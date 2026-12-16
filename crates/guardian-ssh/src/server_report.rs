//! The on-demand server report (ADR 0020): one constant, read-only script over pinned SSH and a
//! bounded parser of its `key\tvalue` lines.

use crate::{PinnedHost, SshIdentity, SshUser, SystemOpenSsh};
use guardian_core::{
    ContainerReport, DiskUsage, DockerContainerState, DockerHealth, DockerReport, LoadAverage,
    MemoryUsage, SecretStore, ServerFacts, ServerReportPort, ServerReportPortError, VdsProfile,
    is_report_text,
};
use std::{fs, time::Duration};
use tempfile::tempdir;

pub const MAX_REPORT_OUTPUT_BYTES: u64 = 256 * 1024;
pub const REPORT_TIMEOUT: Duration = Duration::from_secs(60);

/// Takes no input: nothing is interpolated, nothing is written, nothing runs with `sudo`. Exits 0
/// so that only an ssh failure (255) fails the report.
#[must_use]
pub fn server_report_command() -> &'static str {
    r#"LC_ALL=C; export LC_ALL
printf 'os\t%s\n' "$(sed -n 's/^PRETTY_NAME=//p' /etc/os-release 2>/dev/null | head -n 1)"
printf 'kernel\t%s\n' "$(uname -sr 2>/dev/null)"
printf 'uptime\t%s\n' "$(cut -d ' ' -f 1 /proc/uptime 2>/dev/null)"
printf 'load\t%s\n' "$(cut -d ' ' -f 1-3 /proc/loadavg 2>/dev/null)"
printf 'cpus\t%s\n' "$(nproc 2>/dev/null)"
awk '/^(MemTotal|MemAvailable|SwapTotal|SwapFree):/ { printf "mem\t%s\t%s\n", $1, $2 }' /proc/meminfo 2>/dev/null
df -Pk 2>/dev/null | awk 'NR > 1 { printf "disk\t%s\t%s\t%s\t%s\t%s\n", $1, $6, $2, $3, $4 }'
if command -v docker >/dev/null 2>&1; then
  if out=$(docker ps --all --format '{{.Names}}{{"\t"}}{{.State}}{{"\t"}}{{.Status}}' 2>/dev/null); then
    printf 'docker\tlisted\n'; printf '%s\n' "$out" | awk 'NF { printf "container\t%s\n", $0 }'
  else printf 'docker\tunavailable\n'; fi
else printf 'docker\tabsent\n'; fi
if command -v systemctl >/dev/null 2>&1; then
  systemctl list-units --failed --no-legend --plain 2>/dev/null | awk 'NF { printf "failed\t%s\n", $1 }'
fi
exit 0"#
}

pub struct SshServerReportAdapter<'a> {
    pub ssh: &'a SystemOpenSsh,
    pub credentials: &'a dyn SecretStore,
}

impl ServerReportPort for SshServerReportAdapter<'_> {
    fn collect(&self, profile: &VdsProfile) -> Result<ServerFacts, ServerReportPortError> {
        profile
            .validate()
            .map_err(|_| ServerReportPortError::Rejected)?;
        let endpoint = &profile.endpoint;
        let host = PinnedHost::parse(
            &endpoint.host,
            endpoint.port,
            &endpoint.host_pin.algorithm,
            &endpoint.host_pin.public_key_base64,
        )
        .map_err(|_| ServerReportPortError::Rejected)?;
        let user = SshUser::parse(&endpoint.user).map_err(|_| ServerReportPortError::Rejected)?;
        let identity = SshIdentity::from_store(self.credentials, &profile.credential_id)
            .map_err(|_| ServerReportPortError::Unavailable)?;
        let temporary = tempdir().map_err(|_| ServerReportPortError::Unavailable)?;
        let destination = temporary.path().join("server-report.txt");
        let ssh = self
            .ssh
            .clone()
            .with_total_timeout(REPORT_TIMEOUT)
            .with_idle_timeout(REPORT_TIMEOUT);
        ssh.run_to(
            &host,
            &user,
            &identity,
            server_report_command().into(),
            &destination,
            Some(MAX_REPORT_OUTPUT_BYTES),
        )
        .map_err(|_| ServerReportPortError::Unavailable)?;
        let bytes = fs::read(&destination).map_err(|_| ServerReportPortError::Unavailable)?;
        parse_server_report(&bytes)
    }
}

/// Unknown keys are ignored and a line whose value does not parse is dropped; a report over its
/// bounds is rejected whole.
pub fn parse_server_report(bytes: &[u8]) -> Result<ServerFacts, ServerReportPortError> {
    if u64::try_from(bytes.len()).map_or(true, |length| length > MAX_REPORT_OUTPUT_BYTES) {
        return Err(ServerReportPortError::Rejected);
    }
    let mut report = Collected::default();
    for line in String::from_utf8_lossy(bytes).lines() {
        if let Some((key, value)) = line.split_once('\t') {
            report.take(key, value);
        }
    }
    let facts = report.finish();
    facts
        .validate()
        .map_err(|_| ServerReportPortError::Rejected)?;
    Ok(facts)
}

