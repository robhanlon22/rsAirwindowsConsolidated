//! Join the original collection membership to the pinned suite's complete metadata.
#![forbid(unsafe_code)]
use airwindows_catalog::entries;
use std::{
    collections::BTreeMap,
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

type Notes = BTreeMap<String, String>;
fn notes(file: &str) -> io::Result<Notes> {
    let path = format!("../site/src/data/{file}.json");
    println!("cargo::rerun-if-changed={path}");
    Ok(serde_json::from_str(&fs::read_to_string(path)?)?)
}

// Effects omitted from the original menus use the same categories as the suite manual.
fn category(name: &str) -> &'static str {
    match name {
        "CStrip" | "FastDistance2" | "MidBump" => "Filter",
        "BiquadStereo" => "Biquads",
        "SampleUndelay" => "Utility",
        "ClipOnly" => "Clipping",
        "Pafnuty" => "Effects",
        "Dynamics4" | "Gatelinked" => "Dynamics",
        "PointyDeluxe2" | "PunchyGuitar" => "Amp Sims",
        "Spiral3" => "Saturation",
        "TapeHack3" => "Tape",
        "Ultralight3" => "Reverb",
        name if name.starts_with("Console") => "Consoles",
        _ => panic!("Unclassified effect {name}"),
    }
}

fn main() -> io::Result<()> {
    println!("cargo::rerun-if-changed=registry.tsv");
    println!("cargo::rerun-if-changed=../res/awpdoc");
    let rows: BTreeMap<_, _> = include_str!("registry.tsv")
        .lines()
        .skip(1)
        .map(|line| {
            let cols: Vec<_> = line.split('\t').collect();
            (
                cols[0],
                (
                    cols[1],
                    cols[2].parse::<u16>().unwrap_or(u16::MAX),
                    cols[3] == "true",
                    cols[4],
                ),
            )
        })
        .collect();
    let summaries = notes("descriptions")?;
    let guides = notes("guides")?;
    let paths = notes("technical")?;
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    let mut file = fs::File::create(out.join("entries.rs"))?;
    writeln!(file, "static ENTRIES: &[Entry] = &[")?;
    for (index, entry) in entries().enumerate() {
        let meta = entry.metadata;
        let name = meta.name;
        let base = meta
            .parent
            .or_else(|| name.strip_suffix("Mono"))
            .or_else(|| name.strip_suffix("mono"))
            .unwrap_or(name);
        let (cat, order, mono, tags) = rows.get(name).copied().unwrap_or_else(|| {
            let (cat, order, _, _) =
                rows.get(base)
                    .copied()
                    .unwrap_or(("Unclassified", u16::MAX, false, "-"));
            (cat, order, meta.mono, "-")
        });
        let cat = if cat == "Unclassified" {
            category(base)
        } else {
            cat
        };
        let guide = guides.get(name).unwrap_or_else(|| &guides[base]);
        let article = [name, base, if base=="C5RawChannel"{"C5RawConsole"}else{""}].into_iter()
            .find(|n| !n.is_empty() && Path::new(&format!("../res/awpdoc/{n}.txt")).is_file())
            .map_or_else(||"\"\"".to_owned(), |n|format!("include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../res/awpdoc/{n}.txt\"))"));
        let tags = tags
            .split(',')
            .map(|s| match s {
                "Basic" => 1,
                "Recommended" => 2,
                "Latest" => 4,
                "-" => 0,
                _ => panic!("Unknown collection {s}"),
            })
            .sum::<u8>();
        writeln!(
            file,
            "Entry {{ index: {index}, metadata: &airwindows_catalog::CATALOG[{index}], module: {:?}, category: {cat:?}, order: {order}, mono: {mono}, tags: {tags}, console: {}, summary: {:?}, guide: {guide:?}, signal_path: {:?}, article: {article} }},",
            entry.module,
            entry.has_editor(),
            summaries[name],
            paths[name]
        )?;
        if name == "Galactic" {
            println!("cargo::rustc-env=GALACTIC={index}");
        }
    }
    writeln!(file, "];")?;
    Ok(())
}
