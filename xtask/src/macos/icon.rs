//! Three plum layers for the macOS app.
use airwindows_packaging::macos::{Artwork, Icon};
use std::io;

pub(super) const ICON: Icon = Icon {
    dark_background: 0x392639,
    draw,
};

fn draw(art: &mut Artwork<'_>) -> io::Result<()> {
    for level in (0..3).rev() {
        let face = Artwork::TOP.map(|(x, y)| (x, y + level as f32 * 7.5));
        let [left, back, right, front] = face;
        let below = |(x, y)| (x, y + 4.);
        art.face(
            0xb15d98,
            &[left, back, right, below(right), below(front), below(left)],
        )?;
        art.face(0x7e3472, &[left, front, below(front), below(left)])?;
        if level > 0 {
            art.face(0xe6afca, &face)?;
        }
    }
    art.top(0x411b4c)
}

#[test]
fn the_opening_meets_the_center_seam() -> io::Result<()> {
    ICON.check_alignment()
}
