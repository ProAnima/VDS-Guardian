use guardian_ssh::{MAX_CONFIG_HOSTS, discover_local_keys, parse_ssh_config, read_ssh_config};
use std::{fs, path::Path};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const ED25519: &str =
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGNvbXBsZXRlbHkgZmFrZSBrZXkgZm9yIHRlc3Rz";

#[test]
fn keys_prefer_the_private_file_and_fall_back_to_the_agent() -> TestResult {
    let dir = tempfile::tempdir()?;
    fs::write(
        dir.path().join("id_ed25519.pub"),
        format!("{ED25519} me@laptop\n"),
    )?;
    fs::write(dir.path().join("id_ed25519"), "private")?;
    fs::write(dir.path().join("agent_only.pub"), format!("{ED25519}\n"))?;
    fs::write(
        dir.path().join("old_rsa.pub"),
        "ssh-rsa AAAAB3NzaC1yc2E= rsa\n",
    )?;
    fs::write(dir.path().join("broken.pub"), "ssh-ed25519 not-base64!\n")?;
    fs::write(
        dir.path().join("evil.pub"),
        format!("{ED25519} bad\u{1b}[2Jcomment\n"),
    )?;
    fs::write(dir.path().join("huge.pub"), "x".repeat(20 * 1024))?;
    let keys = discover_local_keys(dir.path());
    let names: Vec<_> = keys.iter().map(|key| name(&key.path)).collect();
    assert_eq!(names, ["agent_only.pub", "evil.pub", "id_ed25519"]);
    let own = keys.iter().find(|key| !key.agent).ok_or("no private key")?;
    assert_eq!(own.comment.as_deref(), Some("me@laptop"));
    assert!(own.fingerprint.starts_with("SHA256:"));
    assert!(
        keys.iter()
            .find(|key| name(&key.path) == "evil.pub")
            .ok_or("evil")?
            .comment
            .is_none()
    );
    assert!(discover_local_keys(&dir.path().join("missing")).is_empty());
    Ok(())
}

#[test]
fn config_gives_concrete_hosts_only_and_runs_nothing() -> TestResult {
    let home = Path::new("/home/op");
    let config = "\
Host *
  User everyone
Host web
  HostName 203.0.113.10
  User deploy
  Port 2222
  IdentityFile ~/.ssh/web_ed25519
  IdentityFile ~/.ssh/second
Host db db-alias
  HostName db.example
Host jumped
  HostName 10.0.0.5
  ProxyJump bastion
Host direct
  ProxyCommand none
Host tokens
  IdentityFile ~/.ssh/%h_key
Host bad-port
  Port 99999
Host evil
  HostName -oProxyCommand=calc
Match exec \"calc\"
  User attacker
Host=eqhost
";
    let hosts = parse_ssh_config(config, home);
    let aliases: Vec<_> = hosts.iter().map(|host| host.alias.as_str()).collect();
    assert_eq!(aliases, ["web", "jumped", "direct", "tokens", "eqhost"]);
    let web = &hosts[0];
    assert_eq!(
        (web.host.as_str(), web.user.as_deref(), web.port),
        ("203.0.113.10", Some("deploy"), 2222)
    );
    assert_eq!(
        web.identity_file.as_deref(),
        Some(home.join(".ssh/web_ed25519").as_path())
    );
    assert!(hosts[1].proxied && !hosts[2].proxied);
    assert!(hosts[3].identity_file.is_none());
    Ok(())
}

#[test]
fn config_is_bounded() -> TestResult {
    let many: String = (0..=MAX_CONFIG_HOSTS)
        .map(|index| format!("Host h{index}\n"))
        .collect();
    assert_eq!(
        parse_ssh_config(&many, Path::new("/home/op")).len(),
        MAX_CONFIG_HOSTS
    );
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("config");
    fs::write(
        &path,
        format!("Host first\n{}\nHost after\n", "#".repeat(300 * 1024)),
    )?;
    let read = read_ssh_config(&path, dir.path());
    assert_eq!(
        read.iter()
            .map(|host| host.alias.as_str())
            .collect::<Vec<_>>(),
        ["first"]
    );
    Ok(())
}

fn name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}
