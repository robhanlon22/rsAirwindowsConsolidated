//! Drive the standalone renderer without opening a window or an audio device.
#![forbid(unsafe_code)]
use anyhow::Result;
use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
use rs_consolidated::catalog::entries;
use std::{fs, path::Path, process::Command};

fn app() -> Command {
    Command::new(env!("CARGO_BIN_EXE_rsAirwindowsConsolidated"))
}

#[test]
fn reports_the_local_release_without_starting_audio() -> Result<()> {
    let result = app().arg("--version").output()?;
    assert!(result.status.success());
    assert_eq!(
        String::from_utf8(result.stdout)?.trim_end(),
        format!(
            "rsAirwindowsConsolidated {}",
            env!("CARGO_PKG_VERSION_MAJOR")
        )
    );
    Ok(())
}

fn source(path: &Path) -> Result<()> {
    let mut wav = WavWriter::create(
        path,
        WavSpec {
            channels: 2,
            sample_rate: 96_000,
            bits_per_sample: 24,
            sample_format: SampleFormat::Int,
        },
    )?;
    for i in 0..2673_i32 {
        let sample = 1331 - i;
        wav.write_sample(sample * 2048)?;
        wav.write_sample(-sample * 1024)?;
    }
    wav.finalize()?;
    Ok(())
}

#[test]
fn directory_lists_each_effect_once_in_catalog_order() -> Result<()> {
    let result = app().arg("--list").output()?;
    assert!(result.status.success());
    let text = String::from_utf8(result.stdout)?;
    let names = text.lines().map(|row| row.split('\t').next().unwrap());
    assert!(names.eq(entries().map(|entry| entry.metadata.name)));
    Ok(())
}

#[test]
fn displayed_and_normalized_settings_render_the_same_file() -> Result<()> {
    let dir = tempfile::tempdir()?;
    source(&dir.path().join("in.wav"))?;
    for (output, control) in [("six.wav", "1=-6"), ("travel.wav", "1=@0.425")] {
        let result = app()
            .current_dir(dir.path())
            .args([
                "--render",
                "PurestGain",
                "in.wav",
                output,
                control,
                "in=0",
                "out=0",
                "--tail",
                "0.01",
            ])
            .output()?;
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    let path = dir.path().join("six.wav");
    assert_eq!(fs::read(&path)?, fs::read(dir.path().join("travel.wav"))?);
    let mut output = WavReader::open(&path)?;
    assert_eq!(output.spec().sample_format, SampleFormat::Float);
    assert_eq!(output.spec().channels, 2);
    assert_eq!(output.spec().sample_rate, 96000);
    assert_eq!(output.duration(), 2673 + 960);
    let samples = output.samples::<f32>().collect::<Result<Vec<_>, _>>()?;
    assert!(samples.iter().all(|x| x.is_finite()));
    assert!(
        samples
            .as_chunks::<2>()
            .0
            .iter()
            .any(|x| x[0] > 0.01 && x[1] < -0.005)
    );
    Ok(())
}

#[test]
fn unusable_sources_invalid_controls_and_existing_files_leave_no_partial_export() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("in.wav");
    let output = dir.path().join("out.wav");
    source(&input)?;
    let run = |control| {
        app()
            .current_dir(dir.path())
            .args(["--render", "PurestGain", "in.wav", "out.wav", control])
            .output()
    };
    fs::write(&output, b"keep")?;
    assert!(!run("1=-6")?.status.success());
    assert_eq!(fs::read(&output)?, b"keep");
    fs::remove_file(&output)?;
    for control in ["0=-2", "1=@NaN", "3=0", "out=@1.01", "out=bad"] {
        assert!(!run(control)?.status.success());
        assert!(!output.exists());
    }
    let size = fs::metadata(&input)?.len();
    fs::OpenOptions::new()
        .write(true)
        .open(&input)?
        .set_len(size - 91)?;
    assert!(!run("1=-6")?.status.success());
    assert!(!output.exists());
    assert_eq!(fs::read_dir(dir.path())?.count(), 1);
    Ok(())
}

#[test]
fn texture_renders_require_plus_and_skip_the_full_analysis_delay() -> Result<()> {
    let dir = tempfile::tempdir()?;
    source(&dir.path().join("in.wav"))?;
    for name in ["TexturePhase", "TextureKalman"] {
        let output = format!("{name}.wav");
        let render = app()
            .current_dir(dir.path())
            .args(["--render", name, "in.wav", &output])
            .output()?;
        let path = dir.path().join(output);
        if !cfg!(feature = "plus") {
            assert!(!render.status.success());
            assert!(!path.exists());
            continue;
        }
        assert!(
            render.status.success(),
            "{}",
            String::from_utf8_lossy(&render.stderr)
        );
        let mut file = WavReader::open(&path)?;
        assert_eq!(file.duration(), 2673);
        let mut samples = file.samples::<f32>();
        for i in 0..2673_i32 {
            let expected = (1331 - i) as f32 / 4096.;
            assert_eq!(samples.next().unwrap()?, expected);
            assert_eq!(samples.next().unwrap()?, -expected * 0.5);
        }
    }
    Ok(())
}