#[derive(Default)]
struct Collected {
    facts: ServerFacts,
    memory: [Option<u64>; 4],
    docker: Option<&'static str>,
    containers: Vec<ContainerReport>,
}

impl Collected {
    fn take(&mut self, key: &str, value: &str) {
        let facts = &mut self.facts;
        match key {
            "os" => facts.os = text(value.trim().trim_matches(['"', '\''])),
            "kernel" => facts.kernel = text(value.trim()),
            "uptime" => facts.uptime_seconds = value.trim().split('.').next().and_then(number),
            "load" => facts.load = load(value),
            "cpus" => facts.cpus = number(value.trim()).filter(|count| *count > 0),
            "mem" => self.memory_line(value),
            "disk" => facts.disks.extend(disk(value)),
            "docker" => self.docker = docker_state(value.trim()),
            "container" => self.containers.extend(container(value)),
            "failed" => facts.failed_units.extend(text(value.trim())),
            _ => {}
        }
    }

    fn memory_line(&mut self, value: &str) {
        let Some((name, amount)) = value.split_once('\t') else {
            return;
        };
        let slot = ["MemTotal:", "MemAvailable:", "SwapTotal:", "SwapFree:"]
            .iter()
            .position(|known| *known == name);
        if let Some(slot) = slot {
            self.memory[slot] = number(amount.trim());
        }
    }

    fn finish(mut self) -> ServerFacts {
        let [total, available, swap_total, swap_free] = self.memory;
        self.facts.memory = total.map(|total_kib| MemoryUsage {
            total_kib,
            available_kib: available.unwrap_or(0).min(total_kib),
            swap_total_kib: swap_total.unwrap_or(0),
            swap_free_kib: swap_free.unwrap_or(0),
        });
        self.facts.docker = match self.docker {
            Some("listed") => DockerReport::Listed {
                containers: self.containers,
            },
            Some("unavailable") => DockerReport::Unavailable,
            _ => DockerReport::Absent,
        };
        self.facts
    }
}

fn text(value: &str) -> Option<String> {
    is_report_text(value).then(|| value.to_owned())
}

fn number<T: std::str::FromStr>(value: &str) -> Option<T> {
    value.parse().ok()
}

fn load(value: &str) -> Option<LoadAverage> {
    let values: Vec<f64> = value
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    match values.as_slice() {
        [one, five, fifteen] if values.iter().all(|v| v.is_finite() && *v >= 0.0) => {
            Some(LoadAverage {
                one: *one,
                five: *five,
                fifteen: *fifteen,
            })
        }
        _ => None,
    }
}

const PSEUDO_FILESYSTEMS: [&str; 6] = ["tmpfs", "devtmpfs", "overlay", "shm", "udev", "none"];
const PSEUDO_MOUNTS: [&str; 7] = [
    "/dev",
    "/proc",
    "/run",
    "/sys",
    "/snap",
    "/var/lib/docker",
    "/var/lib/containers",
];

fn disk(value: &str) -> Option<DiskUsage> {
    let fields: Vec<&str> = value.split('\t').collect();
    let [filesystem, mount, total, used, available] = fields.as_slice() else {
        return None;
    };
    let pseudo_mount = PSEUDO_MOUNTS.iter().any(|root| {
        mount
            .strip_prefix(root)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    });
    // A container-based server may run its root on overlay; only other overlay mounts are noise.
    let pseudo_filesystem = PSEUDO_FILESYSTEMS.contains(filesystem) && *mount != "/";
    if pseudo_filesystem || pseudo_mount || !mount.starts_with('/') {
        return None;
    }
    let total_kib = number(total).filter(|total: &u64| *total > 0)?;
    Some(DiskUsage {
        mount_point: text(mount)?,
        total_kib,
        used_kib: number(used)?,
        available_kib: number(available)?,
    })
}

fn docker_state(value: &str) -> Option<&'static str> {
    ["listed", "unavailable", "absent"]
        .into_iter()
        .find(|known| *known == value)
}

fn container(value: &str) -> Option<ContainerReport> {
    let mut fields = value.splitn(3, '\t');
    let (name, state, status) = (fields.next()?, fields.next()?, fields.next()?.trim());
    let state = match state {
        "created" => DockerContainerState::Created,
        "running" => DockerContainerState::Running,
        "paused" => DockerContainerState::Paused,
        "restarting" => DockerContainerState::Restarting,
        "exited" => DockerContainerState::Exited,
        "dead" => DockerContainerState::Dead,
        _ => return None,
    };
    let health = if status.contains("(unhealthy)") {
        DockerHealth::Unhealthy
    } else if status.contains("(healthy)") {
        DockerHealth::Healthy
    } else if status.contains("(health: starting)") {
        DockerHealth::Starting
    } else {
        DockerHealth::None
    };
    Some(ContainerReport {
        name: text(name)?,
        state,
        health,
        status: text(status)?,
    })
}
