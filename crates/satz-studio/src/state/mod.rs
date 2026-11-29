//! The stores and the two coroutines. [`AppStore`] is the whole application state,
//! provided at the root and read through the accessors `#[derive(Store)]` generates, so
//! a log line does not re-render the sidebar. Every side effect — locating satz, walking a
//! folder, opening a session, running a command — happens in [`app_coroutine`] or in
//! the per-estate coroutine ([`estate_coroutine`]); the stores are written from there,
//! and nothing blocks in an event handler.

mod ansi;
mod app_actions;
mod estate_actions;
mod install;
mod pace;
mod running;
mod toast;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use dioxus::prelude::*;
use dioxus_icons::lucide::{
    Bot, Boxes, FileText, FolderOpen, HardDrive, HousePlus, Inbox, LayoutDashboard,
    MessageCircleQuestionMark, Package, Rocket, ScrollText, Shield,
};
use satz_studio_core::cst::Cst;
use satz_studio_core::diag::{DiagSource, Diagnostic, Severity};
use satz_studio_core::estate::HclState;
use satz_studio_core::git::WorkTree;
use satz_studio_core::github::StudioUpdate;
use satz_studio_core::model::EstateModel;
use satz_studio_core::satz::reports::{
    EstateMode, InterfacesReport, InterviewReport, NoticeRow, PackSourcesReport, PacksReport,
    PrerequisitesReport, QuestionsReport, UpdatePackReport, WorkloadPacksReport,
};
use satz_studio_core::satz::review::ReviewedPack;
use satz_studio_core::satz::self_update::SatzRelease;
use satz_studio_core::satz::{CliLine, EstateSession, ImportReport, QuestionsFormat, SatzBinary};
use satz_studio_core::settings::Settings;

pub use ansi::strip_ansi;
pub use app_actions::{AppAction, app_coroutine, run_line, satz_path_refused, update_refused};
pub use estate_actions::{
    EntryOp, EstateAction, PackOp, SourceOp, command_line, edit_file, estate_coroutine, quote,
    reports_dir,
};
pub use pace::{
    ahead_sentence, install_offer, newer_satz_sentence, satz_available, satz_notice,
    satz_release_sentence, studio_available, studio_look_sentence, window_title,
};
pub use running::{Running, estate_writes, is_running, start};
pub use toast::{Toast, ToastKind};

/// Where the satz binary stands, as the app coroutine found it at startup and after
/// every settings save.
///
/// `binary()` answers for [`SatzStatus::Located`] alone, and every way an estate is
/// opened, created or imported asks it first. A satz NEWER than the build is
/// `Located` too: the app copes with it and [`satz_notice`] tells the operator, and the one
/// version it refuses is an older one (ADR 0014).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SatzStatus {
    #[default]
    Unknown,
    Located(SatzBinary),
    TooOld {
        /// the binary that was refused — `satz self-update` is run on this one
        path: PathBuf,
        found: String,
        required: String,
    },
    /// no satz anywhere the search looks
    Missing(String),
    /// a satz that exists and does not run, or prints no version
    Unusable(String),
}

impl SatzStatus {
    pub fn binary(&self) -> Option<&SatzBinary> {
        match self {
            SatzStatus::Located(b) => Some(b),
            _ => None,
        }
    }

    /// The satz that `self-update` would be run on. A binary that is too old is still a
    /// binary that can update itself — that is the whole point of offering it — so this
    /// answers for `TooOld` as well as `Located`, and for nothing else.
    pub fn updatable(&self) -> Option<&Path> {
        match self {
            SatzStatus::Located(b) => Some(&b.path),
            SatzStatus::TooOld { path, .. } => Some(path),
            SatzStatus::Unknown | SatzStatus::Missing(_) | SatzStatus::Unusable(_) => None,
        }
    }
}

/// Where the window can stand. The sidebar's order is the order of the work on an estate:
/// which estate it is and what it still has to do, which packs it runs, what those packs
/// leave undecided, what it declares, what judges it, what hands it off — then the two
/// secondary destinations at the foot of the sidebar.
///
/// [`View::Start`] is not a sidebar destination: it is the screen with the three doors,
/// where the window stands while no estate is open. Switching estates is the top bar's
/// action, not a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    Start,
    /// which estate this is, in its own answers, and what it still has to do — both
    /// derived from its own state
    Overview,
    /// the questions its packs declare and it has not answered
    Decisions,
    /// the preset library's pack lines: which are in, which are off, which the file has
    /// no line for. The destination of an estate that holds the library — an
    /// organization's; a workload estate has none
    Presets,
    /// the estate's workload packs: templates taken from a source and adapted here
    Packs,
    /// the estate file itself: its params and its resource tree
    Estate,
    /// the estate's way to the organization: who is signed in, what state it is in, and
    /// the steps — the checks, the bootstrap, the HCL code, the plan, the apply
    Apply,
    /// which security checks the estate's own resources fail, as hints: `satz scan`,
    /// Checkov over the HCL code the last transpile wrote (ADR 0035)
    Security,
    /// what the estate hands to people as a file: the decisions sheet
    Documents,
    /// setting an external agent up on this estate, and starting it
    Agent,
    Settings,
}

