//! The Estate destination's Interfaces tab: what the estate publishes to the projects
//! that read it, as `satz interfaces` reports it — the core exports every interface
//! carries, then one card per declared interface with what it uses and what it exports,
//! and the list params it declares. The rows are satz's report; the app derives no export
//! and no interface of its own (ADR 0023).

use dioxus::prelude::*;

use satz_studio_core::entries::{EntryList, commented_items};
use satz_studio_core::satz::reports::{
    ExportHow, ExportRow, InterfaceRow, InterfacesReport, RequestRow,
};

use dioxus_icons::lucide::{
    Braces, CircleAlert, FolderOpen, Globe, Inbox, Key as KeyIcon, Link as LinkIcon, Package,
    Search, Type as TypeIcon, Waypoints,
};

use crate::components::badge::{Badge, BadgeVariant};
use crate::components::button::{Button, ButtonVariant};
use crate::components::card::{Card, CardContent, CardHeader};
use crate::components::progress::Progress;
use crate::state::{AppStore, AppStoreStoreExt, EstateStoreStoreExt, ToastKind, toast};
use crate::widgets::EntryTable;

/// The icon of an export's `how` badge.
fn how_icon(how: ExportHow) -> Element {
    match how {
        ExportHow::Static => rsx! { TypeIcon { size: 12 } },
        ExportHow::Lookup => rsx! { Search { size: 12 } },
        ExportHow::Map => rsx! { Braces { size: 12 } },
    }
}

/// The label of an export's `how` badge: the word satz writes, and the type of an `all` map.
fn how_label(row: &ExportRow) -> String {
    match &row.all {
        Some(t) => format!("{} · {t}", row.how.as_str()),
        None => row.how.as_str().to_string(),
    }
}

#[component]
pub fn InterfacesPane() -> Element {
    let app = use_context::<Store<AppStore>>();
    let interfaces = app.estate().interfaces().cloned();

    let body = match interfaces {
        None => rsx! {
            Card {
                CardContent { class: "interfaces__empty",
                    Progress { value: None }
                    p { "Reading what the estate publishes…" }
                }
            }
        },
        Some(Err(e)) => rsx! {
            div { class: "interfaces__error",
                CircleAlert { size: 20 }
                div {
                    p { "satz interfaces could not say what the estate publishes:" }
                    pre { "{e}" }
                }
            }
        },
        Some(Ok(report)) => rsx! {
            ReportCards { report }
        },
    };

    rsx! {
        div { class: "pane interfaces",
            div { class: "interfaces__head",
                p { class: "view__lead",
                    "What the estate publishes for other estates to read, as satz interfaces reports it: the core exports every interface carries, then each interface with what it uses and what it exports. satz transpile writes each one to an interface folder under interfaces/outgoing/. Delegated access is given by an entry of the list param delegations in presets/delegation.satz."
                }
            }
            {body}
        }
    }
}

/// The core card and one card per interface.
#[component]
fn ReportCards(report: InterfacesReport) -> Element {
    if report.exports.is_empty() && report.interfaces.is_empty() {
        return rsx! {
            Card {
                CardContent { class: "interfaces__empty",
                    Waypoints { size: 48, class: "placeholder__icon" }
                    p { "The estate publishes nothing to a project: it declares no export and no interface." }
                }
            }
        };
    }
    let core: Vec<ExportRow> = report.core().cloned().collect();
    rsx! {
        Card { class: "interfaces__card",
            CardHeader {
                div { class: "interfaces__card-head",
                    Package { size: 22 }
                    h2 { class: "interfaces__name", "core" }
                    span { class: "interfaces__supporting", "every interface carries these" }
                }
            }
            CardContent {
                if core.is_empty() {
                    p { class: "interfaces__supporting", "No core export." }
                }
                for row in core {
                    ExportLine { key: "{row.name}", row: row.clone() }
                }
            }
        }
        for iface in report.interfaces.clone() {
            InterfaceCard {
                key: "{iface.name}",
                rows: report.of(&iface.name).cloned().collect::<Vec<_>>(),
                iface: iface.clone(),
            }
        }
        if !report.list_params.is_empty() {
            RequestsCard { requests: report.list_params.clone() }
        }
    }
}

