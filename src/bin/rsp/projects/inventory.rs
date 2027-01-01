use super::{engine::run, runtime::Fleet, *};
pub fn inspect(op: &str, f: &Fleet) -> Result<String> {
    let args: &[&str] = match op {
        "containers" => &[
            "docker",
            "ps",
            "-a",
            "--format",
            "{{.Names}}  {{.Image}}  {{.Status}}",
        ],
        "images" => &[
            "docker",
            "images",
            "--format",
            "{{.Repository}}:{{.Tag}}  {{.Size}}  {{.ID}}",
        ],
        "networks" => &[
            "docker",
            "network",
            "ls",
            "--format",
            "{{.Name}}  {{.Driver}}  {{.Scope}}",
        ],
        "volumes" => &[
            "docker",
            "volume",
            "ls",
            "--format",
            "{{.Name}}  {{.Driver}}",
        ],
        "space" => &["docker", "system", "df"],
        "usage" => &[
            "docker",
            "stats",
            "--no-stream",
            "--format",
            "{{.Name}}  CPU {{.CPUPerc}}  RAM {{.MemUsage}}  IO {{.BlockIO}}",
        ],
        "cleanup" => {
            let nets = run(&[
                "docker",
                "network",
                "ls",
                "--filter",
                "label=rosplus.scope",
                "--format",
                "{{.Name}}",
            ])?;
            for net in nets.lines().filter(|n| n.starts_with("rsp_")) {
                if !f.keys().any(|id| Revision::network(id) == net)
                    && run(&[
                        "docker",
                        "network",
                        "inspect",
                        "--format",
                        "{{len .Containers}}",
                        net,
                    ])? == "0"
                {
                    run(&["docker", "network", "rm", net])?;
                }
            }
            return Ok("OK".into());
        }
        _ => return Err("Unknown inventory view".into()),
    };
    run(args)
}
