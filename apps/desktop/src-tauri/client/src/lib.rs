//! What every ProAnima product says to ProAnima Hub, written once: usage statistics and
//! feedback (ProAnima Brand, areas `statistics` and `feedback` of the product standard).
//!
//! The product keeps what is its own: the settings, the windows, the HTTP client. This crate
//! decides what may be sent, when, and what the answer means:
//!
//! - [`Consent`]: the person's answer and the install's random number (`stat-consent`,
//!   `stat-switch`, `stat-install`);
//! - [`SetupChoice`]: the answer given already in the installer's window (`inst-statistics`);
//! - [`Statistics`]: the launch, the heartbeats, the session, and the queue they wait in
//!   without a network (`stat-events`, `stat-queue`);
//! - [`feedback`]: the form, its limits, the task that shows a person sends it (`fb-*`);
//! - [`redact`]: what is cut out of a log or a crash report before anyone sees it
//!   (`stat-crash`).
//!
//! It is copied into products, never edited there: `README.md` says how.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

mod consent;
pub mod feedback;
mod hub;
mod human;
mod queue;
mod redact;
mod setup;
mod statistics;

pub use consent::{is_install_id, new_install_id, Consent};
pub use hub::{Hub, Reply, Request, Transport, Unreachable, MAX_REPLY_BYTES};
pub use redact::{redact, redact_names};
pub use setup::SetupChoice;
pub use statistics::{Statistics, BEAT};

#[cfg(test)]
mod tests {
    use std::future::Future;
    use std::task::{Context, Poll, Waker};

    /// The fakes never wait for anything outside, so asking again is enough.
    pub fn run<O>(future: impl Future<Output = O>) -> O {
        let mut future = std::pin::pin!(future);
        let mut context = Context::from_waker(Waker::noop());
        loop {
            if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
                return output;
            }
        }
    }
}
