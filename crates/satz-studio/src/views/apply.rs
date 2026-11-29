//! The Apply destination: the estate's way to the organization, in the order it is
//! walked. Who runs it — the sign-in check, `satz_whoami` — then what state it is in,
//! then the steps: the checks that go further than the transpile every reload runs, the
//! bootstrap, the HCL code, its directory, the plan and the apply
//! ([ADR 0028](../../../../docs/adr/0028-apply-is-one-destination-and-starts-with-who-is-signed-in.md)).
//!
//! `transpile`, `hcl-init` and `plan` run in the app. The three that change a live
//! organization run in your terminal: `apply` because the tool's approval prompt is the
//! safety step, `bootstrap` because it creates the bootstrap's resources as you, and `migrate` because it
//! rewrites the estate and copies the state to the other backend without asking
//! ([ADR 0006](../../../../docs/adr/0006-apply-and-bootstrap-run-in-the-users-terminal.md),
//! [ADR 0012](../../../../docs/adr/0012-migrate-hands-off-to-the-terminal.md)).
//!
//! `update-prerequisites` is the one entry here that can WRITE. The deck runs it
//! `--report-only`, because a command cannot rewrite the estate under the window; the
//! writing run is its own button, which goes through satz's own writer under the
//! estate's write lock and is followed by a reload, like every other write.

use dioxus::prelude::*;
use satz_studio_core::agent;
use satz_studio_core::diag::Severity;
use satz_studio_core::satz::reports::WhoamiReport;

use dioxus_icons::lucide::{
    CircleAlert, CircleCheck, CircleDashed, CircleUser, FolderCog, LogIn, NotebookPen, RefreshCw,
    ShieldUser, UserX,
};

use crate::components::badge::{Badge, BadgeVariant};
use crate::components::button::{Button, ButtonVariant};
use crate::components::card::{Card, CardContent, CardHeader};
use crate::components::progress::Progress;
use crate::state::{
    AppStore, AppStoreStoreExt, EstateAction, EstateStoreStoreExt, SignIn, ToastKind, estate_mode,
    toast,
};
use crate::views::commands::{APPLY, APPLY_WORKLOAD, CommandDeck};
use satz_studio_core::satz::reports::EstateMode;

/// The command that signs in, as satz's own refusal names it.
const SIGN_IN: &str = "gcloud auth application-default login";

