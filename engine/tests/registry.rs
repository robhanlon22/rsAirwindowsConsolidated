//! AirwinRegistry and the DAW editor's menu behavior at 3117e4a.
use airwindows_manual::{Browser, Collection, Direction, Order};
use rs_consolidated::catalog::{at, descriptor, entries, find};
use rs_consolidated_product::{AU_SUBTYPE, AUV3_SUBTYPE, ID, KEY, NAME};
use std::collections::HashSet;

#[test]
fn host_identities_survive_release_and_catalog_updates() {
    let identity = airwindows_dsp::Metadata::stereo("Consolidated", &[]);
    assert_eq!(NAME, "rsAirwindowsConsolidated");
    assert_eq!(rs_consolidated_product::VENDOR, airwindows_dsp::VENDOR);
    assert_eq!(ID, "rsAirwindows.Consolidated");
    assert_eq!(ID, identity.id());
    assert_eq!(KEY.to_be_bytes(), identity.key);
    assert_eq!(rs_consolidated_product::AU_MANUFACTURER, "rsAw");
    assert_eq!(AU_SUBTYPE.as_bytes(), identity.au_subtype());
    assert_eq!(AUV3_SUBTYPE, "Z3O3");
}

#[test]
fn registry_and_added_effects_are_unique_and_documented() {
    let all = entries();
    assert_eq!(
        entries().count(),
        if cfg!(feature = "plus") { 576 } else { 565 }
    );
    assert_eq!(AU_SUBTYPE, "Z3OG");
    assert_ne!(AU_SUBTYPE, AUV3_SUBTYPE);
    let mut keys = HashSet::new();
    let mut preset_numbers = HashSet::new();
    for (index, e) in all.enumerate() {
        let m = e.metadata;
        assert_eq!(e.index(), index);
        assert_eq!(at(index).unwrap().metadata.key, m.key);
        assert_eq!(descriptor(e).unwrap().key, m.key);
        assert!(keys.insert(m.key));
        // AUv3 stores the effect subtype as the factory preset number.
        assert!(preset_numbers.insert(m.au_subtype()), "{}", m.name);
        assert_eq!(find(m.name).unwrap().index(), e.index());
        assert_eq!(find(&m.plugin_name()).unwrap().index(), e.index());
        assert_ne!(m.au_subtype(), AU_SUBTYPE.as_bytes());
        assert_ne!(m.au_subtype(), AUV3_SUBTYPE.as_bytes());
        assert_ne!(m.key, KEY.to_be_bytes());
        assert_ne!(m.plugin_name(), NAME);
        assert_ne!(m.id(), ID);
        assert_ne!(e.category, "Unclassified");
        assert!(
            !e.guide.is_empty() && !e.summary.is_empty() && !e.signal_path.is_empty(),
            "{}",
            m.name
        );
    }
    for row in airwindows_manual::REGISTRY_TSV.lines().skip(1) {
        let name = row.split('\t').next().unwrap();
        assert!(find(name).is_some(), "{name}");
    }
    assert_eq!(entries().filter(|e| e.console).count(), 13);
    assert_eq!(entries().map(|e| e.metadata.params.len()).max(), Some(37));
    assert!(find("galactic").is_none());
    assert!(find("rs").is_none());
    assert_eq!(find("Galactic").unwrap().category, "Reverb");
    assert!(find("Galactic").unwrap().article.contains("super-reverb"));
}