impl View {
    /// The primary destinations, in sidebar order: the order the work happens, which runs
    /// from what the estate HAS to what it still has to decide. A pack is what declares a
    /// question, and `merge-presets` — the command that brings new pack lines in — is in
    /// Packs, so Packs is where the questions in Decisions come from and it stands before
    /// them. Estate is the file itself, where a value no question asks for is set, so it
    /// comes after the questions and before the transpile. Apply is the estate's way to the
    /// organization, Security reads what the transpile Apply runs wrote, and Documents is
    /// what is given to people once the rest is settled. Every one of them is a step of the
    /// path, each ending with a bar that leads to the next (`views/path.rs`; ADR 0027,
    /// ADR 0028, ADR 0035, ADR 0037).
    pub const PRIMARY: [View; 8] = [
        View::Overview,
        View::Presets,
        View::Packs,
        View::Decisions,
        View::Estate,
        View::Apply,
        View::Security,
        View::Documents,
    ];

    /// The primary destinations of the open estate. An estate that holds no preset
    /// library, as satz's presets report says ([`PacksReport::has_presets`]) — a workload
    /// estate without one of its own — has no Presets destination: the library is the
    /// organization's estate's. Neither has an estate whose kind is not known yet
    /// ([`presets_of`]).
    pub fn primary(presets: bool) -> Vec<View> {
        View::PRIMARY
            .into_iter()
            .filter(|v| presets || *v != View::Presets)
            .collect()
    }

    /// The secondary group, in the foot of the sidebar. Agent needs an estate — it
    /// configures an agent for the one that is open; Settings is the one destination
    /// that stands without one.
    pub const SECONDARY: [View; 2] = [View::Agent, View::Settings];

    pub fn label(self) -> &'static str {
        match self {
            View::Start => "Estates",
            View::Overview => "Overview",
            View::Decisions => "Decisions",
            View::Presets => "Presets",
            View::Packs => "Packs",
            View::Estate => "Estate",
            View::Apply => "Apply",
            View::Security => "Security",
            View::Documents => "Documents",
            View::Agent => "Agent",
            View::Settings => "Settings",
        }
    }

    /// The Lucide icon of the destination, `size` pixels square.
    pub fn icon(self, size: u32) -> Element {
        match self {
            View::Start => rsx! { HardDrive { size } },
            View::Overview => rsx! { LayoutDashboard { size } },
            View::Decisions => rsx! { MessageCircleQuestionMark { size } },
            View::Presets => rsx! { Boxes { size } },
            View::Packs => rsx! { Package { size } },
            View::Estate => rsx! { FileText { size } },
            View::Apply => rsx! { Rocket { size } },
            View::Security => rsx! { Shield { size } },
            View::Documents => rsx! { ScrollText { size } },
            View::Agent => rsx! { Bot { size } },
            View::Settings => rsx! { dioxus_icons::lucide::Settings { size } },
        }
    }

    /// A destination that works on the open estate and shows a card without one.
    pub fn needs_estate(self) -> bool {
        matches!(
            self,
            View::Overview
                | View::Decisions
                | View::Presets
                | View::Packs
                | View::Estate
                | View::Apply
                | View::Security
                | View::Documents
                | View::Agent
        )
    }
}

/// The ways an estate reaches the app: the doors of the Start screen. Each is one card
/// in its door row and one pane below it.
///
/// The row reads from nothing to an estate: **Create** makes one where there is none,
/// **Import** makes one out of infrastructure that already exists in another form, and
/// **Open** takes one that is already written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Door {
    /// `satz init` in a folder that holds no estate yet
    Create,
    /// `satz import` over a state file, a live scope or Terraform HCL — with
    /// `satz init` first when the folder is not an estate yet
    Import,
    /// a folder walked for the estates already in it
    #[default]
    Open,
}

impl Door {
    pub const ALL: [Door; 3] = [Door::Create, Door::Import, Door::Open];

    pub fn label(self) -> &'static str {
        match self {
            Door::Create => "Create",
            Door::Import => "Import",
            Door::Open => "Open",
        }
    }

    /// The Lucide icon of the door, `size` pixels square.
    pub fn icon(self, size: u32) -> Element {
        match self {
            Door::Create => rsx! { HousePlus { size } },
            Door::Import => rsx! { Inbox { size } },
            Door::Open => rsx! { FolderOpen { size } },
        }
    }

    /// The line under the door's name: what comes through it.
    pub fn supporting(self) -> &'static str {
        match self {
            Door::Create => {
                "A new estate, made by satz init: the config, the directories and the estate file, with what your sign-in answers already in it."
            }
            Door::Import => {
                "An estate made by satz import out of what exists: a tofu show -json document, a live organization, folder or project, or Terraform HCL."
            }
            Door::Open => "An estate that is already on disk: choose the folder that holds it.",
        }
    }
}

/// One `.satz` estate file found beside a `config.toml`.
#[derive(Debug, Clone, PartialEq)]
pub struct EstateFile {
    pub path: PathBuf,
    /// the file name
    pub name: String,
    /// `local`, `cloud`, `None` when the estate binds nothing, or the parse error
    pub deployment_mode: Result<Option<String>, String>,
}

/// One `config.toml` the Start screen found, with the estates beside it.
#[derive(Debug, Clone, PartialEq)]
pub struct EstateSummary {
    pub config: PathBuf,
    pub dir: PathBuf,
    pub estates: Vec<EstateFile>,
    /// the config could not be opened or its `yaml_dir` not read
    pub error: Option<String>,
}

/// The estate a session is open on.
#[derive(Clone)]
pub struct OpenEstate {
    pub session: Arc<EstateSession>,
    pub dir: PathBuf,
    pub main: PathBuf,
    /// the main file's name
    pub name: String,
    pub runs_as: Option<String>,
    pub deployment_mode: Option<String>,
}

