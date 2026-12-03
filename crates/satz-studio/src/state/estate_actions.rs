//! The per-estate coroutine: one per open session, owning its `Arc<EstateSession>`.
//! It reloads the model, runs CLI commands with their output streamed into the store,
//! calls tools, hands `apply` and `bootstrap` to the OS terminal, and is the one place
//! the estate is written from: an answer through satz's own writer, a value through
//! the app's, a pack switched through `satz_add_preset` and `satz_remove_preset` — each under
//! the session's write lock, each verified by `satz transpile --check`, each followed by
//! a reload. It also runs `satz review-preset` for the Presets view and places a reviewed
//! pack in the estate's library, the estate checked with it there. A running
//! command streams from a tokio task into a local task, so the loop stays free to take
//! `CancelCommand`; the three git commands that put the estate in a repository run the
//! same way, when the operator asks for them.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use dioxus::prelude::*;
use futures_util::StreamExt;
use satz_studio_core::cst::Cst;
use satz_studio_core::diag::{DiagSource, Diagnostic, Severity};
use satz_studio_core::edit::{
    self, CheckFailure, Checker, CommitError, Committed, Delegated, Edit, EditError, EditSession,
    McpChecker, Rollback,
};
use satz_studio_core::editor;
use satz_studio_core::estate::{EstateDir, HclState};
use satz_studio_core::git::{self, WorkTree};
use satz_studio_core::model::EstateModel;
use satz_studio_core::satz::project;
use satz_studio_core::satz::reports::{
    AddEntryArgs, AddPackArgs, EntryAdded, EntryRemoved, EntrySet, FindingSeverity, InterviewArgs,
    InterviewReport, MergeReport, NoticeRow, PackChange, PackReview, PacksReport,
    PrerequisitesReport, PrerequisitesResult, QuestionsReport, RemoveEntryArgs, RemovePackArgs,
    SetEntryArgs, UpdateAction,
};
use satz_studio_core::satz::review::{self, PlaceError, Placed};
use satz_studio_core::satz::workload::{self, NewSource, Which};
use satz_studio_core::satz::{CliLine, EstateSession, SatzError, ToolOutcome, export};
use satz_studio_core::schema::{ResourceRegistry, SchemaError};
use tokio_util::sync::CancellationToken;

use super::SignIn;
use super::View;
use super::app_actions::try_close_estate;
use super::running::Started;
use super::{
    AppStore, AppStoreStoreExt, CommandOutcome, Door, EstateStore, EstateStoreStoreExt, Exported,
    PackReviewState, ToastKind, strip_ansi, toast, toast_message,
};

pub enum EstateAction {
    /// questions, parse, params, schema, model — after every write and on demand
    Reload,
    /// `satz --config <dir> <args…>`, streamed into the log; a reporting command's
    /// file goes into the log after it, whole
    RunCommand(Vec<String>),
    /// the command a pack's notice names — `satz adopt <estate> --execute --import`, which
    /// puts the live ids into the estate file and binds the notice's param itself —
    /// streamed into the log inside the delegated-write discipline, and the estate read
    /// again when it ends
    RunNoticeCommand(Vec<String>),
    CancelCommand,
    /// `satz questions <estate> --format <format> --out <out>`, run like any other
    /// command: the decisions sheet or the workbook at the path the operator chose,
    /// opened once satz has written it
    Export {
        format: String,
        out: PathBuf,
    },
    /// `apply` or `bootstrap`: a one-shot script, opened in the OS terminal
    OpenInTerminal(Vec<String>),
    /// one answer through satz's own writer, `satz_interview {answers: {subject:
    /// value}}`; for a `oneof` the value is the chosen option's param name
    Answer {
        subject: String,
        value: serde_json::Value,
    },
    /// `satz_interview {accept_defaults: true}`: every default the report offers
    AcceptDefaults,
    /// `satz_update_prerequisites {report_only: false}`: the roles and APIs the
    /// estate's own resource types oblige it to declare, written into the file by
    /// satz's writer under the same discipline as an answer
    WritePrerequisites,
    /// the app's own writer: the edit applied in memory, checked as a temp file
    /// beside the real one, renamed over it
    CommitEdit(Edit),
    /// `satz_add_preset`: the pack's gate bound true and its line made active where the
    /// pack graph places it, by satz's own writer — the map's line as much as any other
    AddPack(AddPackArgs),
    /// `satz_remove_preset`: the pack's gate bound false, its line left as it is
    RemovePack(RemovePackArgs),
    /// one entry of a list a pack declares with `entries` — a delegation, a delegated
    /// resource, a subnet — added, changed or removed by satz's own writer (ADR 0040)
    Entry(EntryOp),
    /// `satz_merge_presets`: the line for a pack the library gained
    MergePresets,
    /// `satz --config <dir> review-preset <pack> [--against <estate>]`: the pack judged
    /// against the library's bar, its messages into the drawer at their lines
    ReviewPack {
        pack: PathBuf,
        against: bool,
    },
    /// the reviewed bytes into the estate's `presets_dir` as `<stem>.local.satz`, the
    /// estate checked with it there, then the placed file reviewed where it now stands
    PlacePrivate,
    /// the review closed: its card and its messages leave the window
    CloseReview,
    /// a workload-pack command on the estate's `packs_dir`: `satz packs`, `get-pack`,
    /// `update-pack`, `detach-pack` or `publish-pack`, then the list read again from the
    /// same source
    Packs(PackOp),
    /// a new pack of the repository's own: `packs_dir/<id>.satz` written and formatted
    /// by `satz fmt`, and the file opened in the Editor setting's command; its `use` line
    /// is the estate author's to write
    NewPack(String),
    /// a command on the estate's pack sources: `satz pack-source list`, `add` or
    /// `remove`, the last two followed by the list read again
    PackSources(SourceOp),
    /// `satz_whoami`, online: who is signed in, what the estate runs as, and whether
    /// that works — asked by the Apply destination, never unasked
    CheckSignIn,
    /// `satz_update_prerequisites {report_only: true}`: what a workload estate's resource
    /// types need from the organization's team — asked by the Overview's "Needed roles"
    ReadNeeded,
    /// `satz scan <estate> --format json`: Checkov over the HCL code the last transpile
    /// wrote, each failed check with the Satz line that declared its resource — asked by
    /// the Security destination, never unasked
    Scan,
    /// `git init -b main`, `git add -A` and one commit in the estate directory, streamed
    /// into the log: the repository `satz merge-presets` needs for its undo
    InitRepository,
    /// leave the estate: the window has nowhere to stand without one, so it goes back to
    /// the Start screen as it stands
    Close,
    /// leave it to open another: the Start screen again, with the Open door showing, so
    /// the estates it has found are the first thing there
    Switch,
}

/// What a list's table asks of satz's entry writers.
#[derive(Debug, Clone, PartialEq)]
pub enum EntryOp {
    /// `satz_add_entry`
    Add(AddEntryArgs),
    /// `satz_set_entry`: the fields that changed, the ones unset, and a new key once the
    /// operator unlocked it
    Set(SetEntryArgs),
    /// `satz_remove_entry`
    Remove(RemoveEntryArgs),
}

/// What the Packs view asks of the pack sources. Each writes `config.toml` through satz,
/// or reads it; none writes a pack.
#[derive(Debug, Clone, PartialEq)]
pub enum SourceOp {
    /// `satz pack-source list`
    List,
    /// `satz pack-source add …`
    Add(NewSource),
    /// `satz pack-source remove <name>`
    Remove(String),
}

/// What the Packs view asks of the workload packs.
#[derive(Debug, Clone, PartialEq)]
pub enum PackOp {
    /// `satz packs --local`: the packs of `packs_dir` alone, no source read
    ListLocal,
    /// `satz packs --source <name>`: the source a fetch reads too
    List(String),
    /// `satz get-pack <id>|--all --source <name>`, from the listed source
    Get(Which),
    /// `satz update-pack <id>|--all [--source <from>] [--take-upstream]`: each pack from
    /// its recorded source — only the ones fetched from `from`, where it names one, and
    /// that source is listed after it
    Update {
        which: Which,
        from: Option<String>,
        take_upstream: bool,
    },
    /// `satz detach-pack <id>`
    Detach(String),
    /// `satz publish-pack <id> --source <source> --estate <the open estate> [--force]`:
    /// one of the repository's own packs copied into a folder source and recorded as
    /// fetched from it
    Publish {
        id: String,
        source: String,
        force: bool,
    },
}

impl SourceOp {
    /// What the command does while it runs, as the refusal to close the estate says it
    /// ([`super::close_refusal`]).
    pub fn in_flight(&self) -> &'static str {
        match self {
            SourceOp::List => "the pack sources are being listed",
            SourceOp::Add(_) => "a pack source is being added",
            SourceOp::Remove(_) => "a pack source is being removed",
        }
    }
}

impl PackOp {
    /// What the command does while it runs, as the refusal to close the estate says it
    /// ([`super::close_refusal`]).
    pub fn in_flight(&self) -> &'static str {
        match self {
            PackOp::ListLocal | PackOp::List(_) => "the packs are being listed",
            PackOp::Get(_) => "a pack is being fetched",
            PackOp::Update { .. } => "a pack is being updated",
            PackOp::Detach(_) => "a pack is being detached",
            PackOp::Publish { .. } => "a pack is being published",
        }
    }
}

pub async fn estate_coroutine(
    mut rx: UnboundedReceiver<EstateAction>,
    session: Arc<EstateSession>,
    app: Store<AppStore>,
) {
    app.estate().set(EstateStore::default());
    reload(&session, app).await;
    read_export_formats(&session, app).await;
    let mut running = RunningCommand::default();
    while let Some(action) = rx.next().await {
        let mut started = Started::new(app, &action);
        dispatch(action, &session, app, &mut running, &mut started).await;
        // an action that ran inline has ended here, however it ended; one that runs in a
        // task of its own took its key and clears it when the task ends
        started.end();
    }
}

