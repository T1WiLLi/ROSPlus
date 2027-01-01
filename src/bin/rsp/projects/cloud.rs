//! Explicit publication only. Never infer public access from a hostname.
use super::*;
fn hex(v: &str, n: usize) -> bool {
    v.len() == n && v.bytes().all(|x| x.is_ascii_hexdigit())
}
fn record(app: &App, zone: &str, tunnel: &str) -> Result<String> {
    let parts: Vec<_> = tunnel.split('-').collect();
    check(
        app.access == Access::Public
            && !app.hostname.ends_with(".home.arpa")
            && hex(zone, 32)
            && parts.len() == 5
            && parts.iter().zip([8, 4, 4, 4, 12]).all(|(s, n)| hex(s, n)),
        "Deploy a public domain and enter a zone ID and tunnel UUID",
    )?;
    Ok(serde_json::json!({"type":"CNAME","name":app.hostname,"content":format!("{tunnel}.cfargotunnel.com"),"proxied":true,"ttl":1}).to_string())
}
pub fn publish(app: &App, input: &str) -> Result<String> {
    let parts: Vec<_> = input.split_whitespace().collect();
    let [zone, tunnel, token] = parts.as_slice() else {
        return Err("Expected zone ID, tunnel UUID and token".into());
    };
    let data = record(app, zone, tunnel)?;
    let api = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout(std::time::Duration::from_secs(15))
        .build();
    let response = api
        .post(&format!(
            "https://api.cloudflare.com/client/v4/zones/{zone}/dns_records"
        ))
        .set("Authorization", &format!("Bearer {token}"))
        .set("Content-Type", "application/json")
        .send_string(&data)
        .map_err(|_| "DNS creation failed. Check permissions and existing records.")?;
    let mut data = vec![];
    response.into_reader().take(65536).read_to_end(&mut data)?;
    check(
        serde_json::from_slice::<serde_json::Value>(&data)?["success"] == true,
        "Cloudflare refused record",
    )?;
    Ok("OK".into())
}
pub fn connector(token: Option<&str>) -> Result<String> {
    let unit = "rosplus-cloudflared.service";
    if let Some(token) = token {
        check(
            token.len() >= 32
                && token.len() <= 2048
                && token
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"=+/_-".contains(&c)),
            "Invalid tunnel token",
        )?;
        check(
            Path::new("/usr/bin/cloudflared").is_file(),
            "Install cloudflared first",
        )?;
        fs::write("tunnel.new", token)?;
        fs::rename("tunnel.new", "tunnel.token")?;
        fs::write(
            format!("/etc/systemd/system/{unit}"),
            r#"[Unit]
Description=ROSPlus Cloudflare connector
After=network-online.target
[Service]
DynamicUser=yes
LoadCredential=token:/var/lib/rosplus-apps/tunnel.token
ExecStart=/usr/bin/cloudflared tunnel --no-autoupdate run --token-file %d/token
ProtectSystem=strict
ProtectHome=yes
NoNewPrivileges=yes
PrivateTmp=yes
Restart=on-failure
RestartSec=15
[Install]
WantedBy=multi-user.target
"#,
        )?;
        engine::run(&["systemctl", "daemon-reload"])?;
        engine::run(&["systemctl", "enable", unit])?;
        engine::run(&["systemctl", "restart", unit])?;
    } else {
        engine::run(&["systemctl", "disable", "--now", unit])?;
        fs::remove_file("tunnel.token")?;
    }
    Ok("OK".into())
}
#[test]
fn private_records_fail_closed() {
    let mut app = App::parse(
        "demo/dev/web",
        "image='web'\nport=80\nhostname='site.example.org'",
    )
    .unwrap();
    let zone = "b".repeat(32);
    let id = "01234567-ffff-1234-abcd-0123456789ab";
    assert!(record(&app, &zone, id).is_err());
    app.access = Access::Public;
    assert!(record(&app, &zone, id)
        .unwrap()
        .contains("cfargotunnel.com"));
    assert!(record(&app, "../", id).is_err())
}
