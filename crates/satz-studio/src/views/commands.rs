//! The satz commands studio runs: one table, [`PALETTE`], with each command's argument
//! fields, and the pieces that render it — a deck of entries with the form and the
//! shared log ([`CommandDeck`]), one command laid out whole with its fields, its command
//! line and its button ([`CommandRow`], what a phase of Apply holds), the fields alone
//! ([`CommandFields`]), the log on its own ([`CommandLog`]), and the palette over the
//! window ([`CommandPalette`]).
//!
//! What a command prints into the log is for a person: every entry runs in the format
//! a person reads — `text` where satz offers it, `markdown` where it does not — and
//! `json` stays a choice in the format picker for whoever wants the file.
//!
//! The commands are grouped by the job: [`APPLY`] is the estate's way to the organization,
//! in the order it is walked, and [`COMPLIANCE`] is what the Documents destination runs
//! for a report. The palette holds every entry, including the ones neither gathers, and opens on ⌘K /
//! Ctrl+K. For an estate that holds the preset library it also holds "Review a pack for the
//! preset library" ([`REVIEW_LABEL`]), the pack review of [`crate::views::review`], which is a
//! card of its own rather than a command line. `apply`, `bootstrap` and `migrate` are command lines to copy or to open in
//! the OS terminal ([ADR 0006](../../../../docs/adr/0006-apply-and-bootstrap-run-in-the-users-terminal.md),
//! [ADR 0012](../../../../docs/adr/0012-migrate-hands-off-to-the-terminal.md)).

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use dioxus::prelude::*;
use dioxus_icons::lucide::{
    ArrowLeftRight, BadgeCheck, ChevronDown, ChevronUp, CircleAlert, CircleCheck, CirclePlay,
    Copy as CopyIcon, Diff, Download, ExternalLink, Eye, Hammer, Landmark, ListChecks, ListTodo,
    Merge, MessageCircleQuestionMark, MessageSquareText, Play, Rocket, ShieldUser, Square,
    Terminal, UserSearch, UserX, Workflow, Wrench,
};
use dioxus_primitives::ContentAlign;
use satz_studio_core::satz::CliLine;
use satz_studio_core::satz::export::extension;
use satz_studio_core::satz::reports::EstateMode;

use crate::components::badge::{Badge, BadgeVariant};
use crate::components::button::{Button, ButtonSize, ButtonVariant};
use crate::components::card::{Card, CardContent, CardDescription, CardHeader};
use crate::components::collapsible::{Collapsible, CollapsibleContent, CollapsibleTrigger};
use crate::components::dialog::{Dialog, DialogTitle};
use crate::components::item::{
    Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemMedia, ItemSize, ItemTitle,
    ItemVariant,
};
use crate::components::progress::Progress;
use crate::components::toggle_group::{ToggleGroup, ToggleItem};
use crate::state::{
    AppStore, AppStoreStoreExt, EstateAction, EstateStoreStoreExt, Running, ToastKind,
    command_line, estate_mode, estate_presets, is_running, reports_dir, start, toast,
};
use crate::views::review::PackReviewCard;
use crate::widgets::{ActionRow, CommandButton, Field as TextInput, RowRole, SwitchRow, Tip};

/// Where the open estate's file goes on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstateArg {
    /// the command takes no estate
    None,
    /// as a positional after the positional fields
    Positional,
    /// as `--estate <file>`
    Flag,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// `flag` when on
    Flag {
        key: &'static str,
        flag: &'static str,
        label: &'static str,
    },
    /// `flag <one of options>`, always: the choice starts at `default` and an empty
    /// one is an error naming the field
    Choice {
        key: &'static str,
        flag: &'static str,
        label: &'static str,
        options: &'static [&'static str],
        default: &'static str,
    },
    /// `flag <value>` when the value is not empty
    Option {
        key: &'static str,
        flag: &'static str,
        label: &'static str,
        placeholder: &'static str,
    },
    /// a required positional, before the estate
    Positional {
        key: &'static str,
        label: &'static str,
        default: &'static str,
    },
    /// free words appended last, split on whitespace
    Trailing {
        key: &'static str,
        label: &'static str,
        placeholder: &'static str,
    },
}

impl Field {
    pub fn key(&self) -> &'static str {
        match self {
            Field::Flag { key, .. }
            | Field::Choice { key, .. }
            | Field::Option { key, .. }
            | Field::Positional { key, .. }
            | Field::Trailing { key, .. } => key,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    /// the leading words, `["transpile"]`
    pub head: &'static [&'static str],
    pub estate: EstateArg,
    /// fixed words after the estate, `["--check"]`
    pub tail: &'static [&'static str],
    pub fields: &'static [Field],
    /// a reporting command: satz's ADR 0021 gives it one `--format` and one `--out`,
    /// both required, and it prints nothing. The destination is the file the spec's
    /// `--out` field names, else one of the app's own, which the log is filled from
    /// and which is removed.
    pub reports: bool,
    /// runs in the OS terminal, never in the app
    pub external: bool,
}

impl CommandSpec {
    /// The Lucide icon of the entry, by its id; an id without one of its own shows the
    /// terminal, and a test holds every entry of [`PALETTE`] to having its own.
    pub fn icon(&self, size: u32) -> Element {
        match self.id {
            "transpile-check" | "bootstrap-check" => rsx! { ListChecks { size } },
            "transpile" => rsx! { Wrench { size } },
            "questions" => rsx! { MessageCircleQuestionMark { size } },
            "check-presets" => rsx! { Diff { size } },
            "update-prerequisites" => rsx! { ShieldUser { size } },
            "whoami" => rsx! { UserSearch { size } },
            "update-schema" => rsx! { Workflow { size } },
            "hcl-init" => rsx! { CirclePlay { size } },
            "plan" => rsx! { Eye { size } },
            "require" => rsx! { ListTodo { size } },
            "report-compliance" => rsx! { BadgeCheck { size } },
            "get-presets" => rsx! { Download { size } },
            "merge-presets" => rsx! { Merge { size } },
            "apply" => rsx! { Rocket { size } },
            "migrate" => rsx! { ArrowLeftRight { size } },
            "bootstrap" => rsx! { Landmark { size } },
            _ => rsx! { Terminal { size } },
        }
    }
}

/// The palette entries a deck with `tools` offers as one click each, at their default
/// values: who the estate runs as, whether it transpiles, and what its packs ask. Each
/// is satz's own command, so the log holds satz's own text.
pub const ONE_CLICK: &[&str] = &["whoami", "transpile-check", "questions"];

