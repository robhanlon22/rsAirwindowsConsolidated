//! Stream WAV files on a worker or render at the original clock offline.
use airwindows_dsp::Precision;
use anyhow::{Context, Result, bail, ensure};
use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
use rs_consolidated::{Layout, Sample, Session};
use std::{
    fs::File,
    io::{BufReader, BufWriter},
    path::Path,
};

pub(super) struct Wave {
    source: WavReader<BufReader<File>>,
    scale: f64,
    left: u32,
    pub(super) rate: u32,
}
impl Wave {
    pub(super) fn open(path: &Path) -> Result<Self> {
        let source = WavReader::open(path).context("Cannot open WAV")?;
        let spec = source.spec();
        ensure!(
            matches!(spec.channels, 1 | 2),
            "Expected a mono or stereo WAV"
        );
        ensure!(source.duration() > 0 && spec.sample_rate > 0, "Empty WAV");
        ensure!(
            (1..=32).contains(&spec.bits_per_sample),
            "Unsupported PCM width"
        );
        let scale = 2.0_f64.powi(1 - i32::from(spec.bits_per_sample));
        Ok(Self {
            left: source.duration(),
            source,
            scale,
            rate: spec.sample_rate,
        })
    }
    fn sample(&mut self) -> Result<f64> {
        let x = match self.source.spec().sample_format {
            SampleFormat::Float => self
                .source
                .samples::<f32>()
                .next()
                .context("Truncated WAV")??
                .input(),
            SampleFormat::Int => {
                f64::from(
                    self.source
                        .samples::<i32>()
                        .next()
                        .context("Truncated WAV")??,
                ) * self.scale
            }
        };
        Ok(x)
    }
    pub(super) fn next(&mut self, repeat: bool) -> Result<[f64; 2]> {
        if self.left == 0 {
            if !repeat {
                return Ok([0.; 2]);
            }
            self.source.seek(0)?;
            self.left = self.source.duration();
        }
        self.left -= 1;
        let l = self.sample()?;
        let r = if self.source.spec().channels == 1 {
            l
        } else {
            self.sample()?
        };
        Ok([l, r])
    }
}

/// Render to a new stereo float WAV. Skip the declared processor delay,
/// retain the original duration and optionally allow additional decay.
pub(super) fn render(session: &Session, input: &Path, output: &Path, tail: f64) -> Result<()> {
    ensure!(
        tail.is_finite() && (0.0..=3600.).contains(&tail),
        "Tail must be 0 to 3600 seconds"
    );
    let mut wave = Wave::open(input)?;
    let rate = wave.rate;
    let latency = session
        .activate(rate.into(), Layout::Stereo)
        .context("WAV must be 44.1 to 192 kHz")? as u64;
    let frames = u64::from(wave.left) + (tail * f64::from(rate)).round() as u64;
    ensure!(
        frames <= (u64::from(u32::MAX) - 80) / 8,
        "Output exceeds the WAV size limit"
    );
    // Write beside the requested file. A decode or finalization error must
    // not expose an incomplete WAV, or block a new render to that path.
    ensure!(!output.try_exists()?, "Choose an unused output file");
    let directory = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let dest = tempfile::NamedTempFile::new_in(directory)
        .context("Cannot write in the output directory")?;
    let mut writer = WavWriter::new(
        BufWriter::new(dest.as_file()),
        WavSpec {
            sample_rate: rate,
            channels: 2,
            bits_per_sample: 32,
            sample_format: SampleFormat::Float,
        },
    )?;
    let mut pos = 0;
    let mut left = [0.; 512];
    let mut right = [0.; 512];
    while pos < frames + latency {
        let n = (frames + latency - pos).min(512) as usize;
        for i in 0..n {
            [left[i], right[i]] = wave.next(false)?;
        }
        let Some(mut block) = session.block() else {
            bail!("Processor busy");
        };
        block.render(Precision::Double, &mut left[..n], &mut right[..n], 0);
        for i in latency.saturating_sub(pos) as usize..n {
            writer.write_sample(f32::output(left[i]))?;
            writer.write_sample(f32::output(right[i]))?;
        }
        pos += n as u64;
    }
    writer.finalize()?;
    // Check again at publication in case another render finished first.
    dest.persist_noclobber(output)
        .context("Cannot create the new output file")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn render_preserves_length_aligns_bypass_and_wont_replace_a_file() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let input = dir.path().join("in.wav");
        let output = dir.path().join("out.wav");
        let mut writer = WavWriter::create(
            &input,
            WavSpec {
                sample_rate: 48000,
                channels: 1,
                bits_per_sample: 16,
                sample_format: SampleFormat::Int,
            },
        )?;
        for i in 0..1033 {
            writer.write_sample((i * 13) as i16)?;
        }
        writer.finalize()?;
        let s = Session::default();
        s.set(rs_consolidated::BYPASS, 1.);
        render(&s, &input, &output, 0.01)?;
        assert!(render(&s, &input, &output, 0.).is_err());
        let mut dest = WavReader::open(&output)?;
        assert_eq!(dest.duration(), 1033 + 480);
        for (i, x) in dest.samples::<f32>().enumerate() {
            assert_eq!(
                x?,
                if i / 2 < 1033 {
                    (i / 2 * 13) as f32 / 32768.
                } else {
                    0.
                }
            );
        }
        Ok(())
    }
}
