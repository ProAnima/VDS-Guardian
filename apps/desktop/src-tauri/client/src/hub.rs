//! ProAnima Hub as a product sees it: its address, a request, an answer.

use std::future::Future;
use std::time::Duration;

const BASE: &str = "https://hub.proanima.net";
/// An answer longer than this is not the hub's: the product's client stops reading there.
pub const MAX_REPLY_BYTES: usize = 64 << 10;

/// The hub, one product's part of it.
#[derive(Clone, Debug)]
pub struct Hub {
    base: String,
    project: &'static str,
    version: String,
    automated: bool,
}

impl Hub {
    /// `project` is the product's id in the brand, `version` the one it shows in About.
    #[must_use]
    pub fn new(project: &'static str, version: impl Into<String>) -> Self {
        Self {
            base: BASE.into(),
            project,
            version: version.into(),
            automated: false,
        }
    }

    /// A CI build or an automated test: answered as any other, never counted (`stat-ci`).
    #[must_use]
    pub fn automated(mut self, yes: bool) -> Self {
        self.automated = yes;
        self
    }

    /// A hub on this computer, for development. Anything but a loopback address is refused, so a
    /// mistyped one sends nothing to a stranger.
    #[must_use]
    pub fn local(mut self, base: &str) -> Option<Self> {
        let rest = base.trim_end_matches('/').strip_prefix("http://")?;
        let (host, port) = rest.rsplit_once(':')?;
        port.parse::<u16>().ok()?;
        if !matches!(host, "127.0.0.1" | "localhost" | "[::1]") {
            return None;
        }
        self.base = format!("http://{rest}");
        Some(self)
    }

    #[must_use]
    pub fn project(&self) -> &'static str {
        self.project
    }

    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    pub(crate) fn request(&self, method: &'static str, path: &str, seconds: u64) -> Request {
        let mut headers = Vec::new();
        if self.automated {
            headers.push(("X-Hub-Source", "ci".to_owned()));
        }
        Request {
            method,
            url: format!("{}/v1/{}/{path}", self.base, self.project),
            headers,
            body: Vec::new(),
            timeout: Duration::from_secs(seconds),
        }
    }
}

/// The system in the updater's words (`{{target}}`), so the hub joins the two.
pub(crate) fn os() -> &'static str {
    match std::env::consts::OS {
        "macos" => "darwin",
        os => os,
    }
}

pub(crate) fn arch() -> &'static str {
    std::env::consts::ARCH
}

/// What the product's HTTP client is asked to send.
#[derive(Clone, Debug)]
pub struct Request {
    /// `GET` or `POST`.
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(&'static str, String)>,
    pub body: Vec<u8>,
    pub timeout: Duration,
}

/// What came back, whatever its status.
#[derive(Clone, Debug, Default)]
pub struct Reply {
    pub status: u16,
    /// The `Retry-After` header, when it is a number of seconds.
    pub retry_after: Option<u64>,
    /// At most [`MAX_REPLY_BYTES`].
    pub body: Vec<u8>,
}

/// No answer came: no network, a timeout, a broken connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unreachable;

/// The product's HTTP client. It must not follow redirects: a form or an install's number is
/// never repeated to another address.
pub trait Transport: Sync {
    fn send(&self, request: Request) -> impl Future<Output = Result<Reply, Unreachable>> + Send;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_computer_may_stand_in_for_the_hub() {
        let hub = || Hub::new("demo", "1.0.0");
        assert_eq!(
            hub().request("GET", "challenge", 1).url,
            "https://hub.proanima.net/v1/demo/challenge"
        );
        let local = hub().local("http://127.0.0.1:8099/").expect("loopback");
        assert_eq!(
            local.request("GET", "events", 1).url,
            "http://127.0.0.1:8099/v1/demo/events"
        );
        for other in [
            "http://hub.example.com:80",
            "http://127.0.0.1.example.com:80",
            "http://user@127.0.0.1:80",
            "http://127.0.0.1:80/path",
            "http://127.0.0.1",
            "https://127.0.0.1:80",
            "",
        ] {
            assert!(hub().local(other).is_none(), "{other}");
        }
    }

    #[test]
    fn a_test_run_says_so() {
        let header = ("X-Hub-Source", "ci".to_owned());
        let hub = Hub::new("demo", "1.0.0");
        assert!(hub.request("GET", "x", 1).headers.is_empty());
        assert!(hub
            .automated(true)
            .request("GET", "x", 1)
            .headers
            .contains(&header));
    }
}
