use serde::Deserialize;
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    hostname: String,
    wifi: Wifi,
    ssh: Ssh,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wifi {
    country: String,
    ssid: String,
    password: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ssh {
    user: String,
    authorized_keys: Vec<String>,
    #[serde(default)]
    trust_official_updates: bool,
}

type Result<T> = std::result::Result<T, &'static str>;
fn valid_name(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_lowercase())
        && s.len() <= 31
        && !s.ends_with('-')
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}
fn parse(input: &str) -> Result<Config> {
    let cfg: Config =
        toml::from_str(input.trim_start_matches('\u{feff}')).map_err(|_| "Invalid TOML")?;
    let w = &cfg.wifi;
    if !valid_name(&cfg.hostname) || !valid_name(&cfg.ssh.user) || cfg.ssh.user == "root" {
        return Err("Invalid hostname or username");
    }
    if w.country.len() != 2
        || !w.country.bytes().all(|b| b.is_ascii_uppercase())
        || !(1..=32).contains(&w.ssid.len())
        || w.ssid == "YOUR_WIFI_NAME"
        || !(8..=63).contains(&w.password.len())
        || w.password == "YOUR_WIFI_PASSWORD"
        || w.password.chars().any(char::is_control)
    {
        return Err("Invalid Wi-Fi settings");
    }
    if cfg.ssh.authorized_keys.is_empty()
        || cfg.ssh.authorized_keys.iter().any(|k| {
            !k.starts_with("ssh-ed25519 ")
                || k.chars().any(char::is_control)
                || k.contains("REPLACE_WITH")
        })
    {
        return Err("An Ed25519 public key is required");
    }
    Ok(cfg)
}
fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}
fn wifi(w: &Wifi) -> String {
    let mut key = [0u8; 32];
    pbkdf2::pbkdf2_hmac::<sha1::Sha1>(w.password.as_bytes(), w.ssid.as_bytes(), 4096, &mut key);
    format!(
        "country={}\nctrl_interface=/run/wpa_supplicant\nnetwork={{\n ssid={}\n scan_ssid=1\n key_mgmt=WPA-PSK\n psk={}\n}}\n",
        w.country, hex(w.ssid.as_bytes()), hex(&key)
    )
}
fn write(path: &str, data: &str, mode: u32) -> Result<()> {
    let tmp = format!("{path}.rsos-new");
    fs::write(&tmp, data)
        .and_then(|_| fs::set_permissions(&tmp, fs::Permissions::from_mode(mode)))
        .and_then(|_| fs::rename(tmp, path))
        .map_err(|_| "Write failed")
}
fn run(cmd: &str, args: &[&str]) -> Result<()> {
    if Command::new(cmd)
        .args(args)
        .status()
        .is_ok_and(|s| s.success())
    {
        Ok(())
    } else {
        Err("System setup failed")
    }
}
fn setup() -> Result<()> {
    let cfg =
        parse(&fs::read_to_string("/boot/firmware/rsos.toml").map_err(|_| "Missing rsos.toml")?)?;
    let user = &cfg.ssh.user;
    for k in &cfg.ssh.authorized_keys {
        write("/run/rsos.pub", k, 0o600)?;
        run("ssh-keygen", &["-lf", "/run/rsos.pub"]).map_err(|_| "Invalid SSH key")?;
    }
    let pending = "/var/lib/rsos/pending";
    if Path::new(pending).exists() {
        if fs::read_to_string(pending).as_ref().ok() != Some(user) {
            return Err("Keep the original account name");
        }
    } else {
        if Command::new("id")
            .arg(user)
            .status()
            .is_ok_and(|s| s.success())
        {
            return Err("Account already exists");
        }
        write(pending, user, 0o600)?;
    }
    if !Path::new(&format!("/home/{user}")).exists() {
        run("useradd", &["-m", "-s", "/usr/local/bin/rsp-login", user])?;
    }
    write(
        "/etc/ssh/rsos_keys",
        &(cfg.ssh.authorized_keys.join("\n") + "\n"),
        0o644,
    )?;
    let ssh_config = format!(
        "AddressFamily inet
AllowUsers {user}@192.168.0.0/16 {user}@10.0.0.0/8 {user}@172.16.0.0/12 {user}@127.0.0.1
AuthorizedKeysFile /etc/ssh/rsos_keys
AuthenticationMethods publickey
PasswordAuthentication no
KbdInteractiveAuthentication no
PermitRootLogin no
DisableForwarding yes
PermitUserRC no
"
    );
    write("/etc/ssh/sshd_config.d/00-rsos.conf", &ssh_config, 0o644)?;
    let signer = cfg
        .ssh
        .authorized_keys
        .iter()
        .find(|s| s.starts_with("ssh-ed25519 "))
        .ok_or("Ed25519 release key required")?;
    let mut signers = format!("rosplus {signer}\n");
    if cfg.ssh.trust_official_updates {
        signers.push_str(include_str!("../.github/release-signers"));
    }
    write("/etc/rosplus/signers", &signers, 0o600)?;
    write(
        "/etc/sudoers.d/rosplus-system",
        &format!("{user} ALL=(root) NOPASSWD: /usr/local/lib/rosplus/system\n"),
        0o440,
    )?;
    write(
        "/etc/sudoers.d/rsos",
        &format!("{user} ALL=(root) NOPASSWD: /usr/local/lib/rosplus/admin\n"),
        0o440,
    )?;
    write("/etc/hostname", &format!("{}\n", cfg.hostname), 0o644)?;
    write(
        "/etc/hosts",
        &format!(
            "127.0.0.1 localhost\n127.0.1.1 {}\n::1 localhost\n",
            cfg.hostname
        ),
        0o644,
    )?;
    run("hostname", &[&cfg.hostname])?;
    // Optional alerts must never prevent first login.
    let _ = run(
        "systemctl",
        &[
            "--no-reload",
            "enable",
            &format!("rsp-watch@{user}.service"),
        ],
    );
    write("/etc/wpa_supplicant/rsos.conf", &wifi(&cfg.wifi), 0o600)?;
    run("ssh-keygen", &["-A"])?;
    Ok(())
}
fn main() {
    if Path::new("/var/lib/rsos/done").exists() {
        return;
    }
    let status = "/boot/firmware/rsos-status.txt";
    if let Err(msg) = setup() {
        let _ = fs::write(status, msg);
        eprintln!("{msg}");
        std::process::exit(1);
    }
    let _ = fs::write(
        status,
        "Valid configuration. Waiting for Wi-Fi, DHCP and SSH.",
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_toml() {
        let raw = r#"hostname = "rustserver"
[wifi]
country = "CA"
ssid = "Café #1"
password = "pass\\word\"123"
[ssh]
user = "adminpi"
authorized_keys = ["ssh-ed25519 test"]"#;
        let cfg = parse(&format!("\u{feff}{}", raw.replace('\n', "\r\n"))).unwrap();
        assert!(wifi(&cfg.wifi).contains("ssid=436166c3a9202331"));
        assert!(parse(&raw.replace("CA", "ca")).is_err());
        assert!(parse(&raw.replace("ssh-ed25519 test", "ssh-ed25519 test\\nextra")).is_err());
    }
    #[test]
    fn template_and_injection() {
        let sample = include_str!("../rsos.example.toml");
        assert!(parse(sample).is_err());
        let s = sample
            .replace("YOUR_WIFI_NAME", "IEEE")
            .replace("YOUR_WIFI_PASSWORD", "password")
            .replace("REPLACE_WITH_PUBLIC_KEY", "example");
        let config = parse(&s).unwrap();
        let output = wifi(&config.wifi);
        assert!(
            output.contains("psk=f42c6fc52df0ebef9ebb4b90b38a5f902e83fe1b135a70e23aed762e9710a12e")
        );
        assert!(!output.contains("password"));
        for bad in ["root", "-bad", "../user", "bad name"] {
            assert!(parse(&s.replace("adminpi", bad)).is_err());
        }
    }
}