/// One action of the estate coroutine. `started` is the key of the control that started
/// it, cleared by the caller once this returns — unless a task that outlives this call
/// took it.
async fn dispatch(
    action: EstateAction,
    session: &Arc<EstateSession>,
    app: Store<AppStore>,
    running: &mut RunningCommand,
    started: &mut Started,
) {
    match action {
        EstateAction::Reload => reload(session, app).await,
        EstateAction::RunCommand(args) => {
            running.started(run_command(session, app, args, After::Nothing, started))
        }
        EstateAction::RunNoticeCommand(args) => {
            running.started(notice_command(session, app, args, started))
        }
        EstateAction::CancelCommand => running.cancel(),
        EstateAction::Export { format, out } => {
            let Some(open) = app.open().cloned() else {
                toast(app, ToastKind::Error, "no estate is open to export");
                return;
            };
            let args = export::args(&open.name, &format, &out);
            running.started(run_command(
                session,
                app,
                args,
                After::Open(Exported { format, path: out }),
                started,
            ));
        }
        EstateAction::OpenInTerminal(args) => open_in_terminal(session, app, &args),
        EstateAction::Answer { subject, value } => {
            let args = InterviewArgs {
                answers: BTreeMap::from([(subject, value)]),
                ..Default::default()
            };
            interview(session, app, args).await;
        }
        EstateAction::AcceptDefaults => {
            let args = InterviewArgs {
                accept_defaults: true,
                ..Default::default()
            };
            interview(session, app, args).await;
        }
        EstateAction::WritePrerequisites => write_prerequisites(session, app).await,
        EstateAction::CommitEdit(edit) => commit_edit(session, app, edit).await,
        EstateAction::AddPack(args) => switch_pack(session, app, "satz_add_preset", &args).await,
        EstateAction::RemovePack(args) => {
            switch_pack(session, app, "satz_remove_preset", &args).await
        }
        EstateAction::Entry(op) => write_entry(session, app, op).await,
        EstateAction::MergePresets => {
            {
                let _lock = session.write_lock().await;
                merge_presets(session, app).await;
            }
            reload(session, app).await;
        }
        EstateAction::ReviewPack { pack, against } => {
            if app.estate().reviewing().cloned().is_some() {
                toast(app, ToastKind::Info, "a review is already running");
                return;
            }
            app.estate()
                .reviewing()
                .set(Some("a pack is being reviewed"));
            let session = Arc::clone(session);
            let started = started.take();
            spawn(async move {
                review_pack(&session, app, pack, against).await;
                app.estate().reviewing().set(None);
                started.end();
            });
        }
        EstateAction::PlacePrivate => {
            if app.estate().reviewing().cloned().is_some() {
                toast(app, ToastKind::Info, "a review is already running");
                return;
            }
            app.estate()
                .reviewing()
                .set(Some("a pack is being placed in the preset library"));
            place_private(session, app).await;
            app.estate().reviewing().set(None);
        }
        EstateAction::CloseReview => app.estate().review().set(None),
        EstateAction::Packs(op) => {
            if app.estate().packs_busy().cloned().is_some() {
                toast(app, ToastKind::Info, "a pack command is already running");
                return;
            }
            app.estate().packs_busy().set(Some(op.in_flight()));
            let wrote = workload_packs(session, app, op).await;
            app.estate().packs_busy().set(None);
            // a pack the estate uses may read differently now
            if wrote {
                reload(session, app).await;
            }
        }
        EstateAction::NewPack(id) => {
            if app.estate().packs_busy().cloned().is_some() {
                toast(app, ToastKind::Info, "a pack command is already running");
                return;
            }
            app.estate()
                .packs_busy()
                .set(Some("a pack is being created"));
            new_pack(session, app, &id).await;
            list_local(session, app).await;
            app.estate().packs_busy().set(None);
        }
        EstateAction::PackSources(op) => {
            if app.estate().packs_busy().cloned().is_some() {
                toast(app, ToastKind::Info, "a pack command is already running");
                return;
            }
            app.estate().packs_busy().set(Some(op.in_flight()));
            pack_sources(session, app, op).await;
            app.estate().packs_busy().set(None);
        }
        EstateAction::CheckSignIn => {
            if app.estate().sign_in().cloned() == Some(SignIn::Checking) {
                return;
            }
            app.estate().sign_in().set(Some(SignIn::Checking));
            let session = Arc::clone(session);
            spawn(async move {
                let found = check_sign_in(&session).await;
                app.estate().sign_in().set(Some(found));
            });
        }
        EstateAction::ReadNeeded => {
            app.estate().needed().set(None);
            let session = Arc::clone(session);
            spawn(async move {
                let read = read_needed(&session).await;
                app.estate().needed().set(Some(read));
            });
        }
        EstateAction::Scan => {
            if app.estate().scanning().cloned() {
                return;
            }
            app.estate().scanning().set(true);
            let session = Arc::clone(session);
            spawn(async move {
                let scanned = satz_studio_core::satz::scan::scan(&session.cli, &session.main)
                    .await
                    .map_err(|e| e.to_string());
                app.estate().scan().set(Some(scanned));
                app.estate().scanning().set(false);
            });
        }
        EstateAction::InitRepository => running.started(init_repository(session, app, started)),
        // refused while a command runs: closing would kill it with no check and no
        // restore, and Cancel is the way to stop it
        EstateAction::Close => {
            if let Err(why) = try_close_estate(app) {
                toast(app, ToastKind::Info, why);
            }
        }
        EstateAction::Switch => match try_close_estate(app) {
            Ok(()) => app.door().set(Door::Open),
            Err(why) => toast(app, ToastKind::Info, why),
        },
    }
}

/// The cancel token of the command the estate's log is running, which Cancel reaches.
/// A start that was refused — a command already running, a directory that could not be
/// made — hands back no token and leaves the running command's in place, so the command
/// that is running stays cancellable.
#[derive(Debug, Default)]
struct RunningCommand(Option<CancellationToken>);

impl RunningCommand {
    fn started(&mut self, token: Option<CancellationToken>) {
        if let Some(token) = token {
            self.0 = Some(token);
        }
    }

    fn cancel(&mut self) {
        if let Some(token) = self.0.take() {
            token.cancel();
        }
    }
}

/// What a write hands the reload that follows it.
#[derive(Debug, Default)]
struct Carried {
    /// what the check of the write said — the messages of a check that passed, or the
    /// refusal's own — which the reload keeps instead of running the check again
    checked: Vec<Diagnostic>,
    /// a call that did not land — satz refused, the call ended without a result, or the
    /// write could not start — in the drawer beside what the reload's check says of the
    /// file it left as it was
    refused: Option<Diagnostic>,
    /// the write is on disk and its check passed
    landed: bool,
}

impl Carried {
    fn checked(checked: Vec<Diagnostic>) -> Carried {
        Carried {
            checked,
            refused: None,
            landed: false,
        }
    }
}

/// A delegated write: satz's own writer works on the real file, so the bytes are
/// recorded first and [`edit::Snapshot::delegate`] runs the call around them — a call that
/// landed is checked on the real path and restored when the check refuses; a refusal, or
/// a call that returned nothing, is compared with the record and restored when satz had
/// changed the file. A call that did not land is satz's own sentence, followed by what
/// became of the file when satz had changed it, in a toast and in the drawer. `landed`
/// reads the outcome of a call that landed and says what the toast says — `Err` for an
/// outcome the app could not type, which is a toast in the error color over a write that
/// is already on disk.
async fn delegated_write<F>(
    session: &Arc<EstateSession>,
    app: Store<AppStore>,
    name: &str,
    args: serde_json::Map<String, serde_json::Value>,
    landed: F,
) -> Carried
where
    F: FnOnce(&ToolOutcome) -> Result<String, String>,
{
    delegated(
        session,
        app,
        DiagSource::Tool(name.to_string()),
        session.tool(name, args),
        landed,
    )
    .await
}

/// The delegated write around any call that writes the main file and answers as a tool
/// does — a tool over the session, or a satz command through the CLI
/// ([`streamed_command`]). `source` names the call in the drawer
/// and in the message of a call that did not land. The lock, the record and the check are
/// [`edit::delegated_write`], the one implementation the e2e tests drive too. A write that
/// could not start — the file could not be recorded, and nothing ran — is carried as a
/// refusal, so no caller reads it as a write that landed.
async fn delegated<C, F>(
    session: &Arc<EstateSession>,
    app: Store<AppStore>,
    source: DiagSource,
    call: C,
    landed: F,
) -> Carried
where
    C: Future<Output = Result<ToolOutcome, SatzError>>,
    F: FnOnce(&ToolOutcome) -> Result<String, String>,
{
    let name = match &source {
        DiagSource::Tool(n) | DiagSource::Command(n) => n.clone(),
        other => format!("{other:?}"),
    };
    // the estate is not closed while the write is in flight (`close_refusal`)
    app.estate().writing().set(Some(name.clone()));
    let written = edit::delegated_write(session, call).await;
    app.estate().writing().set(None);
    match written {
        Err(e) => {
            let text = e.to_string();
            toast_message(app, ToastKind::Error, text.clone());
            Carried {
                refused: Some(Diagnostic::error(text, source)),
                ..Carried::default()
            }
        }
        Ok(Delegated::Landed { outcome, committed }) => {
            match landed(&outcome) {
                Ok(text) => toast(app, ToastKind::Info, text),
                Err(e) => toast(app, ToastKind::Error, e),
            }
            Carried {
                landed: true,
                ..Carried::checked(carried_findings(&committed))
            }
        }
        Ok(Delegated::RolledBack { error, .. }) => Carried::checked(rolled_back(app, error)),
        Ok(Delegated::NotLanded(not_landed)) => {
            let text = not_landed.message(&name);
            toast_message(app, ToastKind::Error, text.clone());
            Carried {
                refused: Some(Diagnostic::error(text, source)),
                ..Carried::default()
            }
        }
    }
}