impl PartialEq for OpenEstate {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.session, &other.session)
    }
}

impl std::fmt::Debug for OpenEstate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenEstate")
            .field("main", &self.main)
            .finish()
    }
}

/// Everything about the open estate that the views read. Reset when an estate opens
/// and when it closes; written by the estate coroutine only, but for `configuring`, which
/// the Agent view holds while its task writes a client's configuration.
#[derive(Store, Default)]
pub struct EstateStore {
    pub model: Option<Arc<EstateModel>>,
    /// the main file's document tree as read at the last reload: the views slice a
    /// value's source text and a line's text from it
    pub cst: Option<Arc<Cst>>,
    pub questions: Option<QuestionsReport>,
    /// what the last `satz_interview` call returned — `rename_to` is read from it
    pub interview: Option<InterviewReport>,
    /// the notices a write of this session opened — a pack switched on names a command
    /// to run — and that the estate has not acknowledged since. satz returns each one
    /// once, when it opens, so they are kept here until their param is bound
    pub notices: Vec<NoticeRow>,
    /// the notice dialog stands over the window: raised when notices arrive, lowered by
    /// Later, raised again from the Overview's row
    pub notices_open: bool,
    pub diagnostics: Vec<Diagnostic>,
    /// the streamed output of the last command, ANSI stripped
    pub command_log: Vec<CliLine>,
    /// a command is running: Run is disabled, Cancel is enabled
    pub running: bool,
    /// the write that is in flight on the estate file, by the name of the call that makes
    /// it — one of satz's writers, or the app's own edit; `None` when none is. With
    /// `running` it is what keeps the estate from being closed ([`close_refusal`])
    pub writing: Option<String>,
    /// the command line of the running or last command, for the log header
    pub last_command: Option<String>,
    /// how the last command or tool call ended
    pub outcome: Option<CommandOutcome>,
    /// the estate is being reloaded (questions, parse, model, the transpile's own check)
    pub loading: bool,
    /// what the HCL directory holds, read at every reload: the Overview says
    /// what is still owed from it
    pub hcl: HclState,
    /// whether git holds the estate file's directory in a work tree, asked at every
    /// reload and after `InitRepository`; `None` until it has been asked
    pub work_tree: Option<WorkTree>,
    /// the formats `satz questions` offers, read from the installed satz's help when the
    /// session opens — or why they could not be read; `None` until then
    pub export_formats: Option<Result<Vec<QuestionsFormat>, String>>,
    /// the last decisions sheet or workbook this session wrote, which "Export again"
    /// writes over
    pub last_export: Option<Exported>,
    /// the pack the Presets view reviewed last with `satz review-preset`, or why its review
    /// failed; its messages stand in the drawer beside the estate's own until it is closed
    pub review: Option<PackReviewState>,
    /// the review or the placement that is running, in the words [`close_refusal`] says
    /// it in ("a pack is being reviewed"); `None` when none is
    pub reviewing: Option<&'static str>,
    /// what the estate publishes, from `satz interfaces` at every reload — or satz's
    /// reason it could not say; `None` until the first reload has asked
    pub interfaces: Option<Result<InterfacesReport, String>>,
    /// the entries the estate's packs add to its lists (`contributes_<list>`), as satz's
    /// `estate_contributions` reads them at every reload: what a list's table shows as
    /// added by a pack and offers no change for
    pub contributions: Vec<satz_studio_core::entries::Contributed>,
    /// what satz said to the last entry write a list's form asked for: `Ok` once it is
    /// on disk, `Err` with satz's refusal as it said it; the form sets `None` as it asks
    pub entry_change: Option<Result<(), String>>,
    /// the estate's pack sources as `satz pack-source list` names them — or satz's reason
    /// it could not; read when the Packs view first stands, and again after a source is
    /// added or removed
    pub pack_sources: Option<Result<PackSourcesReport, String>>,
    /// what satz said to the last `satz pack-source add` or `remove`: `Ok` with the
    /// source's name when it was written, `Err` with satz's refusal; `None` while one runs
    /// and before the first
    pub source_change: Option<Result<String, String>>,
    /// the estate's workload packs as `satz packs` listed them against
    /// [`Self::pack_source`] — or satz's reason it could not; `None` until a source has
    /// been chosen, which happens only when the operator asks: a GitHub source is a
    /// network read
    pub workload_packs: Option<Result<WorkloadPacksReport, String>>,
    /// the packs of `packs_dir` as `satz packs --local` listed them — no pack source read,
    /// so no network — with the interface folders the estate uses; read when Packs first
    /// stands and after every pack command; `None` until then
    pub local_packs: Option<Result<WorkloadPacksReport, String>>,
    /// the name of the pack source the list was read from, and the one a fetch reads
    pub pack_source: Option<String>,
    /// what the last `satz update-pack` reported: the edited packs with their
    /// difference stand in the tab until the next list
    pub pack_update: Option<UpdatePackReport>,
    /// what satz said to the last `satz publish-pack`: its report when the pack was
    /// published, its refusal as it said it; `None` while one runs and before the first
    pub pack_publish: Option<Result<satz_studio_core::satz::reports::Published, String>>,
    /// the pack command that is running — a list, a fetch, an update, a detach, a publish,
    /// a new pack, a pack source read or changed — in the words [`close_refusal`] says it
    /// in ("a pack is being fetched"); `None` when none is
    pub packs_busy: Option<&'static str>,
    /// the client whose configuration `satz mcp-config --write` is writing, by its label;
    /// `None` when none is written. The one field the Agent view sets rather than the
    /// estate coroutine: its write runs in a task of the view, and this is what keeps a
    /// second write from starting and the estate from being closed under the first
    pub configuring: Option<&'static str>,
    /// who is signed in on this machine and what the estate's live commands run as, as
    /// `satz_whoami` answered — or why it could not; `None` until it has been asked,
    /// which the Apply destination does: the check mints a token, a network call
    pub sign_in: Option<SignIn>,
    /// what a workload estate's resource types need from the organization's team, as
    /// `satz_update_prerequisites {report_only: true}` lists it — or why it could not;
    /// `None` until the Overview's "Needed roles" asks, and while it is read again
    pub needed: Option<Result<PrerequisitesReport, String>>,
    /// the last `satz scan` of this estate: Checkov's failed checks on the estate's own
    /// resources, or satz's refusal in its words; `None` until the Security destination's
    /// "Scan" asks — Checkov runs for a while, so it never runs unasked
    pub scan: Option<Result<satz_studio_core::satz::reports::ScanReport, String>>,
    /// a scan is running
    pub scanning: bool,
    /// the actions a control started and satz has not answered yet, by the key the
    /// control reads ([`running::start`]): marked by the click, cleared by the estate
    /// coroutine when the action ends, whether it wrote, failed or was refused (ADR 0042)
    pub started: Vec<Running>,
}

