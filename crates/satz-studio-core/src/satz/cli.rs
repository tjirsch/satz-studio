//! Running the satz binary as a command: a call on an estate passes `--config <dir>` so
//! paths resolve against it, stdout and stderr are streamed line by line, and a
//! reporting command's JSON is read from the file it wrote. [`SatzCli::run_in`] is the
//! one call that has no estate to point at yet. This is for what MCP does not serve;
//! the session ([`super::McpSession`]) is for what it does.

use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};

use serde::de::DeserializeOwned;
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::{SatzBinary, SatzError};

/// One line of a running command, as it arrived.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliLine {
    Stdout(String),
    Stderr(String),
}

/// Both pipes of a command that ran to its end, whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub stdout: String,
    pub stderr: String,
}

#[derive(Debug, Clone)]
pub struct SatzCli {
    pub bin: SatzBinary,
    /// the estate's directory — passed as `--config`, and the working directory
    pub config_dir: PathBuf,
}

impl SatzCli {
    pub fn new(bin: SatzBinary, config_dir: PathBuf) -> Self {
        Self { bin, config_dir }
    }

    /// `satz --config <dir> <args…>` in the estate's directory, killed when dropped.
    fn command(&self, args: &[String]) -> Command {
        let mut cmd = Command::new(&self.bin.path);
        cmd.arg("--config")
            .arg(&self.config_dir)
            .args(args)
            .current_dir(&self.config_dir)
            .stdin(Stdio::null())
            .kill_on_drop(true);
        cmd
    }

    /// Run `satz --config <dir> <args…>`, streaming every line into `out`; the exit
    /// status is the result. `cancel` kills the child and the result is
    /// [`SatzError::Cancelled`]. A receiver that has gone ends the forwarding, not the
    /// process: the pipes are drained so the child can finish.
    pub async fn run(
        &self,
        args: &[String],
        out: mpsc::Sender<CliLine>,
        cancel: CancellationToken,
    ) -> Result<ExitStatus, SatzError> {
        stream(
            self.command(args),
            format!("satz {}", args.join(" ")),
            out,
            cancel,
        )
        .await
    }

    /// Run `satz <args…>` **in `dir`, with no `--config`**, streaming every line into
    /// `out` exactly as [`Self::run`] does.
    ///
    /// `satz init` is what this exists for, and it is an associated function because at
    /// that moment there is no estate to build a [`SatzCli`] around. `init` is the
    /// command that WRITES `config.toml`, so the file every other call points at does
    /// not exist yet: satz refuses `--config <dir>` for a directory holding no
    /// `config.toml`, and the working directory is the whole of the address. Run there,
    /// `init` creates `config.toml`, `yaml/`, `hcl/`, `schemas/`, `.gitignore` and the
    /// estate file relative to it.
    pub async fn run_in(
        satz: &Path,
        dir: &Path,
        args: &[String],
        out: mpsc::Sender<CliLine>,
        cancel: CancellationToken,
    ) -> Result<ExitStatus, SatzError> {
        let mut cmd = Command::new(satz);
        cmd.args(args)
            .current_dir(dir)
            .stdin(Stdio::null())
            .kill_on_drop(true);
        stream(cmd, format!("satz {}", args.join(" ")), out, cancel).await
    }

