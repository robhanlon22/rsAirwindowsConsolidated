//! Fixed asymmetric numeric test input for each native format.
#![forbid(unsafe_code)]
pub(crate) const N: usize = 2051;
pub(crate) const RATES: &[f64] = &[
    44100., 47_952.048, 48000., 88200., 96000., 132300., 176400., 192000.,
];

// Allocate each plane directly on the heap. The debug host runs on the
// default Windows main stack, including format conversions and comparisons.
pub(crate) fn samples<T>(convert: impl Fn(f64) -> T) -> [Vec<T>; 2] {
    std::array::from_fn(|ch| {
        (0..N)
            .map(|i| {
                let x = ((i * (ch + 11)) % 4096) as f64 / 1536. - 1.25;
                convert(if i == 9 { -0.0 } else { x })
            })
            .collect()
    })
}