/// The steps of the walk: an organization's estate's, or those of a workload estate. An
/// estate whose kind is not known walks the steps every estate has: the bootstrap and the
/// state's move are an organization's, and are offered once it is known to be one.
pub fn steps(mode: Option<EstateMode>) -> &'static [&'static str] {
    match mode {
        Some(EstateMode::Organization) => APPLY,
        Some(EstateMode::Workload) | None => APPLY_WORKLOAD,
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

/// What Apply says above its steps about the ones it does not offer; nothing for an
/// organization's estate, which is offered every step.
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
    let dir = open.session.dir.hcl_dir();
    let compiles = !diagnostics.iter().any(|d| d.severity == Severity::Error);
    let prerequisites: Vec<String> = diagnostics
        .iter()
        .filter(|d| d.kind.as_deref() == Some("prerequisites") && d.severity != Severity::Info)
        .map(|d| d.message.clone())
        .collect();
    let (headline, failed) = sign_in_headline(sign_in.as_ref());
    let mode = estate_mode(app);
    let workload = mode == Some(EstateMode::Workload);

    rsx! {
        div { class: "view apply",
            h1 { class: "view__title", "Apply" }
            p { class: "view__lead", "The estate's way to the organization: who runs it, what state it is in, and the steps in the order they are walked." }

            Card { class: "apply__signin",
                CardHeader {
                    header { class: "apply__head",
                        if failed { UserX { size: 22 } } else { CircleUser { size: 22 } }
                        h2 { class: "apply__title", class: if failed { "apply__title--error" }, "{headline}" }
                        span { class: "grow" }
                        Button {
                            variant: ButtonVariant::Ghost,
                            disabled: sign_in == Some(SignIn::Checking),
                            onclick: move |_| handle.send(EstateAction::CheckSignIn),
                            RefreshCw { size: 16 }
                            "Check again"
                        }
                    }
                }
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

            Card {
                CardContent { class: "apply__state",
                    FolderCog { size: 22 }
                    code { class: "apply__dir", "{dir.display()}" }
                    span { class: "grow" }
                    Badge { variant: if compiles { BadgeVariant::Outline } else { BadgeVariant::Destructive },
                        if compiles { CircleCheck { size: 12 } } else { CircleAlert { size: 12 } }
                        if compiles { "transpiles" } else { "does not transpile" }
                    }
                    Badge { variant: BadgeVariant::Outline,
                        if prerequisites.is_empty() { CircleCheck { size: 12 } } else { CircleDashed { size: 12 } }
                        "{prerequisites_badge(mode, prerequisites.is_empty())}"
                    }
                    Badge { variant: BadgeVariant::Outline,
                        if hcl.transpiled { CircleCheck { size: 12 } } else { CircleDashed { size: 12 } }
                        if hcl.transpiled { "main.tf written" } else { "not transpiled" }
                    }
                    Badge { variant: BadgeVariant::Outline,
                        if hcl.initialised { CircleCheck { size: 12 } } else { CircleDashed { size: 12 } }
                        if hcl.initialised { "initialized" } else { "not initialized" }
                    }
                }
            }

            if !prerequisites.is_empty() {
                Card { class: "apply__prerequisites",
                    CardHeader {
                        header { class: "apply__head",
                            ShieldUser { size: 22 }
                            h2 { class: "apply__title",
                                if workload { "An API is not declared" } else { "The prerequisites are not declared" }
                            }
                        }
                    }
                    CardContent {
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
                            Button {
                                disabled: loading,
                                onclick: move |_| handle.send(EstateAction::WritePrerequisites),
                                NotebookPen { size: 16 }
                                "Write them into the estate"
                            }
                        }
                    }
                }
            }

            if let Some(note) = steps_note(mode) {
                p { class: "view__lead", "{note}" }
            }
            CommandDeck { key: "{mode:?}", ids: steps(mode).to_vec() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use satz_studio_core::satz::reports::{
        WhoamiCredential, WhoamiEstate, WhoamiPermissions, WhoamiQuotaProject,
    };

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

    /// A workload estate's badge speaks of APIs alone: its roles are the organization's
    /// to grant and are never declared in it.
    #[test]
    fn a_workload_estates_badge_names_no_rights() {
        for declared in [true, false] {
            assert!(prerequisites_badge(Some(EstateMode::Workload), declared).starts_with("APIs"));
            assert!(
                prerequisites_badge(Some(EstateMode::Organization), declared).starts_with("rights")
            );
        }
    }

    /// An estate whose kind is not known is taken for neither kind: it walks the steps
    /// every estate has, without the bootstrap and the state's move, its badge names
    /// neither rights nor APIs, and the view says why.
    #[test]
    fn an_estate_of_unknown_kind_is_offered_no_bootstrap_and_no_migration() {
        assert_eq!(steps(None), steps(Some(EstateMode::Workload)));
        for id in ["bootstrap", "bootstrap-check", "migrate"] {
            assert!(!steps(None).contains(&id), "{id}");
        }
        for declared in [true, false] {
            assert!(prerequisites_badge(None, declared).starts_with("prerequisites"));
        }
        assert!(steps_note(None).unwrap().contains("not known"));
        assert!(steps_note(Some(EstateMode::Workload)).is_some());
        assert_eq!(steps_note(Some(EstateMode::Organization)), None);
    }

    /// A workload estate walks the organization's steps without the bootstrap and without
    /// the state's move, in the same order.
    #[test]
    fn a_workload_estate_has_no_bootstrap_and_no_migration() {
        let workload = steps(Some(EstateMode::Workload));
        let organization = steps(Some(EstateMode::Organization));
        for id in ["bootstrap", "bootstrap-check", "migrate"] {
            assert!(
                organization.contains(&id) && !workload.contains(&id),
                "{id}"
            );
        }
        let rest: Vec<&str> = organization
            .iter()
            .copied()
            .filter(|id| workload.contains(id))
            .collect();
        assert_eq!(rest, workload);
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