/// The list params the estate's packs declare with `entries` — a delegation, a delegated
/// resource, a subnet — each with its declaration and its entry table (`EntryTable`, ADR
/// 0040), the same table Estate → Params shows on a list the estate binds. A list the
/// estate does not bind yet stands here alone, and its first entry is added here. A named
/// use's list is the one the estate binds as `<name>.<list>`.
#[component]
fn RequestsCard(requests: Vec<RequestRow>) -> Element {
    let app = use_context::<Store<AppStore>>();
    let loading = app.estate().loading().cloned();
    let model = app.estate().model().cloned();
    let cst = app.estate().cst().cloned();
    let contributions = app.estate().contributions().cloned();
    rsx! {
        Card { class: "interfaces__card",
            CardHeader {
                div { class: "interfaces__card-head",
                    Inbox { size: 22 }
                    h2 { class: "interfaces__name", "Lists that take entries" }
                }
            }
            CardContent {
                p { class: "interfaces__supporting",
                    "A pack declares what an entry of its list is: delegated access, a subnet, a budget. The table under each list adds, changes and removes this estate's own entries ("
                    code { "satz add-entry" }
                    ", "
                    code { "set-entry" }
                    ", "
                    code { "remove-entry" }
                    "); a workload's team asks for one in a request file, "
                    code { "contributes_<list param>" }
                    ", checked with "
                    code { "satz check-request" }
                    "."
                }
                for r in requests {
                    {
                        let bound = model.as_ref().and_then(|m| m.params.iter().find(|p| p.name == r.param).cloned());
                        let commented = match (&bound, &cst) {
                            (Some(row), Some(cst)) => commented_items(cst, row.id),
                            _ => Vec::new(),
                        };
                        let list = EntryList::build(&r, bound.as_ref().map(|b| &b.value), &commented, &contributions);
                        rsx! {
                            div { key: "{r.param}", class: "interfaces__export",
                                div { class: "interfaces__export-head",
                                    code { class: "interfaces__export-name", "{r.param}" }
                                    Badge { variant: BadgeVariant::Outline,
                                        KeyIcon { size: 12 }
                                        "key {r.key}"
                                    }
                                    span { class: "interfaces__supporting",
                                        {format!("{} entr{}", r.entries, if r.entries == 1 { "y" } else { "ies" })}
                                    }
                                    span { class: "grow" }
                                    code { class: "interfaces__at", "{r.file}:{r.line}" }
                                }
                                code { class: "interfaces__value", {r.fields_shown()} }
                                if let Some(d) = r.description.clone() {
                                    p { class: "interfaces__supporting", "{d}" }
                                }
                                if let Some(name) = &r.named {
                                    p { class: "interfaces__supporting",
                                        "The list of the named use " code { "{name}" } ": this estate binds it, and no request file adds to it."
                                    }
                                }
                                EntryTable { list, disabled: loading }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn InterfaceCard(iface: InterfaceRow, rows: Vec<ExportRow>) -> Element {
    let app = use_context::<Store<AppStore>>();
    // the interface folder the last transpile wrote: what a workload's team copies
    let folder = app
        .open()
        .cloned()
        .map(|o| o.session.dir.outgoing_dir().join(&iface.name));
    rsx! {
        Card { class: "interfaces__card",
            CardHeader {
                div { class: "interfaces__card-head",
                    Waypoints { size: 22 }
                    h2 { class: "interfaces__name", "{iface.name}" }
                    if iface.common {
                        Badge { variant: BadgeVariant::Outline, class: "interfaces__common",
                            Globe { size: 12 }
                            "common"
                        }
                    }
                    span { class: "grow" }
                    code { class: "interfaces__at", "{iface.file}:{iface.line}" }
                    if let Some(folder) = folder.filter(|_| !iface.common) {
                        Button {
                            variant: ButtonVariant::Ghost,
                            onclick: move |_| {
                                if !folder.is_dir() {
                                    toast(app, ToastKind::Info, format!("{} is not written yet: Apply → transpile writes it", folder.display()));
                                } else if let Err(e) = open::that(&folder) {
                                    toast(app, ToastKind::Error, format!("{}: {e}", folder.display()));
                                }
                            },
                            FolderOpen { size: 16 }
                            "Show folder"
                        }
                    }
                }
            }
            CardContent {
                if iface.common {
                    p { class: "interfaces__supporting",
                        "In the library every project's folder carries."
                    }
                }
                if let Some(n) = &iface.named {
                    p { class: "interfaces__supporting",
                        "Of the named use {n}: its own folder, never common."
                    }
                }
                if !iface.uses.is_empty() {
                    div { class: "interfaces__uses",
                        span { class: "interfaces__supporting", "uses" }
                        for u in iface.uses.clone() {
                            Badge { key: "{u}", variant: BadgeVariant::Outline,
                                Waypoints { size: 12 }
                                "{u}"
                            }
                        }
                    }
                }
                if rows.is_empty() {
                    p { class: "interfaces__supporting",
                        "Declares no export of its own: it carries the core exports and those of the interfaces it uses."
                    }
                }
                for row in rows {
                    ExportLine { key: "{row.name}", row: row.clone() }
                }
            }
        }
    }
}

/// One export: its name, how a project holds it, the value, what may be attached to it,
/// its description and where it is declared.
#[component]
fn ExportLine(row: ExportRow) -> Element {
    rsx! {
        div { class: "interfaces__export",
            div { class: "interfaces__export-head",
                code { class: "interfaces__export-name", "{row.name}" }
                Badge { variant: BadgeVariant::Outline,
                    {how_icon(row.how)}
                    {how_label(&row)}
                }
                for a in row.attach.clone() {
                    Badge { key: "{a}", variant: BadgeVariant::Outline,
                        LinkIcon { size: 12 }
                        "attach {a}"
                    }
                }
                span { class: "grow" }
                code { class: "interfaces__at", "{row.file}:{row.line}" }
            }
            code { class: "interfaces__value", "{row.value}" }
            if let Some(d) = &row.description {
                p { class: "interfaces__supporting", "{d}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHOWCASE: &str =
        include_str!("../../../satz-studio-core/tests/fixtures/interfaces-showcase.json");

    fn report() -> InterfacesReport {
        serde_json::from_str(SHOWCASE).unwrap()
    }

    #[test]
    fn a_map_names_its_type() {
        let r = report();
        let map = r
            .exports
            .iter()
            .find(|e| e.how == ExportHow::Map)
            .expect("the showcase exports a map");
        assert!(how_label(map).starts_with("map · "), "{}", how_label(map));
    }
}
