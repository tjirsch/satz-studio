//! The app coroutine: satz, the estate folder, sessions and settings. It runs for the
//! life of the window; the views send [`AppAction`]s and read the store.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use dioxus::prelude::*;
use futures_util::StreamExt;
use satz_studio_core::estate::EstateDir;
use satz_studio_core::github;
use satz_studio_core::satz::import::{ImportPlan, satz_files, written_since};
use satz_studio_core::satz::self_update::{home_dir, read_check, unprompted_checks_allowed};
use satz_studio_core::satz::{
    CliLine, EstateSession, ImportOptions, ImportReport, InitOptions, SatzBinary, SatzCli,
    SatzError,
};
use satz_studio_core::settings::Settings;
use tokio_util::sync::CancellationToken;

use super::install;
use super::{
    AppStore, AppStoreStoreExt, CommandOutcome, CreateStoreStoreExt, Door, EstateFile, EstateStore,
    EstateSummary, ImportStoreStoreExt, OpenEstate, ReadyEstate, SatzStatus,
    StudioLookStoreStoreExt, ToastKind, UpdateStoreStoreExt, View, close_refusal_now, quote,
    satz_release_sentence, strip_ansi, toast,
};

pub enum AppAction {
    /// find satz again (the Settings path changed)
    LocateSatz,
    /// walk a folder for `config.toml` files and remember it as `last_root`
    Discover(PathBuf),
    /// open a session on one estate file of one config
    OpenEstate {
        config: PathBuf,
        estate: PathBuf,
    },
    CloseEstate,
    /// `satz init` in `dir` with no `--config`, streamed into the create log; on a run
    /// that made one estate, that estate is opened
    CreateEstate {
        dir: PathBuf,
        options: InitOptions,
    },
    CancelCreate,
    /// `satz import` in `dir`, streamed into the import log, preceded by `satz init`
    /// when `dir` holds no `config.toml` yet; the estate the import wrote is opened
    ImportEstate {
        dir: PathBuf,
        options: ImportOptions,
        /// what the `satz init` half runs with, used only when `dir` is not an estate
        /// yet — the directory decides, never the form
        init: InitOptions,
    },
    CancelImport,
    /// `satz self-update` on the satz that is installed, streamed into the update log,
    /// followed by locating satz again so the new version is the one in use. satz owns
    /// its own updater; the app only runs it. `check_only` passes `--check-only`, which
    /// reports without installing. On Windows, where `satz self-update` does not install,
    /// the update is satz's PowerShell installer, verified and run into the folder of the
    /// satz in use
    UpdateSatz {
        check_only: bool,
    },
    CancelUpdate,
    /// hide the notice for a satz newer than the build, for that satz version: the
    /// version goes into `Settings.dismissed_satz`, and the notice comes back for any other
    /// newer release. It permits and refuses nothing
    DismissSatzNotice(String),
    /// read the latest satz-studio release on GitHub and compare it with this build — a
    /// look, never an update: nothing is downloaded, run or written. The app looks once at
    /// launch on its own; this is the look again, when asked
    LookForStudioUpdate,
    /// satz's own installer — the shell script, or the PowerShell script on Windows —
    /// verified against its SHA-256 sidecar and run into `~/.local/bin` without editing the
    /// `PATH` or the shell profile, while no satz is found; then satz is located again
    InstallSatz,
    CancelInstall,
    /// write the settings file, then locate satz again
    SaveSettings(Settings),
}

pub async fn app_coroutine(mut rx: UnboundedReceiver<AppAction>, app: Store<AppStore>) {
    locate(app).await;
    // the two release looks run from tasks of their own, so the walk does not wait on them
    let mut updating: Option<CancellationToken> = look_at_launch(app);
    if let Some(root) = app.root().cloned() {
        discover(app, root).await;
    }
    // `init` is a live command against Google and can take a while; it streams from a
    // task so this loop stays free to take `CancelCreate`, as a command does.
    let mut creating: Option<CancellationToken> = None;
    let mut importing: Option<CancellationToken> = None;
    let mut installing: Option<CancellationToken> = None;
    while let Some(action) = rx.next().await {
        match action {
            AppAction::LocateSatz => locate(app).await,
            AppAction::Discover(root) => discover(app, root).await,
            AppAction::OpenEstate { config, estate } => {
                match open_estate(app, config, estate).await {
                    Ok(()) => {}
                    Err(NotOpened::Refused(why)) => toast(app, ToastKind::Info, why),
                    Err(NotOpened::Failed(why)) => toast(app, ToastKind::Error, why),
                }
            }
            AppAction::CloseEstate => {
                if let Err(why) = try_close_estate(app) {
                    toast(app, ToastKind::Info, why);
                }
            }
            AppAction::CreateEstate { dir, options } => {
                creating = create_estate(app, dir, options);
            }
            AppAction::CancelCreate => {
                if let Some(token) = creating.take() {
                    token.cancel();
                }
            }
            AppAction::ImportEstate { dir, options, init } => {
                importing = import_estate(app, dir, options, init);
            }
            AppAction::CancelImport => {
                if let Some(token) = importing.take() {
                    token.cancel();
                }
            }
            AppAction::UpdateSatz { check_only } => {
                if let Some(token) = update_satz(app, check_only, Asked::ByOperator) {
                    updating = Some(token);
                }
            }
            AppAction::CancelUpdate => {
                if let Some(token) = updating.take() {
                    token.cancel();
                }
            }
            AppAction::DismissSatzNotice(version) => dismiss_satz_notice(app, version).await,
            AppAction::LookForStudioUpdate => look_for_studio_update(app),
            AppAction::InstallSatz => {
                installing = install::install_satz(app);
            }
            AppAction::CancelInstall => {
                if let Some(token) = installing.take() {
                    token.cancel();
                }
            }
            // the toast said what went wrong; the view keeps the draft either way
            AppAction::SaveSettings(settings) => {
                let _ = save_settings(app, settings).await;
            }
        }
    }
}

