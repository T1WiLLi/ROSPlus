//! Local scaffolding. No registry or privileged access until explicit deployment.
use super::*;
use std::collections::BTreeMap;
pub type Site = BTreeMap<String, Vec<u8>>;
pub const WEB: &str = "nginxinc/nginx-unprivileged:stable-alpine";
pub fn index(id: &str) -> Result<PathBuf> {
    Ok(draft(id)?.with_extension("site").join("index.html"))
}
pub fn starter(kind: &str, input: &str) -> Result<String> {
    let id = if slug(input) {
        format!("{input}/prod/web")
    } else {
        input.into()
    };
    target(&id)?;
    match kind {
        "static" => {
            let page = index(&id)?;
            fs::create_dir_all(page.parent().unwrap())?;
            let mut f = fs::File::create_new(&page)?;
            write!(
                f,
                r#"<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>{id}</title><style>body{{background:#17192b;color:#bffbea;font:1.5rem system-ui;margin:15vw}}small{{color:#afbaff}}</style><small>ROSPlus / {id}</small><h1>Hello, world!</h1></html>"#
            )?;
            if let Err(e) = create(&id, WEB, "8080", true) {
                fs::remove_file(page)?;
                return Err(e);
            }
        }
        "echo" => {
            create(&id, "traefik/whoami:v1.11", "80", false)?;
        }
        _ => return Err("Unknown starter".into()),
    }
    Ok(id)
}
fn valid(path: &str) -> bool {
    path.len() <= 200
        && path.split('/').all(|p| {
            !p.is_empty()
                && !p.starts_with('.')
                && p.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
        })
}
pub fn validate(files: &Site) -> Result<()> {
    check(
        files.contains_key("index.html")
            && files.len() <= 256
            && files.keys().all(|p| valid(p))
            && files.values().map(Vec::len).sum::<usize>() <= 2 * 1024 * 1024,
        "Expected index.html and up to 256 public files (2 MiB total)",
    )
}
pub fn collect(id: &str) -> Result<Site> {
    fn visit(root: &Path, dir: &Path, out: &mut Site, left: &mut u64) -> Result<()> {
        for entry in fs::read_dir(dir)? {
            let e = entry?;
            let path = e.path();
            let rel = path.strip_prefix(root)?.to_str().ok_or("Invalid path")?;
            check(
                valid(rel) && out.len() < 256,
                "Remove hidden files, spaces or unsupported names",
            )?;
            if e.file_type()?.is_dir() {
                visit(root, &path, out, left)?;
                continue;
            }
            check(e.file_type()?.is_file(), "Only regular files allowed")?;
            let mut bytes = vec![];
            fs::File::open(path.as_path())?
                .take(*left + 1)
                .read_to_end(&mut bytes)?;
            *left = left
                .checked_sub(bytes.len() as u64)
                .ok_or("Static site exceeds 2 MiB")?;
            out.insert(rel.into(), bytes);
        }
        Ok(())
    }
    let root = draft(id)?.with_extension("site");
    check(
        fs::symlink_metadata(&root)?.is_dir(),
        "Missing site directory",
    )?;
    let mut files = Site::new();
    visit(&root, &root, &mut files, &mut 2097152)?;
    validate(&files)?;
    Ok(files)
}
pub fn publish(files: Site) -> Result<String> {
    use std::os::unix::fs::PermissionsExt;
    validate(&files)?;
    let key = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos()
        .to_string();
    let dir = Path::new("sites").join(&key);
    fs::create_dir_all("sites")?;
    fs::create_dir(&dir)?;
    for (name, data) in files {
        let path = dir.join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        for d in path.ancestors().skip(1).take_while(|p| p.starts_with(&dir)) {
            fs::set_permissions(d, fs::Permissions::from_mode(0o755))?;
        }
        fs::write(&path, data)?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o644))?;
    }
    Ok(key)
}
#[test]
fn reject_unsafe_assets() {
    let mut files = Site::from([("index.html".into(), vec![1])]);
    assert!(validate(&files).is_ok());
    for path in ["../escape", "/root", "a/.env", "a//b", "a:b"] {
        assert!(!valid(path))
    }
    files.insert("large.png".into(), vec![0; 2097152]);
    assert!(validate(&files).is_err())
}
pub fn cleanup() -> Result<()> {
    use super::runtime::Fleet;
    if let Ok(live) = serde_json::from_slice::<Fleet>(&fs::read("fleet.json")?) {
        for item in fs::read_dir("sites").into_iter().flatten().flatten() {
            let key = item.file_name();
            if key.as_encoded_bytes().iter().all(u8::is_ascii_digit)
                && !live
                    .values()
                    .flat_map(|s| std::iter::once(&s.current).chain(s.previous.iter()))
                    .any(|r| r.app.snapshot.as_deref() == key.to_str())
            {
                let _ = fs::remove_dir_all(item.path());
            }
        }
    }
    Ok(())
}
