//! Per-user preferences and notes. Called at startup and on UI actions only.
use airwindows_manual::{Browser, Collection, Entry, Order};
use rs_consolidated::catalog::{GALACTIC, find};
use std::{
    env, fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

const LIMIT: u64 = 65_536;

pub(super) fn directory() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    let root = PathBuf::from(env::var_os("HOME")?).join("Library/Application Support");
    #[cfg(windows)]
    let root = PathBuf::from(env::var_os("APPDATA")?);
    #[cfg(not(any(windows, target_os = "macos")))]
    let root = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(root.join(rs_consolidated_product::NAME))
}

fn read(path: &Path) -> io::Result<String> {
    if !path.metadata()?.is_file() {
        return Err(io::Error::other("expected a regular file"));
    }
    let mut text = String::new();
    fs::File::open(path)?
        .take(LIMIT + 1)
        .read_to_string(&mut text)?;
    if text.len() as u64 > LIMIT {
        return Err(io::Error::other("configuration exceeds 64 KiB"));
    }
    Ok(text)
}

pub(super) fn startup() -> &'static Entry {
    startup_in(directory().as_deref())
}

pub(super) fn startup_in(dir: Option<&Path>) -> &'static Entry {
    dir.and_then(|dir| read(&dir.join("startup.txt")).ok())
        .and_then(|name| find(name.trim()))
        .unwrap_or(GALACTIC)
}
pub(super) fn notes(dir: Option<&Path>, name: &str) -> String {
    dir.and_then(|dir| read(&dir.join("customDocs").join(format!("{name}.txt"))).ok())
        .unwrap_or_default()
}

fn parse(text: &str) -> Browser {
    let mut b = Browser::default();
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
    b
}

pub(super) fn load(dir: Option<&Path>) -> Browser {
    dir.and_then(|dir| read(&dir.join("browser.txt")).ok())
        .map_or_else(Browser::default, |text| parse(&text))
}

fn folder(dir: Option<&Path>) -> io::Result<&Path> {
    let dir = dir.ok_or_else(|| io::Error::other("no configuration folder"))?;
    fs::create_dir_all(dir)?;
    Ok(dir)
}

fn write(dir: &Path, name: &str, data: &str) -> io::Result<()> {
    let mut file = NamedTempFile::new_in(dir)?;
    file.write_all(data.as_bytes())?;
    file.persist(dir.join(name))?;
    Ok(())
}

#[derive(Clone, Copy)]
pub(super) enum Setting {
    Collection,
    Order,
    MonoOnly,
    Favorite(&'static str),
}

impl Setting {
    fn replaces(self, line: &str) -> bool {
        match self {
            Self::Collection => line.starts_with("collection="),
            Self::Order => line.starts_with("order="),
            Self::MonoOnly => line.starts_with("mono="),
            Self::Favorite(name) => line
                .strip_prefix("favorite=")
                .and_then(find)
                .is_some_and(|e| e.metadata.name == name),
        }
    }
    fn line(self, b: &Browser) -> Option<String> {
        match self {
            Self::Collection => Some(format!("collection={}", b.collection.label())),
            Self::Order if b.order == Order::Chris => Some("order=chris".into()),
            Self::MonoOnly if b.mono_only => Some("mono=true".into()),
            Self::Favorite(name) if b.favorites.contains(name) => Some(format!("favorite={name}")),
            _ => None,
        }
    }
}

pub(super) fn save(dir: Option<&Path>, b: &mut Browser, change: Setting) -> io::Result<()> {
    let dir = folder(dir)?;
    // Lock a stable file because the browser file itself is replaced. A
    // second editor should never wait for another host on its UI thread.
    let lock = fs::File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("browser.lock"))?;
    lock.try_lock()?;
    let old = match read(&dir.join("browser.txt")) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let mut text = String::new();
    for line in old.lines().filter(|line| !change.replaces(line)) {
        text.push_str(line);
        text.push('\n');
    }
    if let Some(line) = change.line(b) {
        text.push_str(&line);
        text.push('\n');
    }
    if text.len() as u64 > LIMIT {
        return Err(io::Error::other("configuration exceeds 64 KiB"));
    }
    write(dir, "browser.txt", &text)?;
    b.favorites = parse(&text).favorites;
    Ok(())
}

pub(super) fn remember(dir: Option<&Path>, name: &str) -> io::Result<()> {
    write(folder(dir)?, "startup.txt", name)
}