/// One answer, or every default: `satz_interview` on the real file.
///
/// An answer that switches a pack on opens that pack's notices — the command that pack
/// asks to be run — and satz returns each one once, in the report of the call that opened
/// it. They are held in the store from here; the reload is what takes them away again,
/// when the estate binds their param.
async fn interview(session: &Arc<EstateSession>, app: Store<AppStore>, args: InterviewArgs) {
    let Some(args) = serde_json::to_value(&args)
        .ok()
        .and_then(|v| v.as_object().cloned())
    else {
        toast(
            app,
            ToastKind::Error,
            "satz_interview: the arguments did not serialize to an object",
        );
        return;
    };
    let carried = delegated_write(session, app, "satz_interview", args, |outcome| {
        let report = outcome
            .typed::<InterviewReport>("satz_interview")
            .map_err(|e| format!("satz_interview: {e}"))?;
        let written = report.written;
        let opened = report.notices.len();
        queue_notices(app, &report.notices);
        app.estate().interview().set(Some(report));
        Ok(match (written, opened) {
            (1, 0) => "1 answer written".to_string(),
            (n, 0) => format!("{n} answers written"),
            (1, 1) => "1 answer written · 1 notice opened".to_string(),
            (n, o) => format!("{n} answers written · {o} notices opened"),
        })
    })
    .await;
    reload_with(session, app, carried).await;
}

/// One pack switched on or off by satz's own pack logic: `satz_add_preset` or
/// `satz_remove_preset` on the real file, under the delegated-write discipline. satz binds
/// the gate, writes or uncomments the line, transpiles the estate and restores it when the
/// transpile refuses; a switch satz refuses — a pack it needs is off, a pack that needs it
/// is on, a line not gated on its gate — wrote nothing and names why. A switch that
/// turns a pack on can open its notices, which the window raises as an answer's do.
async fn switch_pack<A: serde::Serialize>(
    session: &Arc<EstateSession>,
    app: Store<AppStore>,
    tool: &'static str,
    args: &A,
) {
    let Some(args) = serde_json::to_value(args)
        .ok()
        .and_then(|v| v.as_object().cloned())
    else {
        toast(
            app,
            ToastKind::Error,
            format!("{tool}: the arguments did not serialize to an object"),
        );
        return;
    };
    let carried = delegated_write(session, app, tool, args, |outcome| {
        let change = outcome
            .typed::<PackChange>(tool)
            .map_err(|e| format!("{tool}: {e}"))?;
        queue_notices(app, &change.notices);
        Ok(switched(&change))
    })
    .await;
    reload_with(session, app, carried).await;
}

/// One entry of a list a pack declares added, changed or removed by satz's own writer —
/// `satz_add_entry`, `satz_set_entry` or `satz_remove_entry` on the real file, under the
/// delegated-write discipline. satz checks the entry against the declaration, writes it
/// into the params, transpiles the estate and restores it when the transpile refuses; an
/// entry satz refuses wrote nothing and names why. What satz said is
/// `EstateStore::entry_change`, which the form that asked reads: it closes on a write and
/// shows a refusal as satz said it.
async fn write_entry(session: &Arc<EstateSession>, app: Store<AppStore>, op: EntryOp) {
    let (tool, args) = match &op {
        EntryOp::Add(a) => ("satz_add_entry", serde_json::to_value(a)),
        EntryOp::Set(a) => ("satz_set_entry", serde_json::to_value(a)),
        EntryOp::Remove(a) => ("satz_remove_entry", serde_json::to_value(a)),
    };
    let Some(args) = args.ok().and_then(|v| v.as_object().cloned()) else {
        let said = format!("{tool}: the arguments did not serialize to an object");
        toast(app, ToastKind::Error, said.clone());
        app.estate().entry_change().set(Some(Err(said)));
        return;
    };
    let carried = delegated_write(session, app, tool, args, |outcome| {
        match &op {
            EntryOp::Add(_) => outcome
                .typed::<EntryAdded>(tool)
                .map(|a| format!("{} added to {}", a.key, a.list)),
            EntryOp::Set(_) => outcome
                .typed::<EntrySet>(tool)
                .map(|s| match &s.previous_key {
                    Some(was) => format!("{was} of {} is now {}", s.list, s.key),
                    None => format!("{} of {} changed", s.key, s.list),
                }),
            EntryOp::Remove(_) => outcome
                .typed::<EntryRemoved>(tool)
                .map(|r| format!("{} removed from {}", r.key, r.list)),
        }
        .map_err(|e| format!("{tool}: {e}"))
    })
    .await;
    app.estate().entry_change().set(Some(entry_said(&carried)));
    reload_with(session, app, carried).await;
}

/// What a form that asked for an entry write is told: `Ok` once the write is on disk;
/// satz's refusal as it said it; a check that refused the file and put it back.
fn entry_said(carried: &Carried) -> Result<(), String> {
    if carried.landed {
        return Ok(());
    }
    Err(match &carried.refused {
        Some(d) => d.message.clone(),
        None => "not written — satz refused the estate with the change, and it is back as it was; the drawer says why".to_string(),
    })
}

/// What the toast says after a switch landed: the packs it switched, or what satz left
/// as it was when it switched nothing.
pub fn switched(change: &PackChange) -> String {
    let verb = if change.action == "remove" {
        "off"
    } else {
        "on"
    };
    let mut text = match change.switched.as_slice() {
        [] => change
            .left
            .first()
            .cloned()
            .unwrap_or_else(|| "nothing switched".to_string()),
        [one] => format!("{one} {verb}"),
        many => format!("{} packs {verb}", many.len()),
    };
    match change.opened.len() {
        0 => {}
        1 => text.push_str(" · 1 question opened"),
        n => text.push_str(&format!(" · {n} questions opened")),
    }
    match change.notices.len() {
        0 => {}
        1 => text.push_str(" · 1 notice opened"),
        n => text.push_str(&format!(" · {n} notices opened")),
    }
    text
}

/// The notices the window holds after a write: the ones it held, plus the ones this
/// call opened that it does not hold yet. satz reports a notice once — in the report of
/// the call that opened it — so the window keeps it; what takes it away is the estate
/// binding its param, which every reload asks satz about. A notice satz reports as
/// acknowledged is never held: it is the record of a command that has run.
pub fn queued(current: &[NoticeRow], opened: &[NoticeRow]) -> Vec<NoticeRow> {
    let mut out = current.to_vec();
    for n in opened {
        if !n.acknowledged && !out.iter().any(|held| held.param == n.param) {
            out.push(n.clone());
        }
    }
    out
}

/// [`queued`] into the store, with the dialog raised when a notice the window was not
/// holding has opened.
fn queue_notices(app: Store<AppStore>, opened: &[NoticeRow]) {
    let held = app.estate().notices().cloned();
    let next = queued(&held, opened);
    if next.len() > held.len() {
        app.estate().notices_open().set(true);
    }
    app.estate().notices().set(next);
}

/// The writing half of `update-prerequisites`: satz works out which roles the estate
/// account lacks and which APIs a project its resources' calls are billed to
/// does not enable, and writes both into the estate. It is offline and it is satz's own writer, so it goes through
/// the same discipline as an answer — the write lock, the snapshot, the check on the
/// real path — rather than a command that rewrites the file under the window.
async fn write_prerequisites(session: &Arc<EstateSession>, app: Store<AppStore>) {
    let args =
        serde_json::Map::from_iter([("report_only".to_string(), serde_json::Value::Bool(false))]);
    let carried = delegated_write(session, app, "satz_update_prerequisites", args, |outcome| {
        let result = outcome
            .typed::<PrerequisitesResult>("satz_update_prerequisites")
            .map_err(|e| format!("satz_update_prerequisites: {e}"))?;
        Ok(match result.written.len() {
            0 => "nothing was missing".to_string(),
            1 => "1 prerequisite written".to_string(),
            n => format!("{n} prerequisites written"),
        })
    })
    .await;
    reload_with(session, app, carried).await;
}

/// The app's writer: open, apply in memory, commit through the temp file and the
/// check. An edit the document layer refuses wrote nothing; a commit the check
/// refuses leaves the file as it was and its messages in the drawer.
async fn commit_edit(session: &Arc<EstateSession>, app: Store<AppStore>, edit: Edit) {
    // the estate is not closed while the write is in flight (`close_refusal`)
    app.estate().writing().set(Some("the edit".to_string()));
    let carried = write_edit(session, app, edit).await;
    app.estate().writing().set(None);
    if let Some(carried) = carried {
        reload_with(session, app, carried).await;
    }
}

/// The write of [`commit_edit`], under the write lock: what the reload after it carries,
/// or `None` for an edit that wrote nothing and changes nothing the views read.
async fn write_edit(
    session: &Arc<EstateSession>,
    app: Store<AppStore>,
    edit: Edit,
) -> Option<Carried> {
    let carried = {
        let _lock = session.write_lock().await;
        let main = session.main.clone();
        // The text the views rendered: the edit's node ids are indices into its tree, so
        // the edit lands only on a file that still holds exactly that text.
        let seen = app.estate().cst().read().clone();
        let proposed = tokio::task::spawn_blocking(move || {
            match &seen {
                Some(cst) => EditSession::open_as_seen(&main, cst.text()),
                None => EditSession::open(&main),
            }?
            .apply(&[edit])
        })
        .await;
        let proposed = match proposed {
            Ok(Ok(p)) => p,
            Ok(Err(e @ EditError::ChangedSinceRead(_))) => {
                toast(
                    app,
                    ToastKind::Error,
                    format!("not written: {e}. It is read again: make the edit once more."),
                );
                return Some(Carried::default());
            }
            Ok(Err(e)) => {
                toast(app, ToastKind::Error, format!("not written: {e}"));
                return None;
            }
            Err(e) => {
                toast(
                    app,
                    ToastKind::Error,
                    format!("not written: the edit task failed: {e}"),
                );
                return None;
            }
        };
        let checker = McpChecker {
            session: Arc::clone(session),
        };
        match proposed.commit(&checker).await {
            Ok(committed) => {
                let name = committed
                    .path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                toast(app, ToastKind::Info, format!("{name} written"));
                carried_findings(&committed)
            }
            Err(e) => rolled_back(app, e),
        }
    };
    Some(Carried::checked(carried))
}

/// The messages of a check that passed, to carry through the reload: a
/// warning the transpile raised — a required argument the provider wants, a pack the
/// estate asks for and does not use — belongs in the drawer at its line, beside the
/// write that landed.
fn carried_findings(committed: &Committed) -> Vec<Diagnostic> {
    let base = committed
        .path
        .parent()
        .unwrap_or(Path::new("."))
        .to_path_buf();
    committed
        .summary
        .findings
        .iter()
        .map(|f| Diagnostic::from_finding(&base, f, DiagSource::Check))
        .collect()
}

