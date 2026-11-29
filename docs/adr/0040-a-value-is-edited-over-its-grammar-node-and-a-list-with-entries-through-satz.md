# 0040 — A value is edited over its grammar node, and a list with `entries` through satz

- **Status:** accepted
- **Date:** 2026-11-28
- **Deciders:** the maintainer

## Context

The window edits a param whose value is a text, a number, a yes or no, or a list of those
as a typed field. Anything else — an object, a list of objects — stands in Estate →
Params as its Satz source, one line of text the operator rewrites by hand. The lists of
objects that matter most are the ones a pack declares with an `entries` statement
(`delegations`, `delegated_projects`, `knowledge_spaces`, a named use's
`<name>.bucket_archives`): the statement says what an entry is — its key, its fields, a
pattern per field, the value a field takes when left out ([satz ADR
0093](../../vendor/satz/docs/adr/0093-delegation-is-a-base-and-its-targets-and-entries-are-added-by-one-writer.md), [satz
ADR 0107](../../vendor/satz/docs/adr/0107-an-entries-default-reads-a-field-of-the-entry.md)).
Estate → Interfaces showed the same lists a second time, with an "Add" form over
`satz add-entry` and each entry's key as a badge, and no way to change or remove one.

satz v0.123.0 adds `satz set-entry` and `satz remove-entry` beside `add-entry`, with the
MCP tools `satz_set_entry` and `satz_remove_entry`: one entry of a list the estate
writes in its own params changed — the fields named given a new value, `--unset` fields
taken out so they take the default, `--rename` the key — or removed, each held to the
declaration, an entry a pack contributes refused naming its file, the file kept only
when the estate transpiles. A comment inside a changed entry is not kept.

The maintainer decided the window gets a small editor for the objects of the Satz
grammar, and that a comment inside an edited value is lost — accepted. What had to be
chosen is the shape of that editor, where its fields come from, and how each kind of
value is written.

## Options

**The editor**

1. **One recursive editor over the value's grammar node.** A single value is a typed
   field (as today), a list of single values the list field (as today), an object a form
   with one field per key — each again one of these — and a list of objects a table with
   add, edit (the object's form in a dialog) and remove. Cost: the document layer reads
   an object's entries (`SourceValue::Obj` carries its keys and values), and a form is
   built from data rather than written per list.
2. **A form per known list** — a delegation form, a subnet form. Cost: every new pack
   that declares a list needs app code, which is what satz's `entries` statement exists
   to avoid.
3. **Keep the source line.** Cost: the operator writes Satz by hand for the most common
   edit of an estate, and the patterns are learned from a refusal.

**Where a form's fields come from**

1. **The pack's `entries` statement first** — the fields, patterns and defaults `satz
   interfaces` reports for each list param —, **then satz's shape-from-use** for a `none`
   param ([satz ADR 0108](../../vendor/satz/docs/adr/0108-a-none-param-takes-its-shape-from-where-it-is-read.md)),
   **else the value's own keys.** The declaration is the contract; the value's keys are
   all that is left for an object nothing declares.
2. The value's keys alone. Cost: a field the entry leaves out is invisible, and nothing
   says what a value must match.

**How a list with an `entries` statement is written**

1. **Through satz's own writers only** — `satz_add_entry`, `satz_set_entry`,
   `satz_remove_entry` — under the delegated-write discipline (`docs/architecture.md`
   §4b). satz judges the entry against the declaration and the transpile; the window
   sends what changed.
2. Through the document layer, the whole list rendered and spliced. Cost: a second
   writer for a value satz owns a writer for, which [ADR
   0030](0030-pack-sources-are-satzs-and-the-window-adds-them-through-satz.md)'s rule
   forbids, and the checks of the declaration happen only at the transpile.

**An entry's key**

1. **Offer the rename freely** — the key a field of the Edit form like any other, a new key
   sent as `satz_set_entry`'s `rename`. Cost: the key is the entry's identity; everything
   built from it — the resources an `each` writes, labelled by it, an interface named after
   it — is destroyed and created anew under the new key, from a form that looks like any
   other field edit.
2. **The key fixed in the app** — shown read-only; another key is Remove and Add. Cost: a
   rename the maintainer wants, with its recreate accepted, takes two steps and loses the
   entry's other fields on the way.
3. **The key locked behind an explicit unlock** — read-only by default, with "Rename key…"
   beside it; pressing it shows "Renaming recreates everything built from this entry — its
   resources are destroyed and created under the new key." and unlocks the key only on
   "Rename". Cost: two more presses for a rename, and one more state in the form.

## Decision

Option 1 for the editor, the fields and the writes; option 3 for the key, the maintainer's
choice: a rename is wanted and its recreate accepted, and the unlock makes sure it is never
an accident. Without the unlock the key stays as it is and no `rename` is sent. The editor is recursive over the grammar node; this pull request builds
the list of objects with an `entries` statement, and the later steps are, in order: an
object nothing declares and deeper nesting; then the same editor in Decisions.

- **Reads stay read-only.** A field whose value reads something — a named read, a param
  reference, an interpolation — is shown as written and offered no field, as Decisions
  shows such an answer since #128; satz keeps its text when the entry changes.
- **Comments.** A comment inside an edited value is not kept (the maintainer's
  decision); the dialog says so when the entry holds one.
- **Writes.** A list with an `entries` statement is written by satz's three entry tools
  alone. Every other value, in the later steps, is the document layer's: the whole value
  at once, laid out as `satz fmt` lays it out, checked with `transpile --check` before it
  replaces the file.
- **The table** (`EntryTable`, `crates/satz-studio/src/widgets/entry_table.rs`) is one
  part of the window, shown on the list's row in Estate → Params, where the estate binds the list,
  and under the list in Estate → Interfaces "Lists that take entries", where every list
  stands — the one place for a list the estate does not bind yet. The source line and its
  "Edit the Satz source" toggle are gone from such a row.
- **The form.** Add and Edit share one dialog: one labelled field per declared field, the
  key first; the pattern as its hint; "empty takes the entry's <field>" for a field
  default, "empty takes <default>" for a value default; a list field for a list, a switch
  for a yes or no. The key is typed when an entry is added; an existing entry's key is
  locked behind "Rename key…" as above, and once unlocked a new key is sent as `rename`
  beside any changed fields. A field the entry does not write opens empty, a switch at
  the value it takes. Save sends only what changed, the key naming the entry: a new value
  is set; a field the entry writes and the form empties — or a switch turned back to its
  default — is `unset`, so it takes the default as a field left out of a new entry does.
  A refusal stays in the dialog as satz said it, and nothing is written.
- **Contributed entries** — added by a pack's `contributes_<list>`, which satz's
  `estate_contributions` names — are rows without actions, marked "fixed" with a key, the
  file to change them in in its tooltip; satz
  refuses changing them anyway.
- `MIN_SATZ` is 0.123.0: the tools and their reports are that release's (ADR 0014).

## Consequences

- `SourceValue::Obj` carries the object's keys and values; `satz_studio_core::entries`
  builds the table and works out the three tools' arguments from a form, with no I/O.
- `EstateAction::AddEntry` is `EstateAction::Entry(EntryOp)`, `Add`, `Set` or `Remove`;
  what satz said is `EstateStore::entry_change`, which the dialog reads.
- The estate's contributions are read at every reload (`EstateDir::contributions`).
- Interfaces no longer shows an entry's key as a badge or its own Add form; the card is
  the list's declaration over its table.
