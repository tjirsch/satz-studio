//! The entry table over the real satz (ADR 0040), on a copy of satz's smoke showcase with
//! one more pack that contributes an entry to its list `event_topics`: the table built
//! as the window builds it — satz's report, the estate's own value of the list and satz's
//! contributions — and every write through satz's own writer under the delegated-write
//! discipline, the arguments worked out from a form as the dialog works them out. An
//! entry is added, one field changed, the key renamed after its unlock, a field unset, the
//! entry removed; a value satz refuses leaves the file as it was; the contributed entry offers no
//! form; a named use's list takes an entry and a removal by its dotted name.

#[path = "fixtures/e2e/support.rs"]
mod e2e;
#[path = "fixtures/edit/support.rs"]
mod support;

use std::sync::Arc;

use satz_studio_core::cst::Cst;
use satz_studio_core::edit::Delegated;
use satz_studio_core::entries::{
    CellKind, EntryList, Form, Input, Origin, add_args, commented_items, set_args,
};
use satz_studio_core::satz::EstateSession;
use satz_studio_core::satz::project;
use satz_studio_core::satz::reports::{
    EntryAdded, EntryRemoved, EntrySet, RemoveEntryArgs, SetEntryArgs,
};

/// A pack that adds the entry `team` to the estate's `event_topics`.
const TEAM: &str = "pack team version \"1.0\"\n\nparams {\n  contributes_event_topics = [{ name = \"team\" code = \"t5n1c\" }]\n}\n";

/// The showcase with `team.satz` used.
fn estate() -> support::SmokeCopy {
    let copy = support::copy_smoke();
    std::fs::write(copy.file("team.satz"), TEAM).unwrap();
    let main = copy.file("showcase.satz");
    let mut text = std::fs::read_to_string(&main).unwrap();
    text.push_str("\nuse \"team.satz\"\n");
    std::fs::write(&main, text).unwrap();
    copy
}

/// The table of `list` as the window builds it after a reload.
async fn table(session: &Arc<EstateSession>, list: &str) -> EntryList {
    let report = e2e::within(project::interfaces(&session.cli, &session.main))
        .await
        .unwrap();
    let request = report
        .list_params
        .iter()
        .find(|r| r.param == list)
        .unwrap_or_else(|| panic!("{list}: {:#?}", report.list_params))
        .clone();
    let model = e2e::model(session, Vec::new()).await;
    let cst = Cst::parse(&e2e::read(&session.main)).unwrap();
    let contributions = session.dir.contributions(&session.main).unwrap();
    let row = model.params.iter().find(|p| p.name == list);
    EntryList::build(
        &request,
        row.map(|r| &r.value),
        &row.map(|r| commented_items(&cst, r.id)).unwrap_or_default(),
        &contributions,
    )
}

/// A write that must land, typed as satz returns it.
async fn landed<A: serde::Serialize, T: serde::de::DeserializeOwned>(
    session: &Arc<EstateSession>,
    tool: &str,
    args: &A,
) -> T {
    match e2e::delegate(session, tool, args).await {
        Delegated::Landed { outcome, .. } => outcome.typed(tool).unwrap(),
        Delegated::RolledBack { error, .. } => panic!("{tool} rolled back: {error}"),
        Delegated::NotLanded(n) => panic!("{}", n.message(tool)),
    }
}

/// The value the estate binds `list` to, as written.
fn bound(session: &EstateSession, list: &str) -> String {
    let params = e2e::params_of(&Cst::parse(&e2e::read(&session.main)).unwrap());
    params.get(list).cloned().unwrap_or_default()
}

