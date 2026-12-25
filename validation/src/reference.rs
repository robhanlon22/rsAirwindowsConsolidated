//! Compare every host sample with a fresh instance of the pinned Rust engine.
use crate::{N, samples};
use airwindows_dsp::Precision;
use anyhow::{Context, Result, ensure};
use rs_consolidated::{Sample, Session};

/// Render the expected timeline through the API, independent of each host's wires.
pub(super) fn automated<T: Sample + Into<f64>>(
    session: &Session,
    actual: [Vec<T>; 2],
    changes: &[(usize, usize, f32)],
) -> Result<()> {
    ensure!(actual.iter().all(|plane| plane.len() == N));
    let [mut l, mut r] = samples(|x| {
        if T::SINGLE {
            (x as f32).input()
        } else {
            x.input()
        }
    });
    let precision = if T::SINGLE {
        Precision::Single
    } else {
        Precision::Double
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
            let out: f64 = out.into();
            let expected: f64 = T::output(x).into();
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