/// `satz self-update`, streamed into the update log, then satz is located again.
///
/// satz owns its own updater — it checks GitHub, verifies the sha256 sidecar and runs the
/// installer — so the app runs that and shows what it said rather than fetching anything
/// itself. Two things it must get right. `--no-open-readme`, because without it a
/// successful update opens the documentation site in a browser behind the operator, which
/// is satz's right behavior on a terminal and the wrong one under a window. And the
/// binary it runs is [`SatzStatus::updatable`], which answers for a satz that is TOO OLD
/// as well as a current one: a too-old satz updating itself is the entire point of the
/// offer, and the path is the one the refusal carried.
///
/// On Windows `satz self-update` checks but does not install, so an update there is
/// [`install::update_by_installer`]: satz's PowerShell installer, verified against its
/// sidecar and run into the folder of that same binary.
///
/// A `check_only` run is read: satz's `Latest version:` line against the satz that was
/// asked becomes `update.found`, which the title names and Settings offers. An
/// install clears it. A run the app started on its own ([`Asked::AtLaunch`]) says a failure
/// in the log card and never in a toast: a look that could not reach GitHub is a fact to
/// read, not an error to interrupt with.
///
/// The operator's `self_update_frequency` is theirs; this writes no satz configuration.
///
/// An install is refused while an estate is open ([`update_refused`]): the open session
/// keeps the `satz mcp` child of the binary it started on, and every CLI call after the
/// update would run the new one.
fn update_satz(app: Store<AppStore>, check_only: bool, asked: Asked) -> Option<CancellationToken> {
    let open = app.open().read().as_ref().map(|o| o.name.clone());
    if let Some(why) = update_refused(open.as_deref(), check_only) {
        toast(app, ToastKind::Info, why);
        return None;
    }
    if app.update().running().cloned() {
        if asked == Asked::ByOperator {
            toast(app, ToastKind::Info, "satz self-update is already running");
        }
        return None;
    }
    let Some(path) = app.satz().read().updatable().map(Path::to_path_buf) else {
        if asked == Asked::ByOperator {
            toast(
                app,
                ToastKind::Error,
                "there is no satz to update — see the banner",
            );
        }
        return None;
    };
    // satz's `self-update` refuses to install on Windows and names its PowerShell
    // installer; the check alone runs there as everywhere
    if cfg!(windows) && !check_only {
        return install::update_by_installer(app, &path);
    }
    // the version of the satz asked, which the check's answer is compared with
    let current = match &*app.satz().read() {
        SatzStatus::Located(bin) => Some(bin.version.clone()),
        SatzStatus::TooOld { found, .. } => semver::Version::parse(found).ok(),
        _ => None,
    };
    let mut args = vec!["self-update".to_string(), "--no-open-readme".to_string()];
    if check_only {
        args.push("--check-only".to_string());
    }
    // `self-update` reads no estate, so the working directory only has to exist; the
    // temporary directory always does, and nothing is written into it.
    let dir = std::env::temp_dir();
    let token = CancellationToken::new();
    let (tx, mut lines) = tokio::sync::mpsc::channel::<CliLine>(256);
    let child = token.clone();
    let argv = args.clone();
    let satz = path.clone();
    let join = tokio::spawn(async move { SatzCli::run_in(&satz, &dir, &argv, tx, child).await });

    let update = app.update();
    update
        .command()
        .set(Some(format!("{} {}", path.display(), args.join(" "))));
    update.log().clear();
    update.outcome().set(None);
    update.installs().set(!check_only);
    update.running().set(true);
    spawn(async move {
        let mut last_stderr = None;
        let mut stdout = String::new();
        while let Some(line) = lines.recv().await {
            let clean = match line {
                CliLine::Stdout(s) => {
                    let s = strip_ansi(&s);
                    stdout.push_str(&s);
                    stdout.push('\n');
                    CliLine::Stdout(s)
                }
                CliLine::Stderr(s) => {
                    let s = strip_ansi(&s);
                    if !s.trim().is_empty() {
                        last_stderr = Some(s.clone());
                    }
                    CliLine::Stderr(s)
                }
            };
            update.log().push(clean);
        }
        let ended = join.await;
        let cancelled = matches!(ended, Ok(Err(SatzError::Cancelled)));
        let outcome = match ended {
            Ok(Ok(status)) if !status.success() => CommandOutcome {
                ok: false,
                text: last_stderr.unwrap_or_else(|| format!("exited with {status}")),
            },
            Ok(Ok(_)) if check_only => match &current {
                Some(current) => match read_check(&stdout, current) {
                    Ok(release) => {
                        let found = Ok(release);
                        let text = satz_release_sentence(&found, current);
                        app.update().found().set(Some(found));
                        CommandOutcome { ok: true, text }
                    }
                    Err(e) => CommandOutcome { ok: false, text: e },
                },
                None => CommandOutcome {
                    ok: true,
                    text: "checked — the log has what satz found".to_string(),
                },
            },
            Ok(Ok(_)) => CommandOutcome {
                ok: true,
                text: "satz updated".to_string(),
            },
            Ok(Err(SatzError::Cancelled)) => CommandOutcome {
                ok: false,
                text: "cancelled — satz is as it was".to_string(),
            },
            Ok(Err(e)) => CommandOutcome {
                ok: false,
                text: e.to_string(),
            },
            Err(e) => CommandOutcome {
                ok: false,
                text: format!("the update task failed: {e}"),
            },
        };
        // a check that failed is what the look found this session, with its reason
        if check_only && !outcome.ok && !cancelled {
            app.update().found().set(Some(Err(outcome.text.clone())));
        }
        if !outcome.ok && !cancelled && asked == Asked::ByOperator {
            toast(app, ToastKind::Error, outcome.text.clone());
        }
        let installed = outcome.ok && !check_only;
        app.update().outcome().set(Some(outcome));
        app.update().running().set(false);
        // The version on disk changed, so the one the app holds is stale, and so is what a
        // check found against the old one.
        if installed {
            app.update().found().set(None);
            locate(app).await;
        }
    });
    Some(token)
}

