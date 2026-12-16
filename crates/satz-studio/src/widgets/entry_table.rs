//! A list of objects with an `entries` statement as a table (ADR 0040): one row per entry,
//! one column per field the declaration lists, the key first; Edit and Remove on an entry
//! the estate writes, "added by <file>" on one a pack contributes, and "Add entry". The
//! form in the dialog is built from the declaration, and every write is satz's own —
//! `satz_add_entry`, `satz_set_entry`, `satz_remove_entry` — under the delegated-write
//! discipline; a refusal stands in the dialog as satz said it. The library has no table,
//! so it is a plain HTML table laid out by `app.css`.

use dioxus::prelude::*;
use dioxus_icons::lucide::{Check, KeyRound, Pencil, Plus, Trash2};
use satz_studio_core::entries::{
    CellKind, EntryList, Form, Input, Origin, add_args, kind_of, set_args,
};
use satz_studio_core::satz::reports::{EntryField, RemoveEntryArgs, RequestRow};

use super::{CommandButton, Field, SwitchRow, TagList, Tip};
use crate::components::badge::{Badge, BadgeVariant};
use crate::components::button::{Button, ButtonSize, ButtonVariant};
use crate::components::dialog::{Dialog, DialogTitle};
use crate::components::label::Label;
use crate::state::{
    AppStore, AppStoreStoreExt, EntryOp, EstateAction, EstateStoreStoreExt, Running, is_running,
    start,
};
use crate::views::pack_sources::Refused;

/// The line under a field of the form: the pattern its value matches, and what an empty
/// field takes — the value of another field of the entry, or the declaration's default.
pub fn field_hint(request: &RequestRow, field: &str, kind: EntryField) -> String {
    let mut parts = Vec::new();
    if let Some(p) = request.patterns.get(field) {
        parts.push(format!("matches {p}"));
    }
    if let Some(template) = request.generated.get(field) {
        parts.push(format!(
            "a new entry left empty gets one drawn by satz, {template}"
        ));
    } else if let Some(other) = request.field_defaults.get(field) {
        parts.push(format!("empty takes the entry's {other}"));
    } else if kind != EntryField::Bool
        && let Some(d) = request.default_text(field).filter(|d| !d.is_empty())
    {
        parts.push(format!("empty takes {d}"));
    }
    parts.join("; ")
}

/// The line under an existing entry's key while it is locked (ADR 0040).
pub const KEY_HINT: &str = "The key names the entry.";

/// The warning "Rename key…" shows before it unlocks the key (ADR 0040).
pub const RENAME_WARNING: &str = "Renaming recreates everything built from this entry — its resources are destroyed and created under the new key.";

/// Why an entry the estate does not write cannot be changed here: the tooltip of its
/// "fixed" mark. `None` for an entry the estate writes.
pub fn fixed_tip(request: &RequestRow, origin: &Origin) -> String {
    match origin {
        Origin::Own { .. } => String::new(),
        Origin::Contributed { file } => format!(
            "Added by {file} through `contributes_{}` — changed in that file, not in the estate's params.",
            request.param
        ),
        Origin::Elsewhere => format!(
            "Not written in the estate's params — it comes from {}'s default; bind the list in the estate's params to change its entries.",
            request.file
        ),
    }
}

/// The mark of an entry the window does not change: a key and "fixed", the reason in its
/// tooltip — a mark is an icon and a word, as `marks.rs` draws them.
#[component]
fn FixedBadge(text: String) -> Element {
    rsx! {
        Tip { text,
            Badge { variant: BadgeVariant::Outline,
                KeyRound { size: 12 }
                "fixed"
            }
        }
    }
}

/// The dialog's title: a new entry, or the entry it changes.
pub fn form_title(list: &str, key: Option<&str>) -> String {
    match key {
        None => format!("Add an entry to {list}"),
        Some(k) => format!("Edit {k} of {list}"),
    }
}