/// The sign-in check of the Apply destination.
#[derive(Debug, Clone, PartialEq)]
pub enum SignIn {
    Checking,
    /// satz's report: the sign-in, the estate's account and what was checked
    Known(Box<satz_studio_core::satz::reports::WhoamiReport>),
    /// satz's refusal, in its own words — no sign-in, or a token that is not minted
    Refused(String),
}

/// The pack review of the Presets view.
#[derive(Debug, Clone, PartialEq)]
pub enum PackReviewState {
    Reviewed(ReviewedPack),
    Failed { pack: PathBuf, error: String },
}

impl PackReviewState {
    pub fn pack(&self) -> &Path {
        match self {
            PackReviewState::Reviewed(r) => &r.path,
            PackReviewState::Failed { pack, .. } => pack,
        }
    }

    /// The review's messages, for the drawer; none for a failed review,
    /// whose reason the view and the toast carry.
    pub fn diagnostics(&self) -> Vec<Diagnostic> {
        match self {
            PackReviewState::Reviewed(r) => r.diagnostics(),
            PackReviewState::Failed { .. } => Vec::new(),
        }
    }
}

/// A document an export wrote: the format and the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exported {
    pub format: String,
    pub path: PathBuf,
}

/// How a command or a tool call ended, shown under the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutcome {
    pub ok: bool,
    pub text: String,
}

/// An estate a Create or an Import run made and the window did not open: another estate
/// was open when the run ended, or opening it was refused or failed. The door's "Open"
/// button opens it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadyEstate {
    pub config: PathBuf,
    pub estate: PathBuf,
}

