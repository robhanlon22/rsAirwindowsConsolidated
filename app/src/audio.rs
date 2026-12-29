//! CPAL streams start only on a transport action. WAV decoding and clock
//! conversion happen on a worker. The output callback owns no file or lock.
use crate::wave::Wave;
use airwindows_dsp::Precision;
use anyhow::{Context, Result, bail, ensure};
use cpal::{
    Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use resampler::{ResamplerFft, SampleRate};
use rs_consolidated::{Layout, Session};
use rs_consolidated_editor::{Command, Playback};
use rtrb::{Consumer, Producer, RingBuffer};
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    thread,
    time::Duration,
};
type Frame = [f64; 2];

macro_rules! dispatch {
    ($format:expr,$build:ident) => {
        match $format {
            SampleFormat::F32 => $build::<f32>,
            SampleFormat::F64 => $build::<f64>,
            SampleFormat::I8 => $build::<i8>,
            SampleFormat::I16 => $build::<i16>,
            SampleFormat::I24 => $build::<cpal::I24>,
            SampleFormat::I32 => $build::<i32>,
            SampleFormat::I64 => $build::<i64>,
            SampleFormat::U8 => $build::<u8>,
            SampleFormat::U16 => $build::<u16>,
            SampleFormat::U24 => $build::<cpal::U24>,
            SampleFormat::U32 => $build::<u32>,
            SampleFormat::U64 => $build::<u64>,
            other => bail!("Unsupported device sample format {other}"),
        }
    };
}

struct Running {
    _input: Option<Stream>,
    _output: Stream,
    pause: Arc<AtomicBool>,
    error: Arc<AtomicBool>,
}
pub(super) struct Player {
    session: Session,
    status: Arc<Mutex<Playback>>,
    file: Option<PathBuf>,
    streams: Option<Running>,
    state: Playback,
}

impl Player {
    pub(super) fn new(session: Session, status: Arc<Mutex<Playback>>) -> Self {
        let mut this = Self {
            session,
            status,
            file: None,
            streams: None,
            state: Playback::default(),
        };
        this.command(Command::Stop);
        this
    }
    pub(super) fn tick(&mut self) {
        if self.streams.as_ref().is_some_and(|s| s.error.load(Relaxed)) {
            self.stop();
            self.state.label = "Stream stopped. Check the WAV or audio devices.".into();
            self.publish();
        }
    }
    fn publish(&self) {
        if let Ok(mut state) = self.status.lock() {
            state.clone_from(&self.state);
        }
    }
    pub(super) fn command(&mut self, command: Command) {
        if let Err(error) = self.apply(command) {
            self.stop();
            self.state.label = format!("{error:#}");
        }
        self.publish();
    }
    fn stop(&mut self) {
        self.streams = None;
        self.state = Playback {
            label: self.file.as_ref().and_then(|p| p.file_name()).map_or_else(
                || "Drop a WAV here. Use headphones for input monitoring.".to_owned(),
                |name| name.to_string_lossy().into_owned(),
            ),
            file: self.file.is_some(),
            ..Playback::default()
        };
    }
    fn apply(&mut self, cmd: Command) -> Result<()> {
        match cmd {
            Command::Open => {}
            Command::File(path) => {
                self.stop();
                Wave::open(&path)?;
                self.file = Some(path);
                self.stop();
            }
            Command::Stop => self.stop(),
            Command::Input if self.state.monitoring => self.stop(),
            Command::Play if !self.state.monitoring && self.streams.is_some() => {
                self.state.playing = !self.state.playing;
                if let Some(s) = &self.streams {
                    s.pause.store(!self.state.playing, Relaxed);
                }
            }
            Command::Play | Command::Input => {
                self.stop();
                let live = cmd == Command::Input;
                let host = cpal::default_host();
                let device = host
                    .default_output_device()
                    .context("No default output device")?;
                let output = device.default_output_config()?;
                let config = output.config();
                ensure!(config.channels > 0, "No output channels");
                let rate = config.sample_rate;
                ensure!(
                    rs_consolidated::SAMPLE_RATES.contains(&f64::from(rate)),
                    "Output must be 44.1 to 192 kHz"
                );
                let (tx, rx) = RingBuffer::new(if live { 8192 } else { 65_536 });
                let error = Arc::new(AtomicBool::new(false));
                let input = if live {
                    let mic = host
                        .default_input_device()
                        .context("No default input device")?;
                    let supported = mic.default_input_config()?;
                    let capture = supported.config();
                    ensure!(
                        capture.channels > 0 && capture.sample_rate == rate,
                        "Choose input and output devices at the same rate"
                    );
                    let stream = dispatch!(supported.sample_format(), input_stream)(
                        &mic,
                        capture,
                        tx,
                        Arc::clone(&error),
                    )?;
                    self.state.label =
                        format!("{}   •   Use headphones", mic.description()?.name());
                    Some(stream)
                } else {
                    let reader = Wave::open(self.file.as_ref().context("Open a WAV first")?)?;
                    // Dropping the consumer below ends the worker without a
                    // join on the UI thread.
                    drop(source(reader, rate, tx, Arc::clone(&error))?);
                    None
                };
                self.session
                    .activate(f64::from(rate), Layout::Stereo)
                    .context("Unsupported output rate")?;
                let pause = Arc::new(AtomicBool::new(false));
                let audio = Output {
                    session: self.session.clone(),
                    rx,
                    pause: Arc::clone(&pause),
                };
                let out = dispatch!(output.sample_format(), output_stream)(
                    &device,
                    config,
                    audio,
                    Arc::clone(&error),
                )?;
                if let Some(input) = &input {
                    input.play()?;
                }
                out.play()?;
                self.streams = Some(Running {
                    _input: input,
                    _output: out,
                    pause,
                    error,
                });
                self.state.monitoring = live;
                self.state.playing = !live;
            }
        }
        Ok(())
    }
}