/// The palette, in the order the view lists it.
pub const PALETTE: &[CommandSpec] = &[
    CommandSpec {
        id: "transpile-check",
        label: "transpile --check",
        description: "Transpile in memory and write nothing: the estate either transpiles or the error says why.",
        head: &["transpile"],
        estate: EstateArg::Positional,
        tail: &["--check"],
        fields: &[],
        reports: false,
        external: false,
    },
    CommandSpec {
        id: "transpile",
        label: "transpile",
        description: "Transpile the estate to HCL code in hcl_dir.",
        head: &["transpile"],
        estate: EstateArg::Positional,
        tail: &[],
        fields: &[
            Field::Flag {
                key: "plan",
                flag: "--plan",
                label: "Run plan afterwards",
            },
            Field::Flag {
                key: "scan",
                flag: "--scan",
                label: "Run Checkov afterwards",
            },
            Field::Flag {
                key: "print_variables",
                flag: "--print-variables",
                label: "Print the resolved variables",
            },
        ],
        reports: false,
        external: false,
    },
    CommandSpec {
        id: "questions",
        label: "questions",
        description: "What the estate's packs ask, joined with the answers its params carry.",
        head: &["questions"],
        estate: EstateArg::Positional,
        tail: &[],
        fields: &[
            Field::Choice {
                key: "format",
                flag: "--format",
                label: "Format",
                options: &["text", "markdown", "json"],
                default: "text",
            },
            Field::Flag {
                key: "unanswered",
                flag: "--unanswered",
                label: "Only the unanswered questions",
            },
        ],
        reports: true,
        external: false,
    },
    CommandSpec {
        id: "check-presets",
        label: "check-presets",
        description: "Which packs are clean, behind upstream, or edited locally.",
        head: &["check-presets"],
        estate: EstateArg::Positional,
        tail: &[],
        fields: &[
            Field::Choice {
                key: "format",
                flag: "--format",
                label: "Format",
                options: &["text", "json"],
                default: "text",
            },
            Field::Option {
                key: "pristine_dir",
                flag: "--pristine-dir",
                label: "Pristine directory",
                placeholder: "compare against this directory instead of downloading",
            },
        ],
        reports: true,
        external: false,
    },
    CommandSpec {
        id: "update-prerequisites",
        label: "update-prerequisites",
        description: "What the estate's resource types oblige it to declare and does not: the roles its estate account is missing, and the APIs a project its resources' calls are billed to does not enable.",
        // one of the two commands satz's ADR 0021 leaves on the console: the exit code
        // is the answer and the text is the diagnosis, so it takes no `--out`.
        // `--report-only` is fixed: the command writes the estate file by default, and
        // a write from the palette would have to hold the session's write lock and
        // reload the model, which `RunCommand` does neither of. The writing mode is
        // the terminal's and the agent's (`satz_update_prerequisites`). The format is
        // satz's default, text.
        head: &["update-prerequisites"],
        estate: EstateArg::Positional,
        tail: &["--report-only"],
        fields: &[],
        reports: false,
        external: false,
    },
    CommandSpec {
        id: "whoami",
        label: "whoami",
        description: "Who the estate's live commands run as: the signed-in identity, the estate account a cloud-mode estate impersonates, and — checked live — whether that identity may, whether the quota project is reachable, and which permissions the estate's resource types need.",
        head: &["whoami"],
        estate: EstateArg::Positional,
        tail: &[],
        fields: &[Field::Flag {
            key: "offline",
            flag: "--offline",
            label: "Read the sign-in file only: no network, nothing checked",
        }],
        reports: false,
        external: false,
    },
    CommandSpec {
        id: "update-schema",
        label: "update-schema",
        description: "Fetch the provider schema into schema_dir.",
        head: &["update-schema"],
        estate: EstateArg::None,
        tail: &[],
        fields: &[
            Field::Option {
                key: "providers",
                flag: "--providers",
                label: "Providers",
                placeholder: "comma-separated; the config's by default",
            },
            Field::Option {
                key: "version",
                flag: "--version",
                label: "Provider version",
                placeholder: "the config's by default",
            },
        ],
        reports: false,
        external: false,
    },
    CommandSpec {
        id: "hcl-init",
        label: "hcl-init",
        description: "Run the tool's init in hcl_dir.",
        head: &["hcl-init"],
        estate: EstateArg::None,
        tail: &[],
        fields: &[Field::Trailing {
            key: "args",
            label: "Extra arguments",
            placeholder: "-reconfigure, -migrate-state",
        }],
        reports: false,
        external: false,
    },
    CommandSpec {
        id: "plan",
        label: "plan",
        description: "Run the tool's plan in hcl_dir.",
        head: &["plan"],
        estate: EstateArg::None,
        tail: &[],
        fields: &[Field::Trailing {
            key: "args",
            label: "Extra arguments",
            placeholder: "-target=…, -out=plan.tfplan",
        }],
        reports: false,
        external: false,
    },
    CommandSpec {
        id: "require",
        label: "require",
        description: "Which controls of a catalog the declared estate satisfies.",
        head: &["require"],
        estate: EstateArg::Positional,
        tail: &[],
        fields: &[
            Field::Positional {
                key: "framework",
                label: "Catalog",
                default: "cis-gcp-5.0",
            },
            Field::Choice {
                key: "format",
                flag: "--format",
                label: "Format",
                options: &["text", "json"],
                default: "text",
            },
        ],
        reports: true,
        external: false,
    },
    CommandSpec {
        id: "report-compliance",
        label: "report-compliance",
        description: "The goal view joined with live verification, written as the evidence report.",
        head: &["report-compliance"],
        estate: EstateArg::Positional,
        tail: &[],
        fields: &[
            Field::Positional {
                key: "framework",
                label: "Catalog",
                default: "cis-gcp-5.0",
            },
            Field::Choice {
                key: "format",
                flag: "--format",
                label: "Format",
                options: &["markdown", "json"],
                default: "markdown",
            },
            Field::Flag {
                key: "no_live",
                flag: "--no-live",
                label: "Declared estate only, no live verification",
            },
            Field::Flag {
                key: "checkov",
                flag: "--checkov",
                label: "Add the Checkov column",
            },
            Field::Option {
                key: "prowler",
                flag: "--prowler",
                label: "Prowler OCSF export",
                placeholder: "path to the json-ocsf file",
            },
            Field::Option {
                key: "out",
                flag: "--out",
                label: "Report file",
                placeholder: "a file of the estate's; empty writes one the log shows",
            },
        ],
        reports: true,
        external: false,
    },
    CommandSpec {
        id: "get-presets",
        label: "get-presets",
        description: "Fetch the upstream library: install what is missing, refresh what the estate does not use.",
        head: &["get-presets"],
        estate: EstateArg::None,
        tail: &[],
        // `--force` is not offered: it overwrites the packs the estate uses, which changes
        // what the estate transpiles to under the window with no write lock held and no
        // reload after it. The forced refresh is the terminal's.
        fields: &[Field::Option {
            key: "pristine_dir",
            flag: "--pristine-dir",
            label: "Pristine directory",
            placeholder: "take the library from here instead of downloading",
        }],
        reports: false,
        external: false,
    },
    CommandSpec {
        id: "merge-presets",
        label: "merge-presets",
        description: "What reconciling the presets with upstream would do: new packs installed, unmodified ones upgraded, edited ones forked — reported, nothing written.",
        // `--report-only` is fixed, as it is for `update-prerequisites`: the command writes
        // the estate file and the library by default, and a write from the palette would
        // hold no write lock and reload no model, which `RunCommand` does neither of. The
        // writing run is the Presets view's `EstateAction::MergePresets`, under the lock
        // and followed by a reload.
        head: &["merge-presets"],
        estate: EstateArg::Flag,
        tail: &["--report-only"],
        fields: &[
            Field::Option {
                key: "pristine_dir",
                flag: "--pristine-dir",
                label: "Pristine directory",
                placeholder: "compare against this directory instead of downloading",
            },
            Field::Option {
                key: "adopt",
                flag: "--adopt",
                label: "Adopt upstream in place",
                placeholder: "a pack stem, or all",
            },
        ],
        reports: false,
        external: false,
    },
    CommandSpec {
        id: "bootstrap-check",
        label: "bootstrap --dry-run",
        description: "The bootstrap, read-only: the plan satz would carry out, the identity you are signed in as, and the prerequisites. It creates nothing.",
        head: &["bootstrap"],
        estate: EstateArg::Positional,
        tail: &["--dry-run"],
        fields: &[],
        reports: false,
        external: false,
    },
    CommandSpec {
        id: "apply",
        label: "apply",
        description: "Run the tool's apply in hcl_dir — in your terminal, where its approval prompt is.",
        head: &["apply"],
        estate: EstateArg::None,
        tail: &[],
        fields: &[Field::Trailing {
            key: "args",
            label: "Extra arguments",
            placeholder: "-target=…, a saved plan file",
        }],
        reports: false,
        external: true,
    },
    CommandSpec {
        id: "migrate",
        label: "migrate",
        description: "Move the estate between local and cloud state: it binds deployment_mode in the estate's params, transpiles again and copies the state to the other backend — in your terminal.",
        head: &["migrate"],
        estate: EstateArg::Positional,
        tail: &[],
        fields: &[Field::Choice {
            key: "mode",
            flag: "--mode",
            label: "Target mode",
            options: &["local", "cloud"],
            default: "cloud",
        }],
        reports: false,
        external: true,
    },
    CommandSpec {
        id: "bootstrap",
        label: "bootstrap",
        description: "The bootstrap: folder, project, billing link, core APIs and the state bucket, created as you — in your terminal.",
        head: &["bootstrap"],
        estate: EstateArg::Positional,
        tail: &[],
        fields: &[
            Field::Flag {
                key: "greenfield",
                flag: "--greenfield",
                label: "Greenfield: materialise a not-yet-existing organization",
            },
            Field::Flag {
                key: "no_default_grants",
                flag: "--no-default-grants",
                label: "Never widen your own IAM: report the roles an administrator must grant, and stop",
            },
        ],
        reports: false,
        external: true,
    },
];