impl ReadyEstate {
    /// The estate file's name.
    pub fn name(&self) -> String {
        self.estate
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
}

/// One `satz init` run behind the Create door, reset when a run starts.
///
/// `init` derives a customer's organization id, billing account and administrator
/// address from the sign-in and prints where each came from. Those lines are held
/// here, in memory, for as long as the window shows them; they are written into the
/// estate satz created and nowhere else — not into `Settings`, not into a file of this
/// app's own.
#[derive(Store, Default)]
pub struct CreateStore {
    /// the streamed output of the run, ANSI stripped
    pub log: Vec<CliLine>,
    /// a run is in progress: Create is disabled, Cancel is enabled
    pub running: bool,
    /// the command line of the running or last run, for the log header
    pub command: Option<String>,
    /// how the last run ended
    pub outcome: Option<CommandOutcome>,
    /// the estate the last run made and the window did not open
    pub ready: Option<ReadyEstate>,
}

/// The `satz import` run behind the Import door, reset when a run starts.
///
/// Same four fields as [`CreateStore`] — it is the same kind of thing, one streamed run
/// with an outcome — plus the report satz printed, which is the whole point of the run:
/// what it wrote, what it could not derive and what it left out.
///
/// The privacy rule of [`CreateStore`] holds here word for word, and a live import makes
/// it matter more: the run prints the organization id, the customer directory id, the
/// billing account and an administrator's address it derived from the sign-in. Those
/// lines live here, in memory, for as long as the window shows them; they are written
/// into the estate satz created and nowhere else — not into `Settings`, not into a file
/// of this app's own.
#[derive(Store, Default)]
pub struct ImportStore {
    /// the streamed output of the run, ANSI stripped — `satz init` too, on the two-step
    /// path, so the log is the whole sequence
    pub log: Vec<CliLine>,
    /// a run is in progress: Import is disabled, Cancel is enabled
    pub running: bool,
    /// the command line, or the two of them, of the running or last run
    pub command: Option<String>,
    /// how the last run ended
    pub outcome: Option<CommandOutcome>,
    /// satz's own import report, split out of what the import run printed
    pub report: ImportReport,
    /// the estate the last run made and the window did not open
    pub ready: Option<ReadyEstate>,
}

/// The `satz self-update` run: satz owns its own updater, so the app only runs it and
/// shows what it said. Same shape as [`CreateStore`], because it is the same kind of
/// thing — one streamed command with an outcome.
#[derive(Store, Default)]
pub struct UpdateStore {
    /// the streamed output of the run, ANSI stripped
    pub log: Vec<CliLine>,
    /// a run is in progress
    pub running: bool,
    /// the running or last run installs — it is not a `--check-only` run: while it runs
    /// no estate is opened, since its session would start on the binary being replaced
    pub installs: bool,
    /// the command line of the running or last run, for the log header
    pub command: Option<String>,
    /// how the last run ended
    pub outcome: Option<CommandOutcome>,
    /// what the last `--check-only` run found — the one the app runs once at launch, or one
    /// the operator asked for — kept for the session and cleared when an update installs
    pub found: Option<Result<SatzRelease, String>>,
    /// why no check ran at launch, when none did: the operator's satz config says
    /// `self_update_frequency = "never"`, or could not be read
    pub not_checked: Option<String>,
}

/// The look for a newer satz-studio: once at launch, and again when asked. A look reads
/// the latest release on GitHub and compares it with this build; it downloads nothing,
/// runs nothing and writes nothing, and its result is kept for the session.
#[derive(Store, Default)]
pub struct StudioLookStore {
    /// a look is in flight
    pub looking: bool,
    /// what the last look found, or why it failed, as the sentence to show
    pub outcome: Option<Result<StudioUpdate, String>>,
}

/// The run of satz's own installer, offered while no satz is found. Same shape as
/// [`UpdateStore`]: one streamed run with an outcome — here preceded by the download and
/// the check against the SHA-256 sidecar, whose lines lead the log.
#[derive(Store, Default)]
pub struct InstallStore {
    /// the streamed output of the run, ANSI stripped
    pub log: Vec<CliLine>,
    /// a run is in progress
    pub running: bool,
    /// what is being run, for the log header
    pub command: Option<String>,
    /// how the last run ended
    pub outcome: Option<CommandOutcome>,
}

#[derive(Store)]
pub struct AppStore {
    pub settings: Settings,
    pub satz: SatzStatus,
    /// the folder the Start screen walks
    pub root: Option<PathBuf>,
    pub estates: Vec<EstateSummary>,
    /// a walk is in progress
    pub discovering: bool,
    pub open: Option<OpenEstate>,
    /// the estate file a session is being opened on
    pub opening: Option<PathBuf>,
    pub nav: View,
    /// the place in [`Self::nav`] a link just led to, until the view shows it ([`go_to`])
    pub focus: Option<Focus>,
    /// the door of the Start screen the pane below the row belongs to
    pub door: Door,
    /// the command palette is over the window
    pub palette_open: bool,
    /// the palette opens on the pack review rather than its first command: a message of
    /// the reviewed pack was chosen in the drawer
    pub palette_review: bool,
    /// what waits to be shown as a toast
    pub toasts: VecDeque<Toast>,
    /// every error and warning the window reported, in full, newest last and at most
    /// [`MESSAGES_KEPT`]: their toast is only the count, and the Messages drawer lists
    /// these until they are cleared (ADR 0036)
    pub messages: Vec<Diagnostic>,
    pub drawer_open: bool,
    pub estate: EstateStore,
    /// the `satz init` run behind the Create door
    pub create: CreateStore,
    /// the `satz import` run behind the Import door
    pub import: ImportStore,
    /// the `satz self-update` run offered by the banner and Settings, and the
    /// `--check-only` run the app makes once at launch
    pub update: UpdateStore,
    /// the look for a newer satz-studio: once at launch, again from Settings
    pub studio_look: StudioLookStore,
    /// satz's installer, offered by the banner and by Settings while no satz is found
    pub install: InstallStore,
}

impl AppStore {
    pub fn new(settings: Settings) -> Self {
        let root = settings.last_root.clone();
        Self {
            settings,
            satz: SatzStatus::Unknown,
            root,
            estates: Vec::new(),
            discovering: false,
            open: None,
            opening: None,
            nav: View::default(),
            focus: None,
            door: Door::default(),
            palette_open: false,
            palette_review: false,
            toasts: VecDeque::new(),
            messages: Vec::new(),
            drawer_open: false,
            estate: EstateStore::default(),
            create: CreateStore::default(),
            import: ImportStore::default(),
            update: UpdateStore::default(),
            studio_look: StudioLookStore::default(),
            install: InstallStore::default(),
        }
    }
}

/// A place in another view that a link leads to: a pack's row in Packs, a preset's card in
/// Presets, a param's row in Estate → Params, a question's card in Decisions. [`go_to`]
/// sets it with the view; the part of the view it names takes it once it stands
/// ([`take_focus`]) — scrolls itself into view and opens what the link asked for — and
/// the shell drops one whose view the window has left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Focus {
    /// a workload pack's row, by its id under `packs_dir`: its description opens
    Pack(String),
    /// a preset's card, by its path as a `use` line names it
    Preset(String),
    /// a param's row, by the name the estate binds, `web.vm_zone` for a named use's
    Param(String),
    /// a question's card, by its subject
    Question(String),
}

impl Focus {
    /// The view the place stands in.
    pub fn view(&self) -> View {
        match self {
            Focus::Pack(_) => View::Packs,
            Focus::Preset(_) => View::Presets,
            Focus::Param(_) => View::Estate,
            Focus::Question(_) => View::Decisions,
        }
    }