/// The form the dialog holds: a new entry, or the entry named `key`.
#[derive(Debug, Clone, PartialEq)]
struct Editing {
    key: Option<String>,
    form: Form,
}

#[component]
pub fn EntryTable(list: EntryList, #[props(default)] disabled: bool) -> Element {
    let app = use_context::<Store<AppStore>>();
    let handle = use_coroutine_handle::<EstateAction>();
    let mut editing = use_signal(|| None::<Editing>);
    let mut removing = use_signal(|| None::<String>);
    // a write this table asked for and satz has not answered yet
    let mut asked = use_signal(|| false);
    use_effect(move || {
        let said = app.estate().entry_change().cloned();
        if !*asked.peek() {
            return;
        }
        match said {
            Some(Ok(())) => {
                asked.set(false);
                editing.set(None);
                removing.set(None);
            }
            Some(Err(_)) => asked.set(false),
            None => {}
        }
    });
    let refused = match (asked(), app.estate().entry_change().cloned()) {
        (false, Some(Err(said))) => Some(said),
        _ => None,
    };
    let request = list.request.clone();
    let current = editing();
    // satz is writing an entry of this list: the dialog that asked keeps its spinner and
    // stays open until satz has answered and the estate is read again (ADR 0042)
    let writing = is_running(app, &Running::Entry(request.param.clone()));
    let busy = asked() || writing;
    let send = use_callback(move |op: EntryOp| {
        app.estate().entry_change().set(None);
        asked.set(true);
        start(app, handle, EstateAction::Entry(op));
    });
    let open_form = use_callback(move |e: Editing| {
        app.estate().entry_change().set(None);
        editing.set(Some(e));
    });

    rsx! {
        div { class: "entry-table",
            if list.rows.is_empty() {
                p { class: "entry-table__empty", "No entry yet." }
            } else {
                table { class: "entry-table__table",
                    thead {
                        tr {
                            for c in list.columns.clone() {
                                th { key: "{c}", "{c}" }
                            }
                            th { class: "entry-table__actions" }
                        }
                    }
                    tbody {
                        for row in list.rows.clone() {
                            tr { key: "{row.key}",
                                for (i, cell) in row.cells.iter().enumerate() {
                                    td { key: "{i}",
                                        match cell.kind {
                                            CellKind::Read => rsx! {
                                                Tip { text: "Reads a value, kept as written: change it in the estate file.",
                                                    code { class: "entry-table__read", "{cell.text}" }
                                                }
                                            },
                                            CellKind::Default => rsx! {
                                                Tip { text: "Not written in the entry: the declaration's default.",
                                                    code { class: "entry-table__default", "{cell.text}" }
                                                }
                                            },
                                            CellKind::Written => rsx! {
                                                code { "{cell.text}" }
                                            },
                                        }
                                    }
                                }
                                td { class: "entry-table__actions",
                                    match &row.origin {
                                        Origin::Own { .. } => {
                                            let form = Form::of_entry(&request, &row);
                                            let key = row.key.clone();
                                            let remove_key = row.key.clone();
                                            rsx! {
                                                Button {
                                                    variant: ButtonVariant::Ghost,
                                                    size: ButtonSize::Icon,
                                                    title: "Edit",
                                                    "aria-label": "Edit {row.key}",
                                                    disabled: disabled || form.is_none(),
                                                    onclick: move |_| {
                                                        if let Some(form) = form.clone() {
                                                            open_form(Editing { key: Some(key.clone()), form });
                                                        }
                                                    },
                                                    Pencil { size: 16 }
                                                }
                                                Button {
                                                    variant: ButtonVariant::Ghost,
                                                    size: ButtonSize::Icon,
                                                    title: "Remove",
                                                    "aria-label": "Remove {row.key}",
                                                    disabled,
                                                    onclick: move |_| {
                                                        app.estate().entry_change().set(None);
                                                        removing.set(Some(remove_key.clone()));
                                                    },
                                                    Trash2 { size: 16 }
                                                }
                                            }
                                        }
                                        other => rsx! {
                                            FixedBadge { text: fixed_tip(&request, other) }
                                        },
                                    }
                                }
                            }
                        }
                    }
                }
            }
            div { class: "entry-table__foot",
                Button {
                    variant: ButtonVariant::Secondary,
                    disabled,
                    onclick: {
                        let request = request.clone();
                        move |_| open_form(Editing { key: None, form: Form::new_entry(&request) })
                    },
                    Plus { size: 16 }
                    "Add entry"
                }
            }
        }
        Dialog {
            open: current.is_some(),
            on_open_change: move |now: bool| {
                if !now && !busy {
                    editing.set(None);
                }
            },
            class: "interfaces__add",
            DialogTitle {
                {current.as_ref().map(|e| form_title(&request.param, e.key.as_deref())).unwrap_or_default()}
            }
            if let Some(e) = current.clone() {
                EntryForm {
                    request: request.clone(),
                    row_commented: e.key.as_deref().and_then(|k| list.row(k)).is_some_and(|r| matches!(r.origin, Origin::Own { commented: true, .. })),
                    editing: e,
                    refused: refused.clone(),
                    busy,
                    onchange: move |form: Form| {
                        if let Some(mut e) = editing() {
                            e.form = form;
                            editing.set(Some(e));
                        }
                    },
                    oncancel: move |_| editing.set(None),
                    onsave: move |op: EntryOp| send(op),
                    list: list.clone(),
                }
            }
        }
        Dialog {
            open: removing().is_some(),
            on_open_change: move |now: bool| {
                if !now && !busy {
                    removing.set(None);
                }
            },
            DialogTitle {
                {removing().map(|k| format!("Remove {k} from {}?", request.param)).unwrap_or_default()}
            }
            div { class: "dialog-body",
                p { "satz remove-entry takes the entry out of the estate's params, and keeps the file only when the estate transpiles without it." }
                if let Some(said) = refused.clone() {
                    Refused { said }
                }
            }
            div { class: "dialog-actions",
                Button { variant: ButtonVariant::Ghost, disabled: busy, onclick: move |_| removing.set(None), "Cancel" }
                CommandButton {
                    variant: ButtonVariant::Destructive,
                    running: busy,
                    icon: rsx! { Trash2 { size: 16 } },
                    onclick: {
                        let list_name = request.param.clone();
                        move |_| {
                            if let Some(key) = removing() {
                                send(EntryOp::Remove(RemoveEntryArgs { list: list_name.clone(), key }));
                            }
                        }
                    },
                    "Remove"
                }
            }
        }
    }
}

