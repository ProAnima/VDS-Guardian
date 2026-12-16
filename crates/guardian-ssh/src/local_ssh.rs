//! Suggestions for enrollment from the operator's own `~/.ssh` (ADR 0022): public keys and
//! `Host` entries of `~/.ssh/config`. Only public data is read, within fixed bounds, and nothing
//! in the config file is followed or executed.

use crate::{SshUser, openssh_fingerprint, valid_host};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

pub const MAX_LOCAL_KEYS: usize = 64;
pub const MAX_PUBLIC_KEY_BYTES: u64 = 16 * 1024;
pub const MAX_CONFIG_BYTES: u64 = 256 * 1024;
pub const MAX_CONFIG_HOSTS: usize = 200;
const KEY_ALGORITHMS: [&str; 4] = [
    "ssh-ed25519",
    "ecdsa-sha2-nistp256",
    "ecdsa-sha2-nistp384",
    "ecdsa-sha2-nistp521",
];

/// A key the operator could log in with: its private file, or its `.pub` for an agent key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalKey {
    pub path: PathBuf,
    pub agent: bool,
    pub algorithm: String,
    pub comment: Option<String>,
    pub fingerprint: String,
}

/// Public keys in `ssh_dir`, ed25519 first. A missing or unreadable directory gives none.
#[must_use]
pub fn discover_local_keys(ssh_dir: &Path) -> Vec<LocalKey> {
    let Ok(entries) = fs::read_dir(ssh_dir) else {
        return Vec::new();
    };
    let mut keys: Vec<LocalKey> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "pub"))
        .take(MAX_LOCAL_KEYS)
        .filter_map(|path| local_key(&path))
        .collect();
    keys.sort_by(|a, b| {
        (a.algorithm != "ssh-ed25519", &a.path).cmp(&(b.algorithm != "ssh-ed25519", &b.path))
    });
    keys
}

fn local_key(public: &Path) -> Option<LocalKey> {
    let line = read_bounded(public, MAX_PUBLIC_KEY_BYTES)?;
    let mut fields = line.lines().next()?.split_whitespace();
    let algorithm = fields
        .next()
        .filter(|value| KEY_ALGORITHMS.contains(value))?;
    let fingerprint = openssh_fingerprint(fields.next()?).ok()?;
    let comment = fields.collect::<Vec<_>>().join(" ");
    let private = public.with_extension("");
    let has_private = is_regular_file(&private);
    Some(LocalKey {
        path: if has_private {
            private
        } else {
            public.to_path_buf()
        },
        agent: !has_private,
        algorithm: algorithm.to_owned(),
        comment: plain_text(&comment, 128),
        fingerprint,
    })
}

/// A `Host` entry with one concrete name. `proxied` entries need a jump host, which enrollment
/// does not support.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigHost {
    pub alias: String,
    pub host: String,
    pub user: Option<String>,
    pub port: u16,
    pub identity_file: Option<PathBuf>,
    pub proxied: bool,
}

/// Reads at most [`MAX_CONFIG_BYTES`] of an OpenSSH client config. A missing file gives none.
#[must_use]
pub fn read_ssh_config(path: &Path, home: &Path) -> Vec<ConfigHost> {
    read_bounded(path, MAX_CONFIG_BYTES).map_or_else(Vec::new, |text| parse_ssh_config(&text, home))
}

#[must_use]
pub fn parse_ssh_config(text: &str, home: &Path) -> Vec<ConfigHost> {
    let mut hosts = Vec::new();
    let mut block: Option<Block> = None;
    for line in text.lines() {
        let Some((keyword, value)) = directive(line) else {
            continue;
        };
        match keyword.as_str() {
            "host" => {
                hosts.extend(block.take().and_then(|done| done.finish(home)));
                block = Block::open(value);
            }
            "match" => hosts.extend(block.take().and_then(|done| done.finish(home))),
            _ => {
                if let Some(open) = block.as_mut() {
                    open.take(&keyword, value);
                }
            }
        }
        if hosts.len() >= MAX_CONFIG_HOSTS {
            return hosts;
        }
    }
    hosts.extend(block.and_then(|done| done.finish(home)));
    hosts.truncate(MAX_CONFIG_HOSTS);
    hosts
}

/// `Keyword value` or `Keyword=value`, keyword lower-cased; comments and blank lines give none.
fn directive(line: &str) -> Option<(String, &str)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let split = line.find(|c: char| c.is_whitespace() || c == '=')?;
    let value = line[split..].trim_start_matches(|c: char| c.is_whitespace() || c == '=');
    Some((line[..split].to_ascii_lowercase(), value.trim()))
}

#[derive(Default)]
struct Block {
    alias: String,
    host_name: Option<String>,
    user: Option<String>,
    port: Option<String>,
    identity: Option<String>,
    proxied: bool,
}

impl Block {
    fn open(patterns: &str) -> Option<Self> {
        let names: Vec<&str> = patterns.split_whitespace().collect();
        let concrete = names.len() == 1 && !names[0].contains(['*', '?', '!']);
        concrete.then(|| Self {
            alias: names[0].to_owned(),
            ..Self::default()
        })
    }

    /// OpenSSH uses the first value it finds for a keyword, so later ones are ignored.
    fn take(&mut self, keyword: &str, value: &str) {
        let value = value.trim_matches('"');
        let slot = match keyword {
            "hostname" => &mut self.host_name,
            "user" => &mut self.user,
            "port" => &mut self.port,
            "identityfile" => &mut self.identity,
            "proxyjump" | "proxycommand" => {
                self.proxied |= !value.eq_ignore_ascii_case("none");
                return;
            }
            _ => return,
        };
        if slot.is_none() {
            *slot = Some(value.to_owned());
        }
    }

    fn finish(self, home: &Path) -> Option<ConfigHost> {
        let host = self.host_name.unwrap_or_else(|| self.alias.clone());
        if !valid_host(&host) || plain_text(&self.alias, 255).is_none() {
            return None;
        }
        let port = match self.port {
            Some(port) => port.parse::<u16>().ok().filter(|port| *port > 0)?,
            None => 22,
        };
        Some(ConfigHost {
            alias: self.alias,
            host,
            user: self
                .user
                .filter(|user| SshUser::parse(user.as_str()).is_ok()),
            port,
            identity_file: self.identity.and_then(|path| identity_path(&path, home)),
            proxied: self.proxied,
        })
    }
}

/// `~/x` under the home folder or an absolute path; anything with `%` tokens or relative is dropped.
fn identity_path(value: &str, home: &Path) -> Option<PathBuf> {
    if value.contains('%') {
        return None;
    }
    if let Some(rest) = value.strip_prefix("~/") {
        return Some(home.join(rest));
    }
    let path = PathBuf::from(value);
    path.is_absolute().then_some(path)
}

fn read_bounded(path: &Path, limit: u64) -> Option<String> {
    if !is_regular_file(path) {
        return None;
    }
    let mut text = String::new();
    fs::File::open(path)
        .ok()?
        .take(limit)
        .read_to_string(&mut text)
        .ok()?;
    Some(text)
}

/// A regular file, not a symlink to one.
fn is_regular_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_file())
}

fn plain_text(value: &str, max: usize) -> Option<String> {
    (!value.is_empty() && value.chars().count() <= max && !value.chars().any(char::is_control))
        .then(|| value.to_owned())
}