/// A commit that did not land, as a toast, and the messages to carry through the
/// reload: a check refusal names its first line and keeps every message; a file
/// that changed under the edit says so and is reloaded, nothing kept.
fn rolled_back(app: Store<AppStore>, e: CommitError) -> Vec<Diagnostic> {
    match e {
        CommitError::Rollback(Rollback::Check(diags)) => {
            let first = diags
                .iter()
                .find(|d| d.severity == Severity::Error)
                .or(diags.first());
            let text = match first {
                Some(d) => match d.line {
                    Some(line) => format!(
                        "not written — line {line}: {}",
                        d.message.lines().next().unwrap_or_default()
                    ),
                    None => format!(
                        "not written — {}",
                        d.message.lines().next().unwrap_or_default()
                    ),
                },
                None => "not written — satz refused the file".to_string(),
            };
            toast_message(app, ToastKind::Error, text);
            diags
        }
        CommitError::Rollback(Rollback::ChangedOnDisk) => {
            toast(app, ToastKind::Error, "changed on disk — reloaded");
            Vec::new()
        }
        e => {
            toast(app, ToastKind::Error, format!("not written: {e}"));
            Vec::new()
        }
    }
}

/// Where a reporting command writes when the app names the file. satz's ADR 0021 gives
/// every reporting command one `--format` and one `--out` and leaves the console empty,
/// so the app names a file of its own, reads it into the log and removes it. A file the
/// user named is theirs: it stays, and satz's own `wrote …` line names it in the log.
pub fn reports_dir() -> PathBuf {
    std::env::temp_dir().join("satz-studio-reports")
}

/// The file of [`reports_dir`] a run is about to write, from its arguments.
fn app_report(args: &[String]) -> Option<PathBuf> {
    let out = args
        .iter()
        .position(|a| a == "--out")
        .and_then(|i| args.get(i + 1))?;
    let path = PathBuf::from(out);
    path.starts_with(reports_dir()).then_some(path)
}

/// The report a run wrote into [`reports_dir`]: its text, and the file gone. A command
/// that exited zero and wrote nothing is a failure, not an empty report.
fn take_report(path: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("reading the report at {}: {e}", path.display()))?;
    std::fs::remove_file(path)
        .map_err(|e| format!("removing the report at {}: {e}", path.display()))?;
    Ok(text)
}

/// The command line as the log header shows it.
pub fn command_line(dir: &Path, args: &[String]) -> String {
    let mut parts = vec![
        "satz".to_string(),
        "--config".to_string(),
        quote(&dir.display().to_string()),
    ];
    parts.extend(args.iter().map(|a| quote(a)));
    parts.join(" ")
}

