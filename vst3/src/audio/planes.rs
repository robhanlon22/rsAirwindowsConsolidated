//! VST3 allows in-place output, silence flags and cross-channel buffer reuse.
use airwindows_dsp::Precision;
use rs_consolidated::{Block, Layout, Sample};

/// All active channel arrays and samples are borrowed for one block.
#[expect(
    unsafe_code,
    reason = "borrow host planes of the negotiated size and precision"
)]
#[expect(
    clippy::too_many_arguments,
    reason = "keep host pointers and the borrow of the callback independent"
)]
pub(super) unsafe fn transfer<T: Sample>(
    planes: &mut [Vec<f64>; 2],
    block: &mut Block<'_>,
    layout: Layout,
    frames: usize,
    silence: u64,
    input: Option<*mut *mut T>,
    output: Option<*mut *mut T>,
    points: impl Iterator<Item = (usize, usize, f32)>,
) -> Option<u64> {
    if input
        .into_iter()
        .chain(output)
        .any(|p| p.is_null() || !p.is_aligned())
    {
        return None;
    }
    for (i, plane) in planes.iter_mut().enumerate().take(layout.inputs()) {
        let plane = &mut plane[..frames];
        if let Some(input) = input
            && silence & (1 << i) == 0
        {
            // SAFETY: i is within the negotiated input channel array.
            let src = unsafe { input.add(i).read() };
            if src.is_null() || !src.is_aligned() {
                return None;
            }
            // SAFETY: The input plane spans the current callback. Release
            // this borrow before touching any aliased host output.
            let samples = unsafe { std::slice::from_raw_parts(src, frames) };
            for (x, &sample) in plane.iter_mut().zip(samples) {
                *x = sample.input();
            }
        } else {
            plane.fill(0.);
        }
    }
    let mut dest = [std::ptr::null_mut(); 2];
    if let Some(output) = output {
        for (i, p) in dest.iter_mut().enumerate().take(layout.outputs()) {
            // SAFETY: i is within the negotiated output channel array.
            *p = unsafe { output.add(i).read() };
            if p.is_null() || !p.is_aligned() {
                return None;
            }
        }
        if layout.outputs() == 2 && dest[0] == dest[1] {
            return None;
        }
    }
    let [left, right] = planes;
    let precision = if T::SINGLE {
        Precision::Single
    } else {
        Precision::Double
    };
    block.automate(precision, &mut left[..frames], &mut right[..frames], points);
    let mut flags = 0;
    if output.is_some() {
        for (i, p) in dest.into_iter().enumerate().take(layout.outputs()) {
            let mut silent = true;
            for (j, &x) in planes[i][..frames].iter().enumerate() {
                let sample = T::output(x);
                silent &= sample.input() == 0.;
                // SAFETY: j is within the writable host plane, and input
                // borrows ended before this pass.
                unsafe {
                    p.add(j).write(sample);
                }
            }
            if silent {
                flags |= 1 << i;
            }
        }
    }
    Some(flags)
}
