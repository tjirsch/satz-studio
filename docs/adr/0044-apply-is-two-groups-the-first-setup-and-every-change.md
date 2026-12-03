# 0044 — Apply is two groups, the first setup and every change, and every command copies for a terminal

- **Status:** accepted; amends the order and the layout of the phases in [0043](0043-apply-is-the-workflows-phases-each-a-card-with-its-commands.md)
- **Date:** 2026-12-03
- **Deciders:** the maintainer

## Context

Apply showed its five phases as one numbered list: Check, Bootstrap, Transpile and
initialize, Plan and apply, Move the state. The walk is not one line. The bootstrap and
the state's move happen once, for an organization's estate; after that the state is in
the state bucket and neither runs again. Most presets and packs arrive after that first
setup, and each of them — like a changed param or a role the estate now declares — walks
the check, the transpile, the plan and the apply again, the prerequisites included. In
the one list, the two once-only phases stood between the phases of every change, the
state's move came last although it is done long before most changes, and a phase that
was done took as much room as one that was not.

The command line a row builds could be copied only from inside the row's expand, and
only as the app runs it: a reporting command's line names the app's own file, which the
app reads and removes, so the copied line printed nothing in a terminal.

## Options

1. **One list, done phases collapsed.** Keep the order, shrink a done phase to its
   header. Cost: the once-only phases still sit between the ones every change walks, and
   the order still says the state's move comes after the first apply of every change.
2. **Two groups: the first setup, then every change** *(chosen)*. The first setup —
   Bootstrap and Move the state — once, then the three phases every change walks. A first
   setup that is done is one line. Cost: two levels of expand (a group, then its phases);
   the phases are numbered within their group, so "2 · …" names two cards on the page; a
   workload estate's page has one group, which is a heading over its three cards.
3. **A tag per phase** ("once", "every change") on the one list. Cost: the reader still
   sorts the list in their head; the once-only phases still take a card's room after
   they are done.

## Decision

Option 2, in `crates/satz-studio/src/views/apply.rs` (`GROUPS`, `groups`,
`first_setup_done`, `group_open`, `group_reason`, `phase_done`) and
`crates/satz-studio/src/views/commands.rs` (`APPLY` in the order Apply shows it).

- **First setup** — Bootstrap (`bootstrap --dry-run`, `bootstrap`), then Move the state
  (`migrate`) — is offered to an organization's estate alone, by the rule the palette
  reads too (`apply_steps`). It is done when the estate binds `deployment_mode = "cloud"`:
  the state is in the bucket the bootstrap created. That is the fact the Overview's
  bootstrap row rests on and the Move phase's status says; no second reading is added.
  Done, the group is one closed line — `CircleCheck`, "First setup", "state in the state
  bucket" — that opens on a click; not done, it is open.
- **Every change** — Check (`transpile --check`, `update-prerequisites`), Transpile and
  initialize (`transpile`, `hcl-init`), Plan and apply (`plan`, `apply`) — is open. The
  title says what the group is for in plain words; "iterate" names a method rather than
  the occasion, and "Changes" alone reads as a list of changes, which is what a plan is.
- Within a group the phases open as 0043 says (`opened`, asked per group): a failed
  phase, the first one not done, and Check where nothing in every change points at one.
  A phase whose every badge says done carries the done mark and is its header line
  until opened.
- The commands, their order within a phase, where each runs and the step ids are
  unchanged.

**The copy button.** Every command's line carries a ghost icon button, `Copy`, named
"Copy the command for a terminal" on hover and to a screen reader, beside its Run or
Run in terminal; the palette's command line carries the same button. It copies
`terminal_line`: the argument vector the button sends, after `cd <estate directory> &&
satz --config .`, so it runs from any directory and a relative path in a field — a plan
file, a report file — names the file the app would use, each word quoted where a shell would read it
otherwise, and for a reporting command `--out -` in place of the app's own file, so the
terminal prints the report. It is on the line rather than inside the expand because
copying is a way of running the command — in the operator's own terminal — and the line
is where the ways of running it are; inside the expand it took two clicks and was found
only by someone who opened it. The "Copy" inside the expand is gone, so there is one way.

## Consequences

- With the first setup done, Apply opens on every change: the first setup is one line
  above it.
- `APPLY` lists the first setup's commands first; the palette keeps `PALETTE`'s own
  order, and which commands it offers is unchanged.
- A first setup that was done elsewhere and left the estate in local mode reads as not
  done; the app reads the estate, not the organization.
- The copied line quotes for a POSIX shell (`quote`); a path or option a field holds
  relative to the estate directory is relative to the shell's directory once pasted.