/// Quote one shell word when it needs it: a word of anything but letters, digits and
/// `-_./=:,@+`, an empty one, and one that starts with `=`, which zsh expands to a
/// command's path.
pub fn quote(word: &str) -> String {
    if !word.is_empty()
        && !word.starts_with('=')
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./=:,@+".contains(c))
    {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

/// What follows a run: nothing, or the document an export wrote checked and opened.
#[derive(Debug, Clone, PartialEq, Eq)]
enum After {
    Nothing,
    Open(Exported),
}

/// The formats `satz questions` offers, read from the installed satz's help once per
/// session for the export cards. A help the app cannot read is a toast and the reason
/// the cards show, never an empty picker.
async fn read_export_formats(session: &Arc<EstateSession>, app: Store<AppStore>) {
    let formats = export::formats(&session.cli)
        .await
        .map_err(|e| e.to_string());
    if let Err(e) = &formats {
        toast(app, ToastKind::Error, format!("the export formats: {e}"));
    }
    app.estate().export_formats().set(Some(formats));
}

/// An export that exited zero: the file is checked — there and not empty — then
/// remembered for "Export again" and opened in the application the system gives its
/// type. A file that is not there is the run's failure; one that does not open is a
/// toast over a file that is written.
fn opened(app: Store<AppStore>, exported: Exported) -> Result<(), String> {
    export::written(&exported.path)?;
    let path = exported.path.clone();
    app.estate().last_export().set(Some(exported));
    match open::that(&path) {
        Ok(()) => toast(app, ToastKind::Info, format!("{} written", path.display())),
        Err(e) => toast(
            app,
            ToastKind::Error,
            format!("{} written, but it did not open: {e}", path.display()),
        ),
    }
    Ok(())
}

fn run_command(
    session: &Arc<EstateSession>,
    app: Store<AppStore>,
    args: Vec<String>,
    after: After,
    started: &mut Started,
) -> Option<CancellationToken> {
    if app.estate().running().cloned() {
        toast(app, ToastKind::Info, "a command is already running");
        return None;
    }
    let report = app_report(&args);
    if let Some(dir) = report.as_deref().and_then(Path::parent)
        && let Err(e) = std::fs::create_dir_all(dir)
    {
        toast(app, ToastKind::Error, format!("{}: {e}", dir.display()));
        return None;
    }
    let token = CancellationToken::new();
    let (tx, mut lines) = tokio::sync::mpsc::channel::<CliLine>(256);
    let cli = session.cli.clone();
    let argv = args.clone();
    let child = token.clone();
    let join = tokio::spawn(async move { cli.run(&argv, tx, child).await });

    let estate = app.estate();
    estate
        .last_command()
        .set(Some(command_line(&session.dir.dir, &args)));
    estate.command_log().clear();
    estate.outcome().set(None);
    estate.running().set(true);
    let started = started.take();
    spawn(async move {
        while let Some(line) = lines.recv().await {
            let clean = match line {
                CliLine::Stdout(s) => CliLine::Stdout(strip_ansi(&s)),
                CliLine::Stderr(s) => CliLine::Stderr(strip_ansi(&s)),
            };
            estate.command_log().push(clean);
        }
        let mut outcome = match join.await {
            Ok(Ok(status)) => CommandOutcome {
                ok: status.success(),
                text: format!("exited with {status}"),
            },
            Ok(Err(e)) => CommandOutcome {
                ok: false,
                text: e.to_string(),
            },
            Err(e) => CommandOutcome {
                ok: false,
                text: format!("the command task failed: {e}"),
            },
        };
        if outcome.ok
            && let Some(path) = report
        {
            match take_report(&path) {
                Ok(text) => {
                    for line in text.lines() {
                        estate.command_log().push(CliLine::Stdout(line.to_string()));
                    }
                }
                Err(e) => outcome = CommandOutcome { ok: false, text: e },
            }
        }
        if outcome.ok
            && let After::Open(exported) = &after
            && let Err(e) = opened(app, exported.clone())
        {
            outcome = CommandOutcome { ok: false, text: e };
        }
        if !outcome.ok {
            toast(app, ToastKind::Error, outcome.text.clone());
        }
        estate.outcome().set(Some(outcome));
        estate.running().set(false);
        started.end();
    });
    Some(token)
}

/// The command a pack's notice names, run in the app: `satz adopt <estate> --execute
/// --import`, which writes the verified `"import-id"`s into the estate and binds the
/// notice's param. It is satz's own writer on the estate file, so it runs through the
/// session's `SatzCli` as the call of
/// [`edit::delegated_write`]: the write lock, the record of the main file, the check on the
/// real path once satz exited zero, the recorded bytes back when the check refuses or when
/// satz exited non-zero having changed the file — with its lines streamed into the estate's
/// log as a command's are, and the reload after it. Cancel kills the child, and the record
/// decides what stands. The record is of the main file: an `"import-id"` satz wrote into a
/// `.local.satz` fork in the library, and what `--import` put into the Terraform state,
/// stay where satz put them.
fn notice_command(
    session: &Arc<EstateSession>,
    app: Store<AppStore>,
    args: Vec<String>,
    started: &mut Started,
) -> Option<CancellationToken> {
    if app.estate().running().cloned() {
        toast(app, ToastKind::Info, "a command is already running");
        return None;
    }
    let token = CancellationToken::new();
    let estate = app.estate();
    estate
        .last_command()
        .set(Some(command_line(&session.dir.dir, &args)));
    estate.command_log().clear();
    estate.outcome().set(None);
    estate.running().set(true);
    let session = Arc::clone(session);
    let child = token.clone();
    let started = started.take();
    spawn(async move {
        let command = format!(
            "satz {}",
            args.first().map(String::as_str).unwrap_or_default()
        );
        let call = streamed_command(&session, app, &command, &args, child);
        let carried = delegated(
            &session,
            app,
            DiagSource::Command(command.clone()),
            call,
            |outcome| Ok(last_line(&outcome.text, &command)),
        )
        .await;
        estate
            .outcome()
            .set(Some(delegated_outcome(&carried, &command)));
        estate.running().set(false);
        reload_with(&session, app, carried).await;
        started.end();
    });
    Some(token)
}

/// `satz --config <dir> <args…>` streamed into the estate's log line by line, as the call
/// of a delegated write: the child and the forwarding run together, so the log fills while
/// the command runs, and the exit status with what satz printed becomes the
/// [`ToolOutcome`] the record judges ([`project::outcome`]). A cancelled child is the
/// call's error, and the record puts back what it had changed.
async fn streamed_command(
    session: &Arc<EstateSession>,
    app: Store<AppStore>,
    command: &str,
    args: &[String],
    cancel: CancellationToken,
) -> Result<ToolOutcome, SatzError> {
    let (tx, mut lines) = tokio::sync::mpsc::channel::<CliLine>(256);
    let run = session.cli.run(args, tx, cancel);
    let forward = async {
        let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
        while let Some(line) = lines.recv().await {
            let clean = match line {
                CliLine::Stdout(s) => {
                    let s = strip_ansi(&s);
                    stdout.push(s.clone());
                    CliLine::Stdout(s)
                }
                CliLine::Stderr(s) => {
                    let s = strip_ansi(&s);
                    stderr.push(s.clone());
                    CliLine::Stderr(s)
                }
            };
            app.estate().command_log().push(clean);
        }
        (stdout, stderr)
    };
    let (status, (stdout, stderr)) = tokio::join!(run, forward);
    Ok(project::outcome(
        command,
        status?,
        &stdout.join("\n"),
        &stderr.join("\n"),
    ))
}

/// The toast after a streamed command landed: the last line satz printed — `adopt` ends on
/// what it wrote and what to run next — or that it landed, for one that printed nothing.
fn last_line(text: &str, command: &str) -> String {
    text.lines()
        .rev()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map_or_else(|| format!("{command} landed"), str::to_string)
}

/// The outcome under the log after a delegated write: a call that did not land is its
/// message; a check that refused — an error among the messages carried, since a check that
/// passed carries warnings and infos alone — put the bytes back; otherwise the write landed
/// and the check passed.
fn delegated_outcome(carried: &Carried, command: &str) -> CommandOutcome {
    if let Some(d) = &carried.refused {
        return CommandOutcome {
            ok: false,
            text: d.message.clone(),
        };
    }
    if carried
        .checked
        .iter()
        .any(|d| d.severity == Severity::Error)
    {
        return CommandOutcome {
            ok: false,
            text: format!(
                "{command} wrote the estate and the check refused it; the file is back as it was"
            ),
        };
    }
    CommandOutcome {
        ok: true,
        text: format!("{command} landed and the check passed"),
    }
}

/// The directory satz asks git about before `merge-presets` edits the estate: the estate
/// file's own.
fn estate_file_dir(session: &EstateSession) -> PathBuf {
    session
        .main
        .parent()
        .unwrap_or(Path::new("."))
        .to_path_buf()
}

/// `git <args…>` as the log header shows it.
fn git_line(args: &[String]) -> String {
    std::iter::once("git".to_string())
        .chain(args.iter().map(|a| quote(a)))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The repository `satz merge-presets` needs: `git init -b main`, `git add -A` and one
/// commit naming the estate, run in the estate directory one after the other, streamed
/// into the log, stopping at the first one git refuses. It runs because the operator
/// pressed the Overview's button, and never otherwise.
///
/// Refused before git runs: a directory without a `.gitignore`, because `git add -A`
/// would commit whatever is there — the Terraform state and the provider schema with
/// the estate; an estate file outside the estate directory, which a repository there
/// would not hold; and, once running, a directory git already holds, where a second
/// repository would nest inside the first. The commit takes git's configured identity;
/// the app sets none, and without one git's own refusal is the log and the toast.
fn init_repository(
    session: &Arc<EstateSession>,
    app: Store<AppStore>,
    started: &mut Started,
) -> Option<CancellationToken> {
    if app.estate().running().cloned() {
        toast(app, ToastKind::Info, "a command is already running");
        return None;
    }
    let dir = session.dir.dir.clone();
    if !session.main.starts_with(&dir) {
        toast(
            app,
            ToastKind::Error,
            format!(
                "{} is outside the estate directory {}: a repository there would not hold it",
                session.main.display(),
                dir.display()
            ),
        );
        return None;
    }
    if !dir.join(".gitignore").is_file() {
        toast(
            app,
            ToastKind::Error,
            format!(
                "{}: no .gitignore — `git add -A` would commit the Terraform state and the provider schema with the estate. Write one first; satz init writes one.",
                dir.display()
            ),
        );
        return None;
    }
    let name = session
        .main
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let steps = git::init_steps(&name);
    let asked = estate_file_dir(session);

    let token = CancellationToken::new();
    let estate = app.estate();
    estate.last_command().set(Some(format!(
        "cd {} && {}",
        quote(&dir.display().to_string()),
        steps
            .iter()
            .map(|s| git_line(s))
            .collect::<Vec<_>>()
            .join(" && ")
    )));
    estate.command_log().clear();
    estate.outcome().set(None);
    estate.running().set(true);
    let cancel = token.clone();
    let started = started.take();
    spawn(async move {
        let outcome = match WorkTree::read(&asked).await {
            WorkTree::Inside => CommandOutcome {
                ok: false,
                text: "git already holds this estate in a repository: nothing was run".to_string(),
            },
            WorkTree::NoGit(e) => CommandOutcome { ok: false, text: e },
            WorkTree::Outside(_) => run_steps(&dir, &steps, app, cancel).await,
        };
        if !outcome.ok {
            toast(app, ToastKind::Error, outcome.text.clone());
        }
        estate.outcome().set(Some(outcome));
        estate.work_tree().set(Some(WorkTree::read(&asked).await));
        estate.running().set(false);
        started.end();
    });
    Some(token)
}

/// Each git step in turn, its lines into the log; the first refusal ends the run with
/// git's last line on stderr, which is its reason.
async fn run_steps(
    dir: &Path,
    steps: &[Vec<String>],
    app: Store<AppStore>,
    cancel: CancellationToken,
) -> CommandOutcome {
    for step in steps {
        let line = git_line(step);
        let (tx, mut lines) = tokio::sync::mpsc::channel::<CliLine>(256);
        let join = {
            let (dir, step, cancel) = (dir.to_path_buf(), step.clone(), cancel.clone());
            tokio::spawn(async move { git::run(&dir, &step, tx, cancel).await })
        };
        let mut reason = None;
        while let Some(l) = lines.recv().await {
            if let CliLine::Stderr(s) = &l
                && !s.trim().is_empty()
            {
                reason = Some(s.clone());
            }
            app.estate().command_log().push(l);
        }
        let failed = match join.await {
            Ok(Ok(status)) if status.success() => continue,
            Ok(Ok(status)) => match reason {
                Some(reason) => format!("{line}: {reason}"),
                None => format!("{line} exited with {status}"),
            },
            Ok(Err(e)) => format!("{line}: {e}"),
            Err(e) => format!("{line}: the task failed: {e}"),
        };
        return CommandOutcome {
            ok: false,
            text: failed,
        };
    }
    CommandOutcome {
        ok: true,
        text: "the estate is in a repository of its own, with one commit".to_string(),
    }
}

/// `satz_merge_presets` on the session, into the log: the report typed and written as
/// sentences ([`MergeReport::lines`]), each thing that needs a person an error and each
/// warning of a merge that needs nobody a warning, and the notices it opened queued — a merge that
/// brings a pack in, or a pack that gained one, opens notices of its own, and the same
/// window raises them. A refusal is satz's own text; a report the app cannot type is a
/// failure in the log's outcome and a toast, never the JSON it came as.
async fn merge_presets(session: &Arc<EstateSession>, app: Store<AppStore>) {
    const TOOL: &str = "satz_merge_presets";
    let estate = app.estate();
    estate.last_command().set(Some(TOOL.to_string()));
    estate.command_log().clear();
    estate.outcome().set(None);
    let outcome = match session.tool(TOOL, serde_json::Map::new()).await {
        Ok(o) if o.is_error => {
            for line in o.text.lines() {
                estate.command_log().push(CliLine::Stderr(line.to_string()));
            }
            toast(app, ToastKind::Error, format!("{TOOL}: {}", o.text));
            CommandOutcome {
                ok: false,
                text: format!("{TOOL} refused"),
            }
        }
        Ok(o) => match o.typed::<MergeReport>(TOOL) {
            Ok(report) => {
                for line in report.lines() {
                    estate.command_log().push(CliLine::Stdout(line));
                }
                queue_notices(app, &report.notices);
                let outcome = merge_outcome(&report);
                if !outcome.ok {
                    // each thing that needs a person is an error of its own in the drawer,
                    // in satz's words; the toast counts them
                    let needs = report.needs_you();
                    if needs.is_empty() {
                        toast(app, ToastKind::Error, outcome.text.clone());
                    }
                    for need in needs {
                        toast(app, ToastKind::Error, format!("merge-presets: {need}"));
                    }
                } else {
                    // a warning alone needs nobody now — a file in the presets folder that
                    // is not the library's, say — and is counted as one
                    for warning in report.warnings() {
                        toast(app, ToastKind::Warning, format!("merge-presets: {warning}"));
                    }
                }
                outcome
            }
            Err(e) => {
                toast(app, ToastKind::Error, e.to_string());
                CommandOutcome {
                    ok: false,
                    text: e.to_string(),
                }
            }
        },
        Err(e) => {
            toast(app, ToastKind::Error, format!("{TOOL}: {e}"));
            CommandOutcome {
                ok: false,
                text: e.to_string(),
            }
        }
    };
    estate.outcome().set(Some(outcome));
}

/// The outcome of a merge that returned a report: satz's own verdict. A report with
/// `attention` is what makes `satz merge-presets` exit non-zero, so it is a failed
/// outcome here, as a command that exits non-zero is in `run_command`.
fn merge_outcome(report: &MergeReport) -> CommandOutcome {
    if report.attention {
        let needs = report.needs_you();
        CommandOutcome {
            ok: false,
            text: if needs.is_empty() {
                "merge-presets needs attention and names nothing that does; the log above has its report"
                    .to_string()
            } else {
                format!("merge-presets needs you:\n{}", needs.join("\n"))
            },
        }
    } else {
        CommandOutcome {
            ok: true,
            text: "satz_merge_presets returned".to_string(),
        }
    }
}

/// `satz review-preset` with the estate's config, through the CLI: the MCP tool is confined
/// to the estate's root, and a pack under review usually lives outside it. The review
/// replaces the last one; its messages join the drawer, which opens on a review that has
/// something to say above an info, and the verdict is a toast. A review that failed —
/// satz could not run, or answered in a shape the app does not read — keeps the pack's
/// path and satz's reason in the view.
async fn review_pack(
    session: &Arc<EstateSession>,
    app: Store<AppStore>,
    pack: PathBuf,
    against: bool,
) {
    let estate = against.then_some(session.main.as_path());
    match review::review(&session.cli, &pack, estate).await {
        Ok(reviewed) => {
            toast(app, ToastKind::Info, review_verdict(&reviewed.review));
            if reviewed
                .review
                .findings
                .iter()
                .any(|f| f.severity != FindingSeverity::Info)
            {
                app.drawer_open().set(true);
            }
            app.estate()
                .review()
                .set(Some(PackReviewState::Reviewed(reviewed)));
        }
        Err(e) => {
            let error = e.to_string();
            toast(app, ToastKind::Error, format!("review-preset: {error}"));
            app.estate()
                .review()
                .set(Some(PackReviewState::Failed { pack, error }));
        }
    }
}

/// The toast after a review: satz's verdict and what it counted.
pub fn review_verdict(review: &PackReview) -> String {
    let count = |n: usize, one: &str, many: &str| match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    };
    let errors = review.count(FindingSeverity::Error);
    let warnings = review.count(FindingSeverity::Warning);
    if review.passed() {
        match warnings {
            0 => "the pack clears the bar".to_string(),
            n => format!(
                "the pack clears the bar · {}",
                count(n, "warning", "warnings")
            ),
        }
    } else {
        format!(
            "the pack does not clear the bar yet · {}",
            count(errors, "error", "errors")
        )
    }
}

/// Destination B: the reviewed bytes into the estate's `presets_dir` as
/// `<stem>.local.satz`, under the write lock and checked by `satz_transpile_check` with the
/// file in the library — removed again when the check refuses. Once placed, the placed
/// file is reviewed where it now stands, so the drawer names the file the estate reads.
async fn place_private(session: &Arc<EstateSession>, app: Store<AppStore>) {
    let Some(PackReviewState::Reviewed(reviewed)) = app.estate().review().cloned() else {
        toast(app, ToastKind::Error, "no reviewed pack to place");
        return;
    };
    let presets = session.dir.presets_dir();
    let checker = McpChecker {
        session: Arc::clone(session),
    };
    let placed = {
        let _lock = session.write_lock().await;
        review::place_private(&reviewed, &presets, &session.main, &checker).await
    };
    match placed {
        Ok(Placed::Written { path, .. }) => {
            toast(
                app,
                ToastKind::Info,
                format!("placed in the library as {}", path.display()),
            );
            review_pack(session, app, path, reviewed.against).await;
        }
        Ok(Placed::AlreadyThere(path)) => toast(
            app,
            ToastKind::Info,
            format!(
                "the library already holds this pack as {}: nothing written",
                path.display()
            ),
        ),
        Err(PlaceError::Rollback(diags)) => {
            let first = diags
                .iter()
                .find(|d| d.severity == Severity::Error)
                .or(diags.first())
                .map(|d| d.message.lines().next().unwrap_or_default().to_string())
                .unwrap_or_default();
            toast(
                app,
                ToastKind::Error,
                format!("not placed — the estate did not transpile with it: {first}"),
            );
            app.estate().diagnostics().write().extend(diags);
            app.drawer_open().set(true);
        }
        Err(e) => toast(app, ToastKind::Error, e.to_string()),
    }
}

fn open_in_terminal(session: &Arc<EstateSession>, app: Store<AppStore>, args: &[String]) {
    let opened = session
        .external_command(args)
        .and_then(|script| EstateSession::open_in_terminal(&script).map(|()| script));
    match opened {
        Ok(script) => toast(
            app,
            ToastKind::Info,
            format!("Running in your terminal: {}", script.display()),
        ),
        Err(e) => toast(
            app,
            ToastKind::Error,
            format!("not opened in a terminal: {e}"),
        ),
    }
}

async fn reload(session: &Arc<EstateSession>, app: Store<AppStore>) {
    reload_with(session, app, Carried::default()).await;
}

/// The sign-in check: `satz_whoami` on the open estate, online. A sign-in that mints
/// no token is satz's refusal, and its text names the command that signs in.
async fn check_sign_in(session: &Arc<EstateSession>) -> SignIn {
    let outcome = match session.tool("satz_whoami", serde_json::Map::new()).await {
        Ok(o) => o,
        Err(e) => return SignIn::Refused(e.to_string()),
    };
    if outcome.is_error {
        return SignIn::Refused(outcome.text.clone());
    }
    match outcome.typed::<satz_studio_core::satz::reports::WhoamiReport>("satz_whoami") {
        Ok(report) => SignIn::Known(Box::new(report)),
        Err(e) => SignIn::Refused(e.to_string()),
    }
}

/// What a workload estate needs from the organization's team: the prerequisites report,
/// offline and read-only. A report of the old shape is a failure, never an empty list.
async fn read_needed(session: &Arc<EstateSession>) -> Result<PrerequisitesReport, String> {
    let args =
        serde_json::Map::from_iter([("report_only".to_string(), serde_json::Value::Bool(true))]);
    let outcome = session
        .tool("satz_update_prerequisites", args)
        .await
        .map_err(|e| e.to_string())?;
    if outcome.is_error {
        return Err(outcome.text.clone());
    }
    outcome
        .typed::<PrerequisitesResult>("satz_update_prerequisites")
        .map(|r| r.report)
        .map_err(|e| e.to_string())
}

/// One workload-pack operation, then the lists read again: the local one always, and the
/// listed source's where one is chosen. A fetch, an update, a detach and a publish write
/// `packs_dir`, so they hold the write lock; what satz refuses is a toast carrying satz's
/// sentence — a publish's refusal is kept for its dialog too. Only a fetch needs a
/// listed source; an update and a detach go by each pack's recorded one. Returns whether
/// a pack file was written, which is when the estate is read again.
async fn workload_packs(session: &Arc<EstateSession>, app: Store<AppStore>, op: PackOp) -> bool {
    let estate = app.estate();
    let source = match &op {
        PackOp::List(source) => {
            estate.pack_source().set(Some(source.clone()));
            estate.pack_update().set(None);
            estate.workload_packs().set(None);
            Some(source.clone())
        }
        PackOp::Update {
            from: Some(source), ..
        } => {
            estate.pack_source().set(Some(source.clone()));
            Some(source.clone())
        }
        // the list read after it is the listed source's, the published one's when none is
        PackOp::Publish { source, .. } => match estate.pack_source().cloned() {
            Some(listed) => Some(listed),
            None => {
                estate.pack_source().set(Some(source.clone()));
                Some(source.clone())
            }
        },
        PackOp::Get(_) => match estate.pack_source().cloned() {
            Some(source) => Some(source),
            None => {
                toast(app, ToastKind::Error, "choose a pack source first");
                return false;
            }
        },
        PackOp::ListLocal | PackOp::Update { from: None, .. } | PackOp::Detach(_) => {
            estate.pack_source().cloned()
        }
    };
    let cli = &session.cli;
    let mut wrote = false;
    match op {
        PackOp::ListLocal | PackOp::List(_) => {}
        PackOp::Get(which) => {
            let _lock = session.write_lock().await;
            let source = source.as_deref().expect("a fetch has a listed source");
            match workload::get(cli, &which, source, &session.main).await {
                Ok(report) if report.installed.is_empty() => {
                    toast(
                        app,
                        ToastKind::Info,
                        "every pack of the source is already here",
                    );
                }
                Ok(report) => {
                    wrote = true;
                    let ids: Vec<&str> = report.installed.iter().map(|p| p.id.as_str()).collect();
                    toast(
                        app,
                        ToastKind::Info,
                        format!("fetched {} from {}", ids.join(", "), report.source),
                    );
                    // satz fetches a pack whose read the estate does not give, and warns
                    for pack in report.installed.iter().filter(|p| !p.unmet.is_empty()) {
                        toast(
                            app,
                            ToastKind::Error,
                            format!(
                                "{} reads what this estate does not give: {}",
                                pack.id,
                                pack.unmet.join("; ")
                            ),
                        );
                    }
                }
                Err(e) => toast(
                    app,
                    ToastKind::Error,
                    format!("get-pack: {}", project::said(&e)),
                ),
            }
        }
        PackOp::Update {
            which,
            from,
            take_upstream,
        } => {
            let _lock = session.write_lock().await;
            match workload::update(cli, &which, from.as_deref(), take_upstream).await {
                Ok(report) => {
                    let written = report
                        .packs
                        .iter()
                        .filter(|p| {
                            matches!(p.action, UpdateAction::Updated | UpdateAction::TookUpstream)
                        })
                        .count();
                    wrote = written > 0;
                    if report.attention {
                        toast(
                            app,
                            ToastKind::Error,
                            "a pack was left as it is: it was edited here, or its pack source holds it no longer",
                        );
                    } else if written > 0 {
                        toast(app, ToastKind::Info, format!("updated {written} pack(s)"));
                    } else {
                        toast(app, ToastKind::Info, "every fetched pack is current");
                    }
                    estate.pack_update().set(Some(report));
                }
                Err(e) => toast(
                    app,
                    ToastKind::Error,
                    format!("update-pack: {}", project::said(&e)),
                ),
            }
        }
        PackOp::Detach(id) => {
            let _lock = session.write_lock().await;
            match workload::detach(cli, &id).await {
                Ok(detached) => toast(
                    app,
                    ToastKind::Info,
                    format!("{} is this repository's own pack now", detached.id),
                ),
                Err(e) => toast(
                    app,
                    ToastKind::Error,
                    format!("detach-pack: {}", project::said(&e)),
                ),
            }
        }
        PackOp::Publish {
            id,
            source: target,
            force,
        } => {
            estate.pack_publish().set(None);
            let _lock = session.write_lock().await;
            match workload::publish(cli, &id, &target, &session.main, force).await {
                Ok(published) => {
                    toast(app, ToastKind::Info, workload::published_text(&published));
                    estate.pack_publish().set(Some(Ok(published)));
                }
                // the dialog stays open and shows it; the toast counts it and Messages
                // keeps it
                Err(e) => {
                    let said = project::said(&e);
                    toast(app, ToastKind::Error, format!("publish-pack: {said}"));
                    estate.pack_publish().set(Some(Err(said)));
                }
            }
        }
    }
    if let Some(source) = source {
        let listed = workload::list(cli, &source, &session.main)
            .await
            .map_err(|e| project::said(&e));
        estate.workload_packs().set(Some(listed));
    }
    list_local(session, app).await;
    wrote
}

/// `satz packs --local` into the store: the packs of `packs_dir` with their state and
/// declarations, and the interface folders the estate uses, no pack source read.
async fn list_local(session: &Arc<EstateSession>, app: Store<AppStore>) {
    let listed = workload::list_local(&session.cli, &session.main)
        .await
        .map_err(|e| project::said(&e));
    app.estate().local_packs().set(Some(listed));
}

/// A new pack of the repository's own (`workload::create_pack`, under the write lock),
/// then the file opened for its author. No `use` line is written: the Packs view shows
/// the one satz names, for the author to write into the estate file (ADR 0038).
async fn new_pack(session: &Arc<EstateSession>, app: Store<AppStore>, id: &str) {
    let created = {
        let _lock = session.write_lock().await;
        workload::create_pack(&session.cli, &session.dir.packs_dir(), id).await
    };
    match created {
        Ok(file) => edit_file(app, &file),
        Err(e) => toast(app, ToastKind::Error, format!("no new pack: {e}")),
    }
}

/// A pack's file opened for its author: in the Editor setting's command, or the system's
/// text editor when it is empty ([`satz_studio_core::editor`]). The editor is started on
/// a task of its own and the window goes on; one that does not start, or exits with a
/// failure, is a toast that names the command and the setting.
pub fn edit_file(app: Store<AppStore>, file: &Path) {
    let editor = app.settings().read().editor.clone();
    let file = file.to_path_buf();
    spawn(async move {
        if let Err(e) = editor::open(&editor, &file).await {
            toast(app, ToastKind::Error, edit_failed(&editor, &file, &e));
        }
    });
}

/// The toast of an editor that did not open the file: the file, the command, what went
/// wrong, and where the command is set.
fn edit_failed(editor: &str, file: &Path, e: &editor::EditorError) -> String {
    format!(
        "{} did not open with {}: {e}. Set an editor in Settings → Editor.",
        file.display(),
        editor::shown(editor, editor::Platform::current())
    )
}

/// One pack-source operation. An add and a remove write `config.toml` through satz under
/// the write lock, keep what satz said for the view, and read the sources again; a
/// removed source that was the listed one takes its list with it.
async fn pack_sources(session: &Arc<EstateSession>, app: Store<AppStore>, op: SourceOp) {
    let estate = app.estate();
    let cli = &session.cli;
    let (name, said) = match op {
        SourceOp::List => {
            read_sources(session, app).await;
            return;
        }
        SourceOp::Add(new) => {
            estate.source_change().set(None);
            let _lock = session.write_lock().await;
            (new.name.clone(), workload::add_source(cli, &new).await)
        }
        SourceOp::Remove(name) => {
            estate.source_change().set(None);
            let _lock = session.write_lock().await;
            let said = workload::remove_source(cli, &name).await;
            if said.is_ok() && estate.pack_source().cloned().as_deref() == Some(name.as_str()) {
                estate.pack_source().set(None);
                estate.workload_packs().set(None);
                estate.pack_update().set(None);
            }
            (name, said)
        }
    };
    source_changed(app, &name, said);
    read_sources(session, app).await;
}

/// `satz pack-source list` into the store.
async fn read_sources(session: &Arc<EstateSession>, app: Store<AppStore>) {
    let listed = workload::sources(&session.cli)
        .await
        .map_err(|e| project::said(&e));
    app.estate().pack_sources().set(Some(listed));
}

/// What satz said to a `pack-source add` or `remove`: its first line as a toast when it
/// wrote `config.toml`; its refusal as it said it, kept for the view, counted in a toast
/// and kept in Messages.
fn source_changed(app: Store<AppStore>, name: &str, said: Result<String, SatzError>) {
    match said {
        Ok(stdout) => {
            if let Some(line) = stdout.lines().map(str::trim).find(|l| !l.is_empty()) {
                toast(app, ToastKind::Info, line.to_string());
            }
            app.estate().source_change().set(Some(Ok(name.to_string())));
        }
        Err(e) => {
            let said = project::said(&e);
            toast(app, ToastKind::Error, format!("pack-source {name}: {said}"));
            app.estate().source_change().set(Some(Err(said)));
        }
    }
}

/// `satz_transpile_check` on the estate as it stands: the messages of a transpile that
/// passed, the messages of one that refused, or the one error of a checker that
/// could not run.
async fn check(session: &Arc<EstateSession>) -> Vec<Diagnostic> {
    let checker = McpChecker {
        session: Arc::clone(session),
    };
    let base = session.main.parent().unwrap_or(Path::new("."));
    match checker.check(&session.main).await {
        Ok(summary) => summary
            .findings
            .iter()
            .map(|f| Diagnostic::from_finding(base, f, DiagSource::Check))
            .collect(),
        Err(CheckFailure::Refused(diags)) => diags,
        Err(CheckFailure::Failed(e)) => vec![Diagnostic::error(
            format!("satz_transpile_check: {e}"),
            DiagSource::Check,
        )],
    }
}

/// Questions and packs through the session, then the file, the params and the schema on
/// a blocking thread, then the model, then the transpile's own check. Every failure is a
/// message and a toast; the model stays what it was. `carried` — what the write this
/// reload follows said — stays in the drawer, at its line in the file as it is: what the
/// check already said, so the reload does not run it again, and a tool's refusal.
async fn reload_with(session: &Arc<EstateSession>, app: Store<AppStore>, carried: Carried) {
    let estate = app.estate();
    estate.loading().set(true);
    estate.hcl().set(HclState::read(&session.dir.hcl_dir()));
    estate
        .work_tree()
        .set(Some(WorkTree::read(&estate_file_dir(session)).await));
    let mut diagnostics: Vec<Diagnostic> = Vec::new();

    let questions = match session
        .tool("satz_questions", serde_json::Map::new())
        .await
        .and_then(|o| o.typed::<QuestionsReport>("satz_questions"))
    {
        Ok(report) => Some(report),
        Err(e) => {
            diagnostics.push(Diagnostic::error(
                e.to_string(),
                DiagSource::Tool("satz_questions".to_string()),
            ));
            None
        }
    };
    estate.questions().set(questions.clone());

    let packs = match session
        .tool("satz_presets", serde_json::Map::new())
        .await
        .and_then(|o| o.typed::<PacksReport>("satz_presets"))
    {
        Ok(report) => Some(report),
        Err(e) => {
            diagnostics.push(Diagnostic::error(
                e.to_string(),
                DiagSource::Tool("satz_presets".to_string()),
            ));
            None
        }
    };

    // What the estate publishes. No MCP tool serves it, so it is the CLI's `satz
    // interfaces` (ADR 0023); a failure is satz's reason, in the tab and in the drawer,
    // never an estate that publishes nothing.
    let interfaces = project::interfaces(&session.cli, &session.main)
        .await
        .map_err(|e| project::said(&e));
    if let Err(e) = &interfaces {
        diagnostics.push(Diagnostic::error(
            format!("satz interfaces: {e}"),
            DiagSource::Command("interfaces".to_string()),
        ));
    }
    estate.interfaces().set(Some(interfaces));

    let main = session.main.clone();
    let dir = session.dir.clone();
    // The error is boxed: a message is a path, a text and a source, which is
    // large enough that clippy refuses it as the `Err` of a `Result` returned by value.
    let parsed = tokio::task::spawn_blocking(move || {
        let text = std::fs::read_to_string(&main).map_err(|e| {
            Box::new(Diagnostic::error(
                format!("{}: {e}", main.display()),
                DiagSource::Cst,
            ))
        })?;
        let cst = Cst::parse(&text)
            .map_err(|e| Box::new(Diagnostic::error(e.to_string(), DiagSource::Cst)))?;
        let env = dir
            .scope(&main)
            .map_err(|e| Box::new(Diagnostic::from_pipeline_error(&dir.dir, &e)))?;
        let registry = ResourceRegistry::load_all(&dir.schema_dir());
        let contributions = dir
            .contributions(&main)
            .map_err(|e| Box::new(Diagnostic::from_pipeline_error(&dir.dir, &e)))?;
        Ok::<_, Box<Diagnostic>>((cst, env, registry, contributions))
    })
    .await;

    let built = match parsed {
        Ok(Ok((cst, env, registry, contributions))) => {
            estate.contributions().set(contributions);
            // What takes a notice off the window: the estate binds its param, whether
            // the operator pressed "I ran it" or the command the notice names bound it
            // itself. satz's own rule judges it, over the params of this reload.
            let held = estate.notices().cloned();
            if !held.is_empty() {
                estate.notices().set(
                    held.into_iter()
                        .filter(|n| !EstateDir::acknowledged(&env, &n.param))
                        .collect(),
                );
            }
            let schema_dir = session.dir.schema_dir();
            let registry = match registry {
                Ok(r) => Some(r),
                Err(SchemaError::Missing(_)) => None,
                Err(e) => {
                    diagnostics.push(Diagnostic::error(e.to_string(), DiagSource::Compile));
                    None
                }
            };
            questions.as_ref().zip(packs.as_ref()).map(|(q, p)| {
                EstateModel::build(
                    &session.main,
                    &cst,
                    registry.as_ref().ok_or(schema_dir.as_path()),
                    &env,
                    q,
                    p,
                    diagnostics.clone(),
                )
                .map(|model| (model, cst))
                .map_err(|e| Box::new(Diagnostic::error(e.to_string(), DiagSource::Compile)))
            })
        }
        Ok(Err(d)) => {
            diagnostics.push(*d);
            None
        }
        Err(e) => {
            diagnostics.push(Diagnostic::error(
                format!("the reload task failed: {e}"),
                DiagSource::Compile,
            ));
            None
        }
    };

    let mut built_ok = false;
    match built {
        Some(Ok((model, cst))) => {
            built_ok = true;
            diagnostics = model.diagnostics.clone();
            // an estate without presets has no Presets destination: a window standing
            // there when the estate turns out to be one goes to the Overview
            if !model.packs.has_presets() && app.nav().cloned() == View::Presets {
                app.nav().set(View::Overview);
            }
            estate.model().set(Some(Arc::new(model)));
            estate.cst().set(Some(Arc::new(cst)));
        }
        Some(Err(d)) => diagnostics.push(*d),
        None => {}
    }
    // What the transpile finds after the front end — a role the estate account
    // lacks, a required argument the provider wants, raw HCL nobody has reviewed — is
    // data the estate carries and the app has no other way to learn. It is read here,
    // once per reload, and only when the front end got as far as a model: a file the
    // front end refused has already said why, and the check would say it twice.
    if built_ok && carried.checked.is_empty() {
        diagnostics.extend(check(session).await);
    }
    diagnostics.extend(carried.checked);
    diagnostics.extend(carried.refused);
    // a reload runs on every focus of the window: it raises a toast only when the estate
    // has an error, and then counts every error and warning the drawer lists
    if diagnostics.iter().any(|d| d.severity == Severity::Error) {
        for d in &diagnostics {
            match d.severity {
                Severity::Error => toast_message(app, ToastKind::Error, d.message.clone()),
                Severity::Warning => toast_message(app, ToastKind::Warning, d.message.clone()),
                Severity::Info => {}
            }
        }
    }
    estate.diagnostics().set(diagnostics);
    estate.loading().set(false);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An editor that did not open the file names the file, the command and the setting.
    #[test]
    fn an_editor_that_failed_names_the_command_and_the_setting() {
        let e = editor::EditorError::Launch("exit status: 1".to_string());
        let said = edit_failed("zed", Path::new("/packs/acme.satz"), &e);
        assert_eq!(
            said,
            "/packs/acme.satz did not open with zed: exit status: 1. Set an editor in Settings → Editor."
        );
    }

    fn notice(param: &str) -> NoticeRow {
        NoticeRow {
            param: param.to_string(),
            pack: "presets/cis/block-project-ssh-keys.satz".to_string(),
            text: "Import what is live first.".to_string(),
            run: "satz adopt <estate> --execute --import".to_string(),
            severity: satz_studio_core::satz::reports::FindingSeverity::Error,
            acknowledged: false,
            named: None,
        }
    }

    #[test]
    fn a_notice_is_held_once_and_a_later_call_neither_drops_nor_doubles_it() {
        let opened = vec![notice("cis_baseline_adopted")];
        let held = queued(&[], &opened);
        assert_eq!(held.len(), 1);
        // satz returns a notice once, in the call that opened it: a later call that
        // returns none leaves the window holding it
        assert_eq!(queued(&held, &[]), held);
        // and a call that returns it again adds nothing
        assert_eq!(queued(&held, &opened), held);
    }

    #[test]
    fn a_notice_the_estate_has_already_acknowledged_is_never_held() {
        let mut done = notice("cis_baseline_adopted");
        done.acknowledged = true;
        assert!(queued(&[], &[done]).is_empty());
    }

    #[test]
    fn a_refused_second_command_leaves_the_first_one_cancellable() {
        let mut running = RunningCommand::default();
        let first = CancellationToken::new();
        running.started(Some(first.clone()));
        // `run_command` refuses while a command runs and hands back no token
        running.started(None);
        running.cancel();
        assert!(
            first.is_cancelled(),
            "Cancel still reaches the command that is running"
        );
    }

    #[test]
    fn the_next_command_is_the_one_cancel_reaches() {
        let mut running = RunningCommand::default();
        let first = CancellationToken::new();
        let second = CancellationToken::new();
        running.started(Some(first.clone()));
        running.started(Some(second.clone()));
        running.cancel();
        assert!(second.is_cancelled());
        assert!(!first.is_cancelled());
    }

    fn change(action: &str, switched: &[&str]) -> PackChange {
        PackChange {
            estate: "C0example.satz".to_string(),
            action: action.to_string(),
            switched: switched.iter().map(|s| s.to_string()).collect(),
            bound: Vec::new(),
            lines: Vec::new(),
            left: Vec::new(),
            opened: Vec::new(),
            notices: Vec::new(),
        }
    }

    /// The outcome under the log after a delegated write, as the notice's `satz adopt`
    /// sets it: a call that did not land is its message; an error among the carried
    /// messages is the check's refusal with the bytes back; otherwise it landed.
    #[test]
    fn a_delegated_writes_outcome_is_its_refusal_the_checks_or_that_it_landed() {
        let refused = Carried {
            landed: false,
            checked: Vec::new(),
            refused: Some(Diagnostic::error(
                "2 candidates — satz refused and had changed new.satz; the file is back as it was",
                DiagSource::Command("satz adopt".to_string()),
            )),
        };
        let outcome = delegated_outcome(&refused, "satz adopt");
        assert!(!outcome.ok);
        assert!(outcome.text.starts_with("2 candidates"), "{}", outcome.text);

        let mut error = Diagnostic::error("unknown param", DiagSource::Check);
        error.severity = Severity::Error;
        let rolled_back = Carried::checked(vec![error]);
        let outcome = delegated_outcome(&rolled_back, "satz adopt");
        assert!(!outcome.ok);
        assert!(
            outcome.text.contains("the check refused"),
            "{}",
            outcome.text
        );

        let mut warning = Diagnostic::error("a pack is not adopted", DiagSource::Check);
        warning.severity = Severity::Warning;
        let landed = Carried::checked(vec![warning]);
        let outcome = delegated_outcome(&landed, "satz adopt");
        assert!(outcome.ok);
        assert_eq!(outcome.text, "satz adopt landed and the check passed");
    }

    #[test]
    fn the_toast_after_a_streamed_command_is_satzs_last_line() {
        assert_eq!(
            last_line(
                "adopt: acknowledged the notice\nadopt: 2 written.\n\n",
                "satz adopt"
            ),
            "adopt: 2 written."
        );
        assert_eq!(last_line("  \n", "satz adopt"), "satz adopt landed");
    }

    #[test]
    fn a_switch_says_what_it_switched_and_what_it_opened() {
        assert_eq!(
            switched(&change("add", &["presets/organization-budget.satz"])),
            "presets/organization-budget.satz on"
        );
        let mut two = change(
            "remove",
            &[
                "presets/scc/scc-notifications.satz",
                "presets/scc/scc-findings-mail.satz",
            ],
        );
        assert_eq!(switched(&two), "2 packs off");
        two.action = "add".to_string();
        two.opened = vec!["scc_notification_topic".to_string()];
        two.notices = vec![notice("cis_baseline_adopted")];
        assert_eq!(
            switched(&two),
            "2 packs on · 1 question opened · 1 notice opened"
        );
        let mut nothing = change("add", &[]);
        nothing.left = vec!["already on — nothing to write".to_string()];
        assert_eq!(switched(&nothing), "already on — nothing to write");
    }

    /// satz's verdict decides the badge: `attention` is what makes `satz merge-presets`
    /// exit non-zero, so it is a failed outcome; without it the merge is ok.
    #[test]
    fn a_merge_that_needs_attention_is_a_failed_outcome() {
        let mut report: MergeReport = serde_json::from_value(serde_json::json!({
            "report_only": false,
            "events": [],
            "counts": {
                "installed": 0, "current": 1, "artifacts_updated": 0, "doc_only": 0,
                "unused_overwritten": 0, "adopted_in_place": 0, "forked_and_repointed": 0,
                "fork_diffs_refreshed": 0, "deferred": 0, "refused": 0, "skipped_edited": 0,
                "dropped_removed": 0, "dropped_forked": 0, "forks_kept": 0
            },
            "attention": true
        }))
        .unwrap();
        let failed = merge_outcome(&report);
        assert!(!failed.ok);
        assert!(failed.text.contains("names nothing"), "{}", failed.text);
        report.attention = false;
        assert!(merge_outcome(&report).ok);
    }

    /// A merge that needs a person says what: each event that asks for one, in the words
    /// the log prints it — not "the merge needs attention".
    #[test]
    fn a_merge_that_needs_attention_names_what_needs_you() {
        let report: MergeReport = serde_json::from_value(serde_json::json!({
            "report_only": false,
            "events": [
                {"kind": "pack", "file": "cis/a.satz", "action": "current"},
                {"kind": "pack", "file": "scc/scc-enable-all.sh", "action": "artifact-updated"},
                {"kind": "pack", "file": "logs.satz", "action": "skipped-edited"},
                {"kind": "warning", "file": "x.satz", "text": "content changed but the pack version did not"},
                {"kind": "prerequisites", "wrote": ["roles/storage.admin"], "missing": ["pubsub.googleapis.com"]}
            ],
            "counts": {
                "installed": 0, "current": 1, "artifacts_updated": 1, "doc_only": 0,
                "unused_overwritten": 0, "adopted_in_place": 0, "forked_and_repointed": 0,
                "fork_diffs_refreshed": 0, "deferred": 0, "refused": 0, "skipped_edited": 1,
                "dropped_removed": 0, "dropped_forked": 0, "forks_kept": 0
            },
            "attention": true
        }))
        .unwrap();
        let needs = report.needs_you();
        assert_eq!(needs.len(), 3, "{needs:?}");
        assert!(needs[0].starts_with("logs.satz is skipped"), "{needs:?}");
        assert!(needs[1].starts_with("warning: x.satz"), "{needs:?}");
        assert!(needs[2].contains("pubsub.googleapis.com"), "{needs:?}");
        let failed = merge_outcome(&report);
        assert!(
            failed
                .text
                .starts_with("merge-presets needs you:\nlogs.satz is skipped"),
            "{}",
            failed.text
        );
        // the log still prints every event, the summary and nothing twice
        let lines = report.lines();
        assert!(
            lines.iter().any(|l| l == "updated scc/scc-enable-all.sh"),
            "{lines:?}"
        );
        assert!(
            lines
                .iter()
                .any(|l| l == "prerequisite written: roles/storage.admin"),
            "{lines:?}"
        );
        assert!(!lines.iter().any(|l| l.contains("cis/a.satz")), "{lines:?}");
    }

    /// The toast says satz's verdict and counts what decides it: the errors of a pack that
    /// does not clear the bar, the warnings of one that does.
    #[test]
    fn a_review_toast_says_the_verdict_and_what_it_counted() {
        let broken: PackReview = serde_json::from_str(include_str!(
            "../../../satz-studio-core/tests/fixtures/review/team-access.json"
        ))
        .unwrap();
        assert_eq!(
            review_verdict(&broken),
            "the pack does not clear the bar yet · 3 errors"
        );
        let clean: PackReview = serde_json::from_str(include_str!(
            "../../../satz-studio-core/tests/fixtures/review/organization-budget.json"
        ))
        .unwrap();
        assert_eq!(review_verdict(&clean), "the pack clears the bar");
    }

    #[test]
    fn plain_words_stay_and_spaces_are_quoted() {
        assert_eq!(quote("C0example.satz"), "C0example.satz");
        assert_eq!(quote("--format=json"), "--format=json");
        assert_eq!(quote("a b"), "'a b'");
        assert_eq!(quote("it's"), "'it'\\''s'");
        assert_eq!(quote("=x"), "'=x'");
        assert_eq!(quote("a=b"), "a=b");
        assert_eq!(quote(""), "''");
    }

    #[test]
    fn the_header_names_the_config_and_every_argument() {
        let line = command_line(
            Path::new("/estates/acme"),
            &[
                "transpile".into(),
                "C0example.satz".into(),
                "--check".into(),
            ],
        );
        assert_eq!(
            line,
            "satz --config /estates/acme transpile C0example.satz --check"
        );
    }
}