    /// The `id` of the element the place is, which [`scroll_to`] finds.
    pub fn anchor(&self) -> String {
        match self {
            Focus::Pack(id) => format!("pack-{id}"),
            Focus::Preset(path) => format!("preset-{path}"),
            Focus::Param(name) => format!("param-{name}"),
            Focus::Question(subject) => format!("question-{subject}"),
        }
    }
}

/// Follow a link: open the view `focus` stands in, and leave `focus` for it to take.
pub fn go_to(app: Store<AppStore>, focus: Focus) {
    let view = focus.view();
    app.focus().set(Some(focus));
    app.nav().set(view);
}

/// Whether `place` is where a link just led: called from an effect of the row, card or
/// view that renders the place, which the read subscribes to the focus. The focus is
/// taken, so the place scrolls and opens once.
pub fn take_focus(app: Store<AppStore>, place: &Focus) -> bool {
    if app.focus().read().as_ref() != Some(place) {
        return false;
    }
    app.focus().set(None);
    true
}

/// Scroll the element whose `id` is `anchor` into the middle of the view, on the next
/// frame: after the render that opened what the link asked for.
pub fn scroll_to(anchor: &str) {
    let id = serde_json::to_string(anchor).expect("a string serializes");
    let _ = document::eval(&format!(
        "requestAnimationFrame(() => document.getElementById({id})?.scrollIntoView({{block: 'center', behavior: 'smooth'}}))"
    ));
}

/// The message the drawer selected last; the estate views scroll to it.
#[derive(Clone, Copy, PartialEq)]
pub struct DiagnosticSelection(pub Signal<Option<Diagnostic>>);

/// Hand the window one thing to say; it shows it as a toast. An error and a warning are
/// also kept in full for the Messages drawer, since their toast says only how many came
/// (ADR 0036).
pub fn toast(app: Store<AppStore>, kind: ToastKind, text: impl Into<String>) {
    let text = text.into();
    if let Some(severity) = kept_as(kind) {
        keep_message(&mut app.messages().write(), severity, text.clone());
    }
    app.toasts().write().push_back(Toast { kind, text });
}

/// The severity a toast of `kind` is kept under for the Messages drawer: an error and a
/// warning are counted in their toast, so their text is kept; a notice is its own text
/// and is not.
pub fn kept_as(kind: ToastKind) -> Option<Severity> {
    match kind {
        ToastKind::Error => Some(Severity::Error),
        ToastKind::Warning => Some(Severity::Warning),
        ToastKind::Info => None,
    }
}

/// A toast for an error or a warning the Messages drawer lists as a message of the estate
/// already — a reload's check, a write satz refused: counted in the toast and not kept a
/// second time, since the next reload is what updates the message (ADR 0036).
pub fn toast_message(app: Store<AppStore>, kind: ToastKind, text: impl Into<String>) {
    app.toasts().write().push_back(Toast {
        kind,
        text: text.into(),
    });
}

/// How many of the window's messages the drawer keeps; the oldest goes first.
pub const MESSAGES_KEPT: usize = 50;

/// `text` added to the window's messages as a message of its own, the oldest dropped past
/// [`MESSAGES_KEPT`].
pub fn keep_message(messages: &mut Vec<Diagnostic>, severity: Severity, text: String) {
    messages.push(Diagnostic {
        severity,
        ..Diagnostic::error(text, DiagSource::Window)
    });
    let over = messages.len().saturating_sub(MESSAGES_KEPT);
    messages.drain(..over);
}

/// The messages the Messages drawer lists: the estate's, then those of the reviewed pack,
/// then the window's own, newest first, each one that no message before it already
/// carries — a write satz refused is both a message of the estate and the window's
/// error, with one text. The top bar counts this list, so its number is the drawer's.
pub fn listed_messages(
    estate: &[Diagnostic],
    review: &[Diagnostic],
    window: &[Diagnostic],
) -> Vec<Diagnostic> {
    let mut listed: Vec<Diagnostic> = estate.iter().chain(review).cloned().collect();
    let own: Vec<Diagnostic> = window
        .iter()
        .rev()
        .filter(|w| !listed.iter().any(|f| f.message == w.message))
        .cloned()
        .collect();
    listed.extend(own);
    listed
}

/// [`listed_messages`] of the window as it stands.
pub fn messages_now(app: Store<AppStore>) -> Vec<Diagnostic> {
    let review = app
        .estate()
        .review()
        .read()
        .as_ref()
        .map(PackReviewState::diagnostics)
        .unwrap_or_default();
    listed_messages(
        &app.estate().diagnostics().read(),
        &review,
        &app.messages().read(),
    )
}

/// Which kind of estate it is, from satz's presets report: `None` while there is no
/// report — the estate file has not been read, or does not parse — and then no view
/// takes it for either kind.
pub fn mode_of(packs: Option<&PacksReport>) -> Option<EstateMode> {
    packs.map(|p| p.works_in)
}

/// Whether the estate holds a preset library ([`PacksReport::has_presets`]): `None`
/// while its kind is not known, and then nothing that belongs to a library is offered.
pub fn presets_of(packs: Option<&PacksReport>) -> Option<bool> {
    packs.map(PacksReport::has_presets)
}

/// The kind of the open estate ([`mode_of`]), as every view that depends on it reads it.
pub fn estate_mode(app: Store<AppStore>) -> Option<EstateMode> {
    mode_of(app.estate().model().read().as_deref().map(|m| &m.packs))
}

/// Whether the open estate holds a preset library ([`presets_of`]).
pub fn estate_presets(app: Store<AppStore>) -> Option<bool> {
    presets_of(app.estate().model().read().as_deref().map(|m| &m.packs))
}

