# 0042 — A control that starts a satz command shows that it runs, and a second click does nothing

- **Status:** accepted
- **Date:** 2026-11-29
- **Deciders:** the maintainer

## Context

Most controls of the window start a satz command that takes seconds: an answer written
through `satz_interview`, a pack fetched, an entry saved, a check run. While it ran
nothing changed on the clicked control, so people clicked two or more times. The estate
coroutine runs most actions one after the other, so each extra click queued one more
satz run behind the first: a second answer, a second fetch.

A few runs had a flag of their own that disabled their controls (`packs_busy`,
`reviewing`, `scanning`, `running`, `create.running`, `update.running`), but none said
WHICH control's command was running, and the answers, the switches of Presets, the
edits and the entry writes had nothing at all.

## Options

1. **A flag per view, set by the view.** Each view keeps a signal of its own that it
   sets on click and clears when the answer arrives (the entry table's `asked` did this).
   Cost: every view repeats the lifecycle, and a view that reads the end of a run from a
   result field clears too early or never, when the result does not change.
2. **A spinner in the top bar only.** One global indicator while anything runs. Cost: it
   does not say which of twenty controls is waiting, and it does not stop the second
   click.
3. **One key per started action in the estate's store, marked by the click and cleared by
   the coroutine** *(chosen)*. Each `EstateAction` a control starts names a `Running` key
   — the command by its arguments, the question by its subject, the pack by its path, the
   list by its name. `start(app, handle, action)` marks the key in
   `EstateStore::started` and sends; a key marked already sends nothing. The coroutine
   clears the key once the action has ended — inline, at the end of the loop's turn,
   whatever the outcome; a command that streams in a task of its own carries the key
   into the task and clears it when the task ends. The control reads `is_running` for
   its own key and is a `CommandButton`: the library's `Button` with the spinner in place
   of its icon, disabled and `aria-busy` while its key is marked. Cost: the click writes
   the store, where every other estate field is the coroutine's; a key names an action
   only as precisely as its control needs.

## Decision

Option 3, in `crates/satz-studio/src/state/running.rs` and
`crates/satz-studio/src/widgets/command_button.rs`. The click marks the key itself, not the
coroutine: the coroutine may be busy with another write, and a key marked only when the
coroutine takes the action would leave the window idle-looking and clickable while the
action waits in the queue. The coroutine marks the key too when it takes an action that
was sent without `start` (a view's first read), so every key it clears is one it holds.

The rule for every control that starts a satz command:

- while its command runs, the control shows the spinner (`LoaderCircle` with `.spin`) in
  place of its icon — a text button keeps its label, an icon button swaps its icon — and is
  disabled; a switch shows the spinner after its label (`SwitchRow { running }`);
- a control whose command would conflict is disabled: every Run while a command runs in
  the log, every writer of the estate file while a write is in flight or waiting
  (`estate_writes`), every pack control while a pack command runs (`packs_busy`);
- a dialog whose button started the command stays open and keeps its spinner until satz
  answers (the entry dialog's Save and Remove, Store in a pack source, Add a pack source);
- a run with a flag of its own reads that flag: `scanning`, `SignIn::Checking`,
  `configuring`, `create.running`, `import.running`, `update.running` with `installs`,
  `install.running`, `studio_look.looking` — those coroutines already refuse a second run.

## Consequences

- A second click on a running control does nothing: the button is disabled, and a click
  that arrives before the render that disables it finds the key marked and sends nothing.
- A field that commits on Enter or blur (Estate → Params, Estate → Resources) is disabled
  while its own write runs, with the spinner beside its line number.
- A key stays marked only as long as the estate coroutine lives; opening an estate resets
  the store, so no spinner outlives its estate.
- `writes_estate` is the one list of the actions that write the estate file; a new writer
  is added there and its controls read `estate_writes`.
