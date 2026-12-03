//! The Apply destination: the estate's way to the organization. Who runs it — the
//! sign-in check, `satz_whoami` — then the phases of the work, one card each, in two
//! groups ([`GROUPS`], [`PHASES`]): the first setup, once for an organization's estate —
//! the bootstrap and the state's move — and what every change walks — the check, the HCL
//! code and its folder, the plan and the apply. The first setup, once done, is one line
//! that opens on a click. A phase's card says what it is for and when it is needed, what
//! the app knows of its state, and — where the app knows that the phase before it is not
//! done — what comes first; under that, each of its commands with its fields, the command
//! line they build, the button that copies it for a terminal and the button that runs it
//! ([ADR 0028](../../../../docs/adr/0028-apply-is-one-destination-and-starts-with-who-is-signed-in.md),
//! [ADR 0043](../../../../docs/adr/0043-apply-is-the-workflows-phases-each-a-card-with-its-commands.md),
//! [ADR 0044](../../../../docs/adr/0044-apply-is-two-groups-the-first-setup-and-every-change.md)).
//!
//! `transpile`, `hcl-init` and `plan` run in the app. The three that change a live
//! organization run in your terminal: `apply` because the tool's approval prompt is the
//! safety step, `bootstrap` because it creates the bootstrap's resources as you, and `migrate` because it
//! rewrites the estate and copies the state to the other backend without asking
//! ([ADR 0006](../../../../docs/adr/0006-apply-and-bootstrap-run-in-the-users-terminal.md),
//! [ADR 0012](../../../../docs/adr/0012-migrate-hands-off-to-the-terminal.md)).
//!
//! `update-prerequisites` is the one command here that can WRITE. Its row runs it
//! `--report-only`, because a command cannot rewrite the estate under the window; the
//! writing run is the Check card's own button, which goes through satz's own writer under
//! the estate's write lock and is followed by a reload, like every other write.

use std::collections::HashMap;
use std::path::Path;

use dioxus::prelude::*;
use dioxus_icons::lucide::{
    ChevronDown, ChevronUp, CircleAlert, CircleArrowRight, CircleCheck, CircleDashed, CircleUser,
    FolderCog, Landmark, LogIn, NotebookPen, RefreshCw, Repeat, UserX,
};
use satz_studio_core::agent;
use satz_studio_core::diag::Severity;
use satz_studio_core::estate::HclState;
use satz_studio_core::satz::reports::{EstateMode, WhoamiReport};

use crate::components::badge::{Badge, BadgeVariant};
use crate::components::button::{Button, ButtonVariant};
use crate::components::card::{Card, CardContent, CardDescription, CardHeader};
use crate::components::collapsible::{Collapsible, CollapsibleContent, CollapsibleTrigger};
use crate::components::progress::Progress;
use crate::state::{
    AppStore, AppStoreStoreExt, CommandOutcome, EstateAction, EstateStoreStoreExt, Running, SignIn,
    ToastKind, command_line, estate_mode, estate_writes, is_running, start, toast,
};
use crate::views::commands::{CommandLog, CommandRow, apply_steps, spec_of};
use crate::widgets::{CommandButton, Tip};

/// The command that signs in, as satz's own refusal names it.
const SIGN_IN: &str = "gcloud auth application-default login";

/// The phases of the way to the organization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PhaseId {
    Bootstrap,
    Move,
    Check,
    Transpile,
    Plan,
}

/// The two groups the phases are walked in: the first setup, once for an organization's
/// estate, and the walk every change to the estate takes, again and again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GroupId {
    FirstSetup,
    EveryChange,
}

/// One group: its title and the sentence that says when it is walked.
#[derive(Debug, PartialEq, Eq)]
pub struct Group {
    pub id: GroupId,
    pub title: &'static str,
    pub purpose: &'static str,
}

/// Both groups, in the order Apply shows them ([ADR 0044](../../../../docs/adr/0044-apply-is-two-groups-the-first-setup-and-every-change.md)).
pub const GROUPS: &[Group] = &[
    Group {
        id: GroupId::FirstSetup,
        title: "First setup",
        purpose: "Once, for the organization's estate: the bootstrap creates the state bucket, and the state moves into it.",
    },
    Group {
        id: GroupId::EveryChange,
        title: "Every change",
        purpose: "After every change to the estate — a preset or a pack switched on or off, a param changed, a role or an API declared: the check, the HCL code, the plan and the apply.",
    },
];

/// One phase: its group, its title, the sentence that says what it is for and when it is
/// needed, and its commands in the order they run, each with the line that says what it
/// does.
#[derive(Debug, PartialEq, Eq)]
pub struct Phase {
    pub id: PhaseId,
    pub group: GroupId,
    pub title: &'static str,
    pub purpose: &'static str,
    pub commands: &'static [(&'static str, &'static str)],
}

/// Every phase, in the order Apply shows them: the first setup's, then those of every
/// change. Which of them an estate is offered is [`phases`]; their commands, one after the
/// other, are the steps of `APPLY` in its order.
pub const PHASES: &[Phase] = &[
    Phase {
        id: PhaseId::Bootstrap,
        group: GroupId::FirstSetup,
        title: "Bootstrap",
        purpose: "The one-time first setup of the organization, done as you with your own rights — once, for the organization's estate, before its first apply.",
        commands: &[
            (
                "bootstrap-check",
                "Shows what the bootstrap would create, who you are signed in as and the prerequisites; it creates nothing.",
            ),
            (
                "bootstrap",
                "Creates the folder, the infrastructure project, the billing link, the core APIs and the state bucket, as you — runs in your terminal.",
            ),
        ],
    },
    Phase {
        id: PhaseId::Move,
        group: GroupId::FirstSetup,
        title: "Move the state",
        purpose: "Moves the state between this computer and the state bucket — once, for the organization's estate, after the bootstrap.",
        commands: &[(
            "migrate",
            "Binds deployment_mode in the estate, transpiles again and copies the state to the other backend — runs in your terminal.",
        )],
    },
    Phase {
        id: PhaseId::Check,
        group: GroupId::EveryChange,
        title: "Check",
        purpose: "Whether the estate transpiles and declares the roles and APIs it needs — first, and after every change.",
        commands: &[
            (
                "transpile-check",
                "Transpiles the estate in memory and writes nothing: it transpiles, or the error says why.",
            ),
            (
                "update-prerequisites",
                "Lists the prerequisites the estate needs and does not declare yet; nothing is written.",
            ),
        ],
    },
    Phase {
        id: PhaseId::Transpile,
        group: GroupId::EveryChange,
        title: "Transpile and initialize",
        purpose: "Writes the HCL code and prepares its folder for OpenTofu — after every change to the estate.",
        commands: &[
            (
                "transpile",
                "Writes the HCL code from the estate into the hcl folder.",
            ),
            (
                "hcl-init",
                "Runs OpenTofu's init in the hcl folder: it fetches the providers and connects to the state.",
            ),
        ],
    },
    Phase {
        id: PhaseId::Plan,
        group: GroupId::EveryChange,
        title: "Plan and apply",
        purpose: "Shows what would change in the cloud, then carries it out — after every change, once the HCL code is written and initialized.",
        commands: &[
            (
                "plan",
                "Lists what an apply would create, change or delete; nothing changes.",
            ),
            (
                "apply",
                "Applies the changes — runs in your terminal, where OpenTofu asks for approval.",
            ),
        ],
    },
];

