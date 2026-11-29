//! The view model the app binds to, built pure from the document tree, the questions
//! report, the pack report, the resolved params and the provider schema, and rebuilt
//! after every commit. Nothing here is guessed: a key the schema does not know is
//! `Unknown` and read-only, a computed attribute is locked.
//!
//! Two walks over one file, each in its own module: [`outline`] classifies the blocks as
//! satz's `EstateResolver` and `split_body` do, and [`params`] reads the `params { }`
//! block beside the questions report and the shape of every resolved param, which is what
//! an answer is typed in ([`answer_kind`]). The packs are satz's own report
//! (`satz_presets`), carried as it came: which packs the estate uses and what each needs is
//! satz's pack graph, and the model derives none of it. [`value`] decodes a value the way
//! satz's lexer reads it.

mod outline;
mod params;
mod value;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use satz_core::pipeline::Env;

use crate::cst::{Cst, NodeId, NodeKind, UseLine, scan_uses};
use crate::diag::Diagnostic;
use crate::satz::reports::{PacksReport, QuestionRow, QuestionsReport};
use crate::schema::{AttrType, ResourceRegistry};

pub use params::answer_kind;
pub use value::decode_string;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceKind {
    /// `terraform { }`, `providers { }`, and every block inside them
    Config,
    /// `google_folder { … }` — a map of named resources of one type
    ResourceMap,
    /// `infra { … }` under a map, or `google_folder infra { … }` — one resource
    Resource,
    /// a nested block the schema declares (`versioning { }`), an attribute written in
    /// block form (`labels { }`), or Terraform's `lifecycle { }`
    NestedBlock,
    /// `"group:…" = [roles]` inside a grant type
    MemberGrant,
    /// not in the provider schema — shown, never edited
    Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResourceNode {
    pub id: NodeId,
    pub kind: ResourceKind,
    /// the block's key as written, quotes stripped: the type of a `ResourceMap`, the
    /// name of a `Resource` under a map, the key of a `NestedBlock`, the member of a
    /// `MemberGrant`
    pub key: String,
    /// `key` decoded: one `Lit` for an identifier, the parts of a string key
    pub key_parts: Vec<StrPart>,
    /// the block's name when it has one (`TYPE NAME { }`), as written
    pub label: Option<String>,
    /// `label` decoded
    pub label_parts: Option<Vec<StrPart>>,
    /// the Terraform type of a `ResourceMap`, a `Resource` or a `MemberGrant`
    pub tf_type: Option<String>,
    /// the block's condition as written, `when use_key` or `when not each.email`: satz
    /// writes the block only where it holds
    pub when: Option<String>,
    pub line: u32,
    pub attrs: Vec<AttrRow>,
    pub children: Vec<ResourceNode>,
    /// the `use` lines inside this block and not inside a block below it
    pub uses: Vec<UseLine>,
    /// the schema's required attributes and required blocks (`min_items` ≥ 1) that have
    /// neither a row nor a child here, minus what satz derives from the position (a
    /// folder's `parent`, a project's `folder_id`, a group's `group_key`); sorted
    pub missing_required: Vec<String>,
}

impl ResourceNode {
    /// A `Resource`'s name: the block name of `TYPE NAME { }`, else its key under a map.
    pub fn name(&self) -> Option<&str> {
        match self.kind {
            ResourceKind::Resource => Some(self.label.as_deref().unwrap_or(&self.key)),
            _ => None,
        }
    }
}

/// A value as the file has it, decoded for display.
#[derive(Debug, Clone, PartialEq)]
pub enum SourceValue {
    /// `raw` is the text between the quotes as written; `parts` is what satz reads
    Str {
        raw: String,
        parts: Vec<StrPart>,
    },
    Num(String),
    Bool(bool),
    /// a bare param reference and what it resolves to
    Ref {
        param: String,
        resolved: Option<serde_json::Value>,
    },
    List(Vec<SourceValue>),
    /// `{ key = value … }`: each entry's key as written, its quotes taken off, and its
    /// value, in the file's order
    Obj(Vec<(String, SourceValue)>),
    /// `p = none` in `params { }`: the param is declared and the file gives it no value
    /// (satz ADR 0106). An estate's `none` binds nothing — the question stays open and a
    /// value must be provided. It stands nowhere else: read anywhere else, `none` is a
    /// bare name
    None,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StrPart {
    Lit(String),
    /// `{param}` and its resolved value
    Param {
        name: String,
        resolved: Option<serde_json::Value>,
    },
    /// `${…}` — a Terraform reference
    TfRef(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditMode {
    /// a plain value; braces are refused
    Value,
    /// raw Satz source between the quotes; interpolations and references live here
    Source,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AttrRow {
    pub id: NodeId,
    /// the key as written, quotes stripped
    pub key: String,
    pub value: SourceValue,
    pub typed: AttrType,
    pub required: bool,
    pub optional: bool,
    pub computed: bool,
    /// false for computed-only attributes, `"import-id"`, and every row of an
    /// `Unknown` block
    pub editable: bool,
    pub mode: EditMode,
    /// the attribute's condition as written, `when use_key`: satz writes the attribute
    /// only where it holds. The value is edited as any other; the condition is read
    pub when: Option<String>,
    pub line: u32,
}

/// The shape satz's `interview::parse_answer` reads an answer in: a bool, a number, a
/// list of strings, else a string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamKind {
    Bool,
    Number,
    List,
    String,
}

impl ParamKind {
    /// The shape of a value as `parse_answer` reads an answer like it: an object, a
    /// string and null are all a string.
    pub fn of_json(value: &serde_json::Value) -> ParamKind {
        match value {
            serde_json::Value::Bool(_) => ParamKind::Bool,
            serde_json::Value::Number(_) => ParamKind::Number,
            serde_json::Value::Array(_) => ParamKind::List,
            _ => ParamKind::String,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamRow {
    pub id: NodeId,
    pub name: String,
    pub value: SourceValue,
    pub kind: ParamKind,
    pub question: Option<QuestionRow>,
    pub one_way_door: bool,
    pub mode: EditMode,
    pub line: u32,
    /// the named use a dotted param belongs to — `web.vm_zone` is the param `vm_zone` of
    /// `use "…" named web` (satz's ADR 0109); `None` for a param of the flat namespace
    pub named: Option<NamedUse>,
}

/// A named use of the estate file, as its top-level `use … named <name>` line reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedUse {
    /// the use's name, the first part of its params' dotted names
    pub name: String,
    /// the pack's path as the line writes it
    pub path: String,
}

impl NamedUse {
    /// The heading a named use's params and questions stand under, as satz's own
    /// interview heads them: `web — packs/vm.satz`.
    pub fn heading(&self) -> String {
        format!("{} — {}", self.name, self.path)
    }
}

impl ParamRow {
    /// The pack's own name of the param: the part after the use's name for a named use's
    /// param, the whole name otherwise.
    pub fn own_name(&self) -> &str {
        match &self.named {
            Some(u) => self
                .name
                .strip_prefix(&u.name)
                .and_then(|r| r.strip_prefix('.'))
                .unwrap_or(&self.name),
            None => &self.name,
        }
    }
}

/// One `hcl { … }` block of the file. Raw HCL is written verbatim and is opaque to the
/// compliance plane, so satz warns on every transpile until `hcl trust "<reason>" { … }`
/// says it was reviewed, and notes it after. `trusted` is which of the two this is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HclBlock {
    pub line: u32,
    /// the block is `hcl trust "<reason>" { … }`
    pub trusted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SchemaStatus {
    /// the providers the schema files came from, and how many resource types
    Loaded {
        providers: Vec<String>,
        resources: usize,
    },
    /// `schema_dir` holds no schema: the Resources pane is read-only until
    /// `satz update-schema`
    Missing(PathBuf),
}

#[derive(Debug, Clone, PartialEq)]
pub struct EstateModel {
    pub main: PathBuf,
    pub outline: Vec<ResourceNode>,
    pub params: Vec<ParamRow>,
    /// `satz_presets` for this estate: every pack the pack graph offers, as the estate has it
    pub packs: PacksReport,
    /// the comment block directly above each `use` line, active or commented, by the
    /// line's number: the phase the pack can be adopted in
    pub phases: BTreeMap<u32, String>,
    /// the `use` lines outside every block; the ones inside a block are on its node
    pub uses: Vec<UseLine>,
    /// every raw-HCL block in this file, trusted or not
    pub hcl: Vec<HclBlock>,
    pub diagnostics: Vec<Diagnostic>,
    pub schema: SchemaStatus,
}

/// A value the grammar accepted and satz's lexer rules cannot read — a disagreement
/// between the vendored grammar and [`decode_string`], never a property of the text.
#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("line {line}: {message}")]
    Decode { line: u32, message: String },
}

impl EstateModel {
    /// The model of `main`, whose parsed text is `cst`. `schema` is the registry, or
    /// the directory it is missing from; `env` the resolved params
    /// (`EstateDir::params`); `questions` the report of `satz_questions`; `packs` the
    /// report of `satz_presets`; `findings` what the parse and the transpile said.
    pub fn build(
        main: &Path,
        cst: &Cst,
        schema: Result<&ResourceRegistry, &Path>,
        env: &Env,
        questions: &QuestionsReport,
        packs: &PacksReport,
        diagnostics: Vec<Diagnostic>,
    ) -> Result<EstateModel, ModelError> {
        let uses = scan_uses(cst);
        let (outline, top_uses) = outline::build(cst, schema.ok(), env, &uses)?;
        // a gate is the Packs view's to switch, and an option of a `oneof` is answered as
        // a choice: neither is a param row
        let gates: BTreeSet<&str> = packs
            .packs
            .iter()
            .filter_map(|r| r.gate.as_deref())
            .chain(
                questions
                    .questions
                    .iter()
                    .flat_map(|q| q.options.iter().map(|o| o.param.as_str())),
            )
            .collect();
        let params = params::build(cst, env, questions, &gates)?;
        let schema = match schema {
            Ok(registry) => SchemaStatus::Loaded {
                providers: registry.providers(),
                resources: registry.resources.len(),
            },
            Err(dir) => SchemaStatus::Missing(dir.to_path_buf()),
        };
        Ok(EstateModel {
            main: main.to_path_buf(),
            outline,
            params,
            packs: packs.clone(),
            phases: phases(&uses),
            uses: top_uses,
            hcl: hcl_blocks(cst),
            diagnostics,
            schema,
        })
    }
}

/// The phase comment of every `use` line that has one, by line.
fn phases(uses: &[UseLine]) -> BTreeMap<u32, String> {
    uses.iter()
        .filter_map(|u| u.phase_comment.clone().map(|p| (u.line, p)))
        .collect()
}

/// Every `hcl` statement of the file, at its line. The document layer keeps both forms
/// as one opaque statement, so the reason is read from the source: what follows the
/// keyword is `trust "<reason>"` or the body's brace.
fn hcl_blocks(cst: &Cst) -> Vec<HclBlock> {
    cst.nodes()
        .filter(|(_, n)| matches!(&n.kind, NodeKind::Opaque { statement } if statement == "hcl"))
        .map(|(_, n)| HclBlock {
            line: n.line,
            trusted: cst
                .slice(n.span)
                .strip_prefix("hcl")
                .is_some_and(|rest| rest.trim_start().starts_with("trust")),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_raw_block_is_untrusted_and_one_with_a_reason_is_trusted() {
        let cst = Cst::parse(concat!(
            "estate acme\n\n",
            "hcl {\n  resource \"google_compute_address\" \"a\" {}\n}\n\n",
            "hcl trust \"reviewed 2026-09-16: provider gap\" {\n  resource \"x\" \"y\" {}\n}\n",
        ))
        .unwrap();
        assert_eq!(
            hcl_blocks(&cst),
            [
                HclBlock {
                    line: 3,
                    trusted: false
                },
                HclBlock {
                    line: 7,
                    trusted: true
                },
            ]
        );
    }

    #[test]
    fn a_file_without_raw_hcl_has_no_blocks() {
        let cst = Cst::parse("estate acme\n\nparams {\n  region = \"europe-west3\"\n}\n").unwrap();
        assert!(hcl_blocks(&cst).is_empty());
    }
}
