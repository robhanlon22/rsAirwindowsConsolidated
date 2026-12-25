//! Cable lengths are channel counts. MixMaster uses eight pairs per cable.
use rs_consolidated::SLOTS;

pub(super) const CABLES: usize = 10;
const CHANNELS: usize = 16;
const PAIRS: usize = CHANNELS / 2;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(super) struct Port {
    pub channels: u32,
    pub voltages: [f32; CHANNELS],
}
impl Port {
    fn len(&self) -> usize {
        (self.channels as usize).min(CHANNELS)
    }
    pub(super) fn get(&self, i: usize) -> f32 {
        if i < self.len() && self.voltages[i].is_finite() {
            self.voltages[i]
        } else {
            0.
        }
    }
}

#[repr(C)]
pub(super) struct Frame {
    pub inputs: [Port; 2],
    pub cv: [Port; CABLES],
    pub knobs: [f32; SLOTS],
    pub atten: [f32; CABLES],
    pub input_gain: f32,
    pub output_gain: f32,
    pub outputs: [Port; 2],
}

impl Frame {
    pub(super) fn clear(&mut self) {
        self.outputs = [Port {
            channels: 1,
            ..Port::default()
        }; 2];
    }
}

/// Values match the original patch keys.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Routing {
    Sum,
    Poly,
    Interleaved,
    InterleavedSum,
    Unpack,
    Pack,
}
impl Routing {
    pub(super) fn from_id(id: u32) -> Option<Self> {
        Some(match id {
            0 => Self::Sum,
            1 => Self::Poly,
            2 => Self::Interleaved,
            3 => Self::InterleavedSum,
            4 => Self::Unpack,
            5 => Self::Pack,
            _ => return None,
        })
    }
    pub(super) fn capacity(self) -> usize {
        match self {
            Self::Sum | Self::InterleavedSum => 1,
            _ => CHANNELS,
        }
    }
    pub(super) fn channels(self, [l, r]: &[Port; 2]) -> usize {
        match self {
            Self::Sum | Self::InterleavedSum => 1,
            Self::Poly | Self::Pack => l.len().max(r.len()).max(1),
            // An unused second cable still carries a single 0 V channel in Rack.
            Self::Interleaved | Self::Unpack if r.len() >= 2 => PAIRS + r.len().div_ceil(2),
            Self::Interleaved | Self::Unpack => l.len().div_ceil(2).max(1),
        }
    }
    pub(super) fn outputs(self, frame: &mut Frame, count: usize) {
        let [l, r] = &mut frame.outputs;
        if matches!(self, Self::Interleaved | Self::Pack) {
            l.channels = (2 * count.min(PAIRS)) as u32;
            r.channels = (2 * count.saturating_sub(PAIRS)) as u32;
            if r.channels == 0 {
                // Rack cannot drive an empty cable. Clear its residual voltage.
                r.channels = 1;
                r.voltages[0] = 0.;
            }
        } else {
            l.channels = count as u32;
            r.channels = count as u32;
        }
    }
    pub(super) fn read(self, frame: &Frame, i: usize) -> [f64; 2] {
        let [l, r] = &frame.inputs;
        let right = if r.len() == 0 { l } else { r };
        let scale = |x: f32| f64::from(x) * 0.2 * f64::from(frame.input_gain);
        let pair = match self {
            Self::Sum => {
                [l, right].map(|port| scale((0..port.len()).map(|i| port.get(i)).sum()) as f32)
            }
            Self::InterleavedSum => {
                let mut pair = [0f32; 2];
                for port in &frame.inputs {
                    for c in 0..port.len() {
                        // The original float += double rounds after the sum.
                        let side = &mut pair[c % 2];
                        *side = (f64::from(*side) + scale(port.get(c))) as f32;
                    }
                }
                pair
            }
            Self::Poly | Self::Pack => [l, right].map(|port| scale(port.get(i)) as f32),
            Self::Unpack | Self::Interleaved => {
                let port = &frame.inputs[i / PAIRS];
                let c = i % PAIRS * 2;
                [c, c + 1].map(|channel| scale(port.get(channel)) as f32)
            }
        };
        pair.map(f64::from)
    }
    pub(super) fn write(self, frame: &mut Frame, i: usize, pair: [f64; 2]) {
        let [l, r] = pair.map(|x| x as f32 * 5. * frame.output_gain);
        if matches!(self, Self::Interleaved | Self::Pack) {
            let port = &mut frame.outputs[i / PAIRS];
            let c = i % PAIRS * 2;
            port.voltages[c] = l;
            port.voltages[c + 1] = r;
        } else {
            frame.outputs[0].voltages[i] = l;
            frame.outputs[1].voltages[i] = r;
        }
    }
}