fn fault(error: Arc<AtomicBool>) -> impl FnMut(cpal::Error) + Send + 'static {
    move |e| {
        if !matches!(
            e.kind(),
            cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied
        ) {
            error.store(true, Relaxed);
        }
    }
}
fn input_stream<T: SizedSample>(
    device: &Device,
    config: StreamConfig,
    mut tx: Producer<Frame>,
    error: Arc<AtomicBool>,
) -> Result<Stream>
where
    f64: FromSample<T>,
{
    let n = usize::from(config.channels);
    Ok(device.build_input_stream(
        config,
        move |data: &[T], _| {
            for f in data.chunks_exact(n) {
                let l = f[0].to_sample::<f64>();
                let r = f.get(1).map_or(l, |v| v.to_sample::<f64>());
                let _ = tx.push([l, r]);
            }
        },
        fault(error),
        None,
    )?)
}
fn output_stream<T: SizedSample + FromSample<f64>>(
    device: &Device,
    config: StreamConfig,
    mut audio: Output,
    error: Arc<AtomicBool>,
) -> Result<Stream> {
    let channels = usize::from(config.channels);
    Ok(device.build_output_stream(
        config,
        move |out: &mut [T], _| audio.render(out, channels),
        fault(error),
        None,
    )?)
}

struct Output {
    session: Session,
    rx: Consumer<Frame>,
    pause: Arc<AtomicBool>,
}
impl Output {
    fn render<T: SizedSample + FromSample<f64>>(&mut self, out: &mut [T], channels: usize) {
        out.fill(T::EQUILIBRIUM);
        if self.pause.load(Relaxed) {
            return;
        }
        let Some(mut block) = self.session.block() else {
            return;
        };
        let mut left = [0.; 512];
        let mut right = [0.; 512];
        let mut remain = out.len() / channels;
        for data in out.chunks_mut(channels * 512) {
            let n = data.len() / channels;
            for i in 0..n {
                let [l, r] = self.rx.pop().unwrap_or([0.; 2]);
                left[i] = Precision::double_input(l);
                right[i] = Precision::double_input(r);
            }
            remain -= n;
            block.render(Precision::Double, &mut left[..n], &mut right[..n], remain);
            for (i, f) in data.chunks_exact_mut(channels).enumerate() {
                let sample = |x: f64| T::from_sample(Precision::double_input(x).clamp(-1., 1.));
                if channels == 1 {
                    f[0] = sample((left[i] + right[i]) * 0.5);
                } else {
                    f[0] = sample(left[i]);
                    f[1] = sample(right[i]);
                }
            }
        }
    }
}

struct Channel {
    src: ResamplerFft,
    input: Vec<f32>,
    output: Vec<f32>,
}