/// The phases an estate of `mode` is offered, in order: those whose commands are its
/// steps ([`apply_steps`], the rule the palette reads too). A workload estate, and one
/// whose kind is not known, walk without the bootstrap and the state's move.
pub fn phases(mode: Option<EstateMode>) -> Vec<&'static Phase> {
    let steps = apply_steps(mode);
    PHASES
        .iter()
        .filter(|p| p.commands.iter().all(|(id, _)| steps.contains(id)))
        .collect()
}

/// The groups an estate of `mode` is offered, in order, each with its phases ([`phases`]):
/// a group none of whose phases is offered is left out, so a workload estate, and one
/// whose kind is not known, have no first setup.
pub fn groups(mode: Option<EstateMode>) -> Vec<(&'static Group, Vec<&'static Phase>)> {
    let shown = phases(mode);
    GROUPS
        .iter()
        .map(|g| {
            let of: Vec<&'static Phase> =
                shown.iter().copied().filter(|p| p.group == g.id).collect();
            (g, of)
        })
        .filter(|(_, of)| !of.is_empty())
        .collect()
}

/// What the app knows of the estate's way, read from the store and nothing run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts<'a> {
    pub mode: Option<EstateMode>,
    /// the reload's transpile found no error
    pub transpiles: bool,
    /// the reload's transpile found no prerequisite missing
    pub prerequisites_declared: bool,
    pub hcl: HclState,
    /// `deployment_mode` as the estate bound it when it was opened
    pub deployment_mode: Option<&'a str>,
    /// how the last `plan` the log holds ended, if the log holds one
    pub last_plan: Option<bool>,
}

/// How a status reads: done, not done yet, or an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Done,
    Open,
    Error,
}

/// What a phase's card says of its state: one badge per fact the app knows, nothing for
/// what it does not — the bootstrap leaves no trace the app reads, and a plan none
/// before the log holds one.
pub fn status(phase: PhaseId, facts: &Facts) -> Vec<(Tone, String)> {
    let done = |yes: bool| if yes { Tone::Done } else { Tone::Open };
    let said = |tone: Tone, text: &str| (tone, text.to_string());
    match phase {
        PhaseId::Check => vec![
            if facts.transpiles {
                said(Tone::Done, "transpiles")
            } else {
                said(Tone::Error, "does not transpile")
            },
            said(
                done(facts.prerequisites_declared),
                prerequisites_badge(facts.mode, facts.prerequisites_declared),
            ),
        ],
        PhaseId::Bootstrap => vec![],
        PhaseId::Transpile => vec![
            said(
                done(facts.hcl.transpiled),
                if facts.hcl.transpiled {
                    "main.tf written"
                } else {
                    "not transpiled"
                },
            ),
            said(
                done(facts.hcl.initialised),
                if facts.hcl.initialised {
                    "initialized"
                } else {
                    "not initialized"
                },
            ),
        ],
        PhaseId::Plan => match facts.last_plan {
            Some(true) => vec![said(Tone::Done, "the last plan ran without error")],
            Some(false) => vec![said(Tone::Error, "the last plan failed")],
            None => vec![],
        },
        PhaseId::Move => match facts.deployment_mode {
            Some("cloud") => vec![said(Tone::Done, "state in the state bucket")],
            // satz takes local mode when the estate binds none
            Some("local") | None => vec![said(Tone::Open, "state on this computer")],
            Some(_) => vec![],
        },
    }
}

/// What comes first, where the app knows that the phase before this one is not done: an
/// estate that does not transpile writes no HCL code, and a plan needs the HCL code
/// written and initialized. Nothing where the app does not know.
pub fn next_hint(phase: PhaseId, facts: &Facts) -> Option<&'static str> {
    match phase {
        PhaseId::Transpile if !facts.transpiles => {
            Some("Fix the errors first: the estate does not transpile, and Messages says why.")
        }
        PhaseId::Plan if !facts.hcl.transpiled => {
            Some("Transpile first: the hcl folder holds no main.tf yet.")
        }
        PhaseId::Plan if !facts.hcl.initialised => {
            Some("Initialize first: hcl-init has not run in the hcl folder.")
        }
        _ => None,
    }
}

/// How the last `plan` the log holds ended: `Some(ok)` when the log's command is `satz
/// --config <dir> plan …` and it has ended; `None` when the log holds another command or
/// none, or the plan still runs.
pub fn last_plan(
    dir: &Path,
    last_command: Option<&str>,
    outcome: Option<&CommandOutcome>,
) -> Option<bool> {
    let plan = command_line(dir, &["plan".to_string()]);
    let last = last_command?;
    let is_plan = last == plan || last.starts_with(&format!("{plan} "));
    if is_plan { outcome.map(|o| o.ok) } else { None }
}

/// Whether the sign-in card opens on its lines: when it needs attention — nobody is
/// signed in, or somebody is and the estate cannot run — and closed on its headline
/// otherwise.
pub fn sign_in_open(sign_in: Option<&SignIn>) -> bool {
    sign_in_headline(sign_in).1
}

