# 0043 — Apply is the workflow's phases, each a card with its commands, their options and the command line

- **Status:** accepted; amends the layout part of [0028](0028-apply-is-one-destination-and-starts-with-who-is-signed-in.md); the order and grouping of the phases, and the copy of a command, amended by [0044](0044-apply-is-two-groups-the-first-setup-and-every-change.md)
- **Date:** 2026-11-29
- **Deciders:** the maintainer

## Context

Apply showed, under the sign-in card, a state card — the `hcl` folder's path and four
badges (transpiles, rights declared, `main.tf` written, initialized) — and then the
`APPLY` command deck: a list of nine commands beside the form of the chosen one. The
deck is the palette's layout. It says nothing of the order beyond the list's order,
nothing of which state belongs to which step, and nothing of when a step is needed —
the bootstrap and the state's move are once per organization, the transpile and the
plan after every change. The badges stood in one row and ran past the card's right
edge on a narrow window.

## Options

1. **The flat deck, as it was.** The list and the form of the chosen command. Cost: the
   order, the once-or-every-time distinction and the state of each step are left to the
   reader; one command's options and line are visible at a time.
2. **Phases, each a card with its commands as buttons.** Cost: the options of a command
   (`--plan`, `--greenfield`, `--mode`, extra arguments) are only in the palette, and
   what a button runs is not visible before it runs.
3. **Phases, each a card with its commands, their options and the command line they
   build** *(chosen)*, each card's body and each command's options in an expand, so the
   page is a short list of phases with their state and opens what needs work. Cost: an
   open card shows every command of its phase at once, what is closed needs a click to
   read, the default open state is a rule over the app's state that has to be kept right,
   and a second rendering of the commands beside the palette's deck, which shares
   the deck's fields and argument building rather than repeating them.

## Decision

Option 3, in `crates/satz-studio/src/views/apply.rs` (`PHASES`, `phases`, `status`,
`next_hint`) and `crates/satz-studio/src/views/commands.rs` (`CommandRow`,
`CommandFields`, `prepare`, `action_of`).

- The sign-in card stays first (0028). Under it, one library `Card` per phase, in the
  order the work walks them, numbered: Check (`transpile --check`,
  `update-prerequisites`), Bootstrap (`bootstrap --dry-run`, `bootstrap`), Transpile and
  initialize (`transpile`, `hcl-init`), Plan and apply (`plan`, `apply`), Move the state
  (`migrate`). A phase is offered when its commands are the estate's steps
  (`apply_steps`, the rule the palette reads too), so a workload estate and an estate of
  unknown kind see three phases, numbered 1 to 3, under the sentence that says why.
- A card's title is its number and name, its description one sentence of what the phase
  is for and when it is needed. Its status is the badges of the old state card, each in
  the phase it describes, plus what the app holds already: how the last `plan` in the
  log ended, and where the estate keeps its state (`deployment_mode` as read when the
  estate opened). A phase the app knows nothing of shows no status; nothing is guessed.
- A card says what comes first only from state the app holds: "Fix the errors first" on
  the transpile while the estate does not transpile, "Transpile first" and "Initialize
  first" on the plan while the `hcl` folder holds no `main.tf` or was never initialized.
- Each command is a library `Item`: its name and one line of what it does, its fields
  (a flag as a `Switch`, a choice as a toggle group, a value as a text field), the
  command line they build — the same argument vector the button sends, updated as the
  fields change — with "Copy", and the button: "Run" (`CommandButton` on its
  `Running::Command` key, ADR 0042) or "Run in terminal" for `apply`, `bootstrap` and
  `migrate` (ADR 0006, ADR 0012). The shared log stands under the last phase.
- The prerequisites the transpile found undeclared, and "Write them into the estate",
  stand in the Check card.
- The view reads as a short list: every card's body is a library `Collapsible` under its
  header, toggled by its title with a chevron (`aria-expanded` from the library), as the
  pack descriptions are. The sign-in card's header is its headline and "Check again"; it
  opens on its lines when it needs attention — nobody is signed in, or the estate cannot
  run (`sign_in_open`). A phase's header is its number, title, status badges and hint; it
  opens on its sentence and its commands when its status says it failed, and so does
  the first phase whose status says it is not done; when nothing points at a phase,
  Check is open (`opened`). Only state the app holds decides it. A card the operator
  toggled keeps that until the view is left; one nobody toggled follows its default.
- Within a phase, each command's line carries its button, always visible; its options
  and the command line sit in an expand of their own under that line, closed at first.

## Consequences

- The state card is gone; its badges wrap inside their phase's card, and the `hcl`
  folder's path is cut with an ellipsis, its whole path in a tooltip.
- The palette (⌘K) and Documents keep the deck. The palette and Apply read one table
  (`PALETTE`) and one argument builder (`build_args` through `prepare`), so a command
  runs the same from either.
- A phase's status is only as fresh as the fact under it: the `hcl` folder is read at
  every reload, the last plan from the log, `deployment_mode` when the estate opened.
