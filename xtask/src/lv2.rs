//! Check what a Linux host discovers in the staged LV2 bundle.
use airwindows_manual::entries;
use airwindows_packaging::{Target, lv2};
use anyhow::{Context, Result, ensure};
use rs_consolidated_product::{NAME, RELEASE};
use std::{fs, path::Path, process::Command};

const URI: &str = "https://github.com/robhanlon22/rsAirwindowsConsolidated#lv2";

pub(super) fn verify(dist: &Path, target: Target) -> Result<()> {
    let bundle = dist.join(format!("{NAME}.lv2"));
    let plugins = lv2::uris(&bundle)?;
    ensure!(plugins == [URI], "unexpected LV2 entries {plugins:?}");
    let metadata = fs::read_to_string(bundle.join("plugin.ttl"))?;
    let project = env!("CARGO_PKG_REPOSITORY");
    ensure!(
        metadata.contains(&format!("<{project}> a doap:Project"))
            && metadata.contains(&format!("lv2:project <{project}>"))
            && metadata.contains(&format!(r#"doap:revision "{RELEASE}""#)),
        "LV2 release does not match {RELEASE}"
    );

    // i686 distributions contain plug-ins only. Both variants must match the
    // complete catalog, and the native app must independently report it too.
    let mut expected: Vec<_> = entries().map(|e| e.metadata.name).collect();
    #[cfg(feature = "plus")]
    expected.extend(airwindows_plus::MANUAL.iter().map(|e| e.metadata.name));
    expected.sort_unstable();
    if !target.is_i686() {
        let app = |arg: &str| -> Result<String> {
            let out = Command::new(dist.join(NAME)).arg(arg).output()?;
            ensure!(out.status.success(), "{NAME} {arg} failed");
            Ok(String::from_utf8(out.stdout)?)
        };
        ensure!(
            app("--version")?.trim() == format!("{NAME} {RELEASE}"),
            "standalone release"
        );
        let list = app("--list")?;
        let mut names = list
            .lines()
            .map(|line| {
                line.split_once('\t')
                    .context("standalone catalog row")
                    .map(|row| row.0)
            })
            .collect::<Result<Vec<_>>>()?;
        names.sort_unstable();
        ensure!(
            names == expected,
            "standalone catalog differs from the manual"
        );
    }
    let info = lv2::info(&bundle, URI)?;
    check(&info, &expected)?;
    println!(
        "Lilv found 46 ports, state, X11 UI and {} factory presets.",
        expected.len()
    );
    Ok(())
}

fn check(info: &str, expected: &[&str]) -> Result<()> {
    for field in [
        "state#interface",
        "ui#X11UI",
        "https://github.com/robhanlon22/rsAirwindowsConsolidated#x11",
    ] {
        ensure!(info.contains(field), "missing LV2 feature {field}");
    }
    ensure!(
        info.lines().any(|line| {
            line.trim_start().starts_with("Optional Features:")
                && line.trim_end().ends_with("urid#map")
        }),
        "missing optional LV2 URID map"
    );
    ensure!(
        info.lines().any(
            |l| l.trim_start().starts_with("Has latency:") && l.trim_end().ends_with("port 45")
        ),
        "missing LV2 latency port"
    );
    let (_, body) = info.split_once("Presets:").context("missing LV2 presets")?;
    let mut names = Vec::new();
    let mut ports: Vec<Vec<&str>> = Vec::new();
    for line in body.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(index) = line.strip_prefix("Port ").and_then(|s| s.strip_suffix(':')) {
            ensure!(
                index.parse::<usize>()? == ports.len(),
                "unexpected LV2 port {index}"
            );
            ports.push(Vec::new());
        } else if let Some(fields) = ports.last_mut() {
            fields.push(line);
        } else {
            names.push(line);
        }
    }
    names.sort_unstable();
    ensure!(
        names.len() == expected.len(),
        "Lilv reported {} presets, expected all {} catalog entries",
        names.len(),
        expected.len()
    );
    for (name, wanted) in names.iter().zip(expected) {
        ensure!(
            name == wanted,
            "unexpected LV2 preset {name}, expected {wanted}"
        );
    }
    ensure!(
        ports.len() == 46,
        "Lilv reported {} ports, expected 46",
        ports.len()
    );
    for (i, fields) in ports.iter().enumerate() {
        let symbol = match i {
            0..=3 => ["input_l", "input_r", "output_l", "output_r"][i].to_owned(),
            4..=40 => format!("p{}", i - 3),
            _ => [
                "input_level",
                "output_level",
                "bypass",
                "mono_output",
                "latency",
            ][i - 41]
                .to_owned(),
        };
        let kind = if i < 4 { "#AudioPort" } else { "#ControlPort" };
        let direction = if matches!(i, 2 | 3 | 45) {
            "#OutputPort"
        } else {
            "#InputPort"
        };
        let has = |suffix| fields.iter().any(|line| line.ends_with(suffix));
        ensure!(
            has(kind)
                && has(direction)
                && fields.iter().any(|l| l
                    .strip_prefix("Symbol:")
                    .is_some_and(|s| s.trim() == symbol)),
            "wrong LV2 port {i} ({symbol})"
        );
    }
    Ok(())
}
