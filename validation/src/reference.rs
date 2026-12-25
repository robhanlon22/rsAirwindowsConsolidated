//! Compare every host sample with a fresh instance of the pinned Rust engine.
use crate::{N, samples};
use airwindows_dsp::Precision;
use anyhow::{Context, Result, ensure};
use rs_consolidated::{Sample, Session};

#[cfg(target_os = "macos")]
pub(super) fn compare(session: &Session, double: bool, actual: [[f64; N]; 2]) -> Result<()> {
    automated(session, double, actual, &[])
}

/// Render the expected timeline through the API, independent of each host's wires.
pub(super) fn automated(
    session: &Session,
    double: bool,
    actual: [[f64; N]; 2],
    changes: &[(usize, usize, f32)],
) -> Result<()> {
    let [mut l, mut r] = samples().map(|p| {
        p.map(|x| {
            if double {
                x.input()
            } else {
                (x as f32).input()
            }
        })
    });
    let precision = if double {
        Precision::Double
    } else {
        Precision::Single
    };
    session.block().context("engine not ready")?.automate(
        precision,
        &mut l,
        &mut r,
        changes.iter().copied(),
    );
    for (ch, (got, reference)) in actual
        .into_iter()
        .zip([l, r])
        .take(session.layout().outputs())
        .enumerate()
    {
        for (frame, (out, x)) in got.into_iter().zip(reference).enumerate() {
            let expected = if double {
                f64::output(x)
            } else {
                f64::from(f32::output(x))
            };
            ensure!(
                out.to_bits() == expected.to_bits(),
                "{} at {} Hz {precision:?}, channel {ch}, frame {frame}. Got {out}, expected {expected}",
                session.entry().metadata.name,
                session.rate()
            );
        }
    }
    Ok(())
}