/// Why satz is not updated now: an estate is open, and its session runs on the satz that
/// would be replaced. A check installs nothing and is never refused.
pub fn update_refused(open: Option<&str>, check_only: bool) -> Option<String> {
    let open = open.filter(|_| !check_only)?;
    Some(format!(
        "Close {open} first: an update replaces the satz its session runs on."
    ))
}

/// Why a changed satz path is not saved now: an estate is open, and its session runs on
/// the satz the saved path names while every command would run the one the new path
/// names — the mismatch an update under an open estate makes ([`update_refused`]). A path
/// that did not change is never refused, so every other setting is saved with an estate
/// open.
pub fn satz_path_refused(
    open: Option<&str>,
    saved: Option<&Path>,
    draft: Option<&Path>,
) -> Option<String> {
    let open = open.filter(|_| saved != draft)?;
    Some(format!(
        "Close {open} first: another satz binary replaces the satz its session runs on."
    ))
}

/// Who started a `satz self-update` run.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asked {
    /// the operator, from the banner or Settings: a failure is a toast
    ByOperator,
    /// the app, once at launch: a failure is read in Settings and interrupts nothing
    AtLaunch,
}

/// The two release looks the app makes on its own, once per launch and never on a timer:
/// the latest satz-studio release against this build, and `satz self-update --check-only`
/// on the satz that runs. Their results are kept for the session.
///
/// satz is asked only when there is a satz, and only when the operator's own satz config
/// lets satz look for releases unprompted: `self_update_frequency = "never"` is read as
/// "not on my behalf either", and the look then waits for "Check only". A satz config that
/// does not parse is said the same way — satz refuses to run with it too.
fn look_at_launch(app: Store<AppStore>) -> Option<CancellationToken> {
    look_for_studio_update(app);
    app.satz().read().updatable()?;
    let home = home_dir();
    match unprompted_checks_allowed(home.as_deref()) {
        Ok(true) => update_satz(app, true, Asked::AtLaunch),
        Ok(false) => {
            app.update().not_checked().set(Some(
                "satz was not asked for a newer release at launch: your satz config says self_update_frequency = \"never\". Check only asks it.".to_string(),
            ));
            None
        }
        Err(e) => {
            app.update().not_checked().set(Some(format!(
                "satz was not asked for a newer release at launch: {e}"
            )));
            None
        }
    }
}

/// Close the open estate, unless a command is running in it: unmounting the estate host
/// drops its coroutine and every task of it, which kills a running satz with no check
/// and no restore. The refusal names the command ([`super::close_refusal`]); Cancel is
/// the way to stop it. Every route that closes an estate — the top bar, the Start
/// screen's row, an estate opened over another — comes through here.
pub fn try_close_estate(app: Store<AppStore>) -> Result<(), String> {
    if let Some(why) = close_refusal_now(app) {
        return Err(why);
    }
    close_estate(app);
    Ok(())
}

/// Drop the session: the estate host unmounts and its coroutine with it.
/// Closing an estate is how estates are SWITCHED: the window has nowhere to stand
/// without one, so it goes back to the Start screen with its doors, and the palette
/// over it — which acts on the estate that is gone — closes with it. The window's messages
/// go too: they were about what the window did with what is closing, and an estate opened
/// next — the same file after an edit among them — is read afresh (ADR 0036).
fn close_estate(app: Store<AppStore>) {
    app.open().set(None);
    app.estate().set(EstateStore::default());
    app.messages().write().clear();
    app.palette_open().set(false);
    app.nav().set(View::Start);
}

/// Find satz. The driver refuses an older satz and locates a newer one, which runs: the
/// notice for it is read from the status (`satz_notice`), not decided here.
pub(super) async fn locate(app: Store<AppStore>) {
    let override_path = app.settings().cloned().satz_binary;
    let status = match SatzBinary::locate(override_path.as_deref()).await {
        Ok(bin) => SatzStatus::Located(bin),
        Err(SatzError::TooOld {
            path,
            found,
            required,
        }) => SatzStatus::TooOld {
            path,
            found: found.to_string(),
            required: required.to_string(),
        },
        Err(e @ SatzError::NotFound { .. }) => SatzStatus::Missing(e.to_string()),
        Err(e) => SatzStatus::Unusable(e.to_string()),
    };
    tracing::info!(?status, "satz located");
    app.satz().set(status);
}

/// Hide the notice for a satz newer than the build, for that version. The version goes
/// into the settings file; nothing is located again, because nothing about which satz runs
/// has changed.
async fn dismiss_satz_notice(app: Store<AppStore>, version: String) {
    let mut settings = app.settings().cloned();
    settings.dismissed_satz = Some(version);
    match settings.save() {
        Ok(()) => app.settings().set(settings),
        Err(e) => toast(app, ToastKind::Error, format!("settings not saved: {e}")),
    }
}

/// The latest satz-studio release, compared with this build, on a task of its own so the
/// app coroutine stays free. One look at a time; a look that fails keeps its reason in
/// `studio_look` and raises no toast.
fn look_for_studio_update(app: Store<AppStore>) {
    let look = app.studio_look();
    if look.looking().cloned() {
        return;
    }
    look.outcome().set(None);
    look.looking().set(true);
    spawn(async move {
        let running = semver::Version::parse(env!("CARGO_PKG_VERSION"))
            .expect("the package version is a version");
        let found = github::look_for_studio_update(&github::client(), github::API, &running)
            .await
            .map_err(|e| e.to_string());
        tracing::info!(?found, "looked for a satz-studio update");
        app.studio_look().outcome().set(Some(found));
        app.studio_look().looking().set(false);
    });
}

