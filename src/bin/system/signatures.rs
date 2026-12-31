use super::*;
use std::process::Stdio;
#[test]
fn signed_transport() {
    let s = fixture("signature");
    let key = s.path("key");
    let data = s.path("payload");
    assert!(Command::new("/usr/bin/ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "", "-f"])
        .arg(&key)
        .status()
        .unwrap()
        .success());
    let signers = s.path("allowed");
    fs::write(
        &signers,
        format!("rosplus {}", fs::read_to_string(s.path("key.pub")).unwrap()),
    )
    .unwrap();
    fs::write(
        &data,
        b"{\"version\":\"0.4.3\",\"files\":[{\"name\":\"config/check\",\"size\":2}]}\nok",
    )
    .unwrap();
    assert!(Command::new("/usr/bin/ssh-keygen")
        .args(["-Y", "sign", "-n", "rosplus-system-v1", "-f"])
        .arg(key)
        .arg(&data)
        .stderr(Stdio::null())
        .status()
        .unwrap()
        .success());
    let mut packet = fs::read(s.path("payload.sig")).unwrap();
    packet.resize(4096, 0);
    packet.extend(fs::read(data).unwrap());
    let ready = s.path("ready");
    fs::write(&ready, &packet).unwrap();
    let work = s.path("work");
    fs::create_dir(&work).unwrap();
    assert!(unpack(&ready, &work, "0.4.3", &signers).is_err());
    assert!(unpack(&ready, &work, "0.4.2", &signers).is_ok());
    assert_eq!(fs::read(work.join("0")).unwrap(), b"ok");
    *packet.last_mut().unwrap() = 0;
    fs::write(&ready, &packet).unwrap();
    assert!(unpack(&ready, &work, "0.4.2", &signers).is_err());
    fs::remove_dir_all(s.root).unwrap()
}
