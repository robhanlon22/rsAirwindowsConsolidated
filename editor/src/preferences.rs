//! Per-user preferences and notes. Only called while creating a session or on UI actions.
use rs_consolidated_catalog::{Browser, Collection, Entry, GALACTIC, Order, find};
use std::{
    env, fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

pub(super) fn directory() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    let root = PathBuf::from(env::var_os("HOME")?).join("Library/Application Support");
    #[cfg(windows)]
    let root = PathBuf::from(env::var_os("APPDATA")?);
    #[cfg(not(any(windows, target_os = "macos")))]
    let root = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(root.join(rs_consolidated_catalog::NAME))
}

fn read(path: &Path) -> Option<String> {
    let mut text = String::new();
    let file = fs::File::open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    file.take(65_536).read_to_string(&mut text).ok()?;
    Some(text)
}

pub(super) fn startup() -> &'static Entry {
    directory()
        .and_then(|dir| read(&dir.join("startup.txt")))
        .and_then(|name| find(name.trim()))
        .unwrap_or(GALACTIC)
}
pub(super) fn notes(dir: Option<&Path>, name: &str) -> String {
    dir.and_then(|dir| read(&dir.join("customDocs").join(format!("{name}.txt"))))
        .unwrap_or_default()
}
pub(super) fn load(dir: Option<&Path>) -> Browser {
    let mut b = Browser::default();
    if let Some(text) = dir.and_then(|d| read(&d.join("browser.txt"))) {
        for line in text.lines() {
            if let Some(c) = line.strip_prefix("collection=") {
                if let Some(choice) = Collection::ALL.into_iter().find(|v| v.label() == c) {
                    b.collection = choice;
                }
            } else if line == "order=chris" {
                b.order = Order::Chris;
            } else if line == "mono=true" {
                b.mono_only = true;
            } else if let Some(name) = line.strip_prefix("favorite=")
                && let Some(entry) = find(name)
            {
                b.favorites.insert(entry.metadata.name.to_owned());
            }
        }
    }
    b
}

fn write(dir: Option<&Path>, name: &str, data: &str) -> io::Result<()> {
    let Some(dir) = dir else {
        return Err(io::Error::other("no configuration folder"));
    };
    fs::create_dir_all(dir)?;
    fs::write(dir.join(name), data)
}
pub(super) fn save(dir: Option<&Path>, b: &Browser) -> io::Result<()> {
    use std::fmt::Write;
    let mut text = format!("collection={}\n", b.collection.label());
    if b.order == Order::Chris {
        text.push_str("order=chris\n");
    }
    if b.mono_only {
        text.push_str("mono=true\n");
    }
    for name in &b.favorites {
        let _ = writeln!(text, "favorite={name}");
    }
    write(dir, "browser.txt", &text)
}
pub(super) fn remember(dir: Option<&Path>, name: &str) -> io::Result<()> {
    write(dir, "startup.txt", name)
}
