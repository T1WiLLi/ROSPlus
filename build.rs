//! Generate static dictionaries so the Pi needs neither JSON parsing nor locale files at login.
use std::{collections::BTreeMap, env, fs, path::PathBuf};

fn main() {
    apps();
    banner();
    println!("cargo:rerun-if-changed=lib/i18n");
    let mut locales = BTreeMap::new();
    for item in fs::read_dir("lib/i18n").unwrap() {
        let path = item.unwrap().path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let code = path.file_stem().unwrap().to_str().unwrap().to_string();
        let map: BTreeMap<String, String> = serde_json::from_slice(&fs::read(&path).unwrap())
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(
            map.get("language.name").is_some_and(|s| !s.is_empty()),
            "{code}: language.name"
        );
        assert!(
            !map.values().any(|s| s.chars().any(char::is_control)),
            "{code}: control character"
        );
        locales.insert(code, map);
    }
    let fallback = locales.get("fr").expect("lib/i18n/fr.json");
    let mut out = String::from("pub const LANGUAGES: &[&str] = &[");
    for code in locales.keys() {
        out.push_str(&format!("{code:?},"))
    }
    out.push_str("];\npub fn lookup(lang:&str,key:&'static str)->&'static str {match key {\n");
    for (key, fr) in fallback {
        out.push_str(&format!("{key:?} => match lang {{"));
        for (code, map) in &locales {
            if let Some(value) = map.get(key).filter(|v| *v != fr && !v.is_empty()) {
                out.push_str(&format!("{code:?}=>{value:?},"));
            }
        }
        out.push_str(&format!("_=>{fr:?}}},\n"));
    }
    out.push_str("_=>key,}}");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("languages.rs"),
        out,
    )
    .unwrap();
}

// Keep the original artwork for documentation, ship a compact desktop copy.
fn banner() {
    println!("cargo:rerun-if-changed=assets/banner.png");
    let img = image::open("assets/banner.png").expect("assets/banner.png");
    let small = img.thumbnail(1260, 420).to_rgb8();
    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("banner.jpg");
    let file = std::io::BufWriter::new(fs::File::create(path).unwrap());
    image::codecs::jpeg::JpegEncoder::new_with_quality(file, 90)
        .encode_image(&small)
        .unwrap();
}

/// Discover statically linked applications. Source paths are supplied by Cargo,
/// never by the manifest. Only compile modules checked into the application tree.
fn apps() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("src/bin/rsp/apps");
    println!("cargo:rerun-if-changed=src/bin/rsp/apps");
    let mut modules = String::new();
    let mut entries = BTreeMap::new();
    for dir in fs::read_dir(root).unwrap() {
        let path = dir.unwrap().path();
        if !path.is_dir() {
            continue;
        }
        let manifest = path.join("app.json");
        if !manifest.is_file() {
            continue;
        }
        let meta: serde_json::Value = serde_json::from_slice(&fs::read(&manifest).unwrap())
            .unwrap_or_else(|e| panic!("{}: {e}", manifest.display()));
        let slot = meta["slot"].as_u64().expect("app.json: slot");
        assert!((1..=29).contains(&slot), "Invalid application slot {slot}");
        let field = |key: &str| {
            meta[key]
                .as_str()
                .unwrap_or_else(|| panic!("{}: {key}", manifest.display()))
        };
        let title = field("title");
        let sign = field("sign");
        let keys = field("keywords");
        let icon: [String; 3] = serde_json::from_value(meta["icon"].clone()).expect("icon: 3 rows");
        let [r, g, b]: [u8; 3] =
            serde_json::from_value(meta["color"].clone()).expect("color: [R,G,B]");
        let multi = meta["multiple"].as_bool().unwrap_or(false);
        let source = path.join("mod.rs");
        assert!(source.is_file(), "Missing {}", source.display());
        modules.push_str(&format!("#[path={source:?}] mod app_{slot};\n"));
        let entry=format!("Entry{{title:{title:?},keywords:{keys:?},color:Color::Rgb({r},{g},{b}),sign:{sign:?},icon:{icon:?},multiple:{multi},launch:app_{slot}::launch}},\n");
        assert!(
            entries.insert(slot, entry).is_none(),
            "Duplicate slot {slot}"
        );
    }
    modules.push_str("pub const APPS:&[Entry]=&[\n");
    for (i, (slot, entry)) in entries.into_iter().enumerate() {
        assert_eq!(slot, i as u64 + 1, "Number slots consecutively from 1");
        modules.push_str(&entry);
    }
    modules.push_str("];\n");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("apps.rs"),
        modules,
    )
    .unwrap();
}
