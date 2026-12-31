use super::*;
#[path = "signatures.rs"]
mod signatures;
use package::Entry;
fn fixture(name: &str) -> System {
    let root = std::env::temp_dir().join(format!("rsp42-{}-{name}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let state = root.join("state");
    fs::create_dir(&state).unwrap();
    for (file, text) in [
        ("etc/rosplus-release", "ROSPlus 0.4.2"),
        ("usr/local/bin/rsp", "old"),
        ("boot/firmware/config.txt", "[all]\nkernel=kernel8.img\n"),
    ] {
        atomic(&root.join(file), text.as_bytes(), 0o644).unwrap()
    }
    System { root, state }
}
fn sample() -> Package {
    Package {
        version: "0.4.3".into(),
        files: vec![Entry {
            name: "rsp".into(),
            size: 3,
        }],
        kernel: String::new(),
        packages: vec![],
    }
}
#[test]
fn restrict_targets() {
    let p = sample();
    for name in [
        "../bad",
        "/etc/shadow",
        "config/../bad",
        "rsp-login",
        "system",
        "modules/foo",
        "rsp-app-../../x.service",
    ] {
        assert!(p.destination(name).is_err())
    }
    assert!(package::version("01.1.2").is_err());
}
#[test]
fn interrupted_install_recovers() {
    let s = fixture("fail");
    let mut p = sample();
    p.files.push(Entry {
        name: "rsp-admin".into(),
        size: 5,
    });
    fs::write(s.path("0"), "new").unwrap();
    assert!(s.apply(&p, &s.state).is_err());
    assert_eq!(s.current().unwrap(), "0.4.2");
    assert_eq!(fs::read(s.root.join("usr/local/bin/rsp")).unwrap(), b"old");
    fs::remove_dir_all(s.root).unwrap()
}
#[test]
fn timer_and_confirm() {
    for verb in ["confirm", "rescue"] {
        let s = fixture(verb);
        fs::write(s.path("0"), "new").unwrap();
        s.apply(&sample(), &s.state).unwrap();
        assert!(s.path("pending").exists());
        s.dispatch(verb).unwrap();
        s.dispatch("rescue").unwrap();
        if verb == "confirm" {
            assert_eq!(s.current().unwrap(), "0.4.3");
            s.dispatch("rollback").unwrap()
        }
        assert_eq!(s.current().unwrap(), "0.4.2");
        fs::remove_dir_all(s.root).unwrap()
    }
}
#[test]
fn kernel_trial() {
    let s = fixture("kernel");
    let mut p = sample();
    p.kernel = "new".into();
    fs::write(s.path("0"), "new").unwrap();
    s.apply(&p, &s.state).unwrap();
    assert!(s.dispatch("confirm").is_err());
    let cfg = s.root.join("boot/firmware/config.txt");
    assert!(fs::read_to_string(&cfg).unwrap().contains("kernel8.img"));
    atomic(
        &s.root.join("proc/sys/kernel/osrelease"),
        &b"new"[..],
        0o600,
    )
    .unwrap();
    s.dispatch("confirm").unwrap();
    assert!(fs::read_to_string(&cfg)
        .unwrap()
        .contains("rsp-0.4.3-Image"));
    s.restore().unwrap();
    assert!(fs::read_to_string(&cfg).unwrap().contains("kernel8.img"));
    fs::remove_dir_all(s.root).unwrap()
}