fn source(
    mut wave: Wave,
    rate: u32,
    mut tx: Producer<Frame>,
    error: Arc<AtomicBool>,
) -> Result<thread::JoinHandle<()>> {
    let convert = if rate == wave.rate {
        None
    } else {
        let parse = |hz| {
            SampleRate::try_from(hz)
                .ok()
                .context("Unsupported rate for playback conversion")
        };
        Some((parse(wave.rate)?, parse(rate)?))
    };
    let worker = thread::Builder::new()
        .name("WAV loop".into())
        .spawn(move || {
            // resampler 0.5.2 strides stereo output scratch by the input
            // length. Use separate mono FFTs to avoid overlap or a panic.
            let mut channels: Option<[Channel; 2]> = convert.map(|(from, to)| {
                std::array::from_fn(|_| {
                    let src = ResamplerFft::new(1, from, to);
                    Channel {
                        input: vec![0.; src.chunk_size_input()],
                        output: vec![0.; src.chunk_size_output()],
                        src,
                    }
                })
            });
            let frames = channels.as_ref().map_or(512, |pair| pair[0].output.len());
            let mut feed = || -> Result<()> {
                while !tx.is_abandoned() {
                    if tx.slots() < frames {
                        thread::sleep(Duration::from_millis(3));
                        continue;
                    }
                    if let Some([left, right]) = &mut channels {
                        for (l, r) in left.input.iter_mut().zip(&mut right.input) {
                            [*l, *r] = wave.next(true)?.map(|x| x as f32);
                        }
                        for channel in [&mut *left, &mut *right] {
                            channel
                                .src
                                .resample(&channel.input, &mut channel.output)
                                .map_err(|_| {
                                    anyhow::anyhow!("WAV sample rate conversion failed")
                                })?;
                        }
                        for (&l, &r) in left.output.iter().zip(&right.output) {
                            let _ = tx.push([l.into(), r.into()]);
                        }
                    } else {
                        for _ in 0..frames {
                            let _ = tx.push(wave.next(true)?);
                        }
                    }
                }
                Ok(())
            };
            if feed().is_err() {
                error.store(true, Relaxed);
            }
        })?;
    Ok(worker)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paused_output_neither_reads_nor_advances_and_stereo_uses_first_pair() {
        let session = Session::new(rs_consolidated::catalog::find("PurestGain").unwrap());
        session.activate(48000., Layout::Stereo).unwrap();
        session.set(rs_consolidated::BYPASS, 1.);
        let (mut tx, rx) = RingBuffer::new(16);
        tx.push([-0.4, 0.25]).unwrap();
        tx.push([0.7, -0.125]).unwrap();
        let mut engine = Output {
            session,
            rx,
            pause: Arc::new(AtomicBool::new(true)),
        };
        let mut out = [1f32; 12];
        engine.render(&mut out, 4);
        assert_eq!(out, [0.; 12]);
        engine.pause.store(false, Relaxed);
        let measured = allocation_counter::measure(|| engine.render(&mut out, 4));
        assert_eq!(measured.count_total, 0);
        assert_eq!(
            out,
            [-0.4, 0.25, 0., 0., 0.7, -0.125, 0., 0., 0., 0., 0., 0.]
        );
    }

    #[test]
    fn wave_loop_and_clock_conversion_preserve_both_channels_until_stop() -> Result<()> {
        check_loop(44_100, &[44_100, 48_000, 96_000])?;
        check_loop(96_000, &[48_000, 44_100])?;
        check_loop(32_000, &[192_000])
    }

    fn check_loop(sample_rate: u32, rates: &[u32]) -> Result<()> {
        use std::time::Instant;
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("stereo.wav");
        let mut wav = hound::WavWriter::create(
            &path,
            hound::WavSpec {
                channels: 2,
                sample_rate,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )?;
        for _ in 0..317 {
            wav.write_sample(8192_i16)?;
            wav.write_sample(-2048_i16)?;
        }
        wav.finalize()?;
        for &rate in rates {
            let error = Arc::new(AtomicBool::new(false));
            let (tx, mut rx) = RingBuffer::new(65_536);
            let worker = source(Wave::open(&path)?, rate, tx, Arc::clone(&error))?;
            let start = Instant::now();
            while rx.slots() < 16_384
                && !worker.is_finished()
                && start.elapsed() < Duration::from_secs(5)
            {
                thread::sleep(Duration::from_millis(2));
            }
            let frames: Vec<_> = (0..16_384).map_while(|_| rx.pop().ok()).collect();
            drop(rx);
            worker.join().unwrap();
            assert!(!error.load(Relaxed));
            assert_eq!(frames.len(), 16_384);
            // Measure well past the converter's initial filter delay.
            for &[left, right] in &frames[12_288..] {
                assert!(
                    (left - 0.25).abs() < 0.001,
                    "{sample_rate} -> {rate}: {left}"
                );
                assert!(
                    (right + 0.0625).abs() < 0.001,
                    "{sample_rate} -> {rate}: {right}"
                );
            }
        }
        Ok(())
    }
}
