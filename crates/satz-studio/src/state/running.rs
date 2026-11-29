//! What a person started with a click and satz has not answered yet (ADR 0042). A control
//! that starts a satz command sends its action through [`start`], which marks the action's
//! [`Running`] key in [`EstateStore::started`] before it sends — and sends nothing when the
//! key is marked already, so a second click never queues a second run. The estate
//! coroutine clears the key once the action has ended, however it ended: inline, at the
//! end of the loop's turn; for a command that streams in a task of its own, when that task
//! ends. The control reads [`is_running`] for its own key and shows the spinner of
//! [`crate::widgets::CommandButton`] while it is marked.
//!
//! [`EstateStore::started`]: super::EstateStore::started

use std::path::PathBuf;

use dioxus::prelude::*;
use satz_studio_core::cst::NodeId;
use satz_studio_core::edit::Edit;

use super::estate_actions::{EntryOp, EstateAction, PackOp, SourceOp};
use super::{AppStore, AppStoreStoreExt, EstateStoreStoreExt};

/// The action a control started, as precisely as the control that started it needs to
/// tell it from the others: which command line, which question, which param, which pack,
/// which list.
#[derive(Debug, Clone, PartialEq)]
pub enum Running {
    /// a command run in the app, by its arguments: [`EstateAction::RunCommand`] and
    /// [`EstateAction::RunNoticeCommand`]
    Command(Vec<String>),
    /// the decisions sheet or workbook being written to this file
    Export(PathBuf),
    /// the three git commands that put the estate in a repository
    InitRepository,
    /// the answer to the question with this subject
    Answer(String),
    /// every default the questions offer
    AcceptDefaults,
    /// the prerequisites written into the estate
    Prerequisites,
    /// the app's edit of the param with this name
    Param(String),
    /// the app's edit of the value at this node of the estate file
    Value(NodeId),
    /// a pack switched on or off, by the path or the gate the switch names
    Pack(String),
    /// an entry added, changed or removed in the list with this name
    Entry(String),
    /// `satz_merge_presets`
    MergePresets,
    /// `satz review-preset` on this pack
    Review(PathBuf),
    /// the reviewed pack placed in the library
    PlacePrivate,
    /// a workload-pack command
    Packs(PackOp),
    /// a new pack of the repository's own, by its id
    NewPack(String),
    /// a command on the estate's pack sources
    Sources(SourceOp),
}

impl Running {
    /// Whether the action writes the estate file. Two writes run one after the other, so
    /// a control that would write it is disabled while one is in flight.
    pub fn writes_estate(&self) -> bool {
        matches!(
            self,
            Running::Answer(_)
                | Running::AcceptDefaults
                | Running::Prerequisites
                | Running::Param(_)
                | Running::Value(_)
                | Running::Pack(_)
                | Running::Entry(_)
                | Running::MergePresets
        )
    }
}

impl EstateAction {
    /// The key a control reads while this action runs; `None` for one no control waits
    /// on — a reload, a cancel, a read the view shows as it arrives, leaving the estate.
    pub fn running(&self) -> Option<Running> {
        Some(match self {
            EstateAction::RunCommand(args) | EstateAction::RunNoticeCommand(args) => {
                Running::Command(args.clone())
            }
            EstateAction::Export { out, .. } => Running::Export(out.clone()),
            EstateAction::InitRepository => Running::InitRepository,
            EstateAction::Answer { subject, .. } => Running::Answer(subject.clone()),
            EstateAction::AcceptDefaults => Running::AcceptDefaults,
            EstateAction::WritePrerequisites => Running::Prerequisites,
            EstateAction::CommitEdit(Edit::ReplaceParam { name, .. }) => {
                Running::Param(name.clone())
            }
            EstateAction::CommitEdit(Edit::ReplaceValue { node, .. }) => Running::Value(*node),
            EstateAction::AddPack(args) => Running::Pack(args.pack.clone()),
            EstateAction::RemovePack(args) => Running::Pack(args.pack.clone()),
            EstateAction::Entry(EntryOp::Add(a)) => Running::Entry(a.list.clone()),
            EstateAction::Entry(EntryOp::Set(a)) => Running::Entry(a.list.clone()),
            EstateAction::Entry(EntryOp::Remove(a)) => Running::Entry(a.list.clone()),
            EstateAction::MergePresets => Running::MergePresets,
            EstateAction::ReviewPack { pack, .. } => Running::Review(pack.clone()),
            EstateAction::PlacePrivate => Running::PlacePrivate,
            EstateAction::Packs(op) => Running::Packs(op.clone()),
            EstateAction::NewPack(id) => Running::NewPack(id.clone()),
            EstateAction::PackSources(op) => Running::Sources(op.clone()),
            EstateAction::Reload
            | EstateAction::CancelCommand
            | EstateAction::OpenInTerminal(_)
            | EstateAction::CloseReview
            | EstateAction::CheckSignIn
            | EstateAction::ReadNeeded
            | EstateAction::Scan
            | EstateAction::Close
            | EstateAction::Switch => return None,
        })
    }
}

/// `key` marked in `started`: `false` when it was marked already, and then the action it
/// names is running and must not be sent again.
pub fn mark(started: &mut Vec<Running>, key: Running) -> bool {
    if started.contains(&key) {
        return false;
    }
    started.push(key);
    true
}

/// `key` taken out of `started` once its action has ended.
pub fn unmark(started: &mut Vec<Running>, key: &Running) {
    started.retain(|k| k != key);
}

/// Send `action` from the control that starts it: its key is marked first, and an action
/// whose key is marked already is not sent at all — the control is disabled by then, and
/// a click that arrives before the render that disables it does nothing.
pub fn start(app: Store<AppStore>, handle: Coroutine<EstateAction>, action: EstateAction) {
    if let Some(key) = action.running()
        && !mark(&mut app.estate().started().write(), key)
    {
        return;
    }
    handle.send(action);
}