/// What is in flight on the open estate, as [`close_refusal`] reads it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InFlight<'a> {
    /// a command is running ([`EstateStore::running`])
    pub running: bool,
    /// its command line ([`EstateStore::last_command`]), which stays after it has ended
    pub last_command: Option<&'a str>,
    /// the write in flight on the estate file ([`EstateStore::writing`])
    pub writing: Option<&'a str>,
    /// the pack command that is running ([`EstateStore::packs_busy`])
    pub packs: Option<&'a str>,
    /// the pack review or placement that is running ([`EstateStore::reviewing`])
    pub review: Option<&'a str>,
    /// the client whose configuration is being written ([`EstateStore::configuring`])
    pub configuring: Option<&'a str>,
}

/// What keeps the open estate from being closed or switched, named: the command that is
/// running in it, the write in flight on its file, a pack command, a pack review or
/// placement, or the write of a client's configuration. Closing unmounts the estate's
/// coroutine and the views, which drops the running task and kills its satz with no
/// check and no restore, so the window refuses until what runs has ended — or, for a
/// command, was cancelled. A running command is the one named where several run, since
/// Cancel reaches it. `None` when nothing runs.
pub fn close_refusal(now: &InFlight) -> Option<String> {
    if now.running {
        let what = now.last_command.unwrap_or("a command");
        return Some(format!(
            "{what} is running: the estate stays open until it has ended. Cancel stops it."
        ));
    }
    if let Some(what) = now.writing {
        return Some(format!(
            "{what} is running: the estate stays open until it has ended. Cancel stops it."
        ));
    }
    let what = match (now.packs, now.review, now.configuring) {
        (Some(packs), _, _) => packs.to_string(),
        (None, Some(review), _) => review.to_string(),
        (None, None, Some(client)) => {
            format!("the configuration of {client} is being written")
        }
        (None, None, None) => return None,
    };
    Some(format!(
        "{what}: the estate stays open until that has ended."
    ))
}

