//! The time limits on satz: one place for the calls that are bounded by nature and that
//! hold the estate's write lock or keep the window waiting — `satz --version` when the
//! binary is located, the two steps that open a session, and the check of a write. A
//! call that passes its limit is [`SatzError::TimedOut`], naming the call and the limit.
//!
//! A command that legitimately runs long and that the person can cancel has no limit:
//! the streamed commands, an import, `satz init`, the command of a notice, a scan, a
//! pack fetch.

use std::future::Future;
use std::time::Duration;

use super::SatzError;

/// `satz --version`, when the binary is located: it prints one line and exits.
pub const VERSION: Duration = Duration::from_secs(15);

/// Each of the two steps that open a session: the MCP `initialize` of a `satz mcp` that
/// has just started, and `satz_open`, which reads the estate's `config.toml`.
pub const OPEN: Duration = Duration::from_secs(60);

/// The check of a write — `satz_transpile_check` on the session, `satz transpile --check`
/// through the CLI — which transpiles one estate in memory while the write lock is held.
pub const CHECK: Duration = Duration::from_secs(120);

/// `call`, or [`SatzError::TimedOut`] naming `what` once `limit` has passed. The call is
/// dropped then: a child started with `kill_on_drop` is killed, a request on a session
/// is left unanswered.
pub async fn within<T>(
    limit: Duration,
    what: &str,
    call: impl Future<Output = T>,
) -> Result<T, SatzError> {
    tokio::time::timeout(limit, call)
        .await
        .map_err(|_| SatzError::TimedOut {
            what: what.to_string(),
            limit,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A call that never answers ends at its limit, and the error names the call and the
    /// limit. The clock is paused, so the limit passes without the test waiting for it.
    #[tokio::test(start_paused = true)]
    async fn a_call_that_never_answers_is_an_error_naming_the_call_and_the_limit() {
        let started = tokio::time::Instant::now();
        let err = within(
            CHECK,
            "`satz_transpile_check`",
            std::future::pending::<()>(),
        )
        .await
        .unwrap_err();
        assert_eq!(started.elapsed(), CHECK);
        assert_eq!(
            err.to_string(),
            "satz did not answer `satz_transpile_check` within 120 seconds"
        );
    }

    /// A call that answers inside its limit is its answer.
    #[tokio::test(start_paused = true)]
    async fn a_call_that_answers_in_time_is_its_answer() {
        let answer = within(VERSION, "`satz --version`", async {
            tokio::time::sleep(VERSION - Duration::from_secs(1)).await;
            7
        })
        .await
        .unwrap();
        assert_eq!(answer, 7);
    }
}