/// The palette entries the Apply destination gathers, in the order it shows them: the
/// first setup — the bootstrap's dry run, the bootstrap and the state's move to the other
/// backend — then what every change walks: the checks that go further than the
/// transpile, the HCL code, its directory, the plan and the apply.
pub const APPLY: &[&str] = &[
    "bootstrap-check",
    "bootstrap",
    "migrate",
    "transpile-check",
    "update-prerequisites",
    "transpile",
    "hcl-init",
    "plan",
    "apply",
];

/// The same walk for a workload estate: the bootstrap and the state's move to the other
/// backend are the organization's, and are not its steps.
pub const APPLY_WORKLOAD: &[&str] = &[
    "transpile-check",
    "update-prerequisites",
    "transpile",
    "hcl-init",
    "plan",
    "apply",
];

/// The steps of [`APPLY`] an estate of `mode` is offered: an organization's estate's, or
/// those of a workload estate. An estate whose kind is not known is offered the steps
/// every estate has: the bootstrap and the state's move are an organization's, and are
/// offered once it is known to be one. Apply walks these, and the palette leaves out the
/// rest ([`palette_ids`]): one rule, so the two offer the same commands.
pub fn apply_steps(mode: Option<EstateMode>) -> &'static [&'static str] {
    match mode {
        Some(EstateMode::Organization) => APPLY,
        Some(EstateMode::Workload) | None => APPLY_WORKLOAD,
    }
}

/// The palette's entries for an estate of `mode`: every command but the steps of
/// [`APPLY`] that Apply does not offer that estate ([`apply_steps`]) — the bootstrap, its
/// dry run and the state's move, for a workload estate and for one whose kind is not
/// known.
pub fn palette_ids(mode: Option<EstateMode>) -> Vec<&'static str> {
    let steps = apply_steps(mode);
    PALETTE
        .iter()
        .map(|s| s.id)
        .filter(|id| !APPLY.contains(id) || steps.contains(id))
        .collect()
}

/// The palette entries the Documents destination gathers: the goal view against a
/// catalog and the evidence report, whose result is a document.
pub const COMPLIANCE: &[&str] = &["require", "report-compliance"];

/// The spec an id names.
pub fn spec_of(id: &str) -> Option<&'static CommandSpec> {
    PALETTE.iter().find(|s| s.id == id)
}

/// The argument vector of a palette entry at its default values, as one click runs it:
/// a reporting command writes into the app's own file, which the log is filled from.
pub fn one_click(spec: &CommandSpec, estate: &str) -> Result<Vec<String>, String> {
    let values = defaults(spec);
    build_args(spec, estate, &values, &report_path(spec, &values))
}

/// Whether a command line — the arguments after `satz` — is one the app hands to the OS
/// terminal rather than running itself: `apply`, `bootstrap` and `migrate` are, by the
/// same table that decides it for the decks (ADR 0006, ADR 0012). Read by the notice
/// dialog, so the command a pack asks for goes where the app runs that command.
pub fn runs_in_terminal(args: &[String]) -> bool {
    let Some(head) = args.first() else {
        return false;
    };
    PALETTE
        .iter()
        .filter(|s| s.head.first() == Some(&head.as_str()))
        .filter(|s| s.tail.iter().all(|word| args.iter().any(|a| a == word)))
        // the most specific entry decides: `bootstrap` is the terminal's and
        // `bootstrap --dry-run` is the app's, and they share a head
        .max_by_key(|s| s.tail.len())
        .is_some_and(|s| s.external)
}

/// The initial field values of a spec: positionals and choices at their default,
/// everything else empty.
pub fn defaults(spec: &CommandSpec) -> BTreeMap<String, String> {
    spec.fields
        .iter()
        .map(|f| match f {
            Field::Positional { key, default, .. } | Field::Choice { key, default, .. } => {
                ((*key).to_string(), (*default).to_string())
            }
            _ => (f.key().to_string(), String::new()),
        })
        .collect()
}

/// The `--format` a spec's choice field currently holds, `"text"` for a spec without
/// one.
fn format_of(spec: &CommandSpec, values: &BTreeMap<String, String>) -> String {
    spec.fields
        .iter()
        .find_map(|f| match f {
            Field::Choice {
                key,
                flag: "--format",
                ..
            } => values.get(*key).map(|v| v.trim().to_string()),
            _ => None,
        })
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "text".to_string())
}

/// Where a reporting command writes when no field of its own names a file: the app's
/// own file, one per command, named for the format it holds. The run reads it into the
/// log and removes it.
pub fn report_path(spec: &CommandSpec, values: &BTreeMap<String, String>) -> PathBuf {
    let format = format_of(spec, values);
    reports_dir().join(format!("{}.{}", spec.id, extension(&format)))
}

