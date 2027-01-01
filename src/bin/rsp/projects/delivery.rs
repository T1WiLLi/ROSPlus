//! Registry delivery. Only the owner-approved live spec can be refreshed.
use super::{runtime::Fleet, *};
use std::os::unix::process::CommandExt;
pub fn shell(id: &str) -> Result<()> {
    target(id)?;
    check(unsafe { libc::geteuid() } == 0, "Owner only")?;
    let f: Fleet = serde_json::from_slice(&fs::read(format!("{ROOT}/fleet.json"))?)?;
    let r = &f.get(id).ok_or("Unknown app")?.current;
    Err(Command::new("/usr/bin/docker")
        .args(["exec", "-it", &format!("{}_0", r.project(id)), "/bin/sh"])
        .exec()
        .into())
}
pub fn console(id: &str) -> Command {
    let mut cmd = crate::admin("manage");
    cmd.args(["project-console", &id.replace('/', ".")]);
    cmd
}
fn unit(id: &str) -> String {
    format!("rosplus-pull-{}", name(id))
}
pub fn watching(id: &str) -> bool {
    Path::new(&format!("/etc/systemd/system/{}.timer", unit(id))).exists()
}
pub fn watch(id: &str, on: bool) -> Result<String> {
    target(id)?;
    let key = unit(id);
    let service = format!("/etc/systemd/system/{key}.service");
    let timer = format!("/etc/systemd/system/{key}.timer");
    if on {
        fs::write(service,format!("[Unit]\nDescription=Refresh {id}\nAfter=docker.service\n[Service]\nType=oneshot\nTimeoutStartSec=12min\nExecStart=/usr/local/bin/rsp --project-refresh {id}\n"))?;
        fs::write(timer,format!("[Unit]\nDescription=Watch {id}\n[Timer]\nOnBootSec=5min\nOnUnitInactiveSec=5min\nRandomizedDelaySec=30\n[Install]\nWantedBy=timers.target\n"))?;
        engine::run(&["systemctl", "daemon-reload"])?;
        engine::run(&["systemctl", "enable", "--now", &format!("{key}.timer")])?;
    } else if watching(id) {
        engine::run(&["systemctl", "disable", "--now", &format!("{key}.timer")])?;
        fs::remove_file(timer)?;
        fs::remove_file(service)?;
        engine::run(&["systemctl", "daemon-reload"])?;
    }
    Ok("OK".into())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Compose {
    services: std::collections::BTreeMap<String, Web>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Web {
    image: String,
    expose: [String; 1],
    #[serde(default)]
    environment: std::collections::BTreeMap<String, String>,
}
fn parse(scope: &str, raw: &str) -> Result<Vec<(String, App)>> {
    let spec: Compose = serde_json::from_str(raw)
        .map_err(|_| "Expected Compose JSON with image, expose and optional environment")?;
    check(
        (1..=15).contains(&spec.services.len()),
        "Expected 1–15 services",
    )?;
    spec.services
        .into_iter()
        .map(|(key, v)| {
            let id = format!("{scope}/{key}");
            let app = App::parse(
                &id,
                &format!(
                    "image={}\nport={}\nhostname='{}.home.arpa'",
                    serde_json::to_string(&v.image)?,
                    v.expose[0].parse::<u16>()?,
                    id.split('/').rev().collect::<Vec<_>>().join(".")
                ),
            )?;
            let app = App {
                env: v.environment,
                ..app
            };
            app.validate(&id)?;
            check(
                toml::to_string_pretty(&app)?.len() <= 65536,
                "Manifest too large",
            )?;
            Ok((id, app))
        })
        .collect()
}
pub fn import(scope: &str, path: &str) -> Result<String> {
    let mut raw = String::new();
    fs::File::open(path)?
        .take(262145)
        .read_to_string(&mut raw)?;
    check(raw.len() <= 262144, "Compose file too large")?;
    let drafts = parse(scope, &raw)?;
    for (id, _) in &drafts {
        check(!draft(id)?.exists(), "Draft already exists")?;
    }
    let mut ids = vec![];
    for (id, app) in drafts {
        save_new(&id, &app)?;
        ids.push(id)
    }
    Ok(ids.join("\n"))
}
pub fn github(id: &str, repo: &str, port: &str) -> Result<String> {
    check(
        repo.split('/').count() == 2
            && repo.split('/').all(|p| {
                !p.is_empty()
                    && p.bytes().all(|c| {
                        c.is_ascii_lowercase() || c.is_ascii_digit() || b"-_.".contains(&c)
                    })
            }),
        "Use lowercase owner/repository",
    )?;
    create(id, &format!("ghcr.io/{repo}:main"), port, false)?;
    let path = draft(id)?.with_extension("github.yml");
    fs::File::create_new(&path)?.write_all(include_bytes!("publish.yml"))?;
    Ok(path.display().to_string())
}
#[test]
fn compose_is_data_only() {
    let ok = r#"{"services":{"web":{"image":"app","expose":["80"]}}}"#;
    assert_eq!(parse("demo/dev", ok).unwrap()[0].1.access, Access::Vpn);
    for field in ["ports", "volumes", "command", "privileged", "build"] {
        assert!(parse(
            "demo/dev",
            &ok.replace("\"image\"", &format!("\"{field}\":true,\"image\""))
        )
        .is_err())
    }
}
