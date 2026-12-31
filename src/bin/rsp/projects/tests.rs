use super::*;
const ID: &str = "shop/prod/api";
fn sample() -> App {
    App::parse(
        ID,
        "image='example/api:1'\nport=8080\nhostname='api.shop.test'",
    )
    .unwrap()
}
#[test]
fn defaults_and_limits() {
    let mut a = sample();
    assert_eq!(a.access, Access::Vpn);
    assert!(a.budget(295).is_err());
    assert!(a.budget(296).is_ok());
    a.cpu = f64::NAN;
    assert!(a.validate(ID).is_err());
    assert!(target("x/../api").is_err());
    assert!(target("x/prod/A").is_err());
}
#[test]
fn reject_host_features_and_foreign_secrets() {
    for field in [
        "privileged=true",
        "network_mode='host'",
        "volumes=['/:/host']",
        "clients=[]",
        "access='PUBLIC'",
    ] {
        assert!(App::parse(
            ID,
            &format!("image='api'\nport=80\nhostname='api.home.arpa'\n{field}")
        )
        .is_err())
    }
    let mut a = sample();
    a.secrets.insert("TOKEN".into(), "shop/test/key".into());
    assert!(a.validate(ID).is_err())
}
#[test]
fn compose_is_private_and_scoped() {
    let mut app = sample();
    app.replicas = 2;
    app.env.insert("MODE".into(), "do-not-preview".into());
    app.secrets.insert("TOKEN".into(), "shop/prod/token".into());
    assert!(!app.preview(ID).contains("do-not-preview"));
    let r = Revision {
        app,
        digest: "sha256:fixture".into(),
        slot: 0,
        subnet: 1,
        index: 0,
    };
    let c = r.compose(ID);
    let web = &c["services"]["web0"];
    assert!(web.get("ports").is_none());
    assert_eq!(web["cap_drop"][0], "ALL");
    assert_eq!(web["environment"]["TOKEN_FILE"], "/run/secrets/TOKEN");
    assert_ne!(r.ip(0), r.ip(1));
    assert_ne!(Revision::network(ID), Revision::network("shop/dev/api"));
}