/// Whether the action `key` names is running; the read subscribes the control to it.
pub fn is_running(app: Store<AppStore>, key: &Running) -> bool {
    app.estate().started().read().contains(key)
}

/// Whether a write on the estate file is in flight or waits behind one: a control that
/// would write the file too is disabled until it has ended.
pub fn estate_writes(app: Store<AppStore>) -> bool {
    writes_in_flight(
        app.estate().writing().read().is_some(),
        &app.estate().started().read(),
    )
}

/// [`estate_writes`] over what it reads: a write the coroutine is making, or one a
/// control started that writes the estate file.
pub fn writes_in_flight(writing: bool, started: &[Running]) -> bool {
    writing || started.iter().any(Running::writes_estate)
}

/// The key of the action the coroutine took, marked again when it arrived without
/// [`start`] — a reload's follow-up, a view's own effect — and cleared once the action has
/// ended. The coroutine holds it for an action it runs inline; a command that runs in a
/// task of its own takes it ([`Started::take`]) and clears it when the task ends.
pub(super) struct Started {
    store: Store<AppStore>,
    key: Option<Running>,
}

impl Started {
    pub(super) fn new(app: Store<AppStore>, action: &EstateAction) -> Started {
        let key = action.running();
        if let Some(key) = &key {
            mark(&mut app.estate().started().write(), key.clone());
        }
        Started { store: app, key }
    }

    /// The key handed to the task that runs the action, which clears it with
    /// [`Started::end`] when it ends; this one then clears nothing.
    pub(super) fn take(&mut self) -> Started {
        Started {
            store: self.store,
            key: self.key.take(),
        }
    }

    /// The action has ended: its control stops showing it.
    pub(super) fn end(self) {
        if let Some(key) = &self.key {
            unmark(&mut self.store.estate().started().write(), key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use satz_studio_core::satz::reports::{AddPackArgs, RemoveEntryArgs};
    use satz_studio_core::satz::workload::Which;

    /// A key is marked once: the second click finds it marked and sends nothing; once the
    /// action has ended — written or refused, the coroutine clears it either way — the
    /// control can start it again.
    #[test]
    fn a_key_is_marked_once_and_cleared_when_its_action_ends() {
        let mut started = Vec::new();
        let answer = Running::Answer("org_name".to_string());
        assert!(mark(&mut started, answer.clone()));
        assert!(
            !mark(&mut started, answer.clone()),
            "a second click sends nothing"
        );
        assert!(started.contains(&answer));
        // satz answered — with the write, or with a refusal: the same clear
        unmark(&mut started, &answer);
        assert!(started.is_empty());
        assert!(mark(&mut started, answer), "it can be started again");
    }

    /// Clearing one action leaves the others that run beside it marked.
    #[test]
    fn clearing_one_key_leaves_the_others() {
        let mut started = Vec::new();
        let update = Running::Packs(PackOp::Update {
            which: Which::One("web".to_string()),
            from: None,
            take_upstream: false,
        });
        let review = Running::Review(PathBuf::from("presets/acme.satz"));
        assert!(mark(&mut started, update.clone()));
        assert!(mark(&mut started, review.clone()));
        unmark(&mut started, &update);
        assert_eq!(started, [review]);
    }

    /// Each control's action names the key the control reads: the command by its
    /// arguments, the pack by its path, the list by its name — so the spinner stands on
    /// the control that was clicked and on no other.
    #[test]
    fn an_action_names_the_key_of_the_control_that_started_it() {
        let args = vec!["transpile".to_string(), "--check".to_string()];
        assert_eq!(
            EstateAction::RunCommand(args.clone()).running(),
            Some(Running::Command(args))
        );
        let on = EstateAction::AddPack(AddPackArgs {
            pack: "presets/network.satz".to_string(),
            with_requirements: false,
        });
        assert_eq!(
            on.running(),
            Some(Running::Pack("presets/network.satz".to_string()))
        );
        let remove = EstateAction::Entry(EntryOp::Remove(RemoveEntryArgs {
            list: "subnets".to_string(),
            key: "web".to_string(),
        }));
        assert_eq!(
            remove.running(),
            Some(Running::Entry("subnets".to_string()))
        );
        assert_eq!(EstateAction::Reload.running(), None);
        assert_eq!(EstateAction::CancelCommand.running(), None);
    }

    /// A write of the estate file keeps the other writers disabled; a command that only
    /// reads it, or a pack command, does not.
    #[test]
    fn only_a_write_of_the_estate_file_holds_back_the_other_writers() {
        assert!(Running::Answer("x".to_string()).writes_estate());
        assert!(Running::Pack("presets/x.satz".to_string()).writes_estate());
        assert!(Running::Entry("subnets".to_string()).writes_estate());
        assert!(!Running::Command(vec!["transpile".to_string()]).writes_estate());
        assert!(!Running::Packs(PackOp::ListLocal).writes_estate());
    }

    /// While an answer is written — or waits behind another write — Accept, the switches
    /// and the fields of every other writer are disabled; a running check holds none.
    #[test]
    fn a_started_write_disables_the_other_writers_and_a_check_does_not() {
        let check = Running::Command(vec!["transpile".to_string(), "--check".to_string()]);
        assert!(!writes_in_flight(false, &[]));
        assert!(!writes_in_flight(false, std::slice::from_ref(&check)));
        assert!(writes_in_flight(
            false,
            &[check, Running::Answer("org_name".to_string())]
        ));
        assert!(writes_in_flight(true, &[]), "the coroutine's own write");
    }
}
