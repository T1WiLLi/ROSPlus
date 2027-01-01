use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    Internal,
    #[default]
    Vpn,
    Public,
    Lan,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct App {
    #[serde(default)]
    pub static_site: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot: Option<String>,
    pub data_path: Option<String>,
    pub image: String,
    pub port: u16,
    pub lan_ip: Option<std::net::Ipv4Addr>,
    pub hostname: String,
    #[serde(default)]
    pub access: Access,
    // Missing means all registered VPN peers. An explicit empty list is an error.
    pub clients: Option<Vec<String>>,
    #[serde(default = "memory")]
    pub memory_mib: u64,
    #[serde(default = "cpu")]
    pub cpu: f64,
    #[serde(default = "one")]
    pub replicas: u8,
    #[serde(default = "health")]
    pub health_path: String,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub secrets: BTreeMap<String, String>,
}
fn memory() -> u64 {
    96
}
fn cpu() -> f64 {
    0.5
}
fn one() -> u8 {
    1
}
fn health() -> String {
    "/".into()
}

pub fn slug(v: &str) -> bool {
    (1..=22).contains(&v.len())
        && v.as_bytes()[0].is_ascii_lowercase()
        && v.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        && !v.ends_with('-')
}
pub fn target(id: &str) -> Result<()> {
    check(
        id.split('/').count() == 3 && id.split('/').all(slug),
        "Expected project/environment/service",
    )
}
pub fn scope(id: &str) -> &str {
    id.rsplit_once('/').unwrap().0
}
pub fn name(id: &str) -> String {
    format!("rsp_{}", id.replace('/', "_"))
}
fn variable(k: &str) -> bool {
    !k.is_empty()
        && k.len() <= 64
        && !k.as_bytes()[0].is_ascii_digit()
        && k.bytes()
            .all(|v| v == b'_' || v.is_ascii_uppercase() || v.is_ascii_digit())
}
pub fn hostname(v: &str) -> bool {
    v.len() <= 200
        && v.contains('.')
        && v.split('.').all(|part| {
            !part.is_empty()
                && part.len() <= 63
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        })
        && v.parse::<std::net::IpAddr>().is_err()
}
impl App {
    pub fn parse(id: &str, data: &str) -> Result<Self> {
        target(id)?;
        let app: Self =
            toml::from_str(data).map_err(|_| "Invalid manifest or unsupported field")?;
        app.validate(id)?;
        Ok(app)
    }
    pub fn validate(&self, id: &str) -> Result<()> {
        target(id)?;
        check(
            (1..=240).contains(&self.image.len())
                && self.image.as_bytes()[0].is_ascii_alphanumeric()
                && self
                    .image
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-/:@".contains(&c))
                && !self.image.contains(".."),
            "Invalid image reference",
        )?;
        check(
            self.port != 0 && hostname(&self.hostname),
            "Invalid hostname or port",
        )?;
        check(
            (16..=4096).contains(&self.memory_mib)
                && (0.05..=4.0).contains(&self.cpu)
                && (1..=8).contains(&self.replicas),
            "Use 16–4096 MiB, 0.05–4 CPUs and 1–8 replicas",
        )?;
        check(
            self.health_path.starts_with('/')
                && self.health_path.len() <= 160
                && self
                    .health_path
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"/-_.%".contains(&c)),
            "Invalid health path",
        )?;
        check(
            !self.static_site
                || (self.image == super::starters::WEB
                    && self.port == 8080
                    && self.data_path.is_none()),
            "Use the static starter image and port",
        )?;
        if let Some(p) = &self.data_path {
            check(
                self.replicas == 1 && matches!(p.as_str(), "/data" | "/app/data" | "/var/lib/app"),
                "Choose /data, /app/data or /var/lib/app with one replica",
            )?;
        }
        if self.access == Access::Lan {
            check(
                self.lan_ip.is_some_and(|ip| {
                    ip.is_private()
                        && !ip.octets().starts_with(&[10, 77, 0])
                        && !ip.octets().starts_with(&[10, 201])
                }),
                "Enter the server LAN IPv4 address",
            )?;
        }
        if let Some(peers) = &self.clients {
            check(
                self.access == Access::Vpn
                    && !peers.is_empty()
                    && peers.len() <= 253
                    && peers.iter().collect::<BTreeSet<_>>().len() == peers.len()
                    && peers.iter().all(|p| {
                        !p.is_empty()
                            && p.len() <= 31
                            && p.as_bytes()[0].is_ascii_lowercase()
                            && p.bytes().all(|c| {
                                c.is_ascii_lowercase() || c.is_ascii_digit() || b"_-".contains(&c)
                            })
                    }),
                "Choose valid, unique VPN clients or omit clients for all peers",
            )?;
        }
        for (k, v) in &self.env {
            check(
                variable(k) && !v.chars().any(char::is_control) && v.len() <= 4096,
                "Invalid environment variable",
            )?;
        }
        for (k, v) in &self.secrets {
            target(v)?;
            check(
                variable(k)
                    && scope(v) == scope(id)
                    && !self.env.contains_key(k)
                    && !self.env.contains_key(&format!("{k}_FILE")),
                "Secrets must be scoped to this project and environment",
            )?;
        }
        Ok(())
    }
    pub fn budget(&self, available: u64) -> Result<()> {
        check(
            self.memory_mib * u64::from(self.replicas) + 200 <= available,
            "Insufficient available memory for this revision and 200 MiB reserve",
        )
    }
    pub fn preview(&self, id: &str) -> String {
        format!(
            "{id}\n{}  →  :{}{}\n{:?}  {}  {}\n{} × {} MiB / {} CPU\nEnv: {}\nSecrets: {}",
            self.image,
            self.port,
            self.health_path,
            self.access,
            self.hostname,
            self.clients
                .as_ref()
                .map(|x| x.join(", "))
                .unwrap_or_default(),
            self.replicas,
            self.memory_mib,
            self.cpu,
            self.env.keys().cloned().collect::<Vec<_>>().join(", "),
            self.secrets.keys().cloned().collect::<Vec<_>>().join(", ")
        )
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Revision {
    pub app: App,
    pub digest: String,
    pub slot: u8,
    pub subnet: u8,
    pub index: u8,
}
impl Revision {
    pub fn ip(&self, i: u8) -> String {
        format!(
            "10.201.{}.{}",
            self.subnet,
            2 + 16 * self.index + 8 * self.slot + i
        )
    }
    pub fn project(&self, id: &str) -> String {
        format!("{}s{}", name(id), self.slot)
    }
    pub fn network(id: &str) -> String {
        name(scope(id))
    }
    pub fn compose(&self, id: &str) -> serde_json::Value {
        let mut services = BTreeMap::new();
        let mut env: BTreeMap<_, _> = self
            .app
            .env
            .iter()
            .map(|(k, v)| (k.clone(), v.replace('$', "$$")))
            .collect();
        let mut mounts = vec![];
        for (k, s) in &self.app.secrets {
            env.insert(format!("{k}_FILE"), format!("/run/secrets/{k}"));
            mounts.push(format!("{ROOT}/secrets/{s}:/run/secrets/{k}:ro"));
        }
        if let Some(key) = &self.app.snapshot {
            mounts.push(format!("{ROOT}/sites/{key}:/usr/share/nginx/html:ro"));
        }
        if let Some(p) = &self.app.data_path {
            mounts.push(format!("storage:{p}"));
        }
        for i in 0..self.app.replicas {
            services.insert(format!("web{i}"),serde_json::json!({
                "image":self.digest,"container_name":format!("{}_{}",self.project(id),i),
                "restart":"unless-stopped","security_opt":["no-new-privileges:true"],
                "cap_drop":["ALL"],"pids_limit":128,"mem_limit":format!("{}m",self.app.memory_mib),
                "cpus":self.app.cpu,"environment":env,"volumes":mounts,
                "networks":{"backend":{"ipv4_address":self.ip(i),"aliases":[id.rsplit('/').next().unwrap()]}},
                "logging":{"driver":"json-file","options":{"max-size":"2m","max-file":"2"}}
            }));
        }
        let mut spec = serde_json::json!({"version":"2.4","services":services,"networks":{"backend":{"external":{"name":Self::network(id)}}}});
        if self.app.data_path.is_some() {
            spec["volumes"] =
                serde_json::json!({"storage":{"external":{"name":format!("{}_data",name(id))}}});
        }
        spec
    }
}
