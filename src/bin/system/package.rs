use super::*;
use std::collections::HashSet;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
#[derive(Deserialize, Serialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub version: String,
    #[serde(default)]
    pub kernel: String,
    #[serde(default)]
    pub packages: Vec<String>,
    pub files: Vec<Entry>,
}
#[derive(Deserialize, Serialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub name: String,
    pub size: u64,
}
pub fn version(s: &str) -> Result<[u32; 3]> {
    let v: Vec<u32> = s
        .split('.')
        .map(str::parse)
        .collect::<std::result::Result<_, _>>()
        .map_err(|_| err("Version"))?;
    let a: [u32; 3] = v.try_into().map_err(|_| err("Version"))?;
    require(s == format!("{}.{}.{}", a[0], a[1], a[2]), "Version")?;
    Ok(a)
}
fn simple(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-+.".contains(&b))
}
impl Package {
    pub fn destination(&self, name: &str) -> Result<(String, u32)> {
        let file = match name {
            "rsp" => ("usr/local/bin/rsp".into(), 0o755),
            "rsp-admin" => ("usr/local/lib/rosplus/admin".into(), 0o755),
            "rsp-manage" => ("usr/local/lib/rosplus/manage".into(), 0o755),
            "rsp-watch@.service" => ("etc/systemd/system/rsp-watch@.service".into(), 0o644),
            "Image" | "board.dtb" if !self.kernel.is_empty() => (
                format!("boot/firmware/rsp-{}-{}", self.version, name),
                0o644,
            ),
            _ if name.starts_with("rsp-app-") && name.ends_with(".service") && simple(name) => {
                (format!("etc/systemd/system/{name}"), 0o644)
            }
            _ if name.starts_with("config/") && simple(&name[7..]) => {
                (format!("etc/rosplus/{name}"), 0o644)
            }
            _ if name.starts_with("modules/")
                && !self.kernel.is_empty()
                && name.split('/').all(simple) =>
            {
                (
                    format!("usr/lib/modules/{}/{}", self.kernel, &name[8..]),
                    0o644,
                )
            }
            _ => return Err(err("Unsupported file")),
        };
        Ok(file)
    }
    fn validate(&self, base: &str) -> Result<()> {
        require(
            version(&self.version)? > version(base)?,
            "Release must be newer",
        )?;
        require(
            self.files.len() <= 2048 && !self.files.is_empty(),
            "File count",
        )?;
        require(
            self.packages.len() <= 40
                && self.packages.iter().all(|p| {
                    simple(p)
                        && !p.ends_with(['-', '+'])
                        && p.bytes().all(|b| !b.is_ascii_uppercase() && b != b'_')
                }),
            "APT name",
        )?;
        require(
            self.kernel.is_empty() || simple(&self.kernel),
            "Kernel release",
        )?;
        let mut names = HashSet::new();
        for e in &self.files {
            self.destination(&e.name)?;
            require(
                names.insert(e.name.as_str()) && e.size > 0 && e.size <= LIMIT,
                "Duplicate or invalid size",
            )?;
        }
        if !self.kernel.is_empty() {
            require(
                names.contains("Image")
                    && names.contains("board.dtb")
                    && names.contains("modules/modules.dep")
                    && names.iter().any(|n| n.contains("/brcmfmac.ko")),
                "Incomplete Pi kernel",
            )?
        }
        Ok(())
    }
}
pub fn unpack(file: &Path, out: &Path, base: &str, signers: &Path) -> Result<Package> {
    let mut input = File::open(file)?;
    let mut head = [0; 4096];
    input.read_exact(&mut head)?;
    let len = head
        .iter()
        .position(|b| *b == 0)
        .ok_or(err("Signature header"))?;
    require(head[len..].iter().all(|b| *b == 0), "Signature padding")?;
    fs::write(out.join("sig"), &head[..len])?;
    let verified = Command::new("/usr/bin/ssh-keygen")
        .args(["-Y", "verify", "-q", "-f"])
        .arg(signers)
        .args(["-I", "rosplus", "-n", "rosplus-system-v1", "-s"])
        .arg(out.join("sig"))
        .stdin(input.try_clone()?)
        .status()?;
    require(verified.success(), "Invalid system signature")?;
    input.seek(SeekFrom::Start(4096))?;
    let mut reader = BufReader::new(input);
    let mut json = String::new();
    reader.by_ref().take(262145).read_line(&mut json)?;
    require(
        json.ends_with('\n') && json.len() <= 262144,
        "Manifest too large",
    )?;
    let p: Package = serde_json::from_str(&json)?;
    p.validate(base)?;
    for (i, e) in p.files.iter().enumerate() {
        let path = out.join(i.to_string());
        let mut dst = File::create(&path)?;
        require(
            io::copy(&mut reader.by_ref().take(e.size), &mut dst)? == e.size,
            "Truncated file",
        )?;
        drop(dst);
        match e.name.as_str() {
            "rsp" => {
                let mut h = [0; 20];
                File::open(&path)?.read_exact(&mut h)?;
                require(
                    h.starts_with(b"\x7fELF\x02\x01") && h[18..20] == [183, 0],
                    "ARM64 ELF required",
                )?;
            }
            "rsp-admin" | "rsp-manage" => require(
                Command::new("/bin/sh")
                    .arg("-n")
                    .arg(path)
                    .status()?
                    .success(),
                "Shell syntax",
            )?,
            "Image" => {
                let mut f = File::open(path)?;
                f.seek(SeekFrom::Start(56))?;
                let mut h = [0; 4];
                f.read_exact(&mut h)?;
                require(h == *b"ARM\x64", "Kernel magic")?;
            }
            "board.dtb" => {
                let mut h = [0; 4];
                File::open(path)?.read_exact(&mut h)?;
                require(h == [208, 13, 254, 237], "Invalid DTB")?;
            }
            _ => {}
        }
    }
    require(reader.fill_buf()?.is_empty(), "Unexpected trailing data")?;
    Ok(p)
}
