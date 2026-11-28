//! A list of objects with an `entries` statement, as the window edits it (ADR 0040): one
//! row per entry with one cell per field the declaration lists, the key first, and the
//! arguments of satz's own writers — `satz_add_entry`, `satz_set_entry`,
//! `satz_remove_entry` — worked out from what a form holds. The fields are the
//! declaration's (`satz interfaces`' list params); the values are satz's resolved rows,
//! defaults filled in; which entries the estate writes itself, and how it writes each
//! field, is the estate file's own value of the list (`SourceValue`). An entry a pack
//! contributes is satz's `estate_contributions`. Nothing here writes a file.

use std::collections::BTreeMap;

use crate::cst::{Cst, NodeId, NodeKind};
use crate::model::{SourceValue, StrPart};
use crate::satz::reports::{AddEntryArgs, EntryField, RequestRow, SetEntryArgs};

/// The entries one pack contributes to a list, as satz's `estate_contributions` reads
/// them: the list, the contributing file and the entries it adds, resolved.
#[derive(Debug, Clone, PartialEq)]
pub struct Contributed {
    pub list: String,
    pub file: String,
    pub entries: Vec<serde_json::Value>,
}

/// An entry the estate writes: its key, its fields as written, and whether a comment
/// stands inside it.
type OwnEntry = (String, Vec<(String, SourceValue)>, bool);

/// Where an entry is written, which decides whether the window may change it.
#[derive(Debug, Clone, PartialEq)]
pub enum Origin {
    /// in the estate's own params: each field as the file writes it, and whether a comment
    /// stands inside the entry — one that `satz_set_entry` does not keep
    Own {
        written: Vec<(String, SourceValue)>,
        commented: bool,
    },
    /// added by a pack's `contributes_<list>`, in `file`: changed there, never here
    Contributed { file: String },
    /// in no file the estate's params or a contribution name: the declaration's own
    /// default value of the list
    Elsewhere,
}

impl Origin {
    pub fn is_own(&self) -> bool {
        matches!(self, Origin::Own { .. })
    }
}

/// How a cell's value stands in the entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellKind {
    /// a value the entry writes as text, a number, a yes or no or a list of those
    Written,
    /// a value that reads something — a named read, a param, an interpolation — shown as
    /// written; `satz_set_entry` keeps its text, and the window offers no field for it
    Read,
    /// a field the entry does not write: the declaration's default, or the value of the
    /// field its default names
    Default,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub text: String,
    pub kind: CellKind,
}

/// One entry: its key, one cell per column, and where it is written.
#[derive(Debug, Clone, PartialEq)]
pub struct EntryRow {
    pub key: String,
    pub cells: Vec<Cell>,
    pub origin: Origin,
    /// the entry as satz resolves it, every field with its value
    pub resolved: serde_json::Value,
}

/// A list of objects with an `entries` statement as the table shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct EntryList {
    pub request: RequestRow,
    /// the key field first, then the others in the declaration's order
    pub columns: Vec<String>,
    pub rows: Vec<EntryRow>,
}

