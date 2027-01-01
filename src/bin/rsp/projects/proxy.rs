//! One private HTTPS route per VPN app. Public routes live on a separate loopback listener.
use super::{runtime::Fleet, *};
use serde_json::{json, Value};
const STATE: &str = "/var/lib/rosplus-network";
const CERT: &str = "/etc/rosplus/ingress";
pub fn preflight(app: &App) -> Result<()> {
    if app.access == Access::Vpn {
        check(
            Path::new(STATE).join("enabled").exists() && Path::new("/sys/class/net/rsp0").exists(),
            "Enable WireGuard first",
        )?;
        for p in app.clients.iter().flatten() {
            check(
                Path::new(STATE).join("peers").join(p).is_file(),
                "Unknown VPN client",
            )?;
        }
    }
    Ok(())
}
struct Config {
    file: Value,
    hosts: String,
    peers: String,
    public: bool,
    lan: String,
}
fn generate(f: &Fleet, state: &Path) -> Result<Config> {
    let mut file = json!({"http":{"routers":{},"services":{},"middlewares":{}}});
    let mut hosts = String::new();
    let mut peers = String::new();
    let mut public = false;
    let mut lan = String::new();
    let mut bound = None;
    let reserved = fs::read_to_string(state.join("app-peers")).unwrap_or_default();
    for (id, s) in f {
        let r = &s.current;
        let a = &r.app;
        if s.stopped || a.access == Access::Internal {
            continue;
        }
        let key = name(id);
        let hostname = &a.hostname;
        let mut router = json!({"rule":format!("Host(`{hostname}`)"),"service":key});
        if a.access == Access::Vpn {
            hosts.push_str(&format!("10.77.0.1 {hostname}\n"));
            let mut ranges = vec![];
            if let Some(list) = &a.clients {
                for peer in list {
                    let row = fs::read_to_string(state.join("peers").join(peer)).or_else(|_| {
                        // Revocation removes the WireGuard key. Retain its reserved address until policy removal.
                        reserved
                            .lines()
                            .find_map(|l| {
                                l.split_once(' ')
                                    .filter(|(n, _)| n == peer)
                                    .map(|(_, ip)| ip.to_owned())
                            })
                            .ok_or("Unknown VPN client")
                    })?;
                    let ip = row
                        .split_whitespace()
                        .next()
                        .ok_or("Missing peer address")?;
                    let addr = ip.parse::<std::net::Ipv4Addr>()?.octets();
                    check(
                        addr[..3] == [10, 77, 0] && (2..=254).contains(&addr[3]),
                        "Invalid VPN address",
                    )?;
                    peers.push_str(&format!("{peer} {ip}\n"));
                    ranges.push(format!("{ip}/32"));
                }
            } else {
                ranges.push("10.77.0.0/24".into());
            }
            check(!ranges.is_empty(), "Empty VPN policy")?;
            file["http"]["middlewares"][&key] = json!({"ipAllowList":{"sourceRange":ranges}});
            router["entryPoints"] = json!(["vpn"]);
            router["middlewares"] = json!([key]);
            router["tls"] = json!({});
        } else if a.access == Access::Lan {
            let ip = a.lan_ip.ok_or("Missing LAN IP")?;
            check(bound.is_none_or(|addr| addr == ip), "Use one LAN interface")?;
            bound = Some(ip);
            lan.push_str(&format!("{ip} {hostname}\n"));
            file["http"]["middlewares"][&key] =
                json!({"ipAllowList":{"sourceRange":[format!("{ip}/24")]}});
            router["entryPoints"] = json!(["lan"]);
            router["middlewares"] = json!([key]);
            router["tls"] = json!({});
        } else {
            public = true;
            router["entryPoints"] = json!(["tunnel"]);
        }
        file["http"]["routers"][&key] = router;
        let servers = (0..a.replicas)
            .map(|i| json!({"url":format!("http://{}:{}",r.ip(i),a.port)}))
            .collect::<Vec<_>>();
        file["http"]["services"][&key] = json!({"loadBalancer":{"servers":servers,"healthCheck":{"path":a.health_path,"interval":"15s","timeout":"3s"}}});
    }
    if !hosts.is_empty() || !lan.is_empty() {
        file["tls"] = json!({"certificates":[{"certFile":format!("{CERT}/vpn.crt"),"keyFile":format!("{CERT}/vpn.key")}]});
    }
    Ok(Config {
        file,
        hosts,
        peers,
        public,
        lan,
    })
}
pub fn sync(f: &Fleet) -> Result<()> {
    use std::os::fd::AsRawFd;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open("/run/rsp-network.lock")?;
    check(
        unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } == 0,
        "Network busy",
    )?;
    let c = generate(f, Path::new(STATE))?;
    fs::write("routes.yml", serde_json::to_vec(&c.file)?)?;
    fs::write("lan-hosts", c.lan)?;
    fs::write("app-hosts", c.hosts)?;
    fs::write("app-peers", c.peers)?;
    engine::run(&[
        "bash",
        "/etc/rosplus/config/ingress.sh",
        if c.public { "tunnel" } else { "private" },
    ])?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::super::runtime::Service;
    use super::*;
    #[test]
    fn separate_listeners_and_clients() {
        let dir = std::env::temp_dir().join(format!("rsp-routes-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        fs::create_dir(dir.join("peers")).unwrap();
        fs::write(dir.join("peers/alice"), "10.77.0.2 app key").unwrap();
        let mut f = Fleet::new();
        for (i, access) in [Access::Vpn, Access::Public, Access::Internal]
            .into_iter()
            .enumerate()
        {
            let id = format!("test/live/app{i}");
            let mut app = App::parse(
                &id,
                &format!("image='web'\nport=8000\nhostname='app{i}.example.org'\nreplicas=2"),
            )
            .unwrap();
            app.access = access;
            if i == 0 {
                app.clients = Some(vec!["alice".into()]);
            }
            f.insert(
                id,
                Service {
                    current: Revision {
                        app,
                        digest: String::new(),
                        slot: 0,
                        subnet: 1,
                        index: i as u8,
                    },
                    previous: None,
                    stopped: false,
                },
            );
        }
        let c = generate(&f, &dir).unwrap();
        let http = &c.file["http"];
        assert_eq!(
            http["routers"]["rsp_test_live_app0"]["entryPoints"],
            json!(["vpn"])
        );
        assert_eq!(
            http["middlewares"]["rsp_test_live_app0"]["ipAllowList"]["sourceRange"],
            json!(["10.77.0.2/32"])
        );
        assert_eq!(
            http["routers"]["rsp_test_live_app1"]["entryPoints"],
            json!(["tunnel"])
        );
        assert!(http["routers"].get("rsp_test_live_app2").is_none());
        assert_eq!(c.hosts, "10.77.0.1 app0.example.org\n");
        if let Ok(path) = std::env::var("RSP_ROUTE_FIXTURE") {
            fs::write(path, serde_json::to_vec(&c.file).unwrap()).unwrap();
        }
        fs::remove_file(dir.join("peers/alice")).unwrap();
        assert!(generate(&f, &dir).is_err());
        fs::write(dir.join("app-peers"), &c.peers).unwrap();
        assert_eq!(generate(&f, &dir).unwrap().peers, c.peers);
        fs::remove_dir_all(dir).unwrap();
    }
}