#[test]
fn membership_search_and_empty_favorites() {
    let mut browser = Browser::default();
    for (collection, expected) in [
        (Collection::Recommended, 134),
        (Collection::Basic, 39),
        (Collection::Latest, 311),
        (Collection::All, entries().count()),
        (Collection::Desks, 13),
        (Collection::Favorites, 0),
    ] {
        browser.collection = collection;
        assert_eq!(
            browser.results_in(entries()).len(),
            expected,
            "{collection:?}"
        );
    }
    let current = find("Galactic").unwrap();
    assert!(
        browser
            .neighbor_in(current, Direction::Next, entries())
            .is_none()
    );
    browser.favorites.insert("Galactic".to_owned());
    assert_eq!(browser.results_in(entries())[0].metadata.name, "Galactic");
    browser.collection = Collection::All;
    browser.query = "rEvErB".into();
    assert!(
        browser
            .results_in(entries())
            .iter()
            .any(|e| e.metadata.name == "Galactic")
    );
    browser.query = "rscOnSoLeX3 mono".into();
    assert_eq!(
        browser.results_in(entries())[0].metadata.name,
        "ConsoleX3Mono"
    );
    browser.query = "Slow Fade".into();
    assert!(
        browser
            .results_in(entries())
            .iter()
            .any(|e| e.metadata.name == "PurestGain")
    );
    browser.query = "no such effect".into();
    assert!(browser.results_in(entries()).is_empty());
}

#[test]
fn jog_wraps_inside_current_collection_in_either_order() {
    let mut b = Browser::default();
    for order in [Order::Alphabetical, Order::Chris] {
        b.order = order;
        let results = b.results_in(entries());
        let first = results[0];
        let last = *results.last().unwrap();
        assert_eq!(
            b.neighbor_in(first, Direction::Previous, entries())
                .unwrap()
                .index(),
            last.index()
        );
        assert_eq!(
            b.neighbor_in(last, Direction::Next, entries())
                .unwrap()
                .index(),
            first.index()
        );
    }
    b.collection = Collection::All;
    b.category = Some("Reverb");
    b.order = Order::Chris;
    let next = b
        .neighbor_in(find("Galactic").unwrap(), Direction::Next, entries())
        .unwrap();
    assert_eq!(next.metadata.name, "Galactic2");
}

#[test]
#[ignore = "requires the pinned airwin2rack history and Python"]
fn registry_matches_upstream() {
    let output = std::process::Command::new("python3")
        .args(["-B", "../validation/registry.py"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("read the original C++ registry");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let original = std::str::from_utf8(&output.stdout).expect("UTF-8 registry");
    assert_eq!(
        airwindows_manual::REGISTRY_TSV.lines().collect::<Vec<_>>(),
        original.lines().collect::<Vec<_>>()
    );
}

#[test]
fn plus_is_opt_in_and_preserves_the_suite_directory() {
    let suite = airwindows_manual::entries();
    assert_eq!(suite.len(), 565);
    assert!(
        suite
            .zip(entries())
            .all(|(base, linked)| std::ptr::eq(base, linked))
    );
    let added: Vec<_> = entries().skip(565).map(|e| e.metadata.name).collect();
    let names = [
        "ClipOnly3Mod",
        "Madoggy",
        "Slew4Mod",
        "TexturePhase",
        "TextureKalman",
        "SpectralRuin",
        "Spit",
        "Friction",
        "Beating",
        "Fray",
        "Afterimage",
    ];
    if cfg!(feature = "plus") {
        assert_eq!(added, names);
    } else {
        assert!(added.is_empty());
    }
    for name in names {
        assert!(airwindows_manual::find(name).is_none());
        assert_eq!(find(name).is_some(), cfg!(feature = "plus"));
    }
    assert!(at(entries().count()).is_none());
    assert!(at(usize::MAX).is_none());
}

#[test]
fn unrelated_extension_at_the_same_offset_cannot_change_the_session() {
    use airwindows_dsp::Metadata;
    use rs_consolidated::{Session, catalog::Entry};
    static UNLINKED: Entry = Entry::extension(
        0,
        &Metadata::stereo("OtherExtension", &[]),
        "other",
        "Other",
        "Summary",
        "Guide",
        "Path",
    );
    let session = Session::default();
    let generation = session.generation();
    let before = session.state();
    assert!(descriptor(&UNLINKED).is_none());
    session.select(&UNLINKED);
    assert_eq!(session.generation(), generation);
    assert_eq!(session.state(), before);
}
