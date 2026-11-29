//! The one-shot scripts the app opens in the OS terminal: `apply`, `bootstrap` and
//! `migrate` ([`crate::satz::EstateSession::external_command`]), and the agentic client
//! or the sign-in command ([`crate::agent::start`]). They live under
//! `<data dir>/satz-studio/run/`, never inside an estate.
//!
//! A script's name is its own — the time, this process and a counter — so two written in
//! the same millisecond, or by two windows, are two files. Nothing deletes a script when
//! its terminal closes, since the app does not supervise the terminal; instead every new
//! script sweeps the ones older than [`KEPT`]. A young script is never deleted: the
//! terminal that was just opened may not have read it yet.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How long a script is kept before a later launch deletes it.
pub const KEPT: Duration = Duration::from_secs(24 * 60 * 60);

/// The extension of a script on this platform.
const EXTENSION: &str = if cfg!(windows) { "cmd" } else { "sh" };

/// Counts the scripts this process has named, so no two of them share a name.
static NAMED: AtomicU64 = AtomicU64::new(0);

/// `<data dir>/satz-studio/run`, created when it is not there.
pub fn dir() -> io::Result<PathBuf> {
    let run_dir = crate::settings::data_dir()
        .map_err(io::Error::other)?
        .join("run");
    std::fs::create_dir_all(&run_dir)
        .map_err(|e| io::Error::new(e.kind(), format!("creating {}: {e}", run_dir.display())))?;
    Ok(run_dir)
}

/// The path of a new script in the run directory, after the old ones were swept.
/// `prefix` tells the kinds apart in a listing (`agent-`, or nothing).
pub fn fresh(prefix: &str) -> io::Result<PathBuf> {
    let run_dir = dir()?;
    let now = SystemTime::now();
    sweep(&run_dir, now);
    Ok(run_dir.join(name(prefix, now)?))
}

/// `<prefix><unix millis>-<process id>-<count>.sh` (`.cmd` on Windows): the time orders a
/// listing, and the process and the count make the name this script's alone.
pub fn name(prefix: &str, now: SystemTime) -> io::Result<String> {
    let millis = now
        .duration_since(UNIX_EPOCH)
        .map_err(|e| io::Error::other(format!("the system clock: {e}")))?
        .as_millis();
    let count = NAMED.fetch_add(1, Ordering::Relaxed);
    Ok(format!(
        "{prefix}{millis}-{}-{count}.{EXTENSION}",
        std::process::id()
    ))
}

/// Delete the scripts in `run_dir` last written more than [`KEPT`] before `now`, and
/// return the ones deleted. A script that cannot be read or deleted is logged and left:
/// the launch that asked for the sweep is not failed by an old file.
pub fn sweep(run_dir: &Path, now: SystemTime) -> Vec<PathBuf> {
    let entries = match std::fs::read_dir(run_dir) {
        Ok(entries) => entries,
        Err(e) => {
            tracing::warn!("sweeping {}: {e}", run_dir.display());
            return Vec::new();
        }
    };
    let mut deleted = Vec::new();
    for entry in entries {
        let path = match entry {
            Ok(entry) => entry.path(),
            Err(e) => {
                tracing::warn!("sweeping {}: {e}", run_dir.display());
                continue;
            }
        };
        let is_script = path
            .extension()
            .is_some_and(|ext| ext == "sh" || ext == "cmd");
        if !is_script {
            continue;
        }
        let written = match std::fs::metadata(&path).and_then(|m| m.modified()) {
            Ok(written) => written,
            Err(e) => {
                tracing::warn!("sweeping {}: {e}", path.display());
                continue;
            }
        };
        // a script written after `now` — a clock that moved — is a young one
        let old = now.duration_since(written).is_ok_and(|age| age > KEPT);
        if !old {
            continue;
        }
        match std::fs::remove_file(&path) {
            Ok(()) => deleted.push(path),
            Err(e) => tracing::warn!("deleting the old script {}: {e}", path.display()),
        }
    }
    deleted
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two scripts named in the same instant are two files, and each carries the time it
    /// was named at, the prefix of its kind and the platform's extension.
    #[test]
    fn two_scripts_named_in_the_same_millisecond_have_names_of_their_own() {
        let now = UNIX_EPOCH + Duration::from_millis(4_242);
        let first = name("", now).unwrap();
        let second = name("", now).unwrap();
        assert_ne!(first, second);
        for script in [&first, &second] {
            assert!(script.starts_with("4242-"), "{script}");
            assert!(script.ends_with(&format!(".{EXTENSION}")), "{script}");
        }
        assert!(name("agent-", now).unwrap().starts_with("agent-4242-"));
    }

    /// A sweep deletes the scripts older than a day and nothing else: not a young
    /// script, which a terminal may still be about to read, and not a file that is no
    /// script.
    #[test]
    fn a_sweep_deletes_the_scripts_older_than_a_day_and_keeps_the_young_ones() {
        let dir = tempfile::tempdir().unwrap();
        let now = SystemTime::now();
        let aged = |file: &str, age: Duration| {
            let path = dir.path().join(file);
            std::fs::write(&path, "#!/bin/sh\n").unwrap();
            std::fs::File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(now - age)
                .unwrap();
            path
        };
        let old = aged("1-1-0.sh", KEPT + Duration::from_secs(60));
        let old_cmd = aged("agent-1-1-1.cmd", KEPT * 3);
        let young = aged("2-1-2.sh", Duration::from_secs(5));
        let nearly = aged("3-1-3.sh", KEPT - Duration::from_secs(60));
        let other = aged("notes.txt", KEPT * 3);

        let mut deleted = sweep(dir.path(), now);
        deleted.sort();
        let mut expected = vec![old.clone(), old_cmd.clone()];
        expected.sort();
        assert_eq!(deleted, expected);
        assert!(!old.exists() && !old_cmd.exists());
        assert!(young.exists() && nearly.exists() && other.exists());
    }

    /// A run directory that is not there is nothing to sweep, and no error of the launch.
    #[test]
    fn a_sweep_of_a_directory_that_is_not_there_deletes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        assert!(sweep(&dir.path().join("none"), SystemTime::now()).is_empty());
    }
}