/// Which of the `shown` phases — one group's, as Apply asks it — open on their commands,
/// by default: one whose status says it failed, and the first one whose status says it
/// is not done. A phase the app knows nothing of says neither. When nothing points at a
/// phase, Check is open, where it is one of them.
pub fn opened(shown: &[&Phase], facts: &Facts) -> Vec<bool> {
    let said: Vec<Vec<Tone>> = shown
        .iter()
        .map(|p| status(p.id, facts).into_iter().map(|(t, _)| t).collect())
        .collect();
    let first = said
        .iter()
        .position(|tones| tones.iter().any(|t| *t != Tone::Done));
    let mut open: Vec<bool> = said
        .iter()
        .enumerate()
        .map(|(i, tones)| tones.contains(&Tone::Error) || Some(i) == first)
        .collect();
    if !open.contains(&true)
        && let Some(check) = shown.iter().position(|p| p.id == PhaseId::Check)
    {
        open[check] = true;
    }
    // The bootstrap leaves nothing the app reads, so its status says neither done nor
    // not; while the state is not in the bucket the bootstrap creates, the first setup is
    // not done, and its first step is the bootstrap — it opens with the move
    if let Some(bootstrap) = shown.iter().position(|p| p.id == PhaseId::Bootstrap)
        && !first_setup_done(facts)
    {
        open[bootstrap] = true;
    }
    open
}

/// Whether every fact the app holds of a phase says it is done: a status of at least one
/// badge, each of them done. A phase the app knows nothing of is not done.
pub fn phase_done(phase: PhaseId, facts: &Facts) -> bool {
    let said = status(phase, facts);
    !said.is_empty() && said.iter().all(|(t, _)| *t == Tone::Done)
}

/// Whether the first setup is done: the state is in the state bucket the bootstrap
/// created — `deployment_mode = "cloud"`, as the estate bound it when it was opened, the
/// fact the Overview's bootstrap row rests on and the Move phase's status says. Only an
/// organization's estate has a first setup; a workload estate's, and one whose kind is not
/// known, is never done, and Apply offers neither one ([`groups`]).
pub fn first_setup_done(facts: &Facts) -> bool {
    facts.mode == Some(EstateMode::Organization) && phase_done(PhaseId::Move, facts)
}

/// Whether a group opens on its phases, by default: the first setup while it is not done,
/// and every change always — so with the first setup done, the first setup is one line
/// and the page opens on every change.
pub fn group_open(group: GroupId, facts: &Facts) -> bool {
    match group {
        GroupId::FirstSetup => !first_setup_done(facts),
        GroupId::EveryChange => true,
    }
}

/// What a group's header line says beside its title: why it is done, for a first setup
/// that is — the Move phase's own badge — else the sentence of when it is walked.
pub fn group_reason(group: &Group, facts: &Facts) -> String {
    match group.id {
        GroupId::FirstSetup if first_setup_done(facts) => status(PhaseId::Move, facts)
            .into_iter()
            .map(|(_, text)| text)
            .collect::<Vec<_>>()
            .join(", "),
        _ => group.purpose.to_string(),
    }
}

/// The state badge of the prerequisites. A workload estate's roles are the organization's
/// to grant and are not checked (satz's ADR 0101), so what it can lack is an API; an
/// estate whose kind is not known is said to lack neither in particular.
pub fn prerequisites_badge(mode: Option<EstateMode>, declared: bool) -> &'static str {
    match (mode, declared) {
        (Some(EstateMode::Workload), true) => "APIs declared",
        (Some(EstateMode::Workload), false) => "APIs not declared",
        (Some(EstateMode::Organization), true) => "rights declared",
        (Some(EstateMode::Organization), false) => "rights not declared",
        (None, true) => "prerequisites declared",
        (None, false) => "prerequisites not declared",
    }
}

/// What Apply says above its phases about the ones it does not offer; nothing for an
/// organization's estate, which is offered every phase.
pub fn steps_note(mode: Option<EstateMode>) -> Option<&'static str> {
    match mode {
        Some(EstateMode::Organization) => None,
        Some(EstateMode::Workload) => Some(
            "This is a workload estate: the bootstrap and the state's move to another backend are the organization's, and are not offered here.",
        ),
        None => Some(
            "The kind of this estate is not known until the estate file is read: the bootstrap and the state's move to another backend are an organization's estate's, and are not offered until then.",
        ),
    }
}

/// What the sign-in card says in its first line, and whether it is an error.
pub fn sign_in_headline(sign_in: Option<&SignIn>) -> (String, bool) {
    match sign_in {
        None | Some(SignIn::Checking) => ("Checking who is signed in…".to_string(), false),
        Some(SignIn::Refused(_)) => ("Not signed in".to_string(), true),
        Some(SignIn::Known(report)) => match (report.ready(), report.adc.account.as_deref()) {
            (Some(false), _) => ("Signed in, and the estate cannot run".to_string(), true),
            (_, Some(account)) => (format!("Signed in as {account}"), false),
            (_, None) => ("Signed in".to_string(), false),
        },
    }
}

/// The lines under the headline: what the estate runs as, the project its calls are
/// billed to, and the permission test — each with whether it is in order.
pub fn sign_in_lines(report: &WhoamiReport) -> Vec<(String, bool)> {
    let mut lines = Vec::new();
    if let Some(estate) = &report.estate {
        match (&estate.service_account, estate.impersonated) {
            (Some(account), true) => lines.push((
                match estate.may_impersonate {
                    Some(false) => format!(
                        "The estate runs as {account}, and you are not signed in as someone who may act as it"
                    ),
                    _ => format!("The estate runs as {account}"),
                },
                estate.may_impersonate != Some(false),
            )),
            _ => lines.push((
                format!(
                    "The estate runs as the signed-in identity itself ({} mode)",
                    estate.deployment_mode
                ),
                true,
            )),
        }
        if let Some(error) = &estate.error {
            lines.push((error.clone(), false));
        }
    }
    if let Some(quota) = &report.quota_project {
        lines.push((
            match quota.reachable {
                Some(false) => format!(
                    "Calls are billed to {}, which your sign-in cannot reach",
                    quota.id
                ),
                _ => format!("Calls are billed to {}", quota.id),
            },
            quota.reachable != Some(false),
        ));
        if let Some(error) = &quota.error {
            lines.push((error.clone(), false));
        }
    }
    if let Some(p) = &report.permissions {
        lines.push((
            match p.missing.len() {
                0 => format!("{} permissions tested, none missing", p.tested),
                n => format!(
                    "{} permissions tested, {n} missing — Messages names each",
                    p.tested
                ),
            },
            p.missing.is_empty(),
        ));
    }
    lines
}