async fn discover(app: Store<AppStore>, root: PathBuf) {
    app.discovering().set(true);
    app.root().set(Some(root.clone()));
    let walked = root.clone();
    let found = tokio::task::spawn_blocking(move || walk(&walked)).await;
    match found {
        Ok(estates) => {
            if estates.is_empty() {
                toast(
                    app,
                    ToastKind::Info,
                    format!("No config.toml under {}", root.display()),
                );
            }
            app.estates().set(estates);
        }
        Err(e) => toast(
            app,
            ToastKind::Error,
            format!("walking {}: {e}", root.display()),
        ),
    }
    app.discovering().set(false);
    let mut settings = app.settings().read().clone();
    if settings.last_root.as_deref() != Some(root.as_path()) {
        settings.last_root = Some(root);
        match settings.save() {
            Ok(()) => app.settings().set(settings),
            Err(e) => toast(app, ToastKind::Error, format!("settings not saved: {e}")),
        }
    }
}

/// Every `config.toml` under `root` with its estates: the walk, the config parse and
/// the params of each estate, all on a blocking thread.
fn walk(root: &Path) -> Vec<EstateSummary> {
    EstateDir::discover(root)
        .into_iter()
        .map(|config| match EstateDir::open(&config) {
            Ok(dir) => {
                let (estates, error) = match dir.estates() {
                    Ok(paths) => (
                        paths.into_iter().map(|p| estate_file(&dir, p)).collect(),
                        None,
                    ),
                    Err(e) => (Vec::new(), Some(e.to_string())),
                };
                EstateSummary {
                    config,
                    dir: dir.dir.clone(),
                    estates,
                    error,
                }
            }
            Err(e) => EstateSummary {
                dir: config.parent().map(Path::to_path_buf).unwrap_or_default(),
                config,
                estates: Vec::new(),
                error: Some(e.to_string()),
            },
        })
        .collect()
}

fn estate_file(dir: &EstateDir, path: PathBuf) -> EstateFile {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let deployment_mode = dir.deployment_mode(&path).map_err(|e| e.to_string());
    EstateFile {
        path,
        name,
        deployment_mode,
    }
}

/// Why an estate was not opened: the caller says it — as a toast, or in the outcome of
/// the run that made the estate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotOpened {
    /// not now: another estate is being opened, or a command runs in the open one
    Refused(String),
    /// satz is not there, the config does not read, or the session did not start
    Failed(String),
}

impl NotOpened {
    pub fn text(&self) -> &str {
        match self {
            NotOpened::Refused(why) | NotOpened::Failed(why) => why,
        }
    }
}

/// Open a session on `estate` and stand the window on it, in place of the estate that is
/// open — which is closed first, and refuses that while a command runs in it
/// ([`try_close_estate`]). Nothing is said here: the refusal is the caller's to show.
async fn open_estate(
    app: Store<AppStore>,
    config: PathBuf,
    estate: PathBuf,
) -> Result<(), NotOpened> {
    let Some(bin) = app.satz().read().binary().cloned() else {
        return Err(NotOpened::Failed(
            "satz is not available — see the banner".to_string(),
        ));
    };
    if app.opening().read().is_some() {
        return Err(NotOpened::Refused(
            "an estate is already being opened".to_string(),
        ));
    }
    // a session started now would run on the binary the update is replacing
    if app.update().running().cloned() && app.update().installs().cloned() {
        return Err(NotOpened::Refused(
            "satz is being updated: open the estate once the update has ended".to_string(),
        ));
    }
    // asked before the session is started, and again once it has: a command can start
    // in the open estate while this one opens
    if let Some(why) = close_refusal_now(app) {
        return Err(NotOpened::Refused(why));
    }
    app.opening().set(Some(estate.clone()));
    let opened = match EstateDir::open(&config) {
        Ok(dir) => EstateSession::open(&bin, dir, estate.clone())
            .await
            .map_err(|e| e.to_string()),
        Err(e) => Err(e.to_string()),
    };
    let result = match opened {
        Ok(session) => {
            if let Err(why) = try_close_estate(app) {
                app.opening().set(None);
                return Err(NotOpened::Refused(why));
            }
            let main = estate.clone();
            let name = estate
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let runs_as = session.runs_as().map(str::to_string);
            let deployment_mode = session.deployment_mode().map(str::to_string);
            let dir = session.dir.dir.clone();
            let identity = runs_as
                .clone()
                .unwrap_or_else(|| "the signed-in identity".to_string());
            app.open().set(Some(OpenEstate {
                session: Arc::clone(&session),
                dir,
                main: estate,
                name: name.clone(),
                runs_as,
                deployment_mode,
            }));
            // An estate that opens lands on its Overview: what it still owes is the
            // first thing to read, whichever door it came through.
            app.nav().set(View::Overview);
            toast(app, ToastKind::Info, format!("Opened {name} as {identity}"));
            // the estate a door held ready is the one that is open now
            let is_it = |ready: Option<ReadyEstate>| ready.is_some_and(|r| r.estate == main);
            if is_it(app.create().ready().cloned()) {
                app.create().ready().set(None);
            }
            if is_it(app.import().ready().cloned()) {
                app.import().ready().set(None);
            }
            Ok(())
        }
        Err(e) => Err(NotOpened::Failed(format!("{}: {e}", estate.display()))),
    };
    app.opening().set(None);
    result
}

