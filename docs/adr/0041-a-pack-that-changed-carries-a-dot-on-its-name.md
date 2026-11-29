# 0041 — A pack that changed carries a dot on its name, and one that did not carries nothing

- **Status:** accepted
- **Date:** 2026-11-29
- **Deciders:** the maintainer

## Context

A Packs row showed the state satz reports for a pack as a badge with an icon and a word,
the rule ADR 0039 set for every mark: "Update available", "Edited here", "Gone from
source", and also "Unchanged since fetched" and "Not checked". The last two say that
nothing is known to have changed, and in an estate whose packs are as they were fetched
every row carried one: the badges that ask for nothing outnumbered and hid the ones that
ask for a look. The same row carries badges of another kind — "named web", "unmet read"
— which describe the pack rather than report a change.

The maintainer decided that a pack with nothing to report shows no state mark, and that
a pack that changed shows a small red dot beside its name. What had to be recorded is
that this departs from "a mark is a badge with an icon and a word", and where the line
between the two runs.

## Options

1. **Keep the badges, drop the two that report no change.** Cost: a change still reads as
   one more badge among "named …", "unmet read" and the toggles; nothing sets "this pack
   needs a look" apart from "this is what the pack is".
2. **A dot on the name for a change, nothing otherwise** *(chosen)*. The state of a pack
   that changed — behind its source, edited here, gone from its source — is a filled
   circle in the theme's error color beside the pack's name; its tooltip and its
   `aria-label` carry the words the badge had and their explanation. Cost: the words are
   one hover away instead of in the row, the three changes look alike until then, and the
   library has no notification dot, so the dot is a widget of the app's own.
3. **An icon per change beside the name, no word.** Cost: three more glyphs to learn, in a
   row that already has icon buttons for its actions, which an icon without a word would
   be taken for.

## Decision

Option 2. A state that needs attention is a dot on the name of the thing; a mark that
describes a decision or a declaration — "recreate", "blast: high", "one-way", "asked",
"unmet read", "named …" — stays a badge with an icon and a word, as ADR 0039 says. The
dot is `ChangeDot` (`crates/satz-studio/src/widgets/change_dot.rs`): an 8px circle filled
with `--primary-error-color`, the fill of a destructive badge, inside the app's `Tip`,
with `role="img"` and the tooltip's text as its `aria-label`, so the mark is not its
color alone. The text is "Update available: …", "Edited here: …" or "Gone from source:
…" (`change` in `crates/satz-studio/src/views/workload_packs.rs`); `not-checked`,
`current`, `own` and `available` give no mark. The row's actions are unchanged and are
what tells the three changes apart without a hover: "Update" on a pack behind its
source, the difference and "Take the source's file…" on one edited here.

## Consequences

- "Unchanged since fetched" and "Not checked" are no longer said in a row; the card's
  help says what a row without a dot means. A row no longer needs to know whether the
  local listing or a source's listing gave it.
- The dot is not reachable with Tab; a screen reader reads its label in the row's order.
- Another view that reports a change against a source uses `ChangeDot`; the Presets
  view's line badge ("active", "forked", "ungated" …) describes how the estate reads the
  pack and stays a badge.
