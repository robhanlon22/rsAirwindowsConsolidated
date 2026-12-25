//! Export the host-facing effect catalog as JSON for the documentation site.
#![forbid(unsafe_code)]

use airwindows_dsp::Metadata;
use rs_consolidated_catalog::{Collection, Entry, ID, entries};
use std::fmt::Write;

const RATES: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];

fn main() {
    let effects = entries().map(effect);
    println!("{}", array(effects));
}

fn effect(entry: &Entry) -> String {
    let desc = entry.metadata;
    let params = (0..desc.params.len()).map(|index| parameter(desc, index));
    let latency = RATES.map(|rate| {
        let samples = desc.latency_at(f64::from(rate));
        object([("rate", rate.to_string()), ("samples", samples.to_string())])
    });
    object([
        ("name", quote(desc.name)),
        ("plugin", quote(&desc.plugin_name())),
        ("id", quote(ID)),
        ("category", quote(entry.category)),
        (
            "recommended",
            entry.belongs(Collection::Recommended).to_string(),
        ),
        ("basic", entry.belongs(Collection::Basic).to_string()),
        ("latest", entry.belongs(Collection::Latest).to_string()),
        ("console", entry.console.to_string()),
        ("compatible", entry.mono.to_string()),
        ("parent", desc.parent.map_or_else(|| "null".into(), quote)),
        ("module", quote(entry.module)),
        ("mono", desc.mono.to_string()),
        ("params", array(params)),
        ("latency", array(latency)),
        ("setupLatency", setup_latency(desc)),
    ])
}

fn parameter(desc: &Metadata, index: usize) -> String {
    let param = &desc.params[index];
    let display = |value| quote(&desc.display(index, value));
    object([
        ("name", quote(param.name)),
        ("default", param.default.to_string()),
        ("display", display(f64::from(param.default))),
        ("unit", quote(desc.unit(index))),
        ("separator", quote(desc.unit_separator(index))),
        ("min", display(0.0)),
        ("max", display(1.0)),
        ("options", array(menu_values(desc, index).map(display))),
        ("setup", (desc.setup_parameter() == Some(index)).to_string()),
    ])
}

// Use the same normalized positions as the editor, including uneven menus.
fn menu_values(desc: &Metadata, index: usize) -> impl Iterator<Item = f64> + '_ {
    let steps = desc.menu_steps(index);
    let count = if steps == 0 { 0 } else { steps + 1 };
    (0..count).filter_map(move |step| desc.menu_value(index, step))
}

fn setup_latency(desc: &Metadata) -> String {
    let Some(index) = desc.setup_parameter() else {
        return "[]".into();
    };
    // Setup-dependent latency is independent of sample rate.
    array(menu_values(desc, index).map(|value| {
        let label = desc.display(index, value);
        let samples = desc.configured_latency(44_100.0, |_| value as f32);
        object([("option", quote(&label)), ("samples", samples.to_string())])
    }))
}

fn array(items: impl IntoIterator<Item = String>) -> String {
    format!("[{}]", items.into_iter().collect::<Vec<_>>().join(","))
}

fn object(fields: impl IntoIterator<Item = (&'static str, String)>) -> String {
    let fields = fields
        .into_iter()
        .map(|(key, value)| format!(r#""{key}":{value}"#));
    format!("{{{}}}", fields.collect::<Vec<_>>().join(","))
}

// Rust debug output uses escapes such as \u{1b} that JSON cannot parse.
fn quote(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len() + 2);
    escaped.push('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => {
                escaped.push('\\');
                escaped.push(c);
            }
            '\0'..='\u{1f}' => write!(escaped, "\\u{:04x}", c as u32).expect("write to String"),
            _ => escaped.push(c),
        }
    }
    escaped.push('"');
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;
    use airwindows_catalog::CATALOG;

    #[test]
    fn strings_keep_unicode_and_escape_json_control_characters() {
        assert_eq!(quote("4×\n\\\"\0"), r#""4×\u000a\\\"\u0000""#);
    }

    #[test]
    fn reports_each_setup_delay_in_menu_order() {
        let desc = CATALOG
            .iter()
            .find(|d| d.name == "Madoggy")
            .expect("Madoggy");
        assert_eq!(
            setup_latency(desc),
            concat!(
                r#"[{"option":"1×","samples":0},{"option":"2×","samples":64},"#,
                r#"{"option":"4×","samples":80},{"option":"8×","samples":84}]"#
            )
        );
    }

    #[test]
    fn every_named_menu_option_round_trips_to_its_host_index() {
        for desc in CATALOG {
            for index in 0..desc.params.len() {
                let choices: Vec<_> = menu_values(desc, index).collect();
                let steps = desc.menu_steps(index);
                assert_eq!(choices.len(), if steps > 0 { steps + 1 } else { 0 });
                for (step, value) in choices.into_iter().enumerate() {
                    assert_eq!(desc.menu_index(index, value), Some(step), "{}", desc.name);
                    let label = desc.display(index, value);
                    assert_eq!(desc.parse_display(index, &label), Some(value), "{label}");
                }
            }
        }
    }
}