/// What becomes of an estate a Create or an Import run made, once the run has ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arrival {
    /// no estate is open: the new one is opened
    Open,
    /// the estate the run wrote is the one that is open: it stays, and is read again
    IsOpen,
    /// another estate is open, named: it stays open, and the door holds the new one ready
    Ready(String),
}

/// Whether the estate a run made is opened. A run takes its time and the window does not
/// wait for it, so another estate can be open when it ends — and that one is never
/// replaced by a run that finished in the background.
pub fn arrival(open: Option<(&Path, &str)>, made: &Path) -> Arrival {
    match open {
        None => Arrival::Open,
        Some((main, _)) if main == made => Arrival::IsOpen,
        Some((_, name)) => Arrival::Ready(name.to_string()),
    }
}

/// How the estate a run made reached the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arrived {
    Opened,
    IsOpen,
    /// another estate, named, stays open
    Ready(String),
    /// opening it was refused or failed, with the reason
    NotOpened(String),
}

/// The outcome of a Create or Import run that made the estate `name`: `verb` is
/// "created" or "imported". It says what happened to the estate after satz wrote it —
/// an estate that was made and did not open is a failed outcome, with the reason.
pub fn arrival_outcome(verb: &str, name: &str, arrived: &Arrived) -> CommandOutcome {
    match arrived {
        Arrived::Opened => CommandOutcome {
            ok: true,
            text: format!("{verb} {name}"),
        },
        Arrived::IsOpen => CommandOutcome {
            ok: true,
            text: format!(
                "{verb} {name} — it is the open estate; reload it to read what satz wrote"
            ),
        },
        Arrived::Ready(open) => CommandOutcome {
            ok: true,
            text: format!("{verb} {name} — it is ready to open; {open} stays open"),
        },
        Arrived::NotOpened(why) => CommandOutcome {
            ok: false,
            text: format!("{verb} {name}, and it was not opened: {why}"),
        },
    }
}

/// The estate a run of `door` made, brought to the window ([`arrival`]): opened when no
/// estate is open, held ready in the door's store otherwise — and when opening it was
/// refused or failed, so the door's button can open it later. Returns what the outcome
/// says ([`arrival_outcome`]).
async fn arrive(app: Store<AppStore>, door: Door, config: PathBuf, estate: PathBuf) -> Arrived {
    let hold = move |held: ReadyEstate| match door {
        Door::Import => app.import().ready().set(Some(held)),
        Door::Create | Door::Open => app.create().ready().set(Some(held)),
    };
    let held = ReadyEstate {
        config: config.clone(),
        estate: estate.clone(),
    };
    let open = app
        .open()
        .read()
        .as_ref()
        .map(|o| (o.main.clone(), o.name.clone()));
    match arrival(
        open.as_ref().map(|(m, n)| (m.as_path(), n.as_str())),
        &estate,
    ) {
        Arrival::Open => match open_estate(app, config, estate).await {
            Ok(()) => Arrived::Opened,
            Err(e) => {
                hold(held);
                Arrived::NotOpened(e.text().to_string())
            }
        },
        Arrival::IsOpen => Arrived::IsOpen,
        Arrival::Ready(open) => {
            let name = held.name();
            hold(held);
            toast(
                app,
                ToastKind::Info,
                format!(
                    "{name} is ready. {open} stays open: close it, and the {} door opens {name}.",
                    door.label()
                ),
            );
            Arrived::Ready(open)
        }
    }
}

/// A run IN a directory as it reads on a command line: the directory it runs in, then
/// the command, because the working directory is the whole of the address — there is no
/// `--config` on these calls and, before `init`, no `config.toml` yet for one to name.
/// An empty `dir` is a form before a folder has been chosen and yields the command
/// alone. Create and Import both preview their runs with it.
pub fn run_line(dir: &Path, args: &[String]) -> String {
    let command: Vec<String> = std::iter::once("satz".to_string())
        .chain(args.iter().map(|a| quote(a)))
        .collect();
    let command = command.join(" ");
    if dir.as_os_str().is_empty() {
        return command;
    }
    format!("cd {} && {command}", quote(&dir.display().to_string()))
}

/// `satz init` in `dir`. The target is checked first, the run streams into the create
/// log, and what it made is READ from the directory afterwards — `init` names the estate
/// file after a customer id it may have derived from the sign-in, so the name is
/// never predicted here.
///
/// Nothing the run derived leaves this function: the lines go into `create.log`, which
/// lives as long as the window shows it, and the values themselves are in the estate
/// satz wrote.
fn create_estate(
    app: Store<AppStore>,
    dir: PathBuf,
    options: InitOptions,
) -> Option<CancellationToken> {
    if app.create().running().cloned() {
        toast(app, ToastKind::Info, "an estate is already being created");
        return None;
    }
    let Some(bin) = app.satz().read().binary().cloned() else {
        toast(
            app,
            ToastKind::Error,
            "satz is not available — see the banner",
        );
        return None;
    };
    if let Err(e) = satz_studio_core::satz::init::check_target(&dir) {
        toast(app, ToastKind::Error, e.to_string());
        return None;
    }

    let args = options.argv();
    let token = CancellationToken::new();
    let (tx, mut lines) = tokio::sync::mpsc::channel::<CliLine>(256);
    let child = token.clone();
    let argv = args.clone();
    let run_in = dir.clone();
    let join =
        tokio::spawn(async move { SatzCli::run_in(&bin.path, &run_in, &argv, tx, child).await });

    let create = app.create();
    create.command().set(Some(run_line(&dir, &args)));
    create.log().clear();
    create.outcome().set(None);
    create.ready().set(None);
    create.running().set(true);
    spawn(async move {
        let mut stderr = Vec::new();
        while let Some(line) = lines.recv().await {
            let clean = match line {
                CliLine::Stdout(s) => CliLine::Stdout(strip_ansi(&s)),
                CliLine::Stderr(s) => {
                    let s = strip_ansi(&s);
                    stderr.push(s.clone());
                    CliLine::Stderr(s)
                }
            };
            create.log().push(clean);
        }
        let ended = join.await;
        // a cancel is what the user asked for, so it is the outcome badge and not a toast
        let cancelled = matches!(ended, Ok(Err(SatzError::Cancelled)));
        let outcome = match ended {
            // satz said why on its own stderr — its `error:` line, whole; a status line
            // alone would replace that sentence with a number
            Ok(Ok(status)) if !status.success() => Some(CommandOutcome {
                ok: false,
                text: satz_studio_core::satz::init::refusal(&stderr)
                    .unwrap_or_else(|| format!("exited with {status}")),
            }),
            Ok(Ok(_)) => None,
            Ok(Err(SatzError::Cancelled)) => Some(CommandOutcome {
                ok: false,
                text: "cancelled — the directory is left as satz left it".to_string(),
            }),
            Ok(Err(e)) => Some(CommandOutcome {
                ok: false,
                text: e.to_string(),
            }),
            Err(e) => Some(CommandOutcome {
                ok: false,
                text: format!("the create task failed: {e}"),
            }),
        };
        let outcome = match outcome {
            Some(failed) => failed,
            None => created(app, &dir).await,
        };
        if !outcome.ok && !cancelled {
            toast(app, ToastKind::Error, outcome.text.clone());
        }
        create.outcome().set(Some(outcome));
        create.running().set(false);
    });
    Some(token)
}

