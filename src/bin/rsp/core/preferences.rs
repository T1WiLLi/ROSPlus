use ratatui::prelude::Color;
use serde::{Deserialize, Serialize};
use std::{
    cell::{Cell, RefCell},
    fs,
    io::{self, Read},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

pub(crate) const BG: Color = Color::Rgb(30, 30, 46);
pub(crate) const BAR: Color = Color::Rgb(49, 50, 68);
pub(crate) const TEXT: Color = Color::Rgb(205, 214, 244);
pub(crate) const MUTED: Color = Color::Rgb(166, 173, 200);
pub(crate) const MINT: Color = Color::Rgb(166, 227, 161);
pub(crate) const PINK: Color = Color::Rgb(243, 139, 168);
pub(crate) const THEMES: [Color; 4] = [
    Color::Rgb(180, 190, 254),
    MINT,
    PINK,
    Color::Rgb(137, 220, 235),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Wallpaper {
    Banner,
    Mountains,
    Custom,
}
type StringCode = &'static str;
#[derive(Default, Copy, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FileOptions {
    pub(crate) hidden: bool,
    pub(crate) sort_size: bool,
    pub(crate) hide_sidebar: bool,
    pub(crate) start_pinned: bool,
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Preferences {
    pub(crate) theme: usize,
    pub(crate) english: bool,
    #[serde(default, deserialize_with = "read_language")]
    pub(crate) language: Option<StringCode>,
    pub(crate) offset: Option<i8>,
    pub(crate) bar: u8,
    pub(crate) hide_wallpaper: bool,
    pub(crate) colored_border: bool,
    pub(crate) hide_widgets: bool,
    #[serde(deserialize_with = "read_positions")]
    pub(crate) positions: [Option<(u16, u16)>; 32],
    pub(crate) ram_percent: bool,
    pub(crate) disk_percent: bool,
    pub(crate) disk_used: bool,
    pub(crate) no_snap: bool,
    pub(crate) compact: bool,
    pub(crate) reduce_motion: bool,
    pub(crate) hide_hints: bool,
    pub(crate) quality: u8,
    pub(crate) custom: bool,
    pub(crate) banner: bool,
    pub(crate) files: FileOptions,
    pub(crate) pins: Vec<PathBuf>,
}
impl Preferences {
    fn fresh() -> Self {
        Self {
            banner: true,
            quality: 7,
            ..Self::default()
        }
    }
    pub(crate) fn source(&self) -> Wallpaper {
        if self.custom {
            Wallpaper::Custom
        } else if self.banner {
            Wallpaper::Banner
        } else {
            Wallpaper::Mountains
        }
    }
    pub(crate) fn cycle_source(&mut self, next: bool, cached: bool) {
        use Wallpaper::*;
        let source = match (self.source(), next) {
            (Banner, true) | (Custom, false) => Mountains,
            (Banner, false) | (Mountains, true) if cached => Custom,
            (Banner, false) => Mountains,
            _ => Banner,
        };
        self.custom = source == Custom;
        self.banner = source == Banner;
        self.hide_wallpaper = false;
    }
}
fn read_positions<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<[Option<(u16, u16)>; 32], D::Error> {
    let old = Vec::<Option<(u16, u16)>>::deserialize(d)?;
    let mut positions = [None; 32];
    for (slot, value) in positions.iter_mut().zip(old) {
        *slot = value
    }
    Ok(positions)
}
fn config() -> io::Result<PathBuf> {
    std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join(".rosplus.json"))
        .ok_or_else(|| io::Error::other("HOME"))
}
fn load_preferences() -> Preferences {
    config()
        .ok()
        .and_then(|p| read_regular(&p, 1024 * 1024).ok())
        .and_then(|b| serde_json::from_slice::<Preferences>(&b).ok())
        .filter(|p| {
            p.theme < THEMES.len() && p.bar < 4 && p.offset.is_none_or(|v| (-12..=14).contains(&v))
        })
        .map(|mut p| {
            p.pins.retain(|path| {
                path.is_absolute()
                    && path
                        .to_str()
                        .is_some_and(|s| !s.chars().any(char::is_control))
            });
            p.pins.truncate(64);
            p
        })
        .unwrap_or_else(Preferences::fresh)
}
thread_local! {
    static PREFS: RefCell<Preferences> = RefCell::new(load_preferences());
}
pub(crate) fn use_snapshot(snapshot: Preferences) {
    PREFS.set(snapshot);
}
pub(crate) fn preferences() -> Preferences {
    PREFS.with_borrow(Clone::clone)
}
pub(crate) fn file_options() -> FileOptions {
    PREFS.with_borrow(|p| p.files)
}
pub(crate) fn save(p: Preferences) -> io::Result<()> {
    let saved = config().and_then(|path| {
        let f = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path)?;
        serde_json::to_writer(f, &p).map_err(io::Error::other)
    });
    PREFS.set(p);
    saved
}
pub fn position(n: usize) -> Option<(u16, u16)> {
    PREFS.with_borrow(|p| p.positions[n])
}
pub fn place(n: usize, xy: (u16, u16)) -> bool {
    let mut p = preferences();
    p.positions[n] = Some(xy);
    save(p).is_ok()
}
pub fn snap() -> bool {
    PREFS.with_borrow(|p| !p.no_snap)
}
pub fn compact() -> bool {
    PREFS.with_borrow(|p| p.compact)
}
pub fn motion() -> bool {
    PREFS.with_borrow(|p| !p.reduce_motion)
}
pub fn hints() -> bool {
    PREFS.with_borrow(|p| !p.hide_hints)
}
pub fn units() -> (bool, bool, bool) {
    PREFS.with_borrow(|p| (p.ram_percent, p.disk_percent, p.disk_used))
}
thread_local! {static GRAPHICS:Cell<bool>=const{Cell::new(false)};}
pub fn set_graphics(enabled: bool) {
    GRAPHICS.set(enabled)
}
pub fn graphics() -> bool {
    GRAPHICS.get()
}
pub fn quality() -> u8 {
    let q = PREFS.with_borrow(|p| p.quality);
    if q == 0 {
        4
    } else {
        q.min(super::background::MAX_QUALITY)
    }
}
pub(crate) fn source() -> Wallpaper {
    PREFS.with_borrow(Preferences::source)
}
pub fn bar() -> u8 {
    PREFS.with_borrow(|p| p.bar)
}
pub fn wallpaper() -> bool {
    PREFS.with_borrow(|p| !p.hide_wallpaper)
}
pub fn colored_border() -> bool {
    PREFS.with_borrow(|p| p.colored_border)
}
pub fn widgets() -> bool {
    PREFS.with_borrow(|p| !p.hide_widgets)
}
pub(crate) fn toggle(value: bool) -> String {
    if value {
        tr("common.on")
    } else {
        tr("common.off")
    }
    .into()
}
pub fn accent() -> Color {
    PREFS.with_borrow(|p| THEMES[p.theme])
}
include!(concat!(env!("OUT_DIR"), "/languages.rs"));
fn read_language<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<&'static str>, D::Error> {
    let code = Option::<String>::deserialize(d)?;
    Ok(LANGUAGES
        .iter()
        .copied()
        .find(|l| Some(*l) == code.as_deref()))
}
pub fn language() -> &'static str {
    PREFS.with_borrow(|p| p.language.unwrap_or(if p.english { "en" } else { "fr" }))
}
pub fn cycle_language(p: &mut Preferences, next: bool) {
    let i = LANGUAGES.iter().position(|l| *l == language()).unwrap_or(0);
    let n = LANGUAGES.len();
    p.language = Some(LANGUAGES[(i + if next { 1 } else { n - 1 }) % n]);
    p.english = p.language == Some("en")
}
pub fn tr(key: &str) -> &str {
    lookup(language(), key)
}
fn local() -> libc::tm {
    local_at(unsafe { libc::time(std::ptr::null_mut()) })
}
pub fn stamp(seconds: u64) -> String {
    let t = local_at(seconds.min(253402300799) as i64);
    format!(
        "{:02}/{:02} {:02}:{:02}",
        t.tm_mday,
        t.tm_mon + 1,
        t.tm_hour,
        t.tm_min
    )
}
fn local_at(now: i64) -> libc::tm {
    // Both reentrant conversions write into our own buffer. Fixed offsets never change TZ.
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if let Some(hour) = PREFS.with_borrow(|p| p.offset) {
            libc::gmtime_r(&(now + 3600 * i64::from(hour)), &mut tm);
        } else {
            libc::localtime_r(&now, &mut tm);
        }
        tm
    }
}
pub fn clock() -> String {
    let t = local();
    format!("{:02}:{:02}", t.tm_hour, t.tm_min)
}
pub fn date() -> (i32, u32, u32) {
    let t = local();
    (t.tm_year + 1900, (t.tm_mon + 1) as u32, t.tm_mday as u32)
}