impl EntryList {
    /// The table of `request`. `own` is the estate's own value of the list, when its
    /// params bind it, with `commented` saying for each of its items whether a comment
    /// stands inside it ([`commented_items`]); `contributed` is every contribution of the
    /// estate. Rows are in satz's order, contributions included.
    pub fn build(
        request: &RequestRow,
        own: Option<&SourceValue>,
        commented: &[bool],
        contributed: &[Contributed],
    ) -> EntryList {
        let columns = columns(request);
        let own: Vec<OwnEntry> = match own {
            Some(SourceValue::List(items)) => items
                .iter()
                .enumerate()
                .filter_map(|(i, item)| match item {
                    SourceValue::Obj(fields) => {
                        let key = fields
                            .iter()
                            .find(|(f, _)| *f == request.key)
                            .and_then(|(_, v)| resolved_text(v))?;
                        Some((
                            key,
                            fields.clone(),
                            commented.get(i).copied().unwrap_or(false),
                        ))
                    }
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        let rows = request
            .rows
            .iter()
            .filter_map(|row| {
                let key = key_of(row, &request.key)?;
                let origin =
                    if let Some((_, written, commented)) = own.iter().find(|(k, _, _)| *k == key) {
                        Origin::Own {
                            written: written.clone(),
                            commented: *commented,
                        }
                    } else if let Some(c) = contributed.iter().find(|c| {
                        c.list == request.param
                            && c.entries
                                .iter()
                                .any(|e| key_of(e, &request.key).as_deref() == Some(key.as_str()))
                    }) {
                        Origin::Contributed {
                            file: c.file.clone(),
                        }
                    } else {
                        Origin::Elsewhere
                    };
                let cells = columns
                    .iter()
                    .map(|f| cell(row, f, &origin))
                    .collect::<Vec<_>>();
                Some(EntryRow {
                    key,
                    cells,
                    origin,
                    resolved: row.clone(),
                })
            })
            .collect();
        EntryList {
            request: request.clone(),
            columns,
            rows,
        }
    }

    /// The row of the entry `key` names.
    pub fn row(&self, key: &str) -> Option<&EntryRow> {
        self.rows.iter().find(|r| r.key == key)
    }
}

/// The columns of the table: the key field, then every other field in the declaration's
/// order.
pub fn columns(request: &RequestRow) -> Vec<String> {
    std::iter::once(request.key.clone())
        .chain(
            request
                .fields
                .iter()
                .filter(|f| **f != request.key)
                .cloned(),
        )
        .collect()
}

/// The key of an entry as satz compares it: a string, or a number as its text.
fn key_of(entry: &serde_json::Value, key: &str) -> Option<String> {
    match entry.get(key)? {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn cell(row: &serde_json::Value, field: &str, origin: &Origin) -> Cell {
    if let Origin::Own { written, .. } = origin {
        match written.iter().find(|(f, _)| f == field) {
            Some((_, v)) if reads(v) => {
                return Cell {
                    text: source_text(v),
                    kind: CellKind::Read,
                };
            }
            Some(_) => {
                return Cell {
                    text: json_text(row.get(field)),
                    kind: CellKind::Written,
                };
            }
            None => {
                return Cell {
                    text: json_text(row.get(field)),
                    kind: CellKind::Default,
                };
            }
        }
    }
    Cell {
        text: json_text(row.get(field)),
        kind: CellKind::Written,
    }
}

/// A resolved value as one line: a string as it is, a list joined by `, `, nothing as
/// an empty cell.
fn json_text(value: Option<&serde_json::Value>) -> String {
    match value {
        None | Some(serde_json::Value::Null) => String::new(),
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Array(items)) => items
            .iter()
            .map(|i| json_text(Some(i)))
            .collect::<Vec<_>>()
            .join(", "),
        Some(other) => other.to_string(),
    }
}

/// Whether a value reads something: a param reference, an interpolation or a `${…}`, or
/// a list or an object holding one.
pub fn reads(value: &SourceValue) -> bool {
    match value {
        SourceValue::Str { parts, .. } => parts.iter().any(|p| !matches!(p, StrPart::Lit(_))),
        SourceValue::Ref { .. } => true,
        SourceValue::List(items) => items.iter().any(reads),
        SourceValue::Obj(fields) => fields.iter().any(|(_, v)| reads(v)),
        SourceValue::Num(_) | SourceValue::Bool(_) | SourceValue::None => false,
    }
}

/// A value as Satz writes it, for a cell that shows it as written.
pub fn source_text(value: &SourceValue) -> String {
    match value {
        SourceValue::Str { raw, .. } => format!("\"{raw}\""),
        SourceValue::Num(n) => n.clone(),
        SourceValue::Bool(b) => b.to_string(),
        SourceValue::Ref { param, .. } => param.clone(),
        SourceValue::List(items) => format!(
            "[{}]",
            items.iter().map(source_text).collect::<Vec<_>>().join(", ")
        ),
        SourceValue::Obj(fields) => format!(
            "{{ {} }}",
            fields
                .iter()
                .map(|(k, v)| format!("{k} = {}", source_text(v)))
                .collect::<Vec<_>>()
                .join(" ")
        ),
        SourceValue::None => "none".to_string(),
    }
}

/// The text a value stands for once its params are read: literal text and each `{param}`
/// as it resolves. `None` for a value that is no single text — a list, an object, a
/// `${…}` the plan resolves.
fn resolved_text(value: &SourceValue) -> Option<String> {
    match value {
        SourceValue::Str { parts, .. } => parts
            .iter()
            .map(|p| match p {
                StrPart::Lit(s) => Some(s.clone()),
                StrPart::Param {
                    resolved: Some(serde_json::Value::String(s)),
                    ..
                } => Some(s.clone()),
                StrPart::Param {
                    resolved: Some(serde_json::Value::Number(n)),
                    ..
                } => Some(n.to_string()),
                _ => None,
            })
            .collect(),
        SourceValue::Num(n) => Some(n.clone()),
        SourceValue::Ref {
            resolved: Some(serde_json::Value::String(s)),
            ..
        } => Some(s.clone()),
        _ => None,
    }
}

/// For each item of the list param `param_entry` binds, whether a comment stands inside
/// it — the items as [`SourceValue::List`] holds them, comments between items left out.
pub fn commented_items(cst: &Cst, param_entry: NodeId) -> Vec<bool> {
    let NodeKind::ParamEntry { value, .. } = cst.node(param_entry).kind else {
        return Vec::new();
    };
    cst.node(value)
        .children
        .iter()
        .filter(|&&c| matches!(cst.node(c).kind, NodeKind::Value(_)))
        .map(|&c| has_comment(cst, c))
        .collect()
}

fn has_comment(cst: &Cst, id: NodeId) -> bool {
    cst.node(id)
        .children
        .iter()
        .any(|&c| cst.node(c).kind == NodeKind::Comment || has_comment(cst, c))
}

/// What a form holds for one field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    Text(String),
    List(Vec<String>),
    Switch(bool),
}

impl Input {
    /// The value as satz's writers take a field: a list's values joined by commas, a
    /// switch as `true` or `false`.
    pub fn as_arg(&self) -> String {
        match self {
            Input::Text(t) => t.trim().to_string(),
            Input::List(items) => items.join(","),
            Input::Switch(b) => b.to_string(),
        }
    }

    fn is_empty(&self) -> bool {
        match self {
            Input::Text(t) => t.trim().is_empty(),
            Input::List(items) => items.is_empty(),
            Input::Switch(_) => false,
        }
    }
}

/// How a field is typed in the form: the kind of its declared default, else the kind of
/// the value the entry holds now, else text.
pub fn kind_of(request: &RequestRow, field: &str, now: Option<&serde_json::Value>) -> EntryField {
    match request.defaults.get(field).or(now) {
        Some(serde_json::Value::Bool(_)) => EntryField::Bool,
        Some(serde_json::Value::Array(_)) => EntryField::List,
        _ => EntryField::Text,
    }
}

/// The form of an entry: one input per field it offers, and the fields it shows as written
/// and offers none for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Form {
    pub inputs: BTreeMap<String, Input>,
    /// fields whose value reads something, with the value as written
    pub kept: BTreeMap<String, String>,
    /// an existing entry's new key: `None` while the key is locked, as it is until the
    /// operator unlocks it ("Rename key…", ADR 0040)
    pub rename: Option<String>,
}

impl Form {
    /// The form of a new entry: every field empty, a switch at its default.
    pub fn new_entry(request: &RequestRow) -> Form {
        let inputs = request
            .fields
            .iter()
            .map(|f| {
                let input = match kind_of(request, f, None) {
                    EntryField::Bool => Input::Switch(
                        request
                            .defaults
                            .get(f)
                            .and_then(serde_json::Value::as_bool)
                            .unwrap_or(false),
                    ),
                    EntryField::List => Input::List(Vec::new()),
                    EntryField::Text => Input::Text(String::new()),
                };
                (f.clone(), input)
            })
            .collect();
        Form {
            inputs,
            kept: BTreeMap::new(),
            rename: None,
        }
    }

    /// The form of an entry the estate writes: each field it writes as its value, a field
    /// it writes as a read kept as written, a field it leaves out empty — a switch at the
    /// value it takes. The key field is no input: it is locked, and only an explicit unlock
    /// gives it a new value ([`Form::rename`], ADR 0040). `None` for an entry the estate does
    /// not write.
    pub fn of_entry(request: &RequestRow, row: &EntryRow) -> Option<Form> {
        let Origin::Own { written, .. } = &row.origin else {
            return None;
        };
        let mut inputs = BTreeMap::new();
        let mut kept = BTreeMap::new();
        for f in request.fields.iter().filter(|f| **f != request.key) {
            let now = row.resolved.get(f);
            let kind = kind_of(request, f, now);
            match written.iter().find(|(w, _)| w == f) {
                Some((_, v)) if reads(v) => {
                    kept.insert(f.clone(), source_text(v));
                }
                Some(_) => {
                    let input = match kind {
                        EntryField::Bool => {
                            Input::Switch(now.and_then(serde_json::Value::as_bool).unwrap_or(false))
                        }
                        EntryField::List => Input::List(
                            now.and_then(serde_json::Value::as_array)
                                .map(|items| items.iter().map(|i| json_text(Some(i))).collect())
                                .unwrap_or_default(),
                        ),
                        EntryField::Text => Input::Text(json_text(now)),
                    };
                    inputs.insert(f.clone(), input);
                }
                None => {
                    let input = match kind {
                        EntryField::Bool => {
                            Input::Switch(now.and_then(serde_json::Value::as_bool).unwrap_or(false))
                        }
                        EntryField::List => Input::List(Vec::new()),
                        EntryField::Text => Input::Text(String::new()),
                    };
                    inputs.insert(f.clone(), input);
                }
            }
        }
        Some(Form {
            inputs,
            kept,
            rename: None,
        })
    }
}

/// The arguments of `satz_add_entry` for a new entry: every field given a value, a switch
/// only where it differs from its default — satz leaves a default out of the entry it
/// writes, and so does the form. `None` while the key field is empty.
pub fn add_args(request: &RequestRow, form: &Form) -> Option<AddEntryArgs> {
    let fields: BTreeMap<String, String> = form
        .inputs
        .iter()
        .filter(|(f, input)| match input {
            Input::Switch(b) => {
                request
                    .defaults
                    .get(*f)
                    .and_then(serde_json::Value::as_bool)
                    != Some(*b)
            }
            other => !other.is_empty(),
        })
        .map(|(f, input)| (f.clone(), input.as_arg()))
        .collect();
    fields.contains_key(&request.key).then(|| AddEntryArgs {
        list: request.param.clone(),
        fields,
    })
}

/// The arguments of `satz_set_entry` for what the form changed in the entry `row`, or
/// `None` when it changed nothing. The key field names the entry; a new key typed after
/// the unlock is the rename (ADR 0040). A field given a new value is sent; a field the entry writes and the form
/// empties is unset, so it takes the declaration's default — or the value of the field
/// its default names — as a field left out of a new entry does; so is a switch the entry
/// writes and the form turns back to its default. A field the entry does not write and
/// the form leaves empty stays out of it.
pub fn set_args(request: &RequestRow, row: &EntryRow, form: &Form) -> Option<SetEntryArgs> {
    let before = Form::of_entry(request, row)?;
    let Origin::Own { written, .. } = &row.origin else {
        return None;
    };
    let writes = |f: &str| written.iter().any(|(w, _)| w == f);
    let mut fields = BTreeMap::from([(request.key.clone(), row.key.clone())]);
    let mut unset = Vec::new();
    for (f, input) in &form.inputs {
        let Some(was) = before.inputs.get(f) else {
            continue;
        };
        if input == was {
            continue;
        }
        let back_to_default = match input {
            Input::Switch(b) => {
                request.defaults.get(f).and_then(serde_json::Value::as_bool) == Some(*b)
            }
            other => other.is_empty(),
        };
        if back_to_default {
            if writes(f) {
                unset.push(f.clone());
            }
        } else {
            fields.insert(f.clone(), input.as_arg());
        }
    }
    // the declaration's order, as satz reports what it unset
    unset.sort_by_key(|f| request.fields.iter().position(|d| d == f));
    let rename = form
        .rename
        .as_deref()
        .map(str::trim)
        .filter(|k| !k.is_empty() && *k != row.key)
        .map(str::to_string);
    (fields.len() > 1 || !unset.is_empty() || rename.is_some()).then(|| SetEntryArgs {
        list: request.param.clone(),
        fields,
        unset,
        rename,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn topics() -> RequestRow {
        serde_json::from_value(serde_json::json!({
            "param": "topics", "key": "name",
            "fields": ["retention", "name", "dead_letter", "regions", "ordered"],
            "patterns": {"retention": "[0-9]+s"},
            "description": null, "entries": 3,
            "rows": [
                {"name": "orders", "retention": "60s", "dead_letter": "orders", "regions": ["eu"], "ordered": true},
                {"name": "audit", "retention": "600s", "dead_letter": "{shop}-dl", "regions": [], "ordered": false},
                {"name": "team", "retention": "60s", "dead_letter": "team", "regions": [], "ordered": false}
            ],
            "defaults": {"retention": "60s", "regions": [], "ordered": false},
            "field_defaults": {"dead_letter": "name"},
            "file": "topics.satz", "line": 3
        }))
        .unwrap()
    }

    fn lit(s: &str) -> SourceValue {
        SourceValue::Str {
            raw: s.to_string(),
            parts: vec![StrPart::Lit(s.to_string())],
        }
    }

    /// `[{ name = "orders" regions = ["eu"] ordered = true }, { name = "audit"
    /// retention = "600s" dead_letter = "{shop}-dl" }]`
    fn own() -> SourceValue {
        SourceValue::List(vec![
            SourceValue::Obj(vec![
                ("name".into(), lit("orders")),
                ("regions".into(), SourceValue::List(vec![lit("eu")])),
                ("ordered".into(), SourceValue::Bool(true)),
            ]),
            SourceValue::Obj(vec![
                ("name".into(), lit("audit")),
                ("retention".into(), lit("600s")),
                (
                    "dead_letter".into(),
                    SourceValue::Str {
                        raw: "{shop}-dl".into(),
                        parts: vec![
                            StrPart::Param {
                                name: "shop".into(),
                                resolved: Some(serde_json::json!("shop")),
                            },
                            StrPart::Lit("-dl".into()),
                        ],
                    },
                ),
            ]),
        ])
    }

    fn contributed() -> Vec<Contributed> {
        vec![Contributed {
            list: "topics".into(),
            file: "team.satz".into(),
            entries: vec![serde_json::json!({"name": "team"})],
        }]
    }

    fn list() -> EntryList {
        EntryList::build(&topics(), Some(&own()), &[false, true], &contributed())
    }

    /// The key is the first column, the other fields follow in the declaration's order.
    #[test]
    fn the_key_is_the_first_column() {
        assert_eq!(
            columns(&topics()),
            ["name", "retention", "dead_letter", "regions", "ordered"]
        );
    }

    /// An entry the estate writes is its own, with its comment flag; one a pack contributes
    /// names the file; a field the entry leaves out is its default, and one written as a
    /// read is shown as written.
    #[test]
    fn each_row_says_where_it_is_written_and_how_each_cell_stands() {
        let l = list();
        let keys: Vec<&str> = l.rows.iter().map(|r| r.key.as_str()).collect();
        assert_eq!(keys, ["orders", "audit", "team"]);
        assert!(matches!(
            l.rows[0].origin,
            Origin::Own {
                commented: false,
                ..
            }
        ));
        assert!(matches!(
            l.rows[1].origin,
            Origin::Own {
                commented: true,
                ..
            }
        ));
        assert_eq!(
            l.rows[2].origin,
            Origin::Contributed {
                file: "team.satz".into()
            }
        );
        let orders: Vec<(&str, CellKind)> = l.rows[0]
            .cells
            .iter()
            .map(|c| (c.text.as_str(), c.kind))
            .collect();
        assert_eq!(
            orders,
            [
                ("orders", CellKind::Written),
                ("60s", CellKind::Default),
                ("orders", CellKind::Default),
                ("eu", CellKind::Written),
                ("true", CellKind::Written),
            ]
        );
        assert_eq!(l.rows[1].cells[2].text, "\"{shop}-dl\"");
        assert_eq!(l.rows[1].cells[2].kind, CellKind::Read);
    }

    /// An entry no contribution names and the estate does not write is neither.
    #[test]
    fn an_entry_written_nowhere_the_window_sees_is_elsewhere() {
        let l = EntryList::build(&topics(), Some(&own()), &[], &[]);
        assert_eq!(l.rows[2].origin, Origin::Elsewhere);
        assert!(!l.rows[2].origin.is_own());
    }

    /// The form of an entry holds what it writes, leaves out what it reads, and shows a
    /// field it does not write empty; a contributed entry has no form.
    #[test]
    fn the_form_of_an_entry_is_what_it_writes() {
        let l = list();
        let f = Form::of_entry(&l.request, &l.rows[1]).unwrap();
        assert!(!f.inputs.contains_key("name"), "the key is no input");
        assert_eq!(f.inputs["retention"], Input::Text("600s".into()));
        assert_eq!(f.inputs["regions"], Input::List(vec![]));
        assert_eq!(f.inputs["ordered"], Input::Switch(false));
        assert!(!f.inputs.contains_key("dead_letter"));
        assert_eq!(f.kept["dead_letter"], "\"{shop}-dl\"");
        assert!(Form::of_entry(&l.request, &l.rows[2]).is_none());
    }

    /// Only what changed is sent, with the key naming the entry.
    #[test]
    fn a_changed_field_is_set_and_nothing_else() {
        let l = list();
        let row = &l.rows[0];
        let mut f = Form::of_entry(&l.request, row).unwrap();
        assert_eq!(set_args(&l.request, row, &f), None, "nothing changed");
        f.inputs
            .insert("retention".into(), Input::Text(" 120s ".into()));
        f.inputs.insert(
            "regions".into(),
            Input::List(vec!["eu".into(), "us".into()]),
        );
        assert_eq!(
            set_args(&l.request, row, &f),
            Some(SetEntryArgs {
                list: "topics".into(),
                fields: BTreeMap::from([
                    ("name".into(), "orders".into()),
                    ("retention".into(), "120s".into()),
                    ("regions".into(), "eu,us".into()),
                ]),
                unset: vec![],
                rename: None,
            })
        );
    }

    /// A written field emptied, and a written switch turned back to its default, are
    /// unset; an unwritten field left empty is not.
    #[test]
    fn a_written_field_emptied_is_unset() {
        let l = list();
        let row = &l.rows[0];
        let mut f = Form::of_entry(&l.request, row).unwrap();
        f.inputs.insert("regions".into(), Input::List(vec![]));
        f.inputs.insert("ordered".into(), Input::Switch(false));
        assert_eq!(
            set_args(&l.request, row, &f).map(|a| (a.fields.len(), a.unset)),
            Some((1, vec!["regions".to_string(), "ordered".to_string()]))
        );
    }

    /// The key is locked: a key slipped into the inputs is not sent. Unlocked, a new key is
    /// the rename and the old one still names the entry; the same key, or an empty one, is
    /// no rename.
    #[test]
    fn the_key_changes_only_once_unlocked() {
        let l = list();
        let row = &l.rows[1];
        let mut f = Form::of_entry(&l.request, row).unwrap();
        assert_eq!(f.rename, None, "locked");
        f.inputs
            .insert("name".into(), Input::Text("audit-log".into()));
        assert_eq!(set_args(&l.request, row, &f), None);
        f.rename = Some("audit".into());
        assert_eq!(set_args(&l.request, row, &f), None, "the same key");
        f.rename = Some(" audit-log ".into());
        let args = set_args(&l.request, row, &f).unwrap();
        assert_eq!(
            args.fields,
            BTreeMap::from([("name".into(), "audit".into())])
        );
        assert_eq!(args.rename.as_deref(), Some("audit-log"));
    }

    /// A new entry carries every field given a value and a switch that differs from its
    /// default; without its key there is nothing to send.
    #[test]
    fn a_new_entry_carries_what_was_given() {
        let r = topics();
        let mut f = Form::new_entry(&r);
        assert_eq!(f.inputs["ordered"], Input::Switch(false));
        assert_eq!(add_args(&r, &f), None, "no key");
        f.inputs.insert("name".into(), Input::Text(" rag ".into()));
        f.inputs.insert("ordered".into(), Input::Switch(true));
        assert_eq!(
            add_args(&r, &f),
            Some(AddEntryArgs {
                list: "topics".into(),
                fields: BTreeMap::from([
                    ("name".into(), "rag".into()),
                    ("ordered".into(), "true".into()),
                ]),
            })
        );
    }
}