/// The form of one entry: a labelled field per field the declaration lists, the key first —
/// a switch for a yes or no, the list field for a list, a monospace line otherwise — and a
/// field the entry writes as a read shown as written.
#[component]
fn EntryForm(
    request: RequestRow,
    list: EntryList,
    editing: Editing,
    row_commented: bool,
    refused: Option<String>,
    busy: bool,
    onchange: EventHandler<Form>,
    oncancel: EventHandler<()>,
    onsave: EventHandler<EntryOp>,
) -> Element {
    let form = editing.form.clone();
    // "Rename key…" pressed: the warning stands until the key is unlocked or left locked
    let mut warned = use_signal(|| false);
    let op = match &editing.key {
        None => add_args(&request, &form).map(EntryOp::Add),
        Some(k) => list
            .row(k)
            .and_then(|row| set_args(&request, row, &form))
            .map(EntryOp::Set),
    };
    let why_not = match (&op, &editing.key) {
        (Some(_), _) => None,
        (None, None) => Some(format!("an entry is named by its {}", request.key)),
        (None, Some(_)) => Some("nothing changed".to_string()),
    };
    rsx! {
        div { class: "dialog-body",
            if let Some(d) = request.description.clone() {
                p { class: "entry-table__supporting", "{d}" }
            }
            if row_commented {
                p { class: "entry-table__supporting",
                    "This entry holds comments: Save writes it without them."
                }
            }
            div { class: "entry-form",
            for f in list.columns.clone() {
                {
                    let now = editing.key.as_deref().and_then(|k| list.row(k)).and_then(|r| r.resolved.get(&f).cloned());
                    let kind = kind_of(&request, &f, now.as_ref());
                    let hint = field_hint(&request, &f, kind);
                    let label = if f == request.key { format!("{f} (names the entry)") } else { f.clone() };
                    if f == request.key && let Some(key) = editing.key.clone() {
                        let id = format!("entry-key-{}", request.param.replace('.', "-"));
                        match form.rename.clone() {
                            Some(new) => {
                                let form = form.clone();
                                rsx! {
                                    Field {
                                        key: "{f}",
                                        label: format!("{label}, renamed"),
                                        value: new,
                                        monospace: true,
                                        disabled: busy,
                                        error: true,
                                        supporting: format!("{RENAME_WARNING} {hint}").trim().to_string(),
                                        oninput: move |v: String| {
                                            let mut next = form.clone();
                                            next.rename = Some(v);
                                            onchange.call(next);
                                        },
                                    }
                                }
                            }
                            None => {
                                let unlock = {
                                    let form = form.clone();
                                    let key = key.clone();
                                    move |_| {
                                        let mut next = form.clone();
                                        next.rename = Some(key.clone());
                                        warned.set(false);
                                        onchange.call(next);
                                    }
                                };
                                rsx! {
                                    div { key: "{f}", class: "field",
                                        Label { html_for: id.clone(), "{label}" }
                                        div { class: "entry-table__key",
                                            code { id, "{key}" }
                                            if !warned() {
                                                Button {
                                                    variant: ButtonVariant::Ghost,
                                                    size: ButtonSize::Sm,
                                                    disabled: busy,
                                                    onclick: move |_| warned.set(true),
                                                    "Rename key…"
                                                }
                                            }
                                        }
                                        if warned() {
                                            p { class: "field__supporting field__supporting--error", "{RENAME_WARNING}" }
                                            div { class: "entry-table__key",
                                                Button { variant: ButtonVariant::Ghost, size: ButtonSize::Sm, onclick: move |_| warned.set(false), "Keep the key" }
                                                Button { variant: ButtonVariant::Destructive, size: ButtonSize::Sm, onclick: unlock, "Rename" }
                                            }
                                        } else {
                                            p { class: "field__supporting", "{KEY_HINT}" }
                                        }
                                    }
                                }
                            }
                        }
                    } else if let Some(text) = form.kept.get(&f).cloned() {
                        let id = format!("entry-kept-{}-{f}", request.param.replace('.', "-"));
                        rsx! {
                            div { key: "{f}", class: "field",
                                Label { html_for: id.clone(), "{label}" }
                                code { id, class: "entry-table__read", "{text}" }
                                p { class: "field__supporting", "reads a value, kept as written: change it in the estate file" }
                            }
                        }
                    } else {
                        let input = form.inputs.get(&f).cloned();
                        let field = f.clone();
                        let set = {
                            let form = form.clone();
                            move |value: Input| {
                                let mut next = form.clone();
                                next.inputs.insert(field.clone(), value);
                                onchange.call(next);
                            }
                        };
                        match input {
                            Some(Input::Switch(on)) => rsx! {
                                SwitchRow {
                                    key: "{f}",
                                    label,
                                    checked: on,
                                    disabled: busy,
                                    onchange: move |v: bool| set(Input::Switch(v)),
                                }
                            },
                            Some(Input::List(items)) => rsx! {
                                TagList {
                                    key: "{f}",
                                    label,
                                    items,
                                    supporting: hint,
                                    disabled: busy,
                                    onchange: move |v: Vec<String>| set(Input::List(v)),
                                }
                            },
                            Some(Input::Text(text)) => rsx! {
                                Field {
                                    key: "{f}",
                                    label,
                                    value: text,
                                    monospace: true,
                                    disabled: busy,
                                    supporting: hint,
                                    oninput: move |v: String| set(Input::Text(v)),
                                }
                            },
                            None => rsx! {},
                        }
                    }
                }
            }
            }
            if let Some(said) = refused {
                Refused { said }
            }
        }
        div { class: "dialog-actions",
            if let Some(why) = why_not {
                span { class: "entry-table__supporting", "{why}" }
            }
            Button { variant: ButtonVariant::Ghost, disabled: busy, onclick: move |_| oncancel.call(()), "Cancel" }
            CommandButton {
                running: busy,
                disabled: op.is_none(),
                icon: rsx! { Check { size: 16 } },
                onclick: move |_| {
                    if let Some(op) = op.clone() {
                        onsave.call(op);
                    }
                },
                if editing.key.is_some() { "Save" } else { "Add" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn projects() -> RequestRow {
        serde_json::from_value(serde_json::json!({
            "param": "delegated_projects", "key": "name",
            "fields": ["name", "delegation", "apis", "budgets"],
            "patterns": {"name": "[a-z][a-z0-9-]*"},
            "description": null, "entries": 0, "rows": [],
            "defaults": {"apis": ["iam.googleapis.com", "storage.googleapis.com"], "budgets": false},
            "field_defaults": {"delegation": "name"},
            "file": "presets/delegated-projects.satz", "line": 60
        }))
        .unwrap()
    }

    /// The line under a field says the pattern, the field an empty one takes, or the
    /// default it takes; a switch shows its default and needs no line for it.
    #[test]
    fn a_field_says_its_pattern_and_what_empty_takes() {
        let r = projects();
        assert_eq!(
            field_hint(&r, "name", EntryField::Text),
            "matches [a-z][a-z0-9-]*"
        );
        assert_eq!(
            field_hint(&r, "delegation", EntryField::Text),
            "empty takes the entry's name"
        );
        assert_eq!(
            field_hint(&r, "apis", EntryField::List),
            "empty takes iam.googleapis.com,storage.googleapis.com"
        );
        assert_eq!(field_hint(&r, "budgets", EntryField::Bool), "");
    }

    /// A generated field says that satz draws it for a new entry left empty, with the template.
    #[test]
    fn a_generated_field_says_satz_draws_it() {
        let r: RequestRow = serde_json::from_value(serde_json::json!({
            "param": "delegations", "key": "name",
            "fields": ["name", "infrastructure_project_id"],
            "patterns": {"infrastructure_project_id": "[a-z][a-z0-9-]{4,28}[a-z0-9]"},
            "description": null, "entries": 0, "rows": [],
            "generated": {"infrastructure_project_id": "d{random4}-{each.name}"},
            "file": "presets/delegation.satz", "line": 100
        }))
        .unwrap();
        assert_eq!(
            field_hint(&r, "infrastructure_project_id", EntryField::Text),
            "matches [a-z][a-z0-9-]{4,28}[a-z0-9]; a new entry left empty gets one drawn by satz, d{random4}-{each.name}"
        );
    }

    /// A contributed entry names its file and the contribution; one written nowhere the
    /// window sees names the file whose default it is.
    #[test]
    fn a_fixed_entry_says_why_it_cannot_be_changed_here() {
        let r = projects();
        assert_eq!(
            fixed_tip(
                &r,
                &Origin::Contributed {
                    file: "team.satz".into()
                }
            ),
            "Added by team.satz through `contributes_delegated_projects` — changed in that file, not in the estate's params."
        );
        assert_eq!(
            fixed_tip(&r, &Origin::Elsewhere),
            "Not written in the estate's params — it comes from presets/delegated-projects.satz's default; bind the list in the estate's params to change its entries."
        );
    }

    #[test]
    fn the_title_names_the_list_and_the_entry() {
        assert_eq!(
            form_title("delegations", None),
            "Add an entry to delegations"
        );
        assert_eq!(
            form_title("delegations", Some("shop")),
            "Edit shop of delegations"
        );
    }
}
