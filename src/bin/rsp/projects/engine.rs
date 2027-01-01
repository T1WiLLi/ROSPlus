use super::*;
pub fn run(args: &[&str]) -> Result<String> {
    let out = Command::new("/usr/bin/timeout")
        .arg("-k")
        .arg("5")
        .arg(if args[0] == "bash" { "3600" } else { "240" })
        .args(args)
        .output()?;
    if !out.status.success() {
        let context = match args[0] {
            "docker-compose" => {
                "Compose failed. Check Docker, memory limits and image compatibility"
            }
            "docker" if args[1] == "pull" => {
                "Image pull failed. Check the reference and registry connectivity"
            }
            "bash" => {
                return Err(String::from_utf8_lossy(&out.stderr)
                    .lines()
                    .last()
                    .unwrap_or("Engine operation failed")
                    .to_string()
                    .into())
            }
            _ => "Operation failed. Check engine status and system logs",
        };
        return Err(context.into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().into())
}
pub fn engine(op: &str) -> Result<String> {
    run(&["bash", "/etc/rosplus/config/engine.sh", op])?;
    Ok(format!("Docker • {op} OK"))
}
pub fn pull(image: &str) -> Result<String> {
    run(&["docker", "pull", image])?;
    let raw = run(&[
        "docker",
        "image",
        "inspect",
        "--format",
        "{{.Os}}/{{.Architecture}} {{index .RepoDigests 0}}",
        image,
    ])?;
    let digest = raw
        .strip_prefix("linux/arm64 ")
        .ok_or("Expected a Linux ARM64 image")?;
    check(digest.contains("@sha256:"), "Missing image digest")?;
    Ok(digest.into())
}
pub fn ensure_network(id: &str, subnet: u8) -> Result<()> {
    let network = Revision::network(id);
    let range = format!("10.201.{subnet}.0/24");
    let inspect = || {
        run(&[
            "docker",
            "network",
            "inspect",
            "--format",
            r#"{{.Driver}} {{.Internal}} {{index .Labels "rosplus.scope"}} {{(index .IPAM.Config 0).Subnet}}"#,
            &network,
        ])
    };
    if inspect().is_err() {
        run(&[
            "docker",
            "network",
            "create",
            "--internal",
            "--driver",
            "bridge",
            "--label",
            &format!("rosplus.scope={}", scope(id)),
            "--subnet",
            &range,
            &network,
        ])?;
    }
    check(
        inspect()? == format!("bridge true {} {range}", scope(id)),
        "Conflicting Docker network",
    )
}
pub fn compose(id: &str, r: &Revision, op: &str) -> Result<()> {
    let project = r.project(id);
    let path = format!("{ROOT}/{project}.json");
    fs::write(&path, serde_json::to_vec(&r.compose(id))?)?;
    let mut cmd = vec!["docker-compose", "-p", &project, "-f", &path, op];
    match op {
        "up" => cmd.extend(["-d", "--no-build", "--force-recreate"]),
        "down" => cmd.push("--remove-orphans"),
        _ => (),
    }
    run(&cmd)?;
    if op == "down" {
        fs::remove_file(path)?;
    }
    Ok(())
}
pub fn healthy(r: &Revision) -> Result<()> {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(40);
    while std::time::Instant::now() < end {
        if (0..r.app.replicas).all(|i| {
            Command::new("/usr/bin/curl")
                .args([
                    "--silent",
                    "--fail",
                    "--max-time",
                    "2",
                    "--output",
                    "/dev/null",
                    &format!("http://{}:{}{}", r.ip(i), r.app.port, r.app.health_path),
                ])
                .status()
                .is_ok_and(|v| v.success())
        }) {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    Err("HTTP health check failed".into())
}
pub fn observe(id: &str, r: &Revision, logs: bool) -> Result<String> {
    let mut lines = String::new();
    for i in 0..r.app.replicas {
        let container = format!("{}_{}", r.project(id), i);
        if logs {
            let mut child = Command::new("/usr/bin/timeout")
                .args(["8", "docker", "logs", "--tail", "40", &container])
                .stderr(Stdio::null())
                .stdout(Stdio::piped())
                .spawn()?;
            let mut bytes = vec![];
            child
                .stdout
                .take()
                .unwrap()
                .take(16384)
                .read_to_end(&mut bytes)?;
            let status = child.wait()?;
            check(
                status.success() || bytes.len() == 16384,
                "Log retrieval failed",
            )?;
            lines.push_str(&String::from_utf8_lossy(&bytes));
        } else {
            lines.push_str(&run(&[
                "docker",
                "stats",
                "--no-stream",
                "--format",
                "{{.Name}}  CPU {{.CPUPerc}}  RAM {{.MemUsage}}  IO {{.BlockIO}}",
                &container,
            ])?);
        }
        lines.push('\n');
    }
    for key in r.app.secrets.values() {
        let secret = fs::read_to_string(format!("secrets/{key}"))?;
        if !secret.is_empty() {
            lines = lines.replace(&secret, "[redacted]");
        }
    }
    Ok(lines)
}