#[tokio::test]
async fn an_entry_is_added_changed_renamed_unset_and_removed_through_satz() {
    let copy = estate();
    let session = copy.open("showcase.satz").await;

    let list = table(&session, "event_topics").await;
    assert_eq!(
        list.columns,
        ["name", "code", "retention", "subscription", "dead_letter"]
    );
    assert_eq!(
        list.request.generated.get("code").map(String::as_str),
        Some("t{random4}")
    );
    let keys: Vec<&str> = list.rows.iter().map(|r| r.key.as_str()).collect();
    assert!(
        keys.starts_with(&["orders", "billing"]) && keys.contains(&"team"),
        "{keys:?}"
    );
    // `billing` leaves retention out: the declaration's default, not its own
    let billing = list.row("billing").unwrap();
    assert!(billing.origin.is_own());
    assert_eq!(billing.cells[2].kind, CellKind::Default);
    assert_eq!(billing.cells[2].text, "604800s");
    // the contributed entry names its file and has no form
    let team = list.row("team").unwrap();
    match &team.origin {
        Origin::Contributed { file } => assert!(file.ends_with("team.satz"), "{file}"),
        other => panic!("team is contributed: {other:?}"),
    }
    assert!(Form::of_entry(&list.request, team).is_none());

    // add
    let mut form = Form::new_entry(&list.request);
    form.inputs
        .insert("name".into(), Input::Text("audit".into()));
    form.inputs
        .insert("retention".into(), Input::Text("600s".into()));
    let added: EntryAdded = landed(
        &session,
        "satz_add_entry",
        &add_args(&list.request, &form).unwrap(),
    )
    .await;
    assert_eq!(added.key, "audit");
    assert!(bound(&session, "event_topics").contains("\"audit\""));
    // the form left `code` empty, so satz drew it from the declaration's template
    assert!(added.entry.contains("code = \"t"), "{}", added.entry);

    // one field changed: the other fields keep their text
    let list = table(&session, "event_topics").await;
    let orders = list.row("orders").unwrap();
    let mut form = Form::of_entry(&list.request, orders).unwrap();
    form.inputs
        .insert("retention".into(), Input::Text("3600s".into()));
    let args = set_args(&list.request, orders, &form).unwrap();
    assert_eq!(args.fields.len(), 2, "the key and the one field: {args:?}");
    let set: EntrySet = landed(&session, "satz_set_entry", &args).await;
    assert_eq!(set.set, ["retention"]);
    let text = bound(&session, "event_topics");
    assert!(text.contains("\"3600s\""), "{text}");
    assert!(text.contains("\"orders-audit\""), "{text}");

    // the key is locked; unlocked, a new key renames the entry
    let list = table(&session, "event_topics").await;
    let audit = list.row("audit").unwrap();
    let mut form = Form::of_entry(&list.request, audit).unwrap();
    assert!(!form.inputs.contains_key("name"));
    assert_eq!(form.rename, None);
    form.rename = Some("audit-log".into());
    let set: EntrySet = landed(
        &session,
        "satz_set_entry",
        &set_args(&list.request, audit, &form).unwrap(),
    )
    .await;
    assert_eq!(set.previous_key.as_deref(), Some("audit"));
    assert_eq!(set.key, "audit-log");

    // a written field emptied is unset, and takes the default
    let list = table(&session, "event_topics").await;
    let renamed = list.row("audit-log").unwrap();
    let mut form = Form::of_entry(&list.request, renamed).unwrap();
    form.inputs
        .insert("retention".into(), Input::Text(String::new()));
    let args = set_args(&list.request, renamed, &form).unwrap();
    assert_eq!(args.unset, ["retention"]);
    assert_eq!(args.rename, None, "the key stays locked");
    let _: EntrySet = landed(&session, "satz_set_entry", &args).await;
    let list = table(&session, "event_topics").await;
    let renamed = list.row("audit-log").unwrap();
    assert_eq!(renamed.cells[2].kind, CellKind::Default);
    assert!(!bound(&session, "event_topics").contains("\"600s\""));

    // removed
    let removed: EntryRemoved = landed(
        &session,
        "satz_remove_entry",
        &RemoveEntryArgs {
            list: "event_topics".into(),
            key: "audit-log".into(),
        },
    )
    .await;
    assert_eq!(removed.key, "audit-log");
    assert!(!bound(&session, "event_topics").contains("audit-log"));
}

/// A value the pattern refuses, and a change to the contributed entry, are satz's
/// refusals: nothing is written and the file is byte for byte as it was.
#[tokio::test]
async fn a_refused_change_leaves_the_file_as_it_was() {
    let copy = estate();
    let session = copy.open("showcase.satz").await;
    let before = e2e::read(&session.main);

    let list = table(&session, "event_topics").await;
    let orders = list.row("orders").unwrap();
    let mut form = Form::of_entry(&list.request, orders).unwrap();
    form.inputs
        .insert("retention".into(), Input::Text("a day".into()));
    let args = set_args(&list.request, orders, &form).unwrap();
    match e2e::delegate(&session, "satz_set_entry", &args).await {
        Delegated::NotLanded(n) => {
            let said = n.message("satz_set_entry");
            assert!(said.starts_with("set-entry: "), "{said}");
            assert!(said.contains("[0-9]+s"), "{said}");
        }
        other => panic!("satz accepted a value its pattern refuses: {other:?}"),
    }
    assert_eq!(e2e::read(&session.main), before);

    // the window offers no form for it; satz refuses it anyway, naming the file
    let args = SetEntryArgs {
        list: "event_topics".into(),
        fields: [
            ("name".to_string(), "team".to_string()),
            ("retention".to_string(), "60s".to_string()),
        ]
        .into(),
        unset: Vec::new(),
        rename: None,
    };
    match e2e::delegate(&session, "satz_set_entry", &args).await {
        Delegated::NotLanded(n) => {
            let said = n.message("satz_set_entry");
            assert!(said.contains("team.satz"), "{said}");
        }
        other => panic!("satz changed a contributed entry: {other:?}"),
    }
    assert_eq!(e2e::read(&session.main), before);
}

/// A named use's list is a table like any other, by the name the estate binds it.
#[tokio::test]
async fn a_named_use_s_list_takes_an_entry_and_a_removal() {
    let copy = support::copy_smoke();
    let session = copy.open("showcase.satz").await;
    let list = table(&session, "reports.bucket_archives").await;
    assert!(list.rows.is_empty());
    assert_eq!(list.columns.first().map(String::as_str), Some("name"));

    let mut form = Form::new_entry(&list.request);
    form.inputs.insert("name".into(), Input::Text("old".into()));
    let _: EntryAdded = landed(
        &session,
        "satz_add_entry",
        &add_args(&list.request, &form).unwrap(),
    )
    .await;
    let list = table(&session, "reports.bucket_archives").await;
    let old = list.row("old").expect("the entry stands in the use's list");
    assert!(old.origin.is_own());
    assert!(bound(&session, "reports.bucket_archives").contains("\"old\""));
    assert!(bound(&session, "scratch.bucket_archives").is_empty());
    let removed: EntryRemoved = landed(
        &session,
        "satz_remove_entry",
        &RemoveEntryArgs {
            list: "reports.bucket_archives".into(),
            key: "old".into(),
        },
    )
    .await;
    assert_eq!(removed.list, "reports.bucket_archives");
    assert!(!bound(&session, "reports.bucket_archives").contains("\"old\""));
}
