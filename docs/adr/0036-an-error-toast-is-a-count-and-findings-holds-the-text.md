# 0036 — An error toast is a count, and Findings holds the text

- **Status:** accepted; amended twice 2026-11-24 (below); the drawer it calls Findings is named Messages in the window
- **Date:** 2026-11-23
- **Deciders:** the maintainer

## Context

The window reports a failure as an error toast, and about seventy places hand it the
whole message: satz's stderr, a refusal over MCP, an installer's last lines. A toast is a
small box in the window's corner; a satz message of several lines does not fit it, and it
leaves after twelve seconds whether it was read or not.

Some of those errors are also findings in the Findings drawer — a write satz refused is
both — and the rest are not: a setting not saved, a pack source refused, an installer
that failed, a page that would not open. The drawer showed only the first line of a
finding, so a long message was readable in full nowhere but in the toast.

The component library's toast carries a title and a line of text and no button, so a
toast cannot open a dialog without editing the library, which the window never does
(ADR 0034).

## Options

1. **A count in the toast, the text in Findings.** Every error the window reports is kept
   in full and listed in the drawer; the toast says how many came. The drawer becomes the
   one place errors are read, whether an estate is open or not. Costs a list the window
   keeps and a way to clear it.
2. **The first line in the toast, cut to fit.** Small and says what failed; the rest of a
   message that is not a finding is lost.
3. **A dialog listing the errors after an action.** Full text where it happened; one more
   window to close after every failure, and the actions that report an error are many and
   unrelated.

## Decision

Option 1. `toast` keeps each error's text in `AppStore::errors` (at most 50, the oldest
going first) as a finding whose source is the window. `ToastHost` shows the errors that
arrive together as one toast titled with their count, "1 error" or "3 errors", saying the
Findings drawer holds the full text, for eight seconds. The drawer lists the window's
errors with the estate's findings, newest first and once — an error whose text a finding
already carries is not repeated — and "Clear the window's errors" empties the list. A
selected finding shows its whole text under its first line. Notices stay their own text
in a toast.

## Consequences

- No message is cut: every error is readable in full in the drawer, and selectable there.
- The toast no longer says what failed; the drawer's error badge and list do.
- An error is kept by the window, not by the estate it was about.

## Amendment (2026-11-24)

As first built, the window's errors outlived the estate they were about until they were
cleared or the window closed, and every error was kept — the reload's own toast of its
first finding included. An estate that failed its check, was fixed in an editor, closed
and opened again still listed the old error with its old line beside the fresh findings,
until satz-studio was restarted. Two rules close that:

- Closing an estate and opening one empties the window's errors (`close_estate`): they
  were about what the window did with what is closing.
- An error that is a finding of the estate already — what a reload's check found, a write
  satz refused or rolled back — raises its toast through `toast_finding` and is not kept:
  the finding is the record, and the next reload is what updates it.

## Second amendment (2026-11-24)

The toast's line pointing at the drawer read as noise, and a merge that needed a person
showed one error, "the merge needs attention", that named nothing. Now:

- The toast is the count and nothing else: "1 error", "2 errors · 3 warnings", "1
  warning" (`count_title`). Warnings are counted beside errors; a reload raises a toast
  only when the estate has an error.
- A merge that needs a person is one error per event that asks for one, in the words the
  log prints it (`MergeReport::needs_you`).

## Third amendment (2026-11-29)

A warning raised through `toast` was counted and its text kept nowhere, and a refusal
shown in a dialog or a card alone — a publish, a pack source, an `mcp-config --write` —
reached neither a toast nor the drawer. Now:

- `toast` keeps a warning as it keeps an error, under its own severity; the list is
  `AppStore::messages`, the button reads "Clear the window's messages", and
  `toast_finding` is named `toast_message`, after the drawer.
- A refusal a dialog or a card shows is raised through `toast` as well; the dialog and
  the card keep their text.
- The top bar's count is the length of the list the drawer shows (`listed_messages`):
  the estate's messages, the reviewed pack's and the window's own.
