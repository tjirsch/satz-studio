//! The time limits on satz (`satz::timeout`) against a fake satz that never answers: the
//! version probe, the session's handshake and the check of a write each end at their
//! limit with an error naming the call, and a write whose check timed out is not on disk.
//!
//! The clock is paused (`start_paused`), so a limit passes as soon as nothing else can
//! run: no test waits for one.

// the fake binaries are a unix fixture, and so are the tests that use them
#![cfg(unix)]

#[path = "fixtures/edit/support.rs"]
mod edit_support;
#[path = "fixtures/satz/support.rs"]
mod support;

use std::path::{Path, PathBuf};

use satz_studio_core::cst::TypedValue;
use satz_studio_core::edit::{CliChecker, CommitError, Edit, EditSession};
use satz_studio_core::satz::{Allow, McpSession, SatzBinary, SatzCli, SatzError, timeout};

/// A satz that answers nothing and never exits. The fixture proves a fake runnable by
/// running it once with `--version`; that one run exits, and every run after it hangs —
/// a later `--version` included.
fn never_answers(dir: &Path) -> PathBuf {
    support::fake(
        dir,
        "if [ \"$1\" = \"--version\" ] && [ ! -e \"$0.proved\" ]; then : > \"$0.proved\"; exit 0; fi\nexec sleep 600",
    )
}

fn binary(path: PathBuf) -> SatzBinary {
    SatzBinary {
        path,
        version: semver::Version::parse(satz_studio_core::satz::MIN_SATZ).unwrap(),
    }
}

fn timed_out(err: &SatzError, what: &str, limit: std::time::Duration) {
    match err {
        SatzError::TimedOut {
            what: named,
            limit: after,
        } => {
            assert!(named.contains(what), "{named}");
            assert_eq!(*after, limit);
        }
        other => panic!("expected a time limit, got {other:?}"),
    }
    let said = err.to_string();
    assert!(said.starts_with("satz did not answer "), "{said}");
    assert!(
        said.ends_with(&format!("within {} seconds", limit.as_secs())),
        "{said}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_satz_that_never_prints_its_version_is_refused_at_the_limit() {
    let tmp = tempfile::tempdir().unwrap();
    let path = never_answers(tmp.path());
    let err = SatzBinary::locate(Some(&path)).await.unwrap_err();
    timed_out(&err, "--version", timeout::VERSION);
    assert!(
        err.to_string().contains(&path.display().to_string()),
        "the message names the binary: {err}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_satz_mcp_that_never_answers_the_handshake_is_an_error_at_the_limit() {
    let tmp = tempfile::tempdir().unwrap();
    let bin = binary(never_answers(tmp.path()));
    let err = McpSession::open(
        &bin,
        tmp.path(),
        Allow::STUDIO,
        "config.toml",
        "C0example.satz",
    )
    .await
    .unwrap_err();
    timed_out(&err, "initialize", timeout::OPEN);
}

/// The check holds the write lock: one that satz never answers fails at the limit, the
/// estate file holds what it held, and no temp file is left beside it.
#[tokio::test(start_paused = true)]
async fn a_write_whose_check_satz_never_answers_is_not_on_disk() {
    let tmp = tempfile::tempdir().unwrap();
    let copy = edit_support::copy_smoke();
    let main = copy.file("showcase.satz");
    let checker = CliChecker {
        cli: SatzCli::new(binary(never_answers(tmp.path())), copy.root.clone()),
    };
    let es = EditSession::open(&main).unwrap();
    let node = edit_support::param_value(es.cst(), "audit_retention_days");
    let proposed = es
        .apply(&[Edit::ReplaceValue {
            node,
            value: TypedValue::Num("30".to_string()),
        }])
        .unwrap();
    assert_ne!(proposed.text(), es.text());
    match proposed.commit(&checker).await.unwrap_err() {
        CommitError::Satz(e) => timed_out(&e, "transpile --check", timeout::CHECK),
        other => panic!("expected the check to time out, got {other}"),
    }
    assert_eq!(edit_support::read(&main), es.text());
    assert!(copy.temp_files().is_empty(), "{:?}", copy.temp_files());
}
