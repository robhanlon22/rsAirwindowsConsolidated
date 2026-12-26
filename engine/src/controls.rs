//! Stable normalized slots for the host, with the selected effect's units and menus.
use airwindows_manual::Entry;

/// Largest control bank, used by ConsoleX.
pub const SLOTS: usize = 37;
/// Input gain, ahead of the selected effect.
pub const INPUT: usize = SLOTS;
/// Output gain, following the mono fold if there is one.
pub const OUTPUT: usize = INPUT + 1;
/// Latency-compensated bypass.
pub const BYPASS: usize = OUTPUT + 1;
/// Mono output, either left or the mean of left and right.
pub const MONO: usize = BYPASS + 1;
/// Host parameter count, stable across effect changes.
pub const COUNT: usize = MONO + 1;
/// CubicDBParam's 0 dB setting.
pub const UNITY: f32 = 0.501_187_2;
const MAX_GAIN: f64 = 7.943_282_347_242_815;

/// Convert the normalized level to amplitude with the original unity deadband.
pub fn gain(value: f32) -> f64 {
    level_gain(value, false)
}

// CubicDBParam multiplies the three control values in the host's precision,
// then multiplies the cube by a double-precision maximum and narrows once.
pub(super) fn level_gain(value: f32, single: bool) -> f64 {
    if (f64::from(value) - 0.5011872336272724).abs() <= 5e-6 {
        return 1.;
    }
    if single {
        return f64::from(value * value * value) * MAX_GAIN;
    }
    let x = f64::from(value);
    x * x * x * MAX_GAIN
}

/// Convert between the selected effect's displayed units and normalized controls.
///
/// Slots start at zero. Effect controls occupy the first [`SLOTS`] positions.
/// [`INPUT`], [`OUTPUT`], [`BYPASS`], and [`MONO`] have the same meaning in
/// every session. Check [`Self::label`] before exposing a slot to the host.
/// Parse and format text on the control thread.
pub trait Parameters {
    /// Active name or None for an unused slot.
    fn label(&self, index: usize) -> Option<&'static str>;
    /// Factory setting, including the original trim defaults.
    fn default_value(&self, index: usize) -> f32;
    /// Text used in the editor and by the host.
    fn display(&self, index: usize, value: f32) -> String;
    /// Convert a displayed value or menu label to a normalized setting.
    fn parse(&self, index: usize, text: &str) -> Option<f32>;
    /// Reject unused slots and nonfinite values. Clamp other values to 0–1
    /// and switch bypass and mono output on at or above 0.5.
    fn normalized(&self, index: usize, value: f32) -> Option<f32>;
}

impl Parameters for Entry {
    fn label(&self, index: usize) -> Option<&'static str> {
        Some(match index {
            INPUT => "Input Level",
            OUTPUT => "Output Level",
            BYPASS => "Bypass",
            MONO => "Mono Output",
            _ => self.metadata.params.get(index)?.name,
        })
    }
    fn default_value(&self, index: usize) -> f32 {
        match index {
            INPUT | OUTPUT => UNITY,
            _ => self.metadata.params.get(index).map_or(0., |p| p.default),
        }
    }
    fn display(&self, index: usize, value: f32) -> String {
        match index {
            INPUT | OUTPUT if value == 0. => "-inf dB".into(),
            INPUT | OUTPUT => format!("{:.2} dB", 20. * gain(value).log10()),
            BYPASS => if value >= 0.5 { "On" } else { "Off" }.into(),
            MONO => if value >= 0.5 { "L + R / 2" } else { "Left" }.into(),
            _ => format!(
                "{}{}{}",
                self.metadata.display(index, value.into()),
                self.metadata.unit_separator(index),
                self.metadata.unit(index)
            ),
        }
    }
    fn parse(&self, index: usize, text: &str) -> Option<f32> {
        let text = text.trim();
        let value = match index {
            INPUT | OUTPUT => {
                let text = text.strip_suffix("dB").unwrap_or(text).trim();
                if text.eq_ignore_ascii_case("-inf") {
                    return Some(0.);
                }
                let db = text.parse::<f64>().ok()?;
                if !db.is_finite() || db > 18. {
                    return None;
                }
                (10f64.powf(db / 20.) / MAX_GAIN).cbrt() as f32
            }
            BYPASS | MONO => match text.to_ascii_lowercase().as_str() {
                "on" | "1" | "l + r / 2" => 1.,
                "off" | "0" | "left" => 0.,
                _ => return None,
            },
            _ => self.metadata.parse_display(index, text)? as f32,
        };
        (0.0..=1.0).contains(&value).then_some(value)
    }
    fn normalized(&self, index: usize, value: f32) -> Option<f32> {
        if !value.is_finite() {
            return None;
        }
        self.label(index)?;
        Some(match index {
            BYPASS | MONO => f32::from(value >= 0.5),
            _ => value.clamp(0., 1.),
        })
    }
}