/// The argument vector after `satz --config <dir>`: head, positionals, the estate, the
/// tail, flags, choices and options in field order, the destination of a reporting
/// command, trailing words last. A flag is on when its value is `"true"`. An empty
/// positional or choice is an error naming the field.
///
/// A reporting command writes one file and prints nothing (satz's ADR 0021), so it
/// always carries `--out`: the file its own field names, else `report_to`.
pub fn build_args(
    spec: &CommandSpec,
    estate: &str,
    values: &BTreeMap<String, String>,
    report_to: &Path,
) -> Result<Vec<String>, String> {
    let value = |key: &str| {
        values
            .get(key)
            .map(String::as_str)
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let mut args: Vec<String> = spec.head.iter().map(|s| (*s).to_string()).collect();
    for f in spec.fields {
        if let Field::Positional { key, label, .. } = f {
            let v = value(key);
            if v.is_empty() {
                return Err(format!("{label} is required"));
            }
            args.push(v);
        }
    }
    match spec.estate {
        EstateArg::None => {}
        EstateArg::Positional => args.push(estate.to_string()),
        EstateArg::Flag => {
            args.push("--estate".to_string());
            args.push(estate.to_string());
        }
    }
    args.extend(spec.tail.iter().map(|s| (*s).to_string()));
    for f in spec.fields {
        match f {
            Field::Flag { key, flag, .. } => {
                if value(key) == "true" {
                    args.push((*flag).to_string());
                }
            }
            Field::Choice {
                key, flag, label, ..
            } => {
                let v = value(key);
                if v.is_empty() {
                    return Err(format!("{label} is required"));
                }
                args.push((*flag).to_string());
                args.push(v);
            }
            Field::Option { key, flag, .. } => {
                let v = value(key);
                if !v.is_empty() {
                    args.push((*flag).to_string());
                    args.push(v);
                }
            }
            Field::Positional { .. } => {}
            Field::Trailing { .. } => {}
        }
    }
    if spec.reports && !args.iter().any(|a| a == "--out") {
        args.push("--out".to_string());
        args.push(report_to.display().to_string());
    }
    for f in spec.fields {
        if let Field::Trailing { key, .. } = f {
            args.extend(value(key).split_whitespace().map(str::to_string));
        }
    }
    Ok(args)
}

/// A command as a control runs it and shows it: the argument vector the button sends,
/// and the command line the control shows — the same vector, so the line is what runs,
/// or the error that keeps it from running.
#[derive(Debug, Clone, PartialEq)]
pub struct Prepared {
    pub args: Result<Vec<String>, String>,
    pub line: String,
}

/// The arguments of `spec` at `values` for the estate `estate` of the config in `dir`,
/// and the command line they make ([`build_args`], [`command_line`]).
pub fn prepare(
    spec: &CommandSpec,
    dir: &Path,
    estate: &str,
    values: &BTreeMap<String, String>,
) -> Prepared {
    let args = build_args(spec, estate, values, &report_path(spec, values));
    let line = args
        .as_ref()
        .map(|args| command_line(dir, args))
        .unwrap_or_else(|e| e.clone());
    Prepared { args, line }
}

/// The command line to copy for a terminal: the argument vector the control sends at
/// `values`, after `satz --config <dir>` so it runs from any directory, each word quoted
/// where a shell would read it otherwise ([`command_line`]). A reporting command that
/// would write into the app's own file ([`report_path`]) prints to the terminal instead,
/// `--out -`; a file its own field names stays. An argument the fields cannot make is the
/// error that keeps the control from running.
pub fn terminal_line(
    spec: &CommandSpec,
    dir: &Path,
    estate: &str,
    values: &BTreeMap<String, String>,
) -> Result<String, String> {
    let args = build_args(spec, estate, values, Path::new("-"))?;
    // the shell changes into the estate's folder first: a relative path in a field — a
    // plan file, a report file, a pristine library — names the same file there as when
    // the app runs the command, which runs it in that folder
    let mut parts = vec![
        "cd".to_string(),
        crate::state::quote(&dir.display().to_string()),
        "&&".to_string(),
        "satz".to_string(),
        "--config".to_string(),
        ".".to_string(),
    ];
    parts.extend(args.iter().map(|a| crate::state::quote(a)));
    Ok(parts.join(" "))
}

/// The ghost icon button that copies a command for a terminal ([`terminal_line`]), with
/// its tooltip; disabled while the fields make no command.
#[component]
pub fn CopyCommand(line: Result<String, String>) -> Element {
    let app = use_context::<Store<AppStore>>();
    rsx! {
        Tip { text: COPY_LABEL.to_string(), align: ContentAlign::End,
            Button {
                variant: ButtonVariant::Ghost,
                size: ButtonSize::Icon,
                "aria-label": COPY_LABEL,
                disabled: line.is_err(),
                onclick: move |_| {
                    if let Ok(line) = &line {
                        copy_to_clipboard(app, line);
                    }
                },
                CopyIcon { size: 16 }
            }
        }
    }
}

/// What the copy button says, on hover and to a screen reader.
pub const COPY_LABEL: &str = "Copy the command for a terminal";

/// What a control sends for `args` of `spec`: the OS terminal for an entry that runs
/// there (ADR 0006, ADR 0012), the app's log for every other.
pub fn action_of(spec: &CommandSpec, args: Vec<String>) -> EstateAction {
    if spec.external {
        EstateAction::OpenInTerminal(args)
    } else {
        EstateAction::RunCommand(args)
    }
}

/// The palette entry of the pack review, after the commands.
pub const REVIEW_LABEL: &str = "Review a pack for the preset library";

/// One group of palette entries: the list of them, the argument form of the chosen
/// one, its command line as it will run, and the shared log. Documents holds one over
/// its own ids; the palette is one over every id, and with `review` a
/// last entry, [`REVIEW_LABEL`], whose work area is the pack review card.
///
/// The list is a listbox of options: each entry is a tab stop that Enter and Space
/// choose as a click does ([`ActionRow`]). With `focus` — the palette — the chosen entry
/// takes the keyboard focus when the deck is mounted, so the dialog opens on its list.
#[component]
pub fn CommandDeck(
    ids: Vec<&'static str>,
    #[props(default)] tools: bool,
    #[props(default)] review: bool,
    #[props(default)] focus: bool,
) -> Element {
    let app = use_context::<Store<AppStore>>();
    let handle = use_coroutine_handle::<EstateAction>();
    let specs: Vec<&'static CommandSpec> = ids.iter().filter_map(|id| spec_of(id)).collect();
    let count = specs.len();
    // a message of the reviewed pack chosen in the drawer opens the palette on the review
    let mut selected = use_signal(move || {
        if review && *app.palette_review().peek() {
            count
        } else {
            0
        }
    });
    // read once: the next time the palette opens, it opens on its first command again
    use_effect(move || {
        if *app.palette_review().peek() {
            app.palette_review().set(false);
        }
    });
    let first = specs.first().copied();
    let mut values = use_signal(move || first.map(defaults).unwrap_or_default());
    let open = app.open().cloned();
    let reviewing = review && selected() == count;
    // the review's entry has no spec: the form below it stays the first command's
    let (Some(open), Some(spec)) = (open, specs.get(selected()).or(specs.first()).copied()) else {
        return rsx! {};
    };
    let running = app.estate().running().cloned();
    // the sign-in check's refusal, once Apply has asked: said on every command, since
    // the app does not know which of them call Google
    let not_signed_in = matches!(
        app.estate().sign_in().cloned(),
        Some(crate::state::SignIn::Refused(_))
    );
    let Prepared {
        args: built,
        line: preview,
    } = prepare(spec, &open.dir, &open.name, &values());
    let copied = terminal_line(spec, &open.dir, &open.name, &values());

    rsx! {
        div { class: "commands__layout",
            Card { class: "commands__palette",
                CardContent {
                    ItemGroup { role: "listbox", "aria-label": "Commands",
                        for (i, s) in specs.iter().enumerate() {
                            ActionRow {
                                key: "{s.id}",
                                role: RowRole::Option,
                                size: ItemSize::Sm,
                                selected: i == selected(),
                                focus: focus && i == selected(),
                                onaction: {
                                    let spec = *s;
                                    move |_| {
                                        selected.set(i);
                                        values.set(defaults(spec));
                                    }
                                },
                                ItemMedia { {s.icon(20)} }
                                ItemContent {
                                    ItemTitle { "{s.label}" }
                                    if s.external {
                                        ItemDescription { "in your terminal" }
                                    }
                                }
                            }
                        }
                        if review {
                            ActionRow {
                                role: RowRole::Option,
                                size: ItemSize::Sm,
                                selected: reviewing,
                                focus: focus && reviewing,
                                onaction: move |_| selected.set(count),
                                ItemMedia { MessageSquareText { size: 20 } }
                                ItemContent {
                                    ItemTitle { "{REVIEW_LABEL}" }
                                    ItemDescription { "satz review-preset" }
                                }
                            }
                        }
                    }
                }
            }
            if reviewing {
                div { class: "commands__work", PackReviewCard {} }
            } else {
            div { class: "commands__work",
                Card { class: "commands__form",
                    CardHeader {
                        h2 { class: "commands__heading", {spec.icon(22)} "{spec.label}" }
                        CardDescription { "{spec.description}" }
                    }
                    CardContent {
                        CommandFields { key: "{spec.id}", spec, values }
                        if not_signed_in {
                            p { class: "commands__warning",
                                UserX { size: 18 }
                                "Not signed in: a command that calls Google will fail. Apply says how to sign in."
                            }
                        }
                        div { class: "commands__line",
                            code { class: "commands__preview", "{preview}" }
                            CopyCommand { line: copied }
                        }
                        div { class: "commands__actions",
                            if spec.external {
                                Button {
                                    disabled: built.is_err(),
                                    onclick: {
                                        let built = built.clone();
                                        move |_| {
                                            if let Ok(args) = &built {
                                                handle.send(action_of(spec, args.clone()));
                                            }
                                        }
                                    },
                                    ExternalLink { size: 16 }
                                    "Open in terminal"
                                }
                            } else {
                                CommandButton {
                                    running: built.as_ref().is_ok_and(|args| is_running(app, &Running::Command(args.clone()))),
                                    disabled: running || built.is_err(),
                                    icon: rsx! { Play { size: 16 } },
                                    onclick: {
                                        let built = built.clone();
                                        move |_| {
                                            if let Ok(args) = &built {
                                                start(app, handle, action_of(spec, args.clone()));
                                            }
                                        }
                                    },
                                    "Run"
                                }
                                Button { variant: ButtonVariant::Outline, disabled: !running, onclick: move |_| handle.send(EstateAction::CancelCommand), Square { size: 16 } "Cancel" }
                            }
                        }
                    }
                }
                if tools {
                    Card { class: "commands__tools",
                        CardHeader {
                            h2 { class: "commands__heading", Hammer { size: 22 } "One click" }
                            CardDescription { "Who the estate runs as, whether it transpiles, and what its packs ask: satz's own answer, in the log." }
                        }
                        CardContent {
                            div { class: "commands__actions commands__actions--start",
                                for s in ONE_CLICK.iter().filter_map(|id| spec_of(id)) {
                                    {
                                        let args = one_click(s, &open.name);
                                        rsx! {
                                            Tip { key: "{s.id}", text: s.description,
                                                CommandButton {
                                                    variant: ButtonVariant::Secondary,
                                                    running: args.as_ref().is_ok_and(|args| is_running(app, &Running::Command(args.clone()))),
                                                    disabled: running || args.is_err(),
                                                    icon: s.icon(16),
                                                    onclick: move |_| {
                                                        if let Ok(args) = &args {
                                                            start(app, handle, EstateAction::RunCommand(args.clone()));
                                                        }
                                                    },
                                                    "{s.label}"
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
    }
}

/// The argument fields of `spec` over `values`: a flag as a switch, a choice as a toggle
/// group, a value as a text field. The deck and a [`CommandRow`] both render them.
#[component]
pub fn CommandFields(
    spec: &'static CommandSpec,
    values: Signal<BTreeMap<String, String>>,
) -> Element {
    rsx! {
        for f in spec.fields {
            {
                let key = f.key().to_string();
                let current = values().get(&key).cloned().unwrap_or_default();
                match *f {
                    Field::Flag { label, .. } => rsx! {
                        SwitchRow { key: "{key}", label: label.to_string(), checked: current == "true", onchange: move |v: bool| { values.write().insert(key.clone(), v.to_string()); } }
                    },
                    Field::Choice { label, options, .. } => {
                        let pressed: HashSet<usize> = options.iter().position(|o| *o == current).into_iter().collect();
                        rsx! {
                            p { key: "{key}", class: "commands__label", "{label}" }
                            ToggleGroup {
                                horizontal: true,
                                pressed: Some(pressed.clone()),
                                on_pressed_change: move |now: HashSet<usize>| {
                                    // a click on the pressed one leaves it pressed
                                    if let Some(option) = now.difference(&pressed).next().and_then(|i| options.get(*i)) {
                                        values.write().insert(key.clone(), (*option).to_string());
                                    }
                                },
                                for (i, option) in options.iter().enumerate() {
                                    ToggleItem { key: "{option}", index: i, "{option}" }
                                }
                            }
                        }
                    }
                    Field::Option { label, placeholder, .. } => rsx! {
                        TextInput { key: "{key}", label: label.to_string(), value: current, placeholder: placeholder.to_string(), monospace: true, oninput: move |v: String| { values.write().insert(key.clone(), v); } }
                    },
                    Field::Positional { label, .. } => rsx! {
                        TextInput { key: "{key}", label: label.to_string(), value: current.clone(), monospace: true, error: current.trim().is_empty(), oninput: move |v: String| { values.write().insert(key.clone(), v); } }
                    },
                    Field::Trailing { label, placeholder, .. } => rsx! {
                        TextInput { key: "{key}", label: label.to_string(), value: current, placeholder: placeholder.to_string(), monospace: true, oninput: move |v: String| { values.write().insert(key.clone(), v); } }
                    },
                }
            }
        }
    }
}

/// One command laid out whole, as a phase of Apply holds it: on its line its name, its
/// `summary`, the icon button that copies it for a terminal ([`CopyCommand`]) and the
/// button that sends the command — "Run" into the log ([`CommandButton`] on its `Running`
/// key, with "Cancel" while it runs), or "Run in terminal" for an entry the OS terminal
/// runs. Under the line, a `Collapsible`, closed at first: its fields and the command line
/// they build — updated as they change, the same argument vector the button sends.
#[component]
pub fn CommandRow(spec: &'static CommandSpec, summary: &'static str) -> Element {
    let app = use_context::<Store<AppStore>>();
    let handle = use_coroutine_handle::<EstateAction>();
    let values = use_signal(move || defaults(spec));
    let mut expanded = use_signal(|| false);
    let Some(open) = app.open().cloned() else {
        return rsx! {};
    };
    let busy = app.estate().running().cloned();
    let Prepared { args, line } = prepare(spec, &open.dir, &open.name, &values());
    let copied = terminal_line(spec, &open.dir, &open.name, &values());
    let this_runs = args
        .as_ref()
        .is_ok_and(|args| is_running(app, &Running::Command(args.clone())));
    let what = options_label(spec);
    rsx! {
        Item { variant: ItemVariant::Outline, size: ItemSize::Sm,
            ItemMedia { {spec.icon(20)} }
            ItemContent {
                ItemTitle { code { "{spec.label}" } }
                ItemDescription { "{summary}" }
            }
            ItemActions {
                CopyCommand { line: copied }
                if spec.external {
                    Button {
                        disabled: args.is_err(),
                        onclick: {
                            let args = args.clone();
                            move |_| {
                                if let Ok(args) = &args {
                                    handle.send(action_of(spec, args.clone()));
                                }
                            }
                        },
                        ExternalLink { size: 16 }
                        "Run in terminal"
                    }
                } else {
                    if this_runs {
                        Button { variant: ButtonVariant::Outline, onclick: move |_| handle.send(EstateAction::CancelCommand), Square { size: 16 } "Cancel" }
                    }
                    CommandButton {
                        running: this_runs,
                        disabled: busy || args.is_err(),
                        icon: rsx! { Play { size: 16 } },
                        onclick: {
                            let args = args.clone();
                            move |_| {
                                if let Ok(args) = &args {
                                    start(app, handle, action_of(spec, args.clone()));
                                }
                            }
                        },
                        "Run"
                    }
                }
            }
            Collapsible {
                class: "command-row",
                open: expanded(),
                on_open_change: move |now: bool| expanded.set(now),
                div { class: "command-row__toggle",
                    CollapsibleTrigger {
                        r#as: move |mut trigger: Vec<Attribute>| {
                            let title = if expanded() { format!("Hide the {what}") } else { format!("Show the {what}") };
                            trigger.push(Attribute::new("title", title, None, false));
                            rsx! {
                                Button {
                                    variant: ButtonVariant::Ghost,
                                    size: ButtonSize::Sm,
                                    attributes: trigger,
                                    span { "{capitalized(what)}" }
                                    if expanded() {
                                        ChevronUp { size: 16 }
                                    } else {
                                        ChevronDown { size: 16 }
                                    }
                                }
                            }
                        },
                    }
                }
                CollapsibleContent {
                    div { class: "command-row__body",
                        CommandFields { spec, values }
                        code { class: "commands__preview command-row__cli", "{line}" }
                    }
                }
            }
        }
    }
}

/// What a [`CommandRow`]'s expand holds, in the words of its toggle: the options and the
/// command line, or the command line alone for an entry without fields.
pub fn options_label(spec: &CommandSpec) -> &'static str {
    if spec.fields.is_empty() {
        "command line"
    } else {
        "options and command line"
    }
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The streamed output of the last command or tool call, with its command line and its
/// outcome. There is one log per estate, so every destination that runs something shows
/// the same card.
#[component]
pub fn CommandLog() -> Element {
    let app = use_context::<Store<AppStore>>();
    let running = app.estate().running().cloned();
    let log = app.estate().command_log().cloned();
    let last = app.estate().last_command().cloned();
    let outcome = app.estate().outcome().cloned();
    rsx! {
        Card { class: "commands__log-card",
            CardContent {
                div { class: "commands__log-header",
                    Terminal { size: 20 }
                    code { class: "commands__log-title", {last.unwrap_or_else(|| "no command run yet".to_string())} }
                    span { class: "grow" }
                    if let Some(o) = &outcome {
                        Badge { variant: if o.ok { BadgeVariant::Outline } else { BadgeVariant::Destructive },
                            if o.ok { CircleCheck { size: 12 } } else { CircleAlert { size: 12 } }
                            "{o.text}"
                        }
                    }
                }
                if running {
                    Progress { value: None::<f64>, "aria-label": "working" }
                }
                pre { class: "log",
                    for (i, line) in log.iter().enumerate() {
                        {
                            let (class, text) = match line {
                                CliLine::Stdout(s) => ("log__line", s),
                                CliLine::Stderr(s) => ("log__line log__line--stderr", s),
                            };
                            rsx! { span { key: "{i}", class: "{class}", "{text}\n" } }
                        }
                    }
                }
            }
        }
    }
}

/// The command palette: every satz command the app runs, over the window, opened with
/// ⌘K / Ctrl+K; the sidebar has no entry for it. It is not a destination — the work happens
/// in Apply and Documents — and it is where a command that belongs to neither still
/// lives, and, for an estate that holds the preset library, the pack review.
#[component]
pub fn CommandPalette() -> Element {
    let app = use_context::<Store<AppStore>>();
    let ids = palette_ids(estate_mode(app));
    // the pack review is a preset library's, which an estate of unknown kind is not
    // taken to hold
    let review = estate_presets(app) == Some(true);
    rsx! {
        Dialog {
            open: true,
            on_open_change: move |now: bool| {
                if !now {
                    app.palette_open().set(false);
                }
            },
            class: "command-palette",
            DialogTitle { "Commands" }
            div { class: "dialog-body", CommandDeck { ids, tools: true, review, focus: true } }
        }
    }
}

/// `text` onto the system clipboard, and a toast saying so once the write has resolved —
/// or an error naming why it did not.
pub(crate) fn copy_to_clipboard(app: Store<AppStore>, text: &str) {
    let script = match clipboard_script(text) {
        Ok(script) => script,
        Err(e) => {
            toast(app, ToastKind::Error, format!("not copied: {e}"));
            return;
        }
    };
    spawn(async move {
        let written = document::eval(&script).join::<Option<String>>().await;
        match copied(written.map_err(|e| e.to_string())) {
            Ok(()) => toast(app, ToastKind::Info, "Copied"),
            Err(e) => toast(app, ToastKind::Error, e),
        }
    });
}

/// The script that writes `text` to the clipboard and answers `null` once the write has
/// resolved, or the browser's reason when it was rejected.
fn clipboard_script(text: &str) -> Result<String, serde_json::Error> {
    let literal = serde_json::to_string(text)?;
    Ok(format!(
        "try {{ await navigator.clipboard.writeText({literal}); return null; }} catch (e) {{ return String(e); }}"
    ))
}

/// What the clipboard script answered, as the toast says it: `Ok` for a write that
/// resolved, the browser's reason for one that was rejected, the eval's own error for a
/// script that did not run.
fn copied(answer: Result<Option<String>, String>) -> Result<(), String> {
    match answer {
        Ok(None) => Ok(()),
        Ok(Some(reason)) => Err(format!("not copied: {reason}")),
        Err(e) => Err(format!("not copied: the clipboard script did not run: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The destination the app would name; `build_args` takes it, so a test reads the
    /// same command line the preview shows.
    const OUT: &str = "/tmp/satz-studio-reports/report";

    fn spec(id: &str) -> &'static CommandSpec {
        PALETTE.iter().find(|s| s.id == id).unwrap()
    }

    fn built(id: &str, estate: &str, values: &BTreeMap<String, String>) -> Vec<String> {
        build_args(spec(id), estate, values, Path::new(OUT)).unwrap()
    }

    /// The palette offers an estate the commands Apply offers it: an organization's
    /// estate every command; a workload estate and one whose kind is not known every
    /// command but the bootstrap, its dry run and the state's move.
    #[test]
    fn the_palette_offers_the_steps_apply_offers_for_each_kind_of_estate() {
        let organization = palette_ids(Some(EstateMode::Organization));
        assert_eq!(organization.len(), PALETTE.len());
        for mode in [Some(EstateMode::Workload), None] {
            let ids = palette_ids(mode);
            for id in ["bootstrap", "bootstrap-check", "migrate"] {
                assert!(organization.contains(&id), "{id}");
                assert!(!ids.contains(&id), "{mode:?}: {id}");
            }
            for id in ["transpile", "plan", "apply", "whoami"] {
                assert!(ids.contains(&id), "{mode:?}: {id}");
            }
            assert_eq!(ids.len(), PALETTE.len() - 3, "{mode:?}");
        }
        // the rule is Apply's own: a step of the walk is in the palette exactly when
        // Apply offers it, whatever the kind
        for mode in [
            Some(EstateMode::Organization),
            Some(EstateMode::Workload),
            None,
        ] {
            let ids = palette_ids(mode);
            for step in APPLY {
                assert_eq!(
                    ids.contains(step),
                    apply_steps(mode).contains(step),
                    "{mode:?}: {step}"
                );
            }
        }
    }

    /// The copied line is the button's argument vector after `satz --config <dir>`, each
    /// word quoted where a shell would read it otherwise: a directory with a space, an
    /// argument with a quote.
    #[test]
    fn the_copied_line_runs_in_a_terminal_from_anywhere() {
        let dir = Path::new("/estates/my acme");
        let line = |id: &str, set: &[(&str, &str)]| {
            let mut values = defaults(spec(id));
            for (k, v) in set {
                values.insert((*k).to_string(), (*v).to_string());
            }
            terminal_line(spec(id), dir, "C0example.satz", &values).unwrap()
        };
        assert_eq!(
            line("transpile", &[("plan", "true")]),
            "cd '/estates/my acme' && satz --config . transpile C0example.satz --plan"
        );
        assert_eq!(
            line(
                "plan",
                &[("args", "-target=module.web[\"a\"] -var=owner=it's")]
            ),
            r#"cd '/estates/my acme' && satz --config . plan '-target=module.web["a"]' '-var=owner=it'\''s'"#
        );
        // an external command copies the line it opens in the terminal
        assert_eq!(
            line("migrate", &[]),
            "cd '/estates/my acme' && satz --config . migrate C0example.satz --mode cloud"
        );
        // the copied line runs what the button sends, in the estate's folder
        let values = defaults(spec("transpile"));
        let prepared = prepare(spec("transpile"), dir, "C0example.satz", &values);
        let copied = terminal_line(spec("transpile"), dir, "C0example.satz", &values).unwrap();
        let sent = prepared.line.split_once(" transpile ").unwrap().1;
        assert!(copied.ends_with(&format!(" transpile {sent}")), "{copied}");
        // fields that make no command make no line
        let mut empty = defaults(spec("require"));
        empty.insert("framework".into(), String::new());
        assert_eq!(
            terminal_line(spec("require"), dir, "C0example.satz", &empty),
            Err("Catalog is required".to_string())
        );
    }

    /// The copy button as a row renders it, once with a line and once with the fields'
    /// error.
    #[component]
    fn CopyButtons() -> Element {
        let app = use_store(|| crate::state::AppStore::new(Default::default()));
        use_context_provider(|| app);
        rsx! {
            CopyCommand { line: Ok("satz --config /estates/acme plan".to_string()) }
            CopyCommand { line: Err("Catalog is required".to_string()) }
        }
    }

    /// The copy button is a ghost icon button that names what it does to a screen reader
    /// and in its tooltip, and is disabled while the fields make no command.
    #[test]
    fn the_copy_button_is_a_named_icon_button_disabled_without_a_command() {
        let mut dom = VirtualDom::new(CopyButtons);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert_eq!(
            html.matches(&format!("aria-label=\"{COPY_LABEL}\""))
                .count(),
            2,
            "{html}"
        );
        assert_eq!(html.matches("data-size=\"icon\"").count(), 2, "{html}");
        assert_eq!(html.matches("data-style=\"ghost\"").count(), 2, "{html}");
        assert_eq!(html.matches("disabled=true").count(), 1, "{html}");
    }

    /// A reporting command copies with `--out -`, so the terminal prints the report rather
    /// than writing it into the app's own file; a file its own field names stays.
    #[test]
    fn a_reporting_command_copies_to_print_in_the_terminal() {
        let dir = Path::new("/estates/acme");
        let questions = terminal_line(
            spec("questions"),
            dir,
            "C0example.satz",
            &defaults(spec("questions")),
        )
        .unwrap();
        assert_eq!(
            questions,
            "cd /estates/acme && satz --config . questions C0example.satz --format text --out -"
        );
        assert!(!questions.contains(&reports_dir().display().to_string()));
        let mut named = defaults(spec("report-compliance"));
        named.insert("out".into(), "evidence/cis.md".into());
        assert_eq!(
            terminal_line(spec("report-compliance"), dir, "C0example.satz", &named).unwrap(),
            "cd /estates/acme && satz --config . report-compliance cis-gcp-5.0 C0example.satz --format markdown --out evidence/cis.md"
        );
    }

    /// "Copied" is said for a write that resolved alone: a rejected write is an error
    /// with the browser's reason, and a script that did not run one with the eval's.
    #[test]
    fn a_copy_that_did_not_resolve_is_an_error_naming_the_reason() {
        assert_eq!(copied(Ok(None)), Ok(()));
        assert_eq!(
            copied(Ok(Some(
                "NotAllowedError: Write permission denied.".to_string()
            ))),
            Err("not copied: NotAllowedError: Write permission denied.".to_string())
        );
        let e = copied(Err("the webview is gone".to_string())).unwrap_err();
        assert!(
            e.starts_with("not copied: the clipboard script did not run"),
            "{e}"
        );
        // the text is a JSON string literal inside the script, awaited
        let script = clipboard_script("satz plan \"C0example.satz\"\n").unwrap();
        assert!(
            script.contains(
                r#"await navigator.clipboard.writeText("satz plan \"C0example.satz\"\n")"#
            ),
            "{script}"
        );
    }

    #[test]
    fn the_terminal_takes_the_three_external_commands_and_a_dry_run_stays_in_the_app() {
        let args =
            |line: &str| -> Vec<String> { line.split_whitespace().map(str::to_string).collect() };
        assert!(runs_in_terminal(&args("bootstrap C0example.satz")));
        assert!(runs_in_terminal(&args("apply")));
        assert!(runs_in_terminal(&args("migrate C0example.satz")));
        assert!(!runs_in_terminal(&args(
            "bootstrap C0example.satz --dry-run"
        )));
        assert!(!runs_in_terminal(&args("transpile C0example.satz")));
        // a command the palette does not carry — `adopt`, which a pack's notice names —
        // runs in the app's log like every other satz command
        assert!(!runs_in_terminal(&args(
            "adopt C0example.satz --execute --import"
        )));
        assert!(!runs_in_terminal(&[]));
    }

    #[test]
    fn every_id_is_unique_and_every_field_key_is_unique_within_its_spec() {
        let mut ids: Vec<&str> = PALETTE.iter().map(|s| s.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), PALETTE.len());
        for s in PALETTE {
            let mut keys: Vec<&str> = s.fields.iter().map(Field::key).collect();
            keys.sort_unstable();
            keys.dedup();
            assert_eq!(keys.len(), s.fields.len(), "{}", s.id);
        }
    }

    /// The terminal is what an id without an icon of its own shows, so no entry of the
    /// palette may show it: a new entry takes its own line in [`CommandSpec::icon`].
    #[test]
    fn every_entry_has_an_icon_of_its_own() {
        let terminal = dioxus_ssr::render_element(rsx! { Terminal { size: 16 } });
        for s in PALETTE {
            assert_ne!(dioxus_ssr::render_element(s.icon(16)), terminal, "{}", s.id);
        }
    }

    #[test]
    fn a_check_puts_the_estate_before_the_tail() {
        let args = built("transpile-check", "C0example.satz", &BTreeMap::new());
        assert_eq!(args, ["transpile", "C0example.satz", "--check"]);
    }

    #[test]
    fn flags_and_options_follow_the_fixed_words_in_field_order() {
        let mut v = defaults(spec("report-compliance"));
        v.insert("checkov".into(), "true".into());
        v.insert("prowler".into(), " /tmp/prowler.json ".into());
        assert_eq!(
            built("report-compliance", "C0example.satz", &v),
            [
                "report-compliance",
                "cis-gcp-5.0",
                "C0example.satz",
                "--format",
                "markdown",
                "--checkov",
                "--prowler",
                "/tmp/prowler.json",
                "--out",
                OUT
            ]
        );
    }

    #[test]
    fn an_empty_positional_is_refused_by_name() {
        let mut v = defaults(spec("require"));
        v.insert("framework".into(), "  ".into());
        assert_eq!(
            build_args(spec("require"), "x.satz", &v, Path::new(OUT)).unwrap_err(),
            "Catalog is required"
        );
    }

    #[test]
    fn an_empty_choice_is_refused_by_name() {
        let mut v = defaults(spec("questions"));
        v.insert("format".into(), String::new());
        assert_eq!(
            build_args(spec("questions"), "x.satz", &v, Path::new(OUT)).unwrap_err(),
            "Format is required"
        );
    }

    #[test]
    fn the_estate_flag_and_trailing_words() {
        let mut v = defaults(spec("merge-presets"));
        v.insert("adopt".into(), "all".into());
        assert_eq!(
            built("merge-presets", "C0example.satz", &v),
            [
                "merge-presets",
                "--estate",
                "C0example.satz",
                "--report-only",
                "--adopt",
                "all"
            ]
        );
        let mut v = defaults(spec("plan"));
        v.insert(
            "args".into(),
            "-target=google_folder.x  -out=p.tfplan".into(),
        );
        assert_eq!(
            built("plan", "C0example.satz", &v),
            ["plan", "-target=google_folder.x", "-out=p.tfplan"]
        );
    }

    #[test]
    fn a_flag_that_is_off_or_an_empty_option_adds_nothing() {
        let v = defaults(spec("transpile"));
        assert_eq!(
            built("transpile", "C0example.satz", &v),
            ["transpile", "C0example.satz"]
        );
        let v = defaults(spec("update-schema"));
        assert_eq!(
            built("update-schema", "C0example.satz", &v),
            ["update-schema"]
        );
    }

    /// The three that change a live organization from a terminal, and the read-only
    /// bootstrap check that does not: `bootstrap --dry-run` is its own entry precisely so
    /// that checking the bootstrap is one click in the app and doing it is a hand-off.
    #[test]
    fn only_apply_migrate_and_bootstrap_run_outside_the_app() {
        let external: Vec<&str> = PALETTE
            .iter()
            .filter(|s| s.external)
            .map(|s| s.id)
            .collect();
        assert_eq!(external, ["apply", "migrate", "bootstrap"]);
        assert!(!spec("bootstrap-check").external);
        assert_eq!(
            built("bootstrap-check", "C0example.satz", &BTreeMap::new()),
            ["bootstrap", "C0example.satz", "--dry-run"]
        );
    }

    /// Every id a destination gathers is an entry of the palette, and every entry is
    /// reachable: the palette itself lists them all, so a command that belongs to
    /// neither destination is still one keystroke away.
    #[test]
    fn the_destinations_name_entries_that_exist() {
        for id in APPLY
            .iter()
            .chain(APPLY_WORKLOAD.iter())
            .chain(COMPLIANCE.iter())
        {
            assert!(spec_of(id).is_some(), "{id}");
        }
        assert!(spec_of("no-such-command").is_none());
    }

    /// satz's ADR 0021: a reporting command takes one `--format` and one `--out`, both
    /// required. `update-prerequisites` is the one entry the ADR leaves on the console,
    /// and the palette runs it read-only.
    #[test]
    fn every_reporting_command_names_a_format_and_a_destination() {
        let reporting: Vec<&str> = PALETTE.iter().filter(|s| s.reports).map(|s| s.id).collect();
        assert_eq!(
            reporting,
            ["questions", "check-presets", "require", "report-compliance"]
        );
        for s in PALETTE.iter().filter(|s| s.reports) {
            let args = built(s.id, "C0example.satz", &defaults(s));
            assert!(args.iter().any(|a| a == "--format"), "{}: {args:?}", s.id);
            assert_eq!(
                args.iter().filter(|a| *a == "--out").count(),
                1,
                "{}: {args:?}",
                s.id
            );
        }
        let prerequisites = spec("update-prerequisites");
        assert!(!prerequisites.reports);
        assert_eq!(prerequisites.tail, ["--report-only"]);
        let args = built(
            "update-prerequisites",
            "C0example.satz",
            &defaults(prerequisites),
        );
        assert_eq!(
            args,
            ["update-prerequisites", "C0example.satz", "--report-only"]
        );
    }

    /// The palette writes no estate file: `RunCommand` holds no write lock and reloads no
    /// model, so the two commands that write one by default are pinned to their reporting
    /// mode, and `get-presets` is offered without the `--force` that overwrites the packs
    /// the estate uses. The writing runs are the locked actions' and the terminal's.
    #[test]
    fn the_palette_runs_no_writer_of_the_estate() {
        for id in ["merge-presets", "update-prerequisites"] {
            let s = spec(id);
            assert_eq!(s.tail, ["--report-only"], "{id}");
            assert!(
                !s.fields
                    .iter()
                    .any(|f| matches!(f, Field::Flag { flag, .. } if *flag == "--report-only")),
                "{id}: the flag is fixed, not a choice"
            );
        }
        assert_eq!(
            built(
                "merge-presets",
                "C0example.satz",
                &defaults(spec("merge-presets"))
            ),
            [
                "merge-presets",
                "--estate",
                "C0example.satz",
                "--report-only"
            ]
        );
        assert!(
            !spec("get-presets")
                .fields
                .iter()
                .any(|f| matches!(f, Field::Flag { flag, .. } if *flag == "--force")),
            "get-presets offers no --force"
        );
        assert_eq!(
            built(
                "get-presets",
                "C0example.satz",
                &defaults(spec("get-presets"))
            ),
            ["get-presets"]
        );
    }

    /// The log is for a person: no entry opens on `json`, and no entry's fixed words
    /// fix a format. `json` stays a choice for whoever wants the file.
    #[test]
    fn no_entry_defaults_to_json_and_no_tail_fixes_a_format() {
        for s in PALETTE {
            assert!(
                !s.tail.iter().any(|w| *w == "--format" || *w == "json"),
                "{}: {:?}",
                s.id,
                s.tail
            );
            for f in s.fields {
                if let Field::Choice {
                    flag: "--format",
                    options,
                    default,
                    ..
                } = f
                {
                    assert_ne!(*default, "json", "{}", s.id);
                    assert!(options.contains(default), "{}", s.id);
                }
            }
            let args = built(s.id, "C0example.satz", &defaults(s));
            assert!(!args.iter().any(|a| a == "json"), "{}: {args:?}", s.id);
        }
    }

    /// The one-click entries are palette entries the app runs itself, at their
    /// defaults: satz's own command, with the estate, in the format a person reads.
    #[test]
    fn one_click_runs_satz_s_own_commands_in_text() {
        let run = |id: &str| one_click(spec(id), "C0example.satz").unwrap();
        for id in ONE_CLICK {
            assert!(!spec(id).external, "{id}");
        }
        assert_eq!(run("whoami"), ["whoami", "C0example.satz"]);
        assert_eq!(
            run("transpile-check"),
            ["transpile", "C0example.satz", "--check"]
        );
        let questions = run("questions");
        assert_eq!(
            questions[..4],
            ["questions", "C0example.satz", "--format", "text"]
        );
        assert!(
            Path::new(questions.last().unwrap()).starts_with(reports_dir()),
            "{questions:?}"
        );
    }

    #[test]
    fn a_reporting_command_takes_the_app_s_file_and_a_named_one_wins() {
        let v = defaults(spec("questions"));
        assert_eq!(
            built("questions", "C0example.satz", &v),
            [
                "questions",
                "C0example.satz",
                "--format",
                "text",
                "--out",
                OUT
            ]
        );
        let mut v = defaults(spec("report-compliance"));
        v.insert("out".into(), "evidence/cis.md".into());
        let args = built("report-compliance", "C0example.satz", &v);
        assert_eq!(args.iter().filter(|a| *a == "--out").count(), 1, "{args:?}");
        assert!(args.ends_with(&["--out".to_string(), "evidence/cis.md".to_string()]));
    }

    #[test]
    fn the_app_s_file_is_named_for_the_format_it_holds() {
        let s = spec("questions");
        let mut v = defaults(s);
        assert_eq!(
            report_path(s, &v).file_name().unwrap(),
            std::ffi::OsStr::new("questions.txt")
        );
        v.insert("format".into(), "markdown".into());
        assert_eq!(
            report_path(s, &v).file_name().unwrap(),
            std::ffi::OsStr::new("questions.md")
        );
        v.insert("format".into(), "json".into());
        assert_eq!(
            report_path(s, &v).file_name().unwrap(),
            std::ffi::OsStr::new("questions.json")
        );
        assert!(report_path(s, &v).starts_with(reports_dir()));
    }
}
