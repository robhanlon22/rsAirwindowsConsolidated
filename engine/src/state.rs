//! Fixed-size, versioned state shared by the DAW plug-ins.
use super::{BYPASS, COUNT, MONO, Parameters, Session};
use airwindows_manual::{Entry, entries};

/// Host units. AppKit uses points, Win32 and X11 use physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorSize {
    /// Horizontal extent.
    pub width: u32,
    /// Vertical extent.
    pub height: u32,
}
impl EditorSize {
    /// Smallest supported window.
    pub const MIN: Self = Self {
        width: 800,
        height: 500,
    };
    /// Largest supported window.
    pub const MAX: Self = Self {
        width: 3840,
        height: 2400,
    };
    /// Clamp host requests to the range supported by the surface.
    #[must_use]
    pub fn constrained(self) -> Self {
        Self {
            width: self.width.clamp(Self::MIN.width, Self::MAX.width),
            height: self.height.clamp(Self::MIN.height, Self::MAX.height),
        }
    }
    pub(super) fn pack(self) -> u64 {
        (u64::from(self.width) << 32) | u64::from(self.height)
    }
    pub(super) fn unpack(word: u64) -> Self {
        Self {
            width: (word >> 32) as u32,
            height: word as u32,
        }
    }
}
impl Default for EditorSize {
    fn default() -> Self {
        Self {
            width: 1200,
            height: 750,
        }
    }
}

const HEADER: usize = 24;
/// Exact number of bytes in an RSC1 session.
pub const STATE_SIZE: usize = HEADER + COUNT * 4;

pub(super) struct Snapshot {
    pub entry: &'static Entry,
    pub values: [f32; COUNT],
    pub size: EditorSize,
}

impl Snapshot {
    fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != STATE_SIZE || &bytes[..4] != b"RSC1" {
            return None;
        }
        let entry = entries().find(|e| e.metadata.key == bytes[4..12])?;
        let count = u32::from_le_bytes(bytes[12..16].try_into().ok()?);
        if count as usize != entry.metadata.params.len() {
            return None;
        }
        let size = EditorSize::unpack(u64::from_le_bytes(bytes[16..24].try_into().ok()?));
        if size != size.constrained() {
            return None;
        }
        let mut values = [0.; COUNT];
        for (i, raw) in bytes[HEADER..].as_chunks::<4>().0.iter().enumerate() {
            let x = f32::from_le_bytes(*raw);
            if !(0.0..=1.0).contains(&x)
                || (matches!(i, MONO | BYPASS) && x != 0. && x != 1.)
                || (entry.label(i).is_none() && x != 0.)
            {
                return None;
            }
            values[i] = x;
        }
        Some(Self {
            entry,
            values,
            size,
        })
    }
}
impl Session {
    /// Snapshot the selected effect, normalized controls, and editor size.
    ///
    /// Call on a control thread before writing to a host stream. The fixed-size
    /// payload excludes audio history, favorites, startup choices, and notes.
    pub fn state(&self) -> [u8; STATE_SIZE] {
        let s = self.snapshot();
        let mut out = [0; STATE_SIZE];
        out[..4].copy_from_slice(b"RSC1");
        out[4..12].copy_from_slice(&s.entry.metadata.key);
        out[12..16].copy_from_slice(&(s.entry.metadata.params.len() as u32).to_le_bytes());
        out[16..24].copy_from_slice(&s.size.pack().to_le_bytes());
        for (dst, x) in out[HEADER..]
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(s.values)
        {
            *dst = x.to_le_bytes();
        }
        out
    }

    /// Validate a snapshot and prepare a fresh processor on a control thread.
    ///
    /// Returns the stored editor size on success. An invalid effect, control
    /// count, value, size, or header returns `None` and leaves the session intact.
    pub fn restore(&self, bytes: &[u8]) -> Option<EditorSize> {
        let s = Snapshot::decode(bytes)?;
        let size = s.size;
        self.replace(s);
        Some(size)
    }
}