#[component]
pub fn ApplyView() -> Element {
    let app = use_context::<Store<AppStore>>();
    let handle = use_coroutine_handle::<EstateAction>();
    let open = app.open().cloned();
    let hcl = app.estate().hcl().cloned();
    let diagnostics = app.estate().diagnostics().cloned();
    let loading = app.estate().loading().cloned();
    let sign_in = app.estate().sign_in().cloned();
    let last_command = app.estate().last_command().cloned();
    let outcome = app.estate().outcome().cloned();
    // what the operator opened or closed; a card nobody toggled follows its default
    let mut signin_choice = use_signal(|| None::<bool>);
    let mut group_choice = use_signal(HashMap::<GroupId, bool>::new);
    let mut phase_choice = use_signal(HashMap::<PhaseId, bool>::new);
    // asked once per estate when the destination is entered, never at open: the check
    // mints a token, which is a network call
    use_effect(move || {
        if app.estate().sign_in().peek().is_none() {
            handle.send(EstateAction::CheckSignIn);
        }
    });
    let Some(open) = open else {
        return rsx! {};
    };
    let dir = open.session.dir.hcl_dir().display().to_string();
    let prerequisites: Vec<String> = diagnostics
        .iter()
        .filter(|d| d.kind.as_deref() == Some("prerequisites") && d.severity != Severity::Info)
        .map(|d| d.message.clone())
        .collect();
    let (headline, failed) = sign_in_headline(sign_in.as_ref());
    let mode = estate_mode(app);
    let workload = mode == Some(EstateMode::Workload);
    let facts = Facts {
        mode,
        transpiles: !diagnostics.iter().any(|d| d.severity == Severity::Error),
        prerequisites_declared: prerequisites.is_empty(),
        hcl,
        deployment_mode: open.deployment_mode.as_deref(),
        last_plan: last_plan(&open.dir, last_command.as_deref(), outcome.as_ref()),
    };

    let shown = groups(mode);
    let signin_open = signin_choice().unwrap_or(sign_in_open(sign_in.as_ref()));

    rsx! {
        div { class: "view apply",
            h1 { class: "view__title", "Apply" }
            p { class: "view__lead", "The estate's way to the organization: who runs it, then the first setup, done once, and what every change walks — each phase with its commands." }

            Card {
                Collapsible {
                    class: "apply__phase",
                    open: signin_open,
                    on_open_change: move |now: bool| signin_choice.set(Some(now)),
                    CardHeader {
                        header { class: "apply__head",
                            if failed { UserX { size: 22 } } else { CircleUser { size: 22 } }
                            div { class: "apply__toggle", CollapsibleTrigger {
                                r#as: {
                                    let headline = headline.clone();
                                    move |mut trigger: Vec<Attribute>| {
                                        let title = if signin_open { "Hide what the sign-in check found" } else { "Show what the sign-in check found" };
                                        trigger.push(Attribute::new("title", title, None, false));
                                        rsx! {
                                            Button {
                                                variant: ButtonVariant::Ghost,
                                                attributes: trigger,
                                                span { class: "apply__title", class: if failed { "apply__title--error" }, "{headline}" }
                                                if signin_open { ChevronUp { size: 16 } } else { ChevronDown { size: 16 } }
                                            }
                                        }
                                    }
                                },
                            } }
                            span { class: "grow" }
                            CommandButton {
                                variant: ButtonVariant::Ghost,
                                running: sign_in == Some(SignIn::Checking),
                                icon: rsx! { RefreshCw { size: 16 } },
                                onclick: move |_| handle.send(EstateAction::CheckSignIn),
                                "Check again"
                            }
                        }
                    }
                    CollapsibleContent {
                        CardContent {
                            match &sign_in {
                                None | Some(SignIn::Checking) => rsx! { Progress { value: None::<f64>, "aria-label": "working" } },
                                Some(SignIn::Refused(text)) => rsx! {
                                    p { class: "apply__line apply__line--error", "{text}" }
                                    p { class: "apply__note",
                                        "The steps that call Google will fail until you are signed in. \"Sign in\" runs "
                                        code { "{SIGN_IN}" }
                                        " in your terminal, which opens the browser; when it has finished, \"Check again\"."
                                    }
                                    div { class: "apply__actions",
                                        Button {
                                            onclick: {
                                                let dir = open.dir.clone();
                                                move |_| match agent::start(SIGN_IN, &dir) {
                                                    Ok(_) => toast(app, ToastKind::Info, format!("{SIGN_IN} started in your terminal")),
                                                    Err(e) => toast(app, ToastKind::Error, e.to_string()),
                                                }
                                            },
                                            LogIn { size: 16 }
                                            "Sign in"
                                        }
                                    }
                                },
                                Some(SignIn::Known(report)) => rsx! {
                                    for (i, (line, ok)) in sign_in_lines(report).into_iter().enumerate() {
                                        p { key: "{i}", class: "apply__line", class: if !ok { "apply__line--error" },
                                            if ok { CircleCheck { size: 18 } } else { CircleAlert { size: 18 } }
                                            "{line}"
                                        }
                                    }
                                    if let Some(note) = &report.note {
                                        p { class: "apply__note", "{note}" }
                                    }
                                },
                            }
                        }
                    }
                }
            }

            if let Some(note) = steps_note(mode) {
                p { class: "view__lead", "{note}" }
            }

            for (group, of) in shown {
                {
                    let gid = group.id;
                    let group_is_open = group_choice().get(&gid).copied().unwrap_or(group_open(gid, &facts));
                    let reason = group_reason(group, &facts);
                    let setup_done = gid == GroupId::FirstSetup && first_setup_done(&facts);
                    let open_by_default = opened(&of, &facts);
                    rsx! {
                        Collapsible {
                            key: "{group.title}",
                            class: "apply__group",
                            open: group_is_open,
                            on_open_change: move |now: bool| { group_choice.write().insert(gid, now); },
                            header { class: "apply__group-head",
                                match gid {
                                    GroupId::FirstSetup if setup_done => rsx! { CircleCheck { size: 22 } },
                                    GroupId::FirstSetup => rsx! { Landmark { size: 22 } },
                                    GroupId::EveryChange => rsx! { Repeat { size: 22 } },
                                }
                                h2 { class: "apply__toggle", CollapsibleTrigger {
                                    r#as: move |mut trigger: Vec<Attribute>| {
                                        let title = if group_is_open { format!("Hide {}", group.title) } else { format!("Show {}", group.title) };
                                        trigger.push(Attribute::new("title", title, None, false));
                                        rsx! {
                                            Button {
                                                variant: ButtonVariant::Ghost,
                                                attributes: trigger,
                                                span { class: "apply__group-title", "{group.title}" }
                                                if group_is_open { ChevronUp { size: 16 } } else { ChevronDown { size: 16 } }
                                            }
                                        }
                                    },
                                } }
                                span { class: "apply__reason", "{reason}" }
                            }
                            CollapsibleContent {
                                for (i, phase) in of.iter().copied().enumerate() {
                                    {
                                        let id = phase.id;
                                        let is_open = phase_choice().get(&id).copied().unwrap_or(open_by_default[i]);
                                        let done = phase_done(id, &facts);
                                        let said = status(id, &facts);
                                        rsx! {
                                            Card { key: "{phase.title}",
                                                Collapsible {
                                                    class: "apply__phase",
                                                    open: is_open,
                                                    on_open_change: move |now: bool| { phase_choice.write().insert(id, now); },
                                                    CardHeader {
                                                        div { class: "apply__phase-head",
                                                            if done {
                                                                CircleCheck { size: 18 }
                                                            }
                                                            div { class: "apply__toggle", CollapsibleTrigger {
                                                                r#as: move |mut trigger: Vec<Attribute>| {
                                                                    let title = if is_open { format!("Hide {}", phase.title) } else { format!("Show {}", phase.title) };
                                                                    trigger.push(Attribute::new("title", title, None, false));
                                                                    rsx! {
                                                                        Button {
                                                                            variant: ButtonVariant::Ghost,
                                                                            attributes: trigger,
                                                                            span { class: "apply__title", "{i + 1} · {phase.title}" }
                                                                            if is_open { ChevronUp { size: 16 } } else { ChevronDown { size: 16 } }
                                                                        }
                                                                    }
                                                                },
                                                            } }
                                                            for (tone, text) in said {
                                                                Badge { key: "{text}", variant: if tone == Tone::Error { BadgeVariant::Destructive } else { BadgeVariant::Outline },
                                                                    match tone {
                                                                        Tone::Done => rsx! { CircleCheck { size: 12 } },
                                                                        Tone::Open => rsx! { CircleDashed { size: 12 } },
                                                                        Tone::Error => rsx! { CircleAlert { size: 12 } },
                                                                    }
                                                                    "{text}"
                                                                }
                                                            }
                                                        }
                                                        if let Some(hint) = next_hint(id, &facts) {
                                                            p { class: "apply__next", CircleArrowRight { size: 16 } "{hint}" }
                                                        }
                                                    }
                                                    CollapsibleContent {
                                                        CardContent {
                                                            CardDescription { "{phase.purpose}" }
                                                            if id == PhaseId::Transpile {
                                                                div { class: "apply__hcl",
                                                                    FolderCog { size: 18 }
                                                                    Tip { text: dir.clone(), code { class: "apply__dir", "{dir}" } }
                                                                }
                                                            }
                                                            if id == PhaseId::Check && !prerequisites.is_empty() {
                                                                div { class: "apply__prerequisites",
                                                                    p { class: "apply__title",
                                                                        if workload { "An API is not declared" } else { "The prerequisites are not declared" }
                                                                    }
                                                                    for (i, message) in prerequisites.iter().enumerate() {
                                                                        p { key: "{i}", class: "apply__finding", "{message}" }
                                                                    }
                                                                    if mode.is_none() {
                                                                        p { class: "apply__note", "Writing them puts what satz works out offline, from the resource types this estate transpiles to, into the estate file; the write goes through the same check and rollback as an answer." }
                                                                    } else if workload {
                                                                        p { class: "apply__note", "Writing them declares each API on the project of this estate's own that its calls are billed to, in the estate file. The roles are the organization's to grant and are not written here: the Overview's \"Needed roles\" lists them. satz works the APIs out offline, from the resource types this estate transpiles to; the write goes through the same check and rollback as an answer." }
                                                                    } else {
                                                                        p { class: "apply__note", "Writing them binds the roles on the estate account and each API on the project its calls are billed to — the infrastructure project, or the project a resource sits inside — in the estate file; an API for a project a pack declares is named, not written. satz works both out offline, from the resource types this estate transpiles to; the write goes through the same check and rollback as an answer." }
                                                                    }
                                                                    div { class: "apply__actions",
                                                                        CommandButton {
                                                                            running: is_running(app, &Running::Prerequisites),
                                                                            disabled: loading || estate_writes(app),
                                                                            icon: rsx! { NotebookPen { size: 16 } },
                                                                            onclick: move |_| start(app, handle, EstateAction::WritePrerequisites),
                                                                            "Write them into the estate"
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                            for (cmd, summary) in phase.commands.iter().copied() {
                                                                if let Some(spec) = spec_of(cmd) {
                                                                    CommandRow { key: "{cmd}", spec, summary }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            CommandLog {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::commands::{action_of, defaults, prepare};
    use satz_studio_core::satz::reports::{
        WhoamiCredential, WhoamiEstate, WhoamiPermissions, WhoamiQuotaProject,
    };
    use std::collections::BTreeMap;

    fn report() -> WhoamiReport {
        WhoamiReport {
            adc: WhoamiCredential {
                account: Some("operator@example.com".into()),
                kind: "user-adc".into(),
                file: None,
            },
            estate: Some(WhoamiEstate {
                path: "C0example.satz".into(),
                deployment_mode: "cloud".into(),
                service_account: Some("svc-iac@acme-infra-001.iam.gserviceaccount.com".into()),
                impersonated: true,
                may_impersonate: Some(true),
                error: None,
            }),
            quota_project: Some(WhoamiQuotaProject {
                id: "acme-infra-001".into(),
                reachable: Some(true),
                error: None,
            }),
            offline: false,
            note: None,
            permissions: Some(WhoamiPermissions {
                tested: 12,
                missing: vec![],
                not_tested: vec![],
            }),
        }
    }

    /// An estate with nothing done yet and nothing known of its state.
    fn facts() -> Facts<'static> {
        Facts {
            mode: Some(EstateMode::Organization),
            transpiles: true,
            prerequisites_declared: true,
            hcl: HclState::default(),
            deployment_mode: None,
            last_plan: None,
        }
    }

    fn ids(mode: Option<EstateMode>) -> Vec<PhaseId> {
        phases(mode).iter().map(|p| p.id).collect()
    }

    fn texts(phase: PhaseId, facts: &Facts) -> Vec<String> {
        status(phase, facts).into_iter().map(|(_, t)| t).collect()
    }

    /// The card's first line says who is signed in, that nobody is, or that somebody is
    /// and the estate still cannot run.
    #[test]
    fn the_headline_tells_the_three_cases_apart() {
        assert_eq!(
            sign_in_headline(None),
            ("Checking who is signed in…".to_string(), false)
        );
        assert_eq!(
            sign_in_headline(Some(&SignIn::Refused("no token".into()))),
            ("Not signed in".to_string(), true)
        );
        let ok = SignIn::Known(Box::new(report()));
        assert_eq!(
            sign_in_headline(Some(&ok)),
            ("Signed in as operator@example.com".to_string(), false)
        );
        let mut blocked = report();
        blocked.estate.as_mut().unwrap().may_impersonate = Some(false);
        assert_eq!(
            sign_in_headline(Some(&SignIn::Known(Box::new(blocked)))),
            ("Signed in, and the estate cannot run".to_string(), true)
        );
    }

    /// An organization's estate walks all five phases, the first setup's first; a workload
    /// estate, and one whose kind is not known, walk the three every estate has, under a
    /// sentence saying why.
    #[test]
    fn the_phases_follow_the_kind_of_the_estate() {
        use PhaseId::*;
        assert_eq!(
            ids(Some(EstateMode::Organization)),
            [Bootstrap, Move, Check, Transpile, Plan]
        );
        assert_eq!(ids(Some(EstateMode::Workload)), [Check, Transpile, Plan]);
        assert_eq!(ids(None), [Check, Transpile, Plan]);
        assert!(steps_note(None).unwrap().contains("not known"));
        assert!(steps_note(Some(EstateMode::Workload)).is_some());
        assert_eq!(steps_note(Some(EstateMode::Organization)), None);
    }

    /// Each phase holds its own commands, and the phases an estate is offered hold its
    /// steps, in the order they are walked — the commands the palette offers it too.
    #[test]
    fn each_phase_holds_its_commands_and_together_they_are_the_steps() {
        let of = |id: PhaseId| -> Vec<&str> {
            PHASES
                .iter()
                .find(|p| p.id == id)
                .unwrap()
                .commands
                .iter()
                .map(|(c, _)| *c)
                .collect()
        };
        assert_eq!(
            of(PhaseId::Check),
            ["transpile-check", "update-prerequisites"]
        );
        assert_eq!(of(PhaseId::Bootstrap), ["bootstrap-check", "bootstrap"]);
        assert_eq!(of(PhaseId::Transpile), ["transpile", "hcl-init"]);
        assert_eq!(of(PhaseId::Plan), ["plan", "apply"]);
        assert_eq!(of(PhaseId::Move), ["migrate"]);
        for mode in [
            Some(EstateMode::Organization),
            Some(EstateMode::Workload),
            None,
        ] {
            let walked: Vec<&str> = phases(mode)
                .iter()
                .flat_map(|p| p.commands.iter().map(|(c, _)| *c))
                .collect();
            assert_eq!(walked, apply_steps(mode), "{mode:?}");
        }
        for phase in PHASES {
            for (id, summary) in phase.commands {
                assert!(spec_of(id).is_some(), "{id}");
                assert!(summary.ends_with('.'), "{id}: {summary}");
            }
        }
    }

    /// The external commands say so in their line: they run in your terminal.
    #[test]
    fn a_command_of_the_terminal_says_so_in_its_line() {
        for phase in PHASES {
            for (id, summary) in phase.commands {
                assert_eq!(
                    spec_of(id).unwrap().external,
                    summary.contains("runs in your terminal"),
                    "{id}"
                );
            }
        }
    }

    /// A workload estate's badge speaks of APIs alone: its roles are the organization's
    /// to grant and are never declared in it; an estate of unknown kind names neither.
    #[test]
    fn the_check_says_whether_it_transpiles_and_what_is_declared() {
        let f = facts();
        assert_eq!(
            status(PhaseId::Check, &f),
            [
                (Tone::Done, "transpiles".to_string()),
                (Tone::Done, "rights declared".to_string())
            ]
        );
        let broken = Facts {
            transpiles: false,
            prerequisites_declared: false,
            mode: Some(EstateMode::Workload),
            ..facts()
        };
        assert_eq!(
            status(PhaseId::Check, &broken),
            [
                (Tone::Error, "does not transpile".to_string()),
                (Tone::Open, "APIs not declared".to_string())
            ]
        );
        for declared in [true, false] {
            assert!(prerequisites_badge(Some(EstateMode::Workload), declared).starts_with("APIs"));
            assert!(
                prerequisites_badge(Some(EstateMode::Organization), declared).starts_with("rights")
            );
            assert!(prerequisites_badge(None, declared).starts_with("prerequisites"));
        }
    }

    /// Each status is a fact the app holds, and a phase it knows nothing of says nothing.
    #[test]
    fn the_status_of_each_phase_is_what_the_app_knows() {
        let mut f = facts();
        assert_eq!(
            texts(PhaseId::Transpile, &f),
            ["not transpiled", "not initialized"]
        );
        f.hcl = HclState {
            transpiled: true,
            initialised: true,
        };
        assert_eq!(
            texts(PhaseId::Transpile, &f),
            ["main.tf written", "initialized"]
        );
        assert!(status(PhaseId::Bootstrap, &f).is_empty());
        assert!(status(PhaseId::Plan, &f).is_empty());
        f.last_plan = Some(true);
        assert_eq!(
            texts(PhaseId::Plan, &f),
            ["the last plan ran without error"]
        );
        f.last_plan = Some(false);
        assert_eq!(
            status(PhaseId::Plan, &f),
            [(Tone::Error, "the last plan failed".to_string())]
        );
        assert_eq!(texts(PhaseId::Move, &f), ["state on this computer"]);
        f.deployment_mode = Some("local");
        assert_eq!(texts(PhaseId::Move, &f), ["state on this computer"]);
        f.deployment_mode = Some("cloud");
        assert_eq!(texts(PhaseId::Move, &f), ["state in the state bucket"]);
        f.deployment_mode = Some("elsewhere");
        assert!(status(PhaseId::Move, &f).is_empty());
    }

    /// A hint names what comes first only where the app knows the phase before is not
    /// done: no HCL code without a transpiling estate, no plan without the HCL code
    /// written and initialized.
    #[test]
    fn a_hint_names_what_comes_first() {
        let mut f = facts();
        assert_eq!(
            next_hint(PhaseId::Plan, &f),
            Some("Transpile first: the hcl folder holds no main.tf yet.")
        );
        f.hcl.transpiled = true;
        assert_eq!(
            next_hint(PhaseId::Plan, &f),
            Some("Initialize first: hcl-init has not run in the hcl folder.")
        );
        f.hcl.initialised = true;
        assert_eq!(next_hint(PhaseId::Plan, &f), None);
        assert_eq!(next_hint(PhaseId::Transpile, &f), None);
        f.transpiles = false;
        assert!(
            next_hint(PhaseId::Transpile, &f)
                .unwrap()
                .contains("does not transpile")
        );
        for id in [PhaseId::Check, PhaseId::Bootstrap, PhaseId::Move] {
            assert_eq!(next_hint(id, &facts()), None, "{id:?}");
        }
    }

    /// The sign-in card opens on its lines only when it needs attention: nobody is
    /// signed in, or the estate cannot run.
    #[test]
    fn the_sign_in_card_opens_when_it_needs_attention() {
        assert!(!sign_in_open(None));
        assert!(!sign_in_open(Some(&SignIn::Checking)));
        assert!(sign_in_open(Some(&SignIn::Refused("no token".into()))));
        assert!(!sign_in_open(Some(&SignIn::Known(Box::new(report())))));
        let mut blocked = report();
        blocked.estate.as_mut().unwrap().may_impersonate = Some(false);
        assert!(sign_in_open(Some(&SignIn::Known(Box::new(blocked)))));
    }

    /// An organization's estate has two groups, the first setup — Bootstrap, then Move
    /// the state — and every change — Check, Transpile and initialize, Plan and apply; a
    /// workload estate, and one whose kind is not known, every change alone.
    #[test]
    fn an_organization_s_estate_has_a_first_setup_and_every_change() {
        use PhaseId::*;
        let of = |mode: Option<EstateMode>| -> Vec<(GroupId, Vec<PhaseId>)> {
            groups(mode)
                .into_iter()
                .map(|(g, phases)| (g.id, phases.iter().map(|p| p.id).collect()))
                .collect()
        };
        assert_eq!(
            of(Some(EstateMode::Organization)),
            [
                (GroupId::FirstSetup, vec![Bootstrap, Move]),
                (GroupId::EveryChange, vec![Check, Transpile, Plan]),
            ]
        );
        for mode in [Some(EstateMode::Workload), None] {
            assert_eq!(
                of(mode),
                [(GroupId::EveryChange, vec![Check, Transpile, Plan])],
                "{mode:?}"
            );
        }
        let titles: Vec<&str> = GROUPS.iter().map(|g| g.title).collect();
        assert_eq!(titles, ["First setup", "Every change"]);
        for g in GROUPS {
            assert!(g.purpose.ends_with('.'), "{}", g.title);
        }
    }

    /// The first setup is done when the state is in the state bucket, which only an
    /// organization's estate in cloud mode says; done, its group is one closed line whose
    /// reason is the Move phase's badge, and every change stays open.
    #[test]
    fn the_first_setup_is_done_once_the_state_is_in_the_state_bucket() {
        let first = &GROUPS[0];
        // an organization's estate in local mode, and one that binds no mode: not done
        for bound in [Some("local"), None] {
            let f = Facts {
                deployment_mode: bound,
                ..facts()
            };
            assert!(!first_setup_done(&f), "{bound:?}");
            assert!(group_open(GroupId::FirstSetup, &f), "{bound:?}");
            assert_eq!(group_reason(first, &f), first.purpose, "{bound:?}");
        }
        // an organization's estate in cloud mode: done, closed, and says why
        let cloud = Facts {
            deployment_mode: Some("cloud"),
            ..facts()
        };
        assert!(first_setup_done(&cloud));
        assert!(!group_open(GroupId::FirstSetup, &cloud));
        assert_eq!(group_reason(first, &cloud), "state in the state bucket");
        assert!(group_open(GroupId::EveryChange, &cloud));
        assert_eq!(group_reason(&GROUPS[1], &cloud), GROUPS[1].purpose);
        // a workload estate and one of unknown kind have no first setup of their own,
        // whatever their mode
        for mode in [Some(EstateMode::Workload), None] {
            let f = Facts {
                mode,
                deployment_mode: Some("cloud"),
                ..facts()
            };
            assert!(!first_setup_done(&f), "{mode:?}");
            assert!(group_open(GroupId::EveryChange, &f), "{mode:?}");
        }
    }

    /// A phase is done when the app holds a status for it and every badge says done; a
    /// phase the app knows nothing of is not.
    #[test]
    fn a_phase_is_done_when_every_badge_says_so() {
        let mut f = facts();
        assert!(phase_done(PhaseId::Check, &f));
        assert!(!phase_done(PhaseId::Transpile, &f));
        f.hcl.transpiled = true;
        assert!(!phase_done(PhaseId::Transpile, &f));
        f.hcl.initialised = true;
        assert!(phase_done(PhaseId::Transpile, &f));
        assert!(!phase_done(PhaseId::Plan, &f));
        f.last_plan = Some(true);
        assert!(phase_done(PhaseId::Plan, &f));
        f.last_plan = Some(false);
        assert!(!phase_done(PhaseId::Plan, &f));
        assert!(!phase_done(PhaseId::Bootstrap, &f));
        f.transpiles = false;
        assert!(!phase_done(PhaseId::Check, &f));
    }

    /// Within a group, a phase opens when its status says it failed, and the first phase
    /// whose status says it is not done opens too; the rest stay closed, and when nothing
    /// points at a phase of every change, Check is open.
    #[test]
    fn a_phase_opens_when_it_failed_or_is_the_first_not_done() {
        use PhaseId::*;
        let org = groups(Some(EstateMode::Organization));
        let open_ids = |f: &Facts| -> Vec<PhaseId> {
            org.iter()
                .flat_map(|(_, of)| of.iter().zip(opened(of, f)))
                .filter(|(_, o)| *o)
                .map(|(p, _)| p.id)
                .collect()
        };
        // a new estate: it transpiles, nothing is written — the first setup opens on the
        // bootstrap and the state's move, every change on the transpile
        assert_eq!(open_ids(&facts()), [Bootstrap, Move, Transpile]);
        // it does not transpile: Check failed, and is the first not done
        let broken = Facts {
            transpiles: false,
            ..facts()
        };
        assert_eq!(open_ids(&broken), [Bootstrap, Move, Check]);
        // prerequisites missing: Check is the first not done
        let undeclared = Facts {
            prerequisites_declared: false,
            ..facts()
        };
        assert_eq!(open_ids(&undeclared), [Bootstrap, Move, Check]);
        // written and initialized, the plan failed: Plan failed
        let mut f = facts();
        f.hcl = HclState {
            transpiled: true,
            initialised: true,
        };
        f.last_plan = Some(false);
        assert_eq!(open_ids(&f), [Bootstrap, Move, Plan]);
        // the plan ran: nothing of every change points at a phase, so Check is open
        f.last_plan = Some(true);
        assert_eq!(open_ids(&f), [Bootstrap, Move, Check]);
        // the state in the state bucket: the first setup is done, so it opens nothing
        f.deployment_mode = Some("cloud");
        assert_eq!(open_ids(&f), [Check]);
        // a workload estate, written and initialized, nothing known of a plan: Check
        let work = phases(Some(EstateMode::Workload));
        let mut w = facts();
        w.mode = Some(EstateMode::Workload);
        w.hcl = HclState {
            transpiled: true,
            initialised: true,
        };
        assert_eq!(opened(&work, &w), [true, false, false]);
        // an error after a phase not done opens both
        w.hcl.initialised = false;
        w.last_plan = Some(false);
        assert_eq!(opened(&work, &w), [false, true, true]);
    }

    /// The last plan is the log's command when that is `plan`, with or without extra
    /// arguments, once it has ended; another command, or a plan still running, is none.
    #[test]
    fn the_last_plan_is_read_from_the_log() {
        let dir = Path::new("/estates/acme");
        let ok = CommandOutcome {
            ok: true,
            text: "exited with 0".into(),
        };
        let failed = CommandOutcome {
            ok: false,
            text: "exited with 1".into(),
        };
        let plan = command_line(dir, &["plan".to_string()]);
        let targeted = command_line(dir, &["plan".to_string(), "-target=x".to_string()]);
        assert_eq!(last_plan(dir, Some(&plan), Some(&ok)), Some(true));
        assert_eq!(last_plan(dir, Some(&targeted), Some(&failed)), Some(false));
        assert_eq!(last_plan(dir, Some(&plan), None), None);
        let transpile = command_line(dir, &["transpile".into(), "C0example.satz".into()]);
        assert_eq!(last_plan(dir, Some(&transpile), Some(&ok)), None);
        let planner = command_line(dir, &["planner".to_string()]);
        assert_eq!(last_plan(dir, Some(&planner), Some(&ok)), None);
        assert_eq!(last_plan(dir, None, Some(&ok)), None);
    }

    /// The command line a row shows is what its button sends, for every option the row
    /// offers: "Run" sends it into the log, "Run in terminal" to the OS terminal.
    #[test]
    fn the_command_line_is_what_the_button_sends() {
        let dir = Path::new("/estates/acme");
        let estate = "C0example.satz";
        /// an entry, the fields set on it, and the command line after `satz --config <dir>`
        type Case = (
            &'static str,
            &'static [(&'static str, &'static str)],
            &'static str,
        );
        let cases: &[Case] = &[
            ("transpile", &[], "transpile C0example.satz"),
            (
                "transpile",
                &[("plan", "true"), ("scan", "true")],
                "transpile C0example.satz --plan --scan",
            ),
            (
                "transpile",
                &[("print_variables", "true"), ("plan", "false")],
                "transpile C0example.satz --print-variables",
            ),
            (
                "hcl-init",
                &[("args", "-reconfigure")],
                "hcl-init -reconfigure",
            ),
            (
                "plan",
                &[("args", " -target=x  -out=p.tfplan ")],
                "plan -target=x -out=p.tfplan",
            ),
            ("apply", &[("args", "p.tfplan")], "apply p.tfplan"),
            ("migrate", &[], "migrate C0example.satz --mode cloud"),
            (
                "migrate",
                &[("mode", "local")],
                "migrate C0example.satz --mode local",
            ),
            (
                "bootstrap",
                &[("greenfield", "true")],
                "bootstrap C0example.satz --greenfield",
            ),
            (
                "update-prerequisites",
                &[],
                "update-prerequisites C0example.satz --report-only",
            ),
        ];
        for (id, set, tail) in cases {
            let spec = spec_of(id).unwrap();
            let mut values: BTreeMap<String, String> = defaults(spec);
            for (k, v) in *set {
                values.insert((*k).to_string(), (*v).to_string());
            }
            let prepared = prepare(spec, dir, estate, &values);
            assert_eq!(
                prepared.line,
                format!("satz --config /estates/acme {tail}"),
                "{id}"
            );
            let args = prepared.args.unwrap();
            let sent = match action_of(spec, args.clone()) {
                EstateAction::RunCommand(sent) => {
                    assert!(!spec.external, "{id}");
                    sent
                }
                EstateAction::OpenInTerminal(sent) => {
                    assert!(spec.external, "{id}");
                    sent
                }
                _ => panic!("{id}: neither the log nor the terminal"),
            };
            assert_eq!(command_line(dir, &sent), prepared.line, "{id}");
        }
    }

    /// Every line carries whether it is in order: the account, the billed project and
    /// the permission test.
    #[test]
    fn the_lines_name_the_account_the_billed_project_and_the_permissions() {
        let lines = sign_in_lines(&report());
        assert_eq!(
            lines,
            [
                (
                    "The estate runs as svc-iac@acme-infra-001.iam.gserviceaccount.com".to_string(),
                    true
                ),
                ("Calls are billed to acme-infra-001".to_string(), true),
                ("12 permissions tested, none missing".to_string(), true),
            ]
        );
        let mut broken = report();
        broken.quota_project.as_mut().unwrap().reachable = Some(false);
        broken.permissions.as_mut().unwrap().missing = vec![serde_json::json!({})];
        let lines = sign_in_lines(&broken);
        assert!(
            !lines[1].1 && lines[1].0.contains("cannot reach"),
            "{lines:?}"
        );
        assert!(!lines[2].1 && lines[2].0.contains("1 missing"), "{lines:?}");

        let mut local = report();
        let estate = local.estate.as_mut().unwrap();
        estate.impersonated = false;
        estate.deployment_mode = "local".into();
        assert_eq!(
            sign_in_lines(&local)[0],
            (
                "The estate runs as the signed-in identity itself (local mode)".to_string(),
                true
            )
        );
    }
}
