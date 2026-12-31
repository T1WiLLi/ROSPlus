//! Public metadata only. Installation always passes through the pinned system verifier.
use crate::core::{metrics::safe, preferences::tr};
use serde::Deserialize;
use std::{
    io::{self, Read},
    process::Stdio,
    time::Duration,
};

const API: &str = "https://api.github.com/repos/T1WiLLi/ROSPlus/releases/latest";
const BASE: &str = "https://github.com/T1WiLLi/ROSPlus/releases/download";
const MAX: u64 = 128 << 20;
#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    browser_download_url: String,
}
#[derive(Deserialize)]
pub struct Release {
    pub tag_name: String,
    draft: bool,
    prerelease: bool,
    body: Option<String>,
    assets: Vec<Asset>,
}
fn version(v: &str) -> Option<[u32; 3]> {
    let parts: Vec<u32> = v
        .split('.')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let [a, b, c] = parts.try_into().ok()?;
    (v == format!("{a}.{b}.{c}")).then_some([a, b, c])
}
fn request(url: &str) -> ureq::Request {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(if url == API { 10 } else { 120 }))
        .redirects(3)
        .https_only(true)
        .build()
        .get(url)
        .set("User-Agent", concat!("ROSPlus/", env!("CARGO_PKG_VERSION")))
}
impl Release {
    fn asset(&self) -> Option<&Asset> {
        let url = format!("{BASE}/{}/ROSPlus.rsp", self.tag_name);
        self.assets.iter().find(|a| {
            a.name == "ROSPlus.rsp"
                && a.browser_download_url == url
                && (4097..=MAX).contains(&a.size)
        })
    }
    fn valid(&self) -> bool {
        !self.draft
            && !self.prerelease
            && self.tag_name.strip_prefix('v').and_then(version).is_some()
            && self.asset().is_some()
    }
    pub fn newer(&self) -> bool {
        self.valid() && version(&self.tag_name[1..]) > version(env!("CARGO_PKG_VERSION"))
    }
    fn notes(&self) -> Vec<String> {
        let mut lines = vec![
            format!(
                "ROSPlus {}   ·   {}",
                self.tag_name,
                if self.newer() {
                    tr("release.available")
                } else {
                    tr("release.current")
                }
            ),
            String::new(),
        ];
        lines.extend(
            self.body
                .as_deref()
                .unwrap_or("")
                .lines()
                .take(180)
                .map(safe),
        );
        lines
    }
}
pub fn latest() -> Result<Option<Release>, String> {
    let err = || tr("release.error").to_string();
    let res = match request(API).call() {
        Ok(r) => r,
        Err(ureq::Error::Status(404, _)) => return Ok(None),
        Err(_) => return Err(err()),
    };
    let item: Release =
        serde_json::from_reader(res.into_reader().take(262144)).map_err(|_| err())?;
    if !item.valid() {
        return Err(err());
    }
    Ok(Some(item))
}
pub fn query(download: bool) -> Result<Vec<String>, String> {
    let Some(r) = latest()? else {
        return Ok(vec![tr("release.none").into()]);
    };
    if !download || !r.newer() {
        return Ok(r.notes());
    }
    let asset = r.asset().ok_or_else(|| tr("release.error").to_string())?;
    let response = request(&asset.browser_download_url)
        .call()
        .map_err(|_| tr("release.error").to_string())?;
    let mut child = crate::system("stage")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut pipe = child.stdin.take().unwrap();
    let count = io::copy(&mut response.into_reader().take(asset.size + 1), &mut pipe);
    drop(pipe);
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() || count.ok() != Some(asset.size) {
        return Err(format!(
            "{} {}",
            tr("release.error"),
            safe(&String::from_utf8_lossy(&out.stderr))
        ));
    }
    use crate::plugins::notifications::{Level, Notification};
    let _ = Notification::new("app.updates", Level::Success, "release.ready")
        .detail(&r.tag_name)
        .send();
    Ok(vec![format!(
        "ROSPlus {} · {}",
        r.tag_name,
        tr("release.ready")
    )])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_and_official_only() {
        let mut r = Release {
            tag_name: "v99.0.0".into(),
            draft: false,
            prerelease: false,
            body: Some("\x1b[31mTest".into()),
            assets: vec![Asset {
                name: "ROSPlus.rsp".into(),
                size: 9000,
                browser_download_url: format!("{BASE}/v99.0.0/ROSPlus.rsp"),
            }],
        };
        assert!(r.newer());
        assert!(!r.notes().join("").contains('\x1b'));
        r.draft = true;
        assert!(!r.newer());
        r.draft = false;
        r.prerelease = true;
        assert!(!r.newer());
        r.prerelease = false;
        r.assets[0].browser_download_url = "https://example.invalid".into();
        assert!(!r.newer());
        assert!(version("1.10.0") > version("1.2.1"));
        assert!(version("1.0.0-rc1").is_none());
    }
}
