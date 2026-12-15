use guardian_core::{DockerContainerState, DockerHealth, DockerReport, MAX_REPORT_DISKS};
use guardian_ssh::{MAX_REPORT_OUTPUT_BYTES, parse_server_report, server_report_command};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const DEBIAN: &str = "os\t\"Debian GNU/Linux 12 (bookworm)\"
kernel\tLinux 6.1.0-28-amd64
uptime\t864123.45
load\t0.15 0.30 0.25
cpus\t4
mem\tMemTotal:\t8000000
mem\tMemAvailable:\t5000000
mem\tSwapTotal:\t1000000
mem\tSwapFree:\t900000
disk\t/dev/vda1\t/\t41152736\t12000000\t27000000
disk\ttmpfs\t/dev/shm\t4000000\t0\t4000000
disk\tudev\t/dev\t4000000\t0\t4000000
disk\toverlay\t/var/lib/docker/overlay2/abc/merged\t41152736\t12000000\t27000000
disk\t/dev/vdb\t/srv/data\t104857600\t52428800\t52428800
docker\tlisted
container\tweb\trunning\tUp 3 days (healthy)
container\tworker\texited\tExited (1) 2 hours ago
container\tdb\trunning\tUp 5 minutes (unhealthy)
container\tgone\tremoving\tRemoval In Progress
failed\tnginx.service
";

#[test]
fn a_typical_debian_report_is_parsed() -> TestResult {
    let facts = parse_server_report(DEBIAN.as_bytes())?;
    assert_eq!(facts.os.as_deref(), Some("Debian GNU/Linux 12 (bookworm)"));
    assert_eq!(facts.kernel.as_deref(), Some("Linux 6.1.0-28-amd64"));
    assert_eq!(facts.uptime_seconds, Some(864_123));
    assert_eq!(facts.cpus, Some(4));
    assert_eq!(facts.load.map(|load| load.five), Some(0.30));
    assert_eq!(
        facts.memory.map(|memory| memory.available_kib),
        Some(5_000_000)
    );
    let mounts: Vec<_> = facts
        .disks
        .iter()
        .map(|disk| disk.mount_point.as_str())
        .collect();
    assert_eq!(mounts, ["/", "/srv/data"]);
    let DockerReport::Listed { containers } = &facts.docker else {
        return Err("docker should be listed".into());
    };
    let states: Vec<_> = containers
        .iter()
        .map(|c| (c.name.as_str(), c.state, c.health))
        .collect();
    assert_eq!(
        states,
        [
            ("web", DockerContainerState::Running, DockerHealth::Healthy),
            ("worker", DockerContainerState::Exited, DockerHealth::None),
            ("db", DockerContainerState::Running, DockerHealth::Unhealthy),
        ]
    );
    assert_eq!(facts.failed_units, ["nginx.service"]);
    Ok(())
}

#[test]
fn a_minimal_server_gives_a_short_report_not_an_error() -> TestResult {
    let facts = parse_server_report(
        b"os\t\nkernel\tLinux 5.10\nuptime\t\nload\t\ncpus\t\ndocker\tabsent\n",
    )?;
    assert_eq!(facts.kernel.as_deref(), Some("Linux 5.10"));
    assert!(facts.os.is_none() && facts.uptime_seconds.is_none() && facts.load.is_none());
    assert!(facts.memory.is_none() && facts.disks.is_empty());
    assert_eq!(facts.docker, DockerReport::Absent);
    let container_root = parse_server_report(b"disk\toverlay\t/\t100\t40\t60\n")?;
    assert_eq!(container_root.disks.len(), 1);
    let denied = parse_server_report(b"docker\tunavailable\n")?;
    assert_eq!(denied.docker, DockerReport::Unavailable);
    Ok(())
}

#[test]
fn hostile_lines_are_dropped_and_oversized_reports_rejected() -> TestResult {
    let hostile = "os\tevil\u{1b}]0;title\u{7}\nfailed\tok.service\u{0}\nload\tNaN 1 1\ncpus\t-1\n\
        disk\t/dev/x\trelative\t10\t1\t9\ncontainer\tweb\trunning\nunknown\tkey\n";
    let facts = parse_server_report(hostile.as_bytes())?;
    assert!(facts.os.is_none() && facts.load.is_none() && facts.cpus.is_none());
    assert!(facts.failed_units.is_empty() && facts.disks.is_empty());

    let many_disks: String = (0..=MAX_REPORT_DISKS)
        .map(|index| format!("disk\t/dev/d{index}\t/m{index}\t10\t1\t9\n"))
        .collect();
    assert!(parse_server_report(many_disks.as_bytes()).is_err());
    let too_long = vec![b'a'; usize::try_from(MAX_REPORT_OUTPUT_BYTES)? + 1];
    assert!(parse_server_report(&too_long).is_err());
    Ok(())
}

#[test]
fn the_command_is_constant_read_only_and_unprivileged() {
    let command = server_report_command();
    for forbidden in [
        "sudo", "rm ", " > /", ">>", "tee ", "curl", "wget", "$1\"", "eval",
    ] {
        assert!(!command.contains(forbidden), "{forbidden}");
    }
    assert!(command.ends_with("exit 0"));
    assert!(command.starts_with("LC_ALL=C; export LC_ALL"));
}