pub(crate) fn read_regular(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY)
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::other(tr("common.special_file")));
    }
    let mut bytes = vec![];
    file.take(limit).read_to_end(&mut bytes)?;
    Ok(bytes)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_for_older_settings() {
        let old: Preferences = serde_json::from_str(
            r#"{"positions":[[11,7],null,null,null,null,null,null,null,null,null]}"#,
        )
        .unwrap();
        assert_eq!(old.positions[0], Some((11, 7)));
        assert!(old.positions[10].is_none());
        let p: Preferences = serde_json::from_str(r#"{"english":true}"#).unwrap();
        assert!(p.english);
        assert_eq!(p.bar, 0);
        assert!(!p.hide_wallpaper && !p.hide_widgets && !p.colored_border);
        assert!(p.pins.is_empty() && !p.files.start_pinned);
    }
    #[test]
    fn file_preferences_round_trip() {
        let mut p = Preferences::default();
        p.pins.push("/home/test/été.txt".into());
        p.files.start_pinned = true;
        p.files.sort_size = true;
        let restored: Preferences =
            serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert!(restored.files == p.files);
        assert_eq!(restored.pins, p.pins);
    }
    #[test]
    fn existing_wallpaper_is_preserved_and_banner_is_selectable() {
        let mut p: Preferences = serde_json::from_str(r#"{"custom":true,"quality":8}"#).unwrap();
        assert_eq!(p.source(), Wallpaper::Custom);
        p.cycle_source(true, true);
        assert_eq!(p.source(), Wallpaper::Banner);
        p.cycle_source(false, true);
        assert_eq!(p.source(), Wallpaper::Custom);
        assert_eq!(p.quality, 8);
        let mut old: Preferences = serde_json::from_str(r#"{"custom":false}"#).unwrap();
        assert_eq!(old.source(), Wallpaper::Mountains);
        old.cycle_source(true, false);
        assert_eq!(old.source(), Preferences::fresh().source());
        assert_eq!(old.source(), Wallpaper::Banner);
    }
}

#[cfg(test)]
mod locale_tests {
    use super::*;
    #[test]
    fn generated_translations() {
        assert_eq!(lookup("fr", "app.files"), "Fichiers");
        assert_eq!(lookup("en", "app.files"), "Files");
        assert_eq!(lookup("xx", "app.files"), "Fichiers");
        let p: Preferences = serde_json::from_str(r#"{"language":"en"}"#).unwrap();
        assert_eq!(p.language, Some("en"));
    }
}
