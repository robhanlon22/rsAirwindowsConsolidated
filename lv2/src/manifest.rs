//! Write an LV2 bundle from the same ordered port definitions as the processor.
#![forbid(unsafe_code)]
use rs_consolidated::catalog::{GALACTIC, entries};
use rs_consolidated::{BYPASS, COUNT, MONO, Parameters, SLOTS};
use rs_consolidated_lv2::{EFFECT, FIRST, LATENCY, UI, URI};
use rs_consolidated_product::NAME;
use std::{
    env, fs,
    io::{BufWriter, Result, Write},
    path::PathBuf,
};

const PREFIXES: &str = r#"@prefix doap: <http://usefulinc.com/ns/doap#> .
@prefix lv2: <http://lv2plug.in/ns/lv2core#> .
@prefix pset: <http://lv2plug.in/ns/ext/presets#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix state: <http://lv2plug.in/ns/ext/state#> .
@prefix ui: <http://lv2plug.in/ns/extensions/ui#> .
@prefix urid: <http://lv2plug.in/ns/ext/urid#> .
"#;

fn control(i: usize) -> (String, String) {
    if i < SLOTS {
        (format!("p{}", i + 1), format!("Control {}", i + 1))
    } else {
        let label = GALACTIC.label(i).expect("global control");
        (
            label.to_ascii_lowercase().replace(' ', "_"),
            label.to_owned(),
        )
    }
}

fn main() -> Result<()> {
    let root = PathBuf::from(env::args_os().nth(1).expect("LV2 bundle path"));
    let release = env!("CARGO_PKG_VERSION_MAJOR");
    let project = env!("CARGO_PKG_REPOSITORY");
    let uri = URI.to_string_lossy();
    let ui = UI.to_string_lossy();
    let effect = EFFECT.to_string_lossy();
    let mut manifest = BufWriter::new(fs::File::create(root.join("manifest.ttl"))?);
    let mut plugin = BufWriter::new(fs::File::create(root.join("plugin.ttl"))?);
    let mut presets = BufWriter::new(fs::File::create(root.join("presets.ttl"))?);
    writeln!(
        manifest,
        r#"{PREFIXES}
<{uri}> a lv2:Plugin ; lv2:binary <{NAME}.so> ; rdfs:seeAlso <plugin.ttl> .
<{ui}> a ui:X11UI ; ui:binary <{NAME}.so> ; rdfs:seeAlso <plugin.ttl> ."#
    )?;
    writeln!(
        plugin,
        r#"{PREFIXES}
<{project}> a doap:Project ;
    doap:name "{NAME}" ;
    doap:release [ a doap:Version ; doap:revision "{release}" ] .

<{effect}> a rdf:Property ;
    rdfs:label "Effect name" .

<{ui}> a ui:X11UI ;
    lv2:requiredFeature ui:parent, ui:idleInterface, <http://lv2plug.in/ns/ext/instance-access> ;
    lv2:optionalFeature ui:resize, ui:touch ;
    lv2:extensionData ui:idleInterface, ui:resize .

<{uri}> a lv2:Plugin ;
    doap:name "{NAME}" ;
    lv2:project <{project}> ;
    doap:license <https://opensource.org/license/mit/> ;
    lv2:optionalFeature urid:map ;
    lv2:extensionData state:interface ;
    ui:ui <{ui}> ;
    lv2:port"#
    )?;
    for (i, name) in ["Input L", "Input R", "Output L", "Output R"]
        .iter()
        .enumerate()
    {
        let direction = if i < 2 { "InputPort" } else { "OutputPort" };
        let symbol = name.to_ascii_lowercase().replace(' ', "_");
        writeln!(
            plugin,
            r#"    [ a lv2:AudioPort, lv2:{direction} ; lv2:index {i} ; lv2:symbol "{symbol}" ; lv2:name "{name}" ],"#
        )?;
    }
    for i in 0..COUNT {
        let (sym, name) = control(i);
        let props = if matches!(i, BYPASS | MONO) {
            " ; lv2:portProperty lv2:toggled"
        } else {
            ""
        };
        writeln!(
            plugin,
            r#"    [ a lv2:ControlPort, lv2:InputPort ; lv2:index {} ; lv2:symbol "{sym}" ; lv2:name "{name}" ; lv2:minimum 0.0 ; lv2:maximum 1.0 ; lv2:default {:.9}{props} ],"#,
            FIRST + i,
            GALACTIC.default_value(i)
        )?;
    }
    writeln!(
        plugin,
        r#"    [ a lv2:ControlPort, lv2:OutputPort ; lv2:index {LATENCY} ; lv2:symbol "latency" ; lv2:name "Latency" ; lv2:designation lv2:latency ; lv2:portProperty lv2:reportsLatency, lv2:integer ] ."#
    )?;
    writeln!(presets, "{PREFIXES}")?;
    for e in entries() {
        let name = e.metadata.name;
        assert!(
            name.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
        );
        let resource = format!("<{uri}-{name}>");
        writeln!(
            manifest,
            "{resource} a pset:Preset ; lv2:appliesTo <{uri}> ; rdfs:seeAlso <presets.ttl> ."
        )?;
        writeln!(
            presets,
            r#"{resource} a pset:Preset ; lv2:appliesTo <{uri}> ; rdfs:label "{name}" ;
    state:state [ <{effect}> "{name}" ] ;
    lv2:port"#
        )?;
        for i in 0..COUNT {
            let end = if i + 1 == COUNT { "." } else { "," };
            let (sym, _) = control(i);
            writeln!(
                presets,
                r#"    [ lv2:symbol "{sym}" ; pset:value {:.9} ]{end}"#,
                e.default_value(i)
            )?;
        }
    }
    manifest.flush()?;
    plugin.flush()?;
    presets.flush()
}