/// [`close_refusal`] of the open estate as it stands.
pub fn close_refusal_now(app: Store<AppStore>) -> Option<String> {
    let estate = app.estate();
    close_refusal(&InFlight {
        running: estate.running().cloned(),
        last_command: estate.last_command().read().as_deref(),
        writing: estate.writing().read().as_deref(),
        packs: estate.packs_busy().cloned(),
        review: estate.reviewing().cloned(),
        configuring: estate.configuring().cloned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_primary_destination_works_on_an_estate_and_settings_is_the_one_that_does_not() {
        for view in View::PRIMARY {
            assert!(view.needs_estate(), "{view:?}");
        }
        let without: Vec<View> = View::SECONDARY
            .into_iter()
            .filter(|v| !v.needs_estate())
            .collect();
        assert_eq!(without, [View::Settings]);
    }

    /// The Start screen is where the window stands with no estate open, not a
    /// destination of the sidebar.
    #[test]
    fn the_start_screen_is_in_neither_group() {
        assert!(!View::PRIMARY.contains(&View::Start));
        assert!(!View::SECONDARY.contains(&View::Start));
    }

    #[test]
    fn no_two_destinations_share_a_label() {
        let all = [
            View::Start,
            View::Overview,
            View::Decisions,
            View::Presets,
            View::Packs,
            View::Estate,
            View::Apply,
            View::Security,
            View::Documents,
            View::Agent,
            View::Settings,
        ];
        let mut labels: Vec<&str> = all.iter().map(|v| v.label()).collect();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), all.len());
    }

    const PACKS: &str = include_str!("../../../satz-studio-core/tests/fixtures/presets-smoke.json");

    /// Without a presets report the estate is of neither kind and is not taken to hold a
    /// preset library; with one, both are what satz says.
    #[test]
    fn the_kind_is_unknown_without_a_presets_report_and_then_no_library_is_assumed() {
        assert_eq!(mode_of(None), None);
        assert_eq!(presets_of(None), None);
        // what the views make of `None`: no Presets destination
        assert!(!View::primary(presets_of(None).unwrap_or(false)).contains(&View::Presets));

        let library: PacksReport = serde_json::from_str(PACKS).unwrap();
        assert_eq!(mode_of(Some(&library)), Some(EstateMode::Organization));
        assert_eq!(presets_of(Some(&library)), Some(true));

        let mut workload = library.clone();
        workload.works_in = EstateMode::Workload;
        workload.packs.clear();
        assert_eq!(mode_of(Some(&workload)), Some(EstateMode::Workload));
        assert_eq!(presets_of(Some(&workload)), Some(false));
    }

    /// An error and a warning are counted in their toast, so both are kept for Messages
    /// under their own severity; a notice is its own text and is not kept.
    #[test]
    fn a_warning_is_kept_for_messages_as_an_error_is_and_a_notice_is_not() {
        assert_eq!(kept_as(ToastKind::Error), Some(Severity::Error));
        assert_eq!(kept_as(ToastKind::Warning), Some(Severity::Warning));
        assert_eq!(kept_as(ToastKind::Info), None);
        let mut kept = Vec::new();
        keep_message(
            &mut kept,
            Severity::Warning,
            "merge-presets: x.satz is not the library's".to_string(),
        );
        assert_eq!(kept[0].severity, Severity::Warning);
        assert_eq!(kept[0].source, DiagSource::Window);
    }

    /// The window's messages stand newest first after the estate's and the review's, and
    /// one whose text a message already carries is not listed twice.
    #[test]
    fn the_windows_messages_are_listed_newest_first_and_once() {
        let refused = Diagnostic::error(
            "satz refused the answer",
            DiagSource::Tool("satz_interview".into()),
        );
        let reviewed = Diagnostic::error(
            "the pack has no version",
            DiagSource::Command("review-preset".into()),
        );
        let mut window = Vec::new();
        for text in [
            "settings not saved: disk full",
            "satz refused the answer",
            "no pack source",
        ] {
            keep_message(&mut window, Severity::Error, text.to_string());
        }
        let listed: Vec<String> = listed_messages(
            std::slice::from_ref(&refused),
            std::slice::from_ref(&reviewed),
            &window,
        )
        .into_iter()
        .map(|d| d.message)
        .collect();
        assert_eq!(
            listed,
            [
                "satz refused the answer",
                "the pack has no version",
                "no pack source",
                "settings not saved: disk full"
            ]
        );
    }

    /// The top bar's count is the length of the drawer's list: the window's own messages
    /// and the review's count, with no estate message at all.
    #[test]
    fn the_messages_count_is_what_the_drawer_lists() {
        let mut window = Vec::new();
        keep_message(
            &mut window,
            Severity::Error,
            "publish-pack: refused".to_string(),
        );
        keep_message(
            &mut window,
            Severity::Warning,
            "merge-presets: a warning".to_string(),
        );
        let reviewed = Diagnostic::error("m", DiagSource::Command("review-preset".into()));
        assert_eq!(listed_messages(&[], &[], &[]).len(), 0);
        assert_eq!(listed_messages(&[], &[], &window).len(), 2);
        assert_eq!(listed_messages(&[], &[reviewed], &window).len(), 3);
    }

    /// The window keeps its newest messages and lets the oldest go.
    #[test]
    fn the_window_keeps_its_newest_messages() {
        let mut kept = Vec::new();
        for n in 0..MESSAGES_KEPT + 3 {
            keep_message(&mut kept, Severity::Error, format!("error {n}"));
        }
        assert_eq!(kept.len(), MESSAGES_KEPT);
        assert_eq!(kept[0].message, "error 3");
    }

    /// A running command keeps the estate open and is named; so does a write in flight;
    /// a command that has ended keeps nothing, though its command line is still shown.
    #[test]
    fn an_estate_is_not_closed_while_a_command_or_a_write_runs() {
        let adopt = "satz --config /estates/acme adopt C0example.satz --execute --import";
        let ended = InFlight {
            last_command: Some(adopt),
            ..InFlight::default()
        };
        assert_eq!(close_refusal(&ended), None);
        assert_eq!(close_refusal(&InFlight::default()), None);
        let running = close_refusal(&InFlight {
            running: true,
            ..ended
        })
        .unwrap();
        assert_eq!(
            running,
            format!(
                "{adopt} is running: the estate stays open until it has ended. Cancel stops it."
            )
        );
        let writing = close_refusal(&InFlight {
            writing: Some("satz_interview"),
            ..ended
        })
        .unwrap();
        assert!(
            writing.starts_with("satz_interview is running"),
            "{writing}"
        );
        // a running command is the one named, since Cancel reaches it
        let both = close_refusal(&InFlight {
            running: true,
            writing: Some("satz adopt"),
            packs: Some("a pack is being fetched"),
            ..ended
        })
        .unwrap();
        assert!(both.starts_with(adopt), "{both}");
    }

    /// A pack command, a pack review or placement and the write of a client's
    /// configuration each keep the estate open, and the refusal names which one runs.
    #[test]
    fn an_estate_is_not_closed_while_a_pack_command_a_review_or_a_configuration_write_runs() {
        let stays = ": the estate stays open until that has ended.";
        let packs = close_refusal(&InFlight {
            packs: Some("a pack is being fetched"),
            ..InFlight::default()
        });
        assert_eq!(packs, Some(format!("a pack is being fetched{stays}")));
        let review = close_refusal(&InFlight {
            review: Some("a pack is being reviewed"),
            ..InFlight::default()
        });
        assert_eq!(review, Some(format!("a pack is being reviewed{stays}")));
        let configuring = close_refusal(&InFlight {
            configuring: Some("Claude Code"),
            ..InFlight::default()
        });
        assert_eq!(
            configuring,
            Some(format!(
                "the configuration of Claude Code is being written{stays}"
            ))
        );
        // none of them offers Cancel: only a command has one
        for said in [packs, review, configuring] {
            assert!(!said.unwrap().contains("Cancel"));
        }
        // the pack command is named before the review, the review before the client
        let all = close_refusal(&InFlight {
            packs: Some("a pack is being published"),
            review: Some("a pack is being reviewed"),
            configuring: Some("Claude Code"),
            ..InFlight::default()
        })
        .unwrap();
        assert!(all.starts_with("a pack is being published"), "{all}");
    }

    /// An organization's estate has Presets and Packs; an estate without a preset library
    /// has every other destination, Packs among them.
    #[test]
    fn an_estate_without_presets_has_every_primary_destination_but_presets() {
        assert_eq!(View::primary(true), View::PRIMARY);
        let workload = View::primary(false);
        assert!(!workload.contains(&View::Presets) && workload.contains(&View::Packs));
        assert_eq!(workload.len(), View::PRIMARY.len() - 1);
        assert_eq!(
            (View::Presets.label(), View::Packs.label()),
            ("Presets", "Packs")
        );
    }
}