/// What the finished run left in `dir`, and the estate opened when it made exactly one.
async fn created(app: Store<AppStore>, dir: &Path) -> CommandOutcome {
    let read = dir.to_path_buf();
    let found = tokio::task::spawn_blocking(move || {
        satz_studio_core::satz::init::created(&read).map_err(|e| e.to_string())
    })
    .await;
    let (estate_dir, estates) = match found {
        Ok(Ok(found)) => found,
        Ok(Err(e)) => return CommandOutcome { ok: false, text: e },
        Err(e) => {
            return CommandOutcome {
                ok: false,
                text: format!("reading {}: {e}", dir.display()),
            };
        }
    };
    match estates.as_slice() {
        // satz writes the directories and the config whatever happens, and the estate
        // file only once it has a customer id — stated, or derived from the sign-in
        [] => CommandOutcome {
            ok: false,
            text: format!(
                "satz wrote no estate file in {}: no customer id was stated and none could be derived. The log has what satz said.",
                dir.display()
            ),
        },
        [estate] => {
            let name = estate
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let arrived = arrive(
                app,
                Door::Create,
                estate_dir.config_path.clone(),
                estate.clone(),
            )
            .await;
            // A created estate is a skeleton: every question of its own is open and it
            // owes them all, so it lands on Decisions rather than on an Overview that
            // would only say so. The sidebar keeps one order for every estate — where the
            // window LANDS is what the door decides, not what the sidebar reads.
            if arrived == Arrived::Opened {
                app.nav().set(View::Decisions);
            }
            arrival_outcome("created", &name, &arrived)
        }
        many => CommandOutcome {
            ok: false,
            text: format!(
                "{} estate files in {} — open the one you want",
                many.len(),
                dir.display()
            ),
        },
    }
}

// ---- the Import door -----------------------------------------------------------
//
// `satz import` imports INTO a project — run where there is no `config.toml` it refuses
// and creates nothing. So the door is two steps, and the DIRECTORY decides which:
// `ImportPlan` is read from disk in the runner, never taken from the form, so a form
// filled in before the folder changed cannot run an `init` over an estate or skip one
// that is needed.
//
// What the run wrote is read back rather than predicted: the file name differs by shape
// and `--output` moves it again, so the `.satz` files of the directories the shape writes
// into are hashed before the import and compared after. Exactly one of them declaring an
// estate is the estate that opens; none at all is a failure, whatever the exit status
// said.
//
// Nothing the run derived leaves here. A live import prints the organization id, the
// customer directory id, the billing account and an administrator's address it read from
// the sign-in: those lines go into the import log, which lives as long as the window
// shows it, and the values themselves are in the estate satz wrote.

/// `satz import` in `dir`, with `satz init` first when `dir` holds no `config.toml`.
///
/// Everything that can refuse before a child is spawned does: satz is there, no run is in
/// flight, the directory exists, and the source is one this shape can read — which is
/// where a raw `.tfstate` is turned away with satz's own sentence rather than after a
/// run.
pub fn import_estate(
    app: Store<AppStore>,
    dir: PathBuf,
    options: ImportOptions,
    init: InitOptions,
) -> Option<CancellationToken> {
    if app.import().running().cloned() {
        toast(app, ToastKind::Info, "an import is already running");
        return None;
    }
    let Some(bin) = app.satz().read().binary().cloned() else {
        toast(
            app,
            ToastKind::Error,
            "satz is not available — see the banner",
        );
        return None;
    };
    let plan = match satz_studio_core::satz::import::plan(&dir) {
        Ok(plan) => plan,
        Err(e) => {
            toast(app, ToastKind::Error, e.to_string());
            return None;
        }
    };
    if let Err(e) = options.check_source(&dir) {
        toast(app, ToastKind::Error, e.to_string());
        return None;
    }

    let init_args = init.argv();
    let import_args = options.argv();
    let command = match plan {
        ImportPlan::Import => run_line(&dir, &import_args),
        ImportPlan::InitThenImport => format!(
            "{}\n{}",
            run_line(&dir, &init_args),
            run_line(&dir, &import_args)
        ),
    };

    let token = CancellationToken::new();
    let store = app.import();
    store.command().set(Some(command));
    store.log().clear();
    store.outcome().set(None);
    store.ready().set(None);
    store.report().set(ImportReport::default());
    store.running().set(true);

    let satz = bin.path.clone();
    let child = token.clone();
    spawn(async move {
        let (outcome, cancelled) = run_import(app, satz, dir, plan, init, options, child).await;
        // a cancel is what the user asked for, so it is the outcome badge and not a toast
        if !outcome.ok && !cancelled {
            toast(app, ToastKind::Error, outcome.text.clone());
        }
        app.import().outcome().set(Some(outcome));
        app.import().running().set(false);
    });
    Some(token)
}