    /// `satz --config <dir> <args…>`, run to its end with both pipes held rather than
    /// streamed: for a command whose whole output is the answer — a block to render, a
    /// help to read. A non-zero exit is an error carrying stderr as satz wrote it.
    pub async fn output(&self, args: &[String]) -> Result<Output, SatzError> {
        let line = args.join(" ");
        let output = self
            .command(args)
            .output()
            .await
            .map_err(|e| SatzError::Io {
                context: format!("running `satz {line}`"),
                source: e,
            })?;
        if !output.status.success() {
            return Err(SatzError::Exit {
                command: line,
                status: output.status,
                stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            });
        }
        Ok(Output {
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }

    /// `satz --config <dir> <command…> --help`: the long help, as satz prints it on
    /// stdout. A non-zero exit is an error carrying stderr.
    pub async fn help(&self, command: &[&str]) -> Result<String, SatzError> {
        let mut argv: Vec<String> = command.iter().map(|w| (*w).to_string()).collect();
        argv.push("--help".to_string());
        Ok(self.output(&argv).await?.stdout)
    }

    /// Run a reporting command and type the report it wrote. A reporting command takes
    /// one format and writes one file (satz's ADR 0021): `args` is the command and its
    /// own arguments, and this adds `--format json` and an `--out` of its own — a
    /// file in a temporary directory that is removed when the call returns, whichever
    /// way it returns. A non-zero exit is an error carrying stderr, never a value; so
    /// is an exit that wrote no file.
    pub async fn json_report<T: DeserializeOwned>(&self, args: &[String]) -> Result<T, SatzError> {
        let run = self.report_run(args).await?;
        if !run.status.success() {
            return Err(SatzError::Exit {
                command: run.command,
                status: run.status,
                stderr: run.stderr,
            });
        }
        run.typed()
    }

    /// Run a reporting command whose exit status is a VERDICT on what it judged — `satz
    /// review-preset` exits non-zero when the pack does not clear the bar, and writes its
    /// report either way — and type the report with the status beside it. A non-zero exit
    /// that wrote no file is an error carrying stderr: satz failed before it judged
    /// anything. The caller holds the status to the report's own verdict.
    pub async fn json_verdict<T: DeserializeOwned>(
        &self,
        args: &[String],
    ) -> Result<(T, ExitStatus), SatzError> {
        let run = self.report_run(args).await?;
        if !run.status.success() && run.written.is_err() {
            return Err(SatzError::Exit {
                command: run.command,
                status: run.status,
                stderr: run.stderr,
            });
        }
        let status = run.status;
        Ok((run.typed()?, status))
    }

    /// Run a command that prints its report as JSON on stdout — `satz get-pack`, `satz
    /// update-pack`, `satz detach-pack` take `--format json` and no `--out` — and type it
    /// with the exit status beside it: `update-pack` exits non-zero when a pack needs
    /// attention and prints its report either way. A non-zero exit whose stdout is no
    /// report is an error carrying stderr: satz refused before it had one.
    pub async fn json_stdout<T: DeserializeOwned>(
        &self,
        args: &[String],
    ) -> Result<(T, ExitStatus), SatzError> {
        let argv = with_flags(args, &["--format", "json"]);
        let command = argv.join(" ");
        let output = self
            .command(&argv)
            .output()
            .await
            .map_err(|e| SatzError::Io {
                context: format!("running `satz {command}`"),
                source: e,
            })?;
        match serde_json::from_slice(&output.stdout) {
            Ok(report) => Ok((report, output.status)),
            Err(_) if !output.status.success() => Err(SatzError::Exit {
                command,
                status: output.status,
                stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            }),
            Err(e) => Err(SatzError::Json { command, source: e }),
        }
    }

    /// `args` with `--format json --out <file>` added ([`with_flags`]), run to its end: the status,
    /// stderr, and the file it wrote — read before the temporary directory goes.
    async fn report_run(&self, args: &[String]) -> Result<ReportRun, SatzError> {
        let dir = tempfile::Builder::new()
            .prefix("satz-studio-report")
            .tempdir()
            .map_err(|e| SatzError::Io {
                context: "making a directory for a satz report".to_string(),
                source: e,
            })?;
        let out = dir.path().join("report.json");
        let argv = with_flags(
            args,
            &["--format", "json", "--out", &out.display().to_string()],
        );
        let command = argv.join(" ");
        let output = self
            .command(&argv)
            .output()
            .await
            .map_err(|e| SatzError::Io {
                context: format!("running `satz {command}`"),
                source: e,
            })?;
        let written = tokio::fs::read(&out).await;
        Ok(ReportRun {
            status: output.status,
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            written,
            command,
        })
    }
}

/// The word that ends a command's options: every argument after it is a positional,
/// whatever it starts with. A value that reaches satz from outside the app — a pack id
/// from a pack source, a source's name — is passed after it, so one that starts with `-`
/// is read as the value it is and never as a flag.
pub const END_OF_OPTIONS: &str = "--";

/// `args` with `flags` added where satz reads them as flags: before the
/// [`END_OF_OPTIONS`] word when `args` carries one, at the end otherwise.
pub fn with_flags(args: &[String], flags: &[&str]) -> Vec<String> {
    let at = args
        .iter()
        .position(|a| a == END_OF_OPTIONS)
        .unwrap_or(args.len());
    let mut argv = args[..at].to_vec();
    argv.extend(flags.iter().map(|f| (*f).to_string()));
    argv.extend_from_slice(&args[at..]);
    argv
}

/// One reporting command, run: what [`SatzCli::json_report`] and
/// [`SatzCli::json_verdict`] each hold to their own rule.
struct ReportRun {
    status: ExitStatus,
    stderr: String,
    /// the report file's bytes, or why it could not be read
    written: std::io::Result<Vec<u8>>,
    /// the command line after `satz`, for the errors
    command: String,
}

impl ReportRun {
    /// The report, typed. A run that wrote no file is an error, never an empty report.
    fn typed<T: DeserializeOwned>(self) -> Result<T, SatzError> {
        let ReportRun {
            written, command, ..
        } = self;
        let written = written.map_err(|e| SatzError::Io {
            context: format!("reading the report `satz {command}` wrote"),
            source: e,
        })?;
        serde_json::from_slice(&written).map_err(|e| SatzError::Json { command, source: e })
    }
}

/// Spawn one child and stream both its pipes into `out` until it exits. `command` is what
/// the call looks like on the command line (`satz transpile`, `sh satz-installer.sh`), for
/// the error messages. The satz calls above and the satz installer ([`super::install`])
/// share it.
pub(super) async fn stream(
    mut cmd: Command,
    command: String,
    out: mpsc::Sender<CliLine>,
    cancel: CancellationToken,
) -> Result<ExitStatus, SatzError> {
    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| SatzError::Io {
            context: format!("spawning `{command}`"),
            source: e,
        })?;
    let stdout = child.stdout.take().expect("stdout is piped");
    let stderr = child.stderr.take().expect("stderr is piped");
    let pump_out = tokio::spawn(pump(stdout, out.clone(), CliLine::Stdout));
    let pump_err = tokio::spawn(pump(stderr, out, CliLine::Stderr));

    let status = tokio::select! {
        () = cancel.cancelled() => {
            if let Err(e) = child.kill().await {
                // `kill` refuses a child that has already exited; that child is
                // reaped below, and anything else is a real failure.
                let exited = child.try_wait().map_err(|e| SatzError::Io { context: format!("waiting for `{command}`"), source: e })?.is_some();
                if !exited {
                    return Err(SatzError::Io { context: format!("killing `{command}`"), source: e });
                }
            }
            join_pumps(pump_out, pump_err, &command).await?;
            return Err(SatzError::Cancelled);
        }
        status = child.wait() => status.map_err(|e| SatzError::Io { context: format!("waiting for `{command}`"), source: e })?,
    };
    join_pumps(pump_out, pump_err, &command).await?;
    Ok(status)
}

/// Forward one pipe line by line. Once the receiver is gone the lines are read and
/// dropped, so the child never blocks on a full pipe.
async fn pump<R: AsyncRead + Unpin>(
    pipe: R,
    out: mpsc::Sender<CliLine>,
    wrap: fn(String) -> CliLine,
) -> std::io::Result<()> {
    let mut lines = BufReader::new(pipe).lines();
    let mut forwarding = true;
    while let Some(line) = lines.next_line().await? {
        if forwarding && out.send(wrap(line)).await.is_err() {
            forwarding = false;
        }
    }
    Ok(())
}

async fn join_pumps(
    pump_out: tokio::task::JoinHandle<std::io::Result<()>>,
    pump_err: tokio::task::JoinHandle<std::io::Result<()>>,
    command: &str,
) -> Result<(), SatzError> {
    for (name, handle) in [("stdout", pump_out), ("stderr", pump_err)] {
        let context = format!("reading the {name} of `{command}`");
        handle
            .await
            .map_err(|e| SatzError::Io {
                context: context.clone(),
                source: std::io::Error::other(e),
            })?
            .map_err(|e| SatzError::Io { context, source: e })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flag the runner adds goes where satz reads it as a flag: at the end of a
    /// command without positionals after `--`, and before the `--` of one with them.
    #[test]
    fn a_flag_is_added_before_the_word_that_ends_the_options() {
        let args = |words: &[&str]| words.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        assert_eq!(
            with_flags(
                &args(&["questions", "C0example.satz"]),
                &["--format", "json"]
            ),
            ["questions", "C0example.satz", "--format", "json"]
        );
        assert_eq!(
            with_flags(&args(&["detach-pack", "--", "-x"]), &["--format", "json"]),
            ["detach-pack", "--format", "json", "--", "-x"]
        );
    }
}