/// The sequence: `init` when the plan says so, the directories read before the import,
/// the import, its report, and the estate it wrote. The second half of the answer is
/// whether the operator cancelled, which is an outcome and not an error to raise.
async fn run_import(
    app: Store<AppStore>,
    satz: PathBuf,
    dir: PathBuf,
    plan: ImportPlan,
    init: InitOptions,
    options: ImportOptions,
    cancel: CancellationToken,
) -> (CommandOutcome, bool) {
    let failed = |text: String| (CommandOutcome { ok: false, text }, false);
    if plan == ImportPlan::InitThenImport {
        let end = stream_into_import_log(app, &satz, &dir, &init.argv(), cancel.clone()).await;
        if let Some(failure) = end.failure {
            if failure.cancelled {
                return (
                    CommandOutcome {
                        ok: false,
                        text: failure.text,
                    },
                    true,
                );
            }
            // the import never ran, and on this path that is the thing to say first
            return failed(format!(
                "satz init refused, so nothing was imported: {}",
                failure.text
            ));
        }
    }

    // `init` has written config.toml by now, whichever way this got here
    let estate = match EstateDir::open(&dir) {
        Ok(estate) => estate,
        Err(e) => return failed(e.to_string()),
    };
    let dirs = options.write_dirs(&estate);
    let before = match read_import_dirs(dirs.clone(), satz_files).await {
        Ok(before) => before,
        Err(text) => return failed(text),
    };

    let end = stream_into_import_log(app, &satz, &dir, &options.argv(), cancel).await;
    app.import().report().set(ImportReport::of(&end.lines));
    if let Some(failure) = end.failure {
        return (
            CommandOutcome {
                ok: false,
                text: failure.text,
            },
            failure.cancelled,
        );
    }

    let written =
        match read_import_dirs(dirs.clone(), move |dirs| written_since(&before, dirs)).await {
            Ok(written) => written,
            Err(text) => return failed(text),
        };
    let estates: Vec<PathBuf> = written
        .iter()
        .filter(|w| w.declares_estate)
        .map(|w| w.path.clone())
        .collect();
    let names = |paths: &[PathBuf]| {
        paths
            .iter()
            .map(|p| {
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let done = |text: String| (CommandOutcome { ok: true, text }, false);
    // an estate that was imported and did not open is a failed outcome, with the reason
    let arrived = |outcome: CommandOutcome| (outcome, false);
    match (written.len(), estates.len()) {
        // satz exited zero and left nothing behind: the log says what it did, and this
        // is not an import that quietly succeeded
        (0, _) => failed(format!(
            "satz wrote no .satz file in {} — the report and the log have what it said",
            dirs.iter()
                .map(|d| d.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        )),
        (_, 1) => {
            let estate_file = estates[0].clone();
            let name = estate_file
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let how = arrive(app, Door::Import, estate.config_path.clone(), estate_file).await;
            arrived(arrival_outcome("imported", &name, &how))
        }
        // a converted pack is a file, not an estate: there is nothing to open, and
        // saying so is better than opening something else
        (_, 0) => done(format!(
            "wrote {} — no estate is declared there, so nothing was opened",
            names(&written.iter().map(|w| w.path.clone()).collect::<Vec<_>>())
        )),
        (_, many) => done(format!(
            "{many} estate files written ({}) — open the one you want",
            names(&estates)
        )),
    }
}

/// The import's write directories read on a blocking thread, with the failure as the
/// sentence it will be shown as.
async fn read_import_dirs<T, F>(dirs: Vec<PathBuf>, read: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce(&[PathBuf]) -> Result<T, satz_studio_core::estate::EstateError> + Send + 'static,
{
    match tokio::task::spawn_blocking(move || read(&dirs)).await {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(e)) => Err(e.to_string()),
        Err(e) => Err(format!("reading what the import wrote: {e}")),
    }
}

/// How one command of the sequence ended.
struct RunEnd {
    /// why it did not finish. `None` is a clean exit.
    failure: Option<Failure>,
    /// every line it streamed, which is what the import report is read out of
    lines: Vec<CliLine>,
}

/// A command that did not finish: what to show, and whether the operator asked for it.
struct Failure {
    /// satz's own last stderr line, the cancel, or the status
    text: String,
    cancelled: bool,
}

/// One satz command in `dir`, streamed into the import log and collected.
async fn stream_into_import_log(
    app: Store<AppStore>,
    satz: &Path,
    dir: &Path,
    args: &[String],
    cancel: CancellationToken,
) -> RunEnd {
    let (tx, mut rx) = tokio::sync::mpsc::channel::<CliLine>(256);
    let (satz, dir, argv) = (satz.to_path_buf(), dir.to_path_buf(), args.to_vec());
    let join = tokio::spawn(async move { SatzCli::run_in(&satz, &dir, &argv, tx, cancel).await });

    let store = app.import();
    let mut lines = Vec::new();
    let mut last_stderr = None;
    while let Some(line) = rx.recv().await {
        let clean = match line {
            CliLine::Stdout(s) => CliLine::Stdout(strip_ansi(&s)),
            CliLine::Stderr(s) => {
                let s = strip_ansi(&s);
                if !s.trim().is_empty() {
                    last_stderr = Some(s.clone());
                }
                CliLine::Stderr(s)
            }
        };
        store.log().push(clean.clone());
        lines.push(clean);
    }
    let refused = |text: String| {
        Some(Failure {
            text,
            cancelled: false,
        })
    };
    let failure = match join.await {
        // satz said why on its own stderr; a status line alone would replace that
        // sentence with a number
        Ok(Ok(status)) if !status.success() => {
            refused(last_stderr.unwrap_or_else(|| format!("exited with {status}")))
        }
        Ok(Ok(_)) => None,
        Ok(Err(SatzError::Cancelled)) => Some(Failure {
            text: "cancelled — the folder is left as satz left it".to_string(),
            cancelled: true,
        }),
        Ok(Err(e)) => refused(e.to_string()),
        Err(e) => refused(format!("the import task failed: {e}")),
    };
    RunEnd { failure, lines }
}

/// Write the settings file, put them in the store and locate satz again. The one
/// saver: the Settings view sends [`AppAction::SaveSettings`] and this writes the file,
/// then locates satz again. An Editor whose program is not found is refused before
/// anything is written — the Settings view shows why under the field — and so is a
/// changed satz path while an estate is open ([`satz_path_refused`]). A file that did not
/// write is a toast and the sentence, so the caller can refuse to go on.
pub async fn save_settings(app: Store<AppStore>, settings: Settings) -> Result<(), String> {
    let open = app.open().read().as_ref().map(|o| o.name.clone());
    let saved = app.settings().read().satz_binary.clone();
    if let Some(why) = satz_path_refused(
        open.as_deref(),
        saved.as_deref(),
        settings.satz_binary.as_deref(),
    ) {
        let message = format!("settings not saved: satz binary: {why}");
        toast(app, ToastKind::Error, message.clone());
        return Err(message);
    }
    if let Err(e) = satz_studio_core::editor::validate(&settings.editor) {
        let message = format!("settings not saved: Editor: {e}");
        toast(app, ToastKind::Error, message.clone());
        return Err(message);
    }
    match settings.save() {
        Ok(()) => {
            app.settings().set(settings);
            toast(app, ToastKind::Info, "Settings saved");
            locate(app).await;
            Ok(())
        }
        Err(e) => {
            let message = format!("settings not saved: {e}");
            toast(app, ToastKind::Error, message.clone());
            Err(message)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An update replaces the binary an open session runs on, so it waits for the estate
    /// to be closed and names it; a check installs nothing and is never refused.
    #[test]
    fn satz_is_not_updated_under_an_open_estate_and_a_check_is_never_refused() {
        assert_eq!(update_refused(None, false), None);
        assert_eq!(update_refused(None, true), None);
        assert_eq!(update_refused(Some("C0example.satz"), true), None);
        assert_eq!(
            update_refused(Some("C0example.satz"), false).as_deref(),
            Some("Close C0example.satz first: an update replaces the satz its session runs on.")
        );
    }

    /// A changed satz path is not saved under an open estate, which the refusal names; an
    /// unchanged one is saved with an estate open, and any path with none open.
    #[test]
    fn a_changed_satz_path_is_not_saved_under_an_open_estate() {
        let old = Path::new("/usr/local/bin/satz");
        let new = Path::new("/opt/satz/bin/satz");
        let open = Some("C0example.satz");
        assert_eq!(satz_path_refused(None, Some(old), Some(new)), None);
        assert_eq!(satz_path_refused(None, None, Some(new)), None);
        assert_eq!(satz_path_refused(open, Some(old), Some(old)), None);
        assert_eq!(satz_path_refused(open, None, None), None);
        let why = "Close C0example.satz first: another satz binary replaces the satz its session runs on.";
        for (saved, draft) in [(Some(old), Some(new)), (None, Some(new)), (Some(old), None)] {
            assert_eq!(
                satz_path_refused(open, saved, draft).as_deref(),
                Some(why),
                "{saved:?} -> {draft:?}"
            );
        }
    }

    /// A run that ends while another estate is open leaves that estate open and holds the
    /// new one ready; with none open the new one is opened; the open one is not reopened.
    #[test]
    fn a_run_that_ends_while_another_estate_is_open_does_not_replace_it() {
        let made = Path::new("/estates/acme/satz/C0example.satz");
        assert_eq!(arrival(None, made), Arrival::Open);
        assert_eq!(
            arrival(
                Some((Path::new("/estates/other/satz/other.satz"), "other.satz")),
                made
            ),
            Arrival::Ready("other.satz".to_string())
        );
        assert_eq!(
            arrival(Some((made, "C0example.satz")), made),
            Arrival::IsOpen
        );
    }

    /// The outcome says what became of the estate after satz wrote it: opened, held ready
    /// beside the estate that stays open, or made and not opened — which is a failure
    /// carrying the reason, never "created".
    #[test]
    fn the_outcome_says_what_became_of_the_estate_the_run_made() {
        let opened = arrival_outcome("created", "C0example.satz", &Arrived::Opened);
        assert_eq!(
            (opened.ok, opened.text.as_str()),
            (true, "created C0example.satz")
        );

        let ready = arrival_outcome(
            "imported",
            "C0example.satz",
            &Arrived::Ready("other.satz".to_string()),
        );
        assert!(ready.ok);
        assert_eq!(
            ready.text,
            "imported C0example.satz — it is ready to open; other.satz stays open"
        );

        let refused = arrival_outcome(
            "created",
            "C0example.satz",
            &Arrived::NotOpened("an estate is already being opened".to_string()),
        );
        assert!(!refused.ok);
        assert_eq!(
            refused.text,
            "created C0example.satz, and it was not opened: an estate is already being opened"
        );

        let same = arrival_outcome("imported", "C0example.satz", &Arrived::IsOpen);
        assert!(
            same.ok && same.text.contains("the open estate"),
            "{}",
            same.text
        );
    }
}
