# satz-studio

A desktop app for [satz](https://github.com/tjirsch/satz), the tool that transpiles an
estate written in Satz into HCL code for OpenTofu and asks, through the `question` statements of
its packs, what a customer decides. satz-studio creates an estate with `satz init` or
opens one that exists, runs that interview, edits the estate map and the estate files
through a typed interface that keeps every comment and every line where it was, runs
satz commands, and configures and starts an agentic client on the estate with satz's own
`satz mcp-config` — it runs no model itself. An answer, a pack choice, a list entry, the
prerequisites or an import id is written by satz's own writer; every other edit is checked by `satz transpile --check`
before it replaces the file. macOS on Apple silicon, Linux and Windows on x86_64.

## First run

1. **Install satz-studio.** Take the bundle for your computer from the
   [releases page](https://github.com/tjirsch/satz-studio/releases): the `.dmg` or the
   zipped app on a Mac with Apple silicon, the `.deb` or the `.AppImage` on Linux, the
   `.msi` on Windows. The bundles are not signed, so macOS and Windows ask once before
   the first launch; [Release](#release) says what to press.
2. **Install satz.** With no satz on the computer, a banner offers "Install satz"; with
   one that is too old, "Update satz". Settings holds the path of a satz that is
   somewhere else. [What it needs](#what-it-needs) has the rest.
3. **Sign in to Google.** `gcloud auth application-default login` in a terminal, or
   "Sign in" on Apply once an estate is open. The commands that read a Google
   organization run as that person.
4. **Pick a door on the [start screen](#the-start-screen).** Create writes a new estate
   — "An organization", or "A workload, from interface folders" — Import writes one
   from infrastructure that exists, and Open opens one that is already on the computer.
5. **[Overview](#overview).** Read the identity card: it says which estate is open.
   "Still to do" lists what the estate owes; the steps below work it down.
6. **[Presets](#presets)**, in an organization's estate. Switch on the presets the
   organization uses. A preset that names a command raises a [notice](#notices) with
   it.
7. **[Packs](#packs).** Choose a pack source, "Fetch" a workload pack, and write the
   `use` line its row shows into the estate file — or start one of your own with
   "New pack…".
8. **[Decisions](#decisions).** Answer the questions the presets and packs ask. The
   sidebar counts the ones still open.
9. **[Estate](#estate).** Set what no question asks for under Params, read the resource
   tree under Resources, and give delegated access with "Add entry" on a list's table.
10. **[Apply](#apply).** The first card says who is signed in; below it stand the
    phases in two groups — the first setup (bootstrap, move the state), once, and every
    change (check, transpile and initialize, plan and apply) — one card each, with their
    commands.
11. **[Security](#security).** "Scan" lists the resources that fail a Checkov check.
12. **[Documents](#documents).** "Export…" writes the decisions sheet or the workbook
    for the customer; the compliance reports and the documents an agent writes stand
    below it.
13. **[Agent](#agent).** "Configure Claude Code" or "Configure Claude Desktop" points
    that client at the estate, and "Open in <client>" starts it there.

A bar at the window's foot leads from each step to the next, ⌘K (Ctrl+K on Windows and
Linux) opens the [commands palette](#the-commands-palette), and the "Messages" button
in the top bar opens what satz said about the estate.

## The start screen

The start screen is the way in, and it has three doors.

**Create** runs `satz init` in a folder that holds no estate yet: satz writes
`config.toml`, the directories and the estate file, deriving the customer's domain,
directory id, organization id, billing account and first administrator from the sign-in
of the person signed in on this computer and saying where each value came from. The form
asks for what satz cannot derive — the customer's short name above all — and offers the
derivable values as overrides that are empty by default. "Terraform tool" chooses `tofu`
or `terraform`; "Fetch the Google provider schema now" runs that tool for the schema of
`google` and `google-beta`, so it has to be installed, and "Extra providers" names
providers beside those two. "A workload, from interface folders" writes a workload
estate from the interface folders an organization's estate wrote for a delegation. A
folder that already holds an estate's files — `config.toml`, `.gitignore`, an estate
file, an earlier copy of an interface folder — is named in one warning line before
anything runs, with a "Rewrite the estate file" switch that adds `--force`; satz keeps
the other files either way, and a run it refuses writes nothing. The run streams into a
log; when it made an estate, that estate opens, and when satz refused, its whole
`error:` line stands under the log's head.

**Import** runs `satz import` over infrastructure that already exists: a
`tofu show -json` document, a live organization, folder or project, a Terraform HCL file
or directory. The source decides the shape and the shape decides the flags, so the form
shows the options of the chosen source and no others. `satz import` imports INTO a
project, so a folder that is not an estate yet gets `satz init` first; the form says
which of the two it will do and shows both command lines before it runs. What satz wrote
is read back out of the directory rather than guessed at, and the estate it wrote opens.
Beside the log the result carries satz's own report split into what it wrote, what it
skipped and why, the params it could not derive with its reason for each, and its
warnings — among them the attributes an apply would reset and the asset types Cloud
Asset Inventory does not serve. A state or a Terraform configuration that names no
organization takes it in the form's Organization field (`--organization`), which satz
needs before it writes an estate from it; an HCL import with `--wrap-all` translates
nothing and always needs it.

**Open** walks a folder for every `config.toml` under it, six levels deep, and lists the
estates beside them: "Open" on a card opens that estate, "Show in the file manager"
shows its folder, and "Rescan" walks the folder again.

A Create or Import run takes a while, and the window does not wait for it. The estate
it made opens when the run ends, unless you opened another estate in the meantime: that
one stays open, the run's outcome reads "created <estate> — it is ready to open;
<the open estate> stays open", and the door carries "Open <estate>". The outcome says
"created" or "imported" alone only for an estate that opened; one that was made and did
not open says why.

Nothing about how an estate reached the app is remembered: created, imported and opened
estates show the same window, because the same facts are true of them.

## The window

Once an estate is open the window is ordered by the job, and the sidebar reads in that
order: **Overview**, **Presets**, **Packs**, **Decisions**, **Estate**, **Apply**,
**Security**, **Documents**. All of them are a path, and a bar at the window's foot goes
back to the step before and on to the next: what the estate is, its presets and workload
packs, their questions, the estate file, its way to the organization, the security
checks its resources fail, its documents. **Agent** and **Settings** sit at the foot of
the sidebar.

satz says which kind of estate it is — an organization's estate or a workload estate —
and the window follows it on the same path: an organization's estate has Presets and
Packs, a workload estate Packs alone; Apply leaves the bootstrap to the organization;
the compliance reports are offered where the library's catalogs are. Until the estate
file is read — and while it does not parse — the kind is not known, and the window
offers nothing that belongs to one kind: no Presets, no bootstrap, no compliance card.
The Overview says so in its "Kind" row.

Beside the estate's name the top bar holds "Reload estate", "Switch estate" — the start
screen with your estates listed — and "Close estate". While a command runs in the
estate the last two are disabled and their tooltip names the command: closing would
stop it halfway, and "Cancel" is the way to stop it. The same holds, without a Cancel,
while a pack is fetched, updated, detached, published, reviewed or placed in the
library, and while the Agent destination writes a client's configuration: the tooltip
names what runs, and the estate stays open until it has ended. At its far end a status button
says whether the estate still owes anything — a green check when nothing is owed, the
count of items otherwise — and opens the Overview, and "Messages" opens the Messages
drawer: the messages satz has for the estate, each at its line, and the errors and
warnings the window reported, with the count of all of them on the button.

A button that starts a satz command shows a spinner in place of its icon while the
command runs, and is disabled until satz has answered: a second click starts nothing.
What would conflict with it waits too — another command in the log, another write of the
estate file, another pack command — and a dialog whose button started it stays open
until satz answers.

What a command or a write reports arrives as a toast. A note is its own text. Errors and
warnings are counted, not quoted — "1 error", "2 errors · 3 warnings" — and the Messages
drawer holds their text.

### Overview

The Overview is three cards. The identity card says which estate this is — its kind, its
short name, the customer, the customer id and the organization id as its own file sets
them, the estate's other answers, whom the live calls run as, and the file, state,
schema and HCL it has. For a workload estate it names each interface folder the estate
uses: the organization's estate that wrote it, the estate account it carries and what it
exports. A workload estate's roles are the organization's to grant, and satz checks none
of them: "Needed roles" lists the roles its resource types need, by where each is
granted, and the APIs they need on the delegation's infrastructure project — the list
the workload's team hands to the organization's team, which "Copy" puts on the clipboard
as plain text.

"Still to do" lists what the estate owes — no git repository, which `satz merge-presets`
needs before it edits the estate, so an estate outside one cannot take preset updates
(one button runs `git init`, `git add` and a first commit), the bootstrap unconfirmed,
questions unanswered, an estate map that is off or missing, what satz's pack graph finds
wrong with the packs the estate uses, a `use` line without its `when <gate>`, which
switches its pack on whatever the estate answers, no provider schema, a pack whose
notice is open, prerequisites the transpile found undeclared (for a workload estate, an
API on a project of its own), raw HCL nobody has reviewed, an HCL directory nothing has
planned against. Every row is derived from the estate as it is on the screen, so it
cannot go stale, and the card is not there when nothing is owed — the top bar's status
says so. The third card is the log of the last command run from a row.

### Presets

Presets is there for an estate that holds the preset library — an organization's: every
pack satz's pack graph offers, as the estate has it, the packs that need another hung
below it, each switched on and off by satz's own `add-preset` and `remove-preset`.

### Packs

Packs, for every estate, are workload packs: templates taken from a source and adapted
here. Packs lists every workload pack the estate uses first, each with a badge per name
it is used under, then the other files of `packs_dir`: the ones the repository wrote
itself ("Own pack") and the ones `satz get-pack` fetched. When Packs opens,
`satz packs --local` lists them without reading any pack source — no network — so each
row has its state, where it came from and its params at once: a fetched pack that was
changed here carries a red dot beside its name ("Edited here"), one that is as it was
fetched carries none. The name of a pack the estate uses opens the pack's
description under its row.

Choosing a pack source — `satz`, the satz repository's `packs/`, then each source
`config.toml` names, a GitHub repository or a folder — says how each fetched pack stands
against it — a red dot beside the name of a pack that changed, its tooltip saying how
("Update available", "Edited here", "Gone from source"), and nothing on a pack that did
not — and what the source holds beyond them. A row's actions
follow its state: "Fetch" takes a pack the estate does not have (`satz get-pack`);
"Update" brings a fetched pack up to its source (`satz update-pack`), and "Update all"
in the card's head does that for every pack with an update available; on a pack edited
here, "Show the difference to the source's file" shows how it differs and "Take the
source's file…" replaces the edited file with the source's; "Keep as own…" makes a
fetched pack your own (`satz detach-pack`: satz forgets where it came from and leaves
the file).

Every listed pack — fetched or not yet — counts what flows through it, seen from the
pack, as `satz packs --estate` matched it: "Interfaces (N ↓ / M ↑)", the values it reads
from the interface folders and the values it exports. Opened, it shows a table of the
incoming values grouped by what gives them — each interface folder of this estate, with
the organization's estate that wrote it; the estate itself, where it sets the param the
value would fill; or not given, with why — each with the description of the export that
gives it and the param it fills with that param's question; and the outgoing values by
interface, the core exports first, each with its description, in a second table. A pack
with a value this estate does not give is marked "unmet read", so the list says before a
fetch whether a pack fits. Beside it, "Params (n)" opens — in the same place, closing
the other — a table of its params with their defaults — `none — must be provided` for
one it declares without a value — and an "asked" mark where a question asks for one,
then a table of its list params with their fields; for a pack the estate uses, a param's
name opens its row in Estate → Params and the mark opens the question in Decisions.

satz-studio fetches a pack and writes no `use` line: a pack in `packs_dir` the estate
does not use shows, under its row, "Write this line into the estate file <file>:" over
the line satz names for it, with "Copy" and an Edit button that opens the estate file —
for a pack whose header says `multiple`, the line ends in `named <name>`, and the text
adds "and replace <name> with the use's name".

"New pack…" writes a pack of your own into `packs_dir` and opens it in the editor
Settings → Editor names — a command line such as `zed` or `subl -n`, run with the file
last — or, with that empty, in the system's text editor (`open -t` on macOS, `xdg-open`
on Linux, `notepad` on Windows); Edit opens any pack the same way, and Reload on the
card reads the estate and the listed source again once the editor is done. A pack of
your own is developed here, where the estate uses it, and once it works "Store in a pack
source…" on its row copies it into a folder pack source (`satz publish-pack`): satz
first checks it inside the estate against `review-pack`'s bar, then records it as
fetched from that source, so other estates fetch it from there and `update-pack` follows
it here too. A GitHub source is written by a pull request, not from the window.

The sources card names the pack sources in one line; "Manage" lists them all, updates
the packs fetched from one, removes one no fetched pack names (`satz pack-source
remove`) and adds one (`satz pack-source add`, from a name and a repository with an
optional branch or tag and folder, or a folder you choose); satz writes `config.toml`,
and what it refuses is shown as it says it. What each card means beyond its two lines is
behind its help button.

### Decisions

Decisions holds the questions the estate's presets and packs declare and it has not
answered. A pack the estate uses several times, each a named use
(`use "packs/vm.satz" named web`), asks its questions once per use, under
`web — packs/vm.satz`, and the answer is written as `web.vm_zone`. The pack's name on a
question's card opens the pack's description. An answer the estate file writes as
something a field cannot hold — a named read from an interface folder, a reference to
another param, a string that interpolates — is shown as the file writes it and in words,
with no field, and "Edit in Params" opens its row in Estate → Params.

### Estate

Estate is the file itself, on three tabs. It stands after Decisions, for a value no
question asks for, and before the transpile.

**Params** are the estate's params: a named use's `web.<param>` stand under the use; a
param it declares `none` reads "no value — must be provided" until a value is typed in
its place; its own `locals { }` values are not params and stay as the file writes them.
A group's pack name opens the pack in Packs or the preset in Presets, and "Asked in
Decisions" on a param opens the question that asks for it.

**Resources** is the estate's resource tree.

**Interfaces** are the interfaces the estate publishes for other estates to read, as
`satz interfaces` reports them: the core exports every interface carries, then each
interface with the interfaces it uses and its own exports — an interface of a named use,
`<name>-<interface>`, saying which use it is, its folder that use's own and never
common. Where the estate's packs declare `entries` statements, the tab also shows its
list params: each list param, the field that keys an entry and the fields an entry
carries, each with the pattern its value must match.

A list a pack declares with an `entries` statement — `delegations`,
`delegated_projects`, a named use's `web.<list>` — is a table, one row per entry and one
column per declared field, the key first, on its row under Params and under "Lists that
take entries" on Interfaces. "Add entry", Edit and Remove write through satz's own
`satz add-entry`, `set-entry` and `remove-entry`, from a form of the declared fields with
each field's pattern under it; Save sends only the fields that changed, and a field
emptied takes the declaration's default again. An entry's key is locked; "Rename key…"
unlocks it after a warning that renaming recreates everything built from the entry. A
field that reads a value is shown as written and kept, a comment inside a changed entry
is not kept, and an entry the window does not change — one a pack contributes, or one
the estate's params do not write — carries a key mark "fixed" whose tooltip names the
file to change it in. Delegated access is given to a team this way: by an entry of the
list param `delegations` of satz's `presets/delegation.satz`, which writes the
delegation's interface with the rest.

### Apply

Apply is the estate's way to the organization. Its first card says who is signed in;
signed out, "Sign in" runs `gcloud auth application-default login` in your terminal and
"Check again" reads the sign-in once more. Below it stand the phases of the work, one
card each, in two groups. **First setup**, once for an organization's estate: 1 ·
Bootstrap (`bootstrap --dry-run`, `bootstrap`) and 2 · Move the state (`migrate`). Once
the estate keeps its state in the state bucket the bootstrap created
(`deployment_mode = "cloud"`), the first setup is done and is one line — a check mark,
"First setup" and "state in the state bucket" — that opens on its phases with a click.
**Every change**, again and again — a preset or a pack switched on or off, a param
changed, a role or an API declared: 1 · Check (`transpile --check`,
`update-prerequisites`), 2 · Transpile and initialize (`transpile`, `hcl-init`) and 3 ·
Plan and apply (`plan`, `apply`). A workload estate has no first setup: the bootstrap
and the state's move are the organization's. Each card's header shows what the app knows
of the phase's state — whether the estate transpiles, whether `main.tf` is written and
initialized, how the last plan ended, where the state is kept — with a check mark when
all of it is done, and what comes first where it knows the phase before is not done; it
opens on the sentence that says what the phase is for and when it is needed, and on its
commands. A card opens by itself where it needs attention: the sign-in card when nobody
is signed in or the estate cannot run, a phase that failed, and the first phase of its
group not done; when nothing in every change points at one, Check is open. Each command
is a line with what it does, a copy button and "Run", or "Run in terminal" for `apply`,
`bootstrap` and `migrate`; under it, "Options and command line" opens its options and
the command line they build. The copy button puts the command on the clipboard for a
terminal, with the options as set: `cd <estate directory> && satz --config . …`, so it
runs from any directory and a relative path in a field names the file the app would use,
each word quoted where a shell needs it; a command that writes a
report prints it there instead (`--out -`). On macOS and Linux
the terminal then says how satz exited and waits for Enter, so a run that failed stays
readable. Prerequisites the transpile found undeclared — the roles on the estate account
and the APIs its calls need, or for a workload estate the APIs alone — are listed in the
Check card with "Write them into the estate", a write that goes through the same check
and rollback as an answer.

### Security

Security holds hints on what the estate declares: "Scan" runs `satz scan`, Checkov over
the HCL code the last transpile wrote, and lists each resource with a failed check, the
Satz line that declared it, and the checks in Checkov's words with its guideline — for
an organization's estate and a workload estate alike, offline and with no sign-in. It is
not a review; the security review is an agent's, on Documents.

### Documents

Documents is what goes to people as a file, in three cards.

The two documents a customer receives are `satz questions` in two renderings: the
**decisions sheet** — every decision the estate rests on, what it is set to, whether it
was chosen or taken as offered, and what changing it later costs — and the **workbook**,
the same catalog as a spreadsheet the customer fills in and sends back. The sheet is
signed before an organization is touched and kept as the record after the apply. Pick a
format, press "Export…" and choose where the file goes, and satz writes it
(`satz questions <estate> --format <format> --out <file>`); the app opens it once it is
there. The formats are the ones the installed satz lists in `satz questions --help`, so
the picker offers exactly what satz can produce. The sheet is derived from the estate:
after an edit, "Export again" writes the same format over the same file.

"Compliance" runs the compliance reports, `require` and `report-compliance`, for an
estate that holds the library's catalogs.

"Written by an agent" lists the documents an agent writes with one of satz's skills —
"Estate documentation" and "Security review" — each with "Start in <client>", which
starts it in the client Settings names; the app runs no model.

### Agent

Agent configures an agentic client on the estate and starts it;
[What it needs](#what-it-needs) says how.

### Settings

Settings holds the path of the satz binary, with "Update satz" and what the look for a
newer release found; the capability ceiling an agent's configuration is written with and
the command that starts the agentic client; the editor a pack's file opens in; and the
theme — "System", "Light" or "Dark". They are kept in `settings.toml` in the
`satz-studio` folder of the system's configuration directory, and "Show file" opens that
folder. Settings is the one destination that stands without an open estate.

While an estate is open, its session runs on the satz it was opened with, so two things
wait until the estate is closed, and Settings says so where they stand: "Update satz",
and saving a changed satz path. Every other setting is saved with an estate open.

"Update satz" waits for the open estate to be closed: the estate's session runs on the
satz an update replaces. "Check only" installs nothing and is always there.

#### The settings file

`settings.toml` in the `satz-studio` folder of the system's configuration directory
(`~/Library/Application Support/satz-studio/` on macOS, `~/.config/satz-studio/` on Linux,
`%APPDATA%\satz-studio\` on Windows). Settings writes it; every key may be left out.

| key | what it holds |
|---|---|
| `satz_binary` | the path of the satz binary; without it, `PATH`, then `~/.local/bin/satz` |
| `dismissed_satz` | the newer satz release whose notice was dismissed |
| `mcp_allow` | the capability ceiling an agent's configuration is written with: `read`, `read_write` or `read_write_exec` |
| `agent_command` | the command line that starts the agentic client |
| `editor` | the command line a pack's file opens in; empty for the system's text editor |
| `theme` | `system`, `light` or `dark` |
| `last_root` | the folder the start screen opened last |

A key it does not take, or a file that does not parse, stops the app at start: the window
names the file, each line it refuses and why, and links here.

The file holds seven keys — `satz_binary`, `dismissed_satz`, `mcp_allow`,
`agent_command`, `editor`, `theme`, `last_root` — and a key left out takes its default.
A file that does not parse, or that holds a key the app does not read, stops the app at
startup with the reason on the screen: a misspelled `mcp_alow = "read"` is named there
rather than leaving the ceiling at its default.

### The commands palette

Every satz command the app runs is one keystroke away in the commands palette: ⌘K, or
Ctrl+K on Windows and Linux. It holds `transpile --check`, `transpile`, `questions`,
`check-presets`, `update-prerequisites`, `whoami`, `update-schema`, `hcl-init`, `plan`,
`require`, `report-compliance`, `get-presets`, `merge-presets` and
`bootstrap --dry-run`, each with its options as fields, and `apply`, `migrate` and
`bootstrap`, which run in your terminal. What a command prints lands in the log in the
form satz writes for a person — text, or markdown for the evidence report; `json` is a
format you pick when you want the file. The copy button beside the command line copies
it for a terminal, as Apply's does.

The palette offers an estate what Apply offers it: `bootstrap --dry-run`, `bootstrap` and
`migrate` are an organization's estate's, and a workload estate's palette — like that of
an estate whose kind is not read yet — does not list them. The list is worked by keyboard
as well as by pointer: the palette opens with the focus on its chosen entry, Tab moves
through the entries, and Enter or Space chooses one. The same holds for every list of
rows in the window — the questions beside a decision, the messages in the drawer and in a
pack review, the pack sources — and for the three doors of the Start screen.

The palette also holds "Review a pack for the preset library": a pack you wrote judged
against the library's own bar with `satz review-preset` — each message in the Messages
drawer at its line — then placed in the estate's library as a `.local.satz` or handed
upstream by a pull request.

### Notices

A pack can name one command to run once it is switched on — `satz adopt` for the CIS
org-policy packs, so every policy that is already live is in the state before the first
apply. Switching such a pack on raises that notice as a dialog: it carries the pack's
own sentence and the command, and offers to run it, to say it has been run, or to leave
it for later. The estate says a notice has been dealt with by binding its param, which
is what "I ran it" writes and what `satz adopt --execute --import` writes itself — run
from the dialog, it is satz's own writer under the same guard as an answer: the file is
recorded before, checked after, and put back if either refuses; until then the notice
stands on the Overview, in the Messages drawer, and — for a notice that holds them up —
in front of apply and bootstrap, which satz refuses.

## What it needs

- **`satz` 0.123.0 or newer.** `MIN_SATZ` in `crates/satz-studio-core/src/satz/binary.rs`
  names the oldest satz this build works with. It rises when a satz release breaks the
  app or the app starts using something a later satz introduced, not with every satz
  release. Install satz with its installer or bring it up to date with `satz
  self-update`. The app looks at the path set in Settings, then on `PATH`, then at
  `~/.local/bin/satz` (`%USERPROFILE%\.local\bin\satz.exe` on Windows). An older binary
  is refused at startup, naming the version found; the banner runs `satz self-update` on
  it. With no satz at all, the banner runs satz's own installer — the shell script, or
  `satz-installer.ps1` through PowerShell on Windows — checked against the SHA-256 its
  release publishes, into `~/.local/bin` and without touching your `PATH` or shell
  profile. On Windows `satz self-update` does not install, so "Update satz" runs that
  PowerShell installer into the folder of the satz in use. A satz NEWER than the one the build was tested against runs, and a banner says
  so: both versions, and what satz's release rule makes of the difference — a patch
  changes nothing an estate needs; a minor may mean edits, refusals or a different plan
  — until you dismiss it for that version. Nothing runs without satz; the app has no
  mode of its own.
- **A gcloud sign-in, for the live commands.** `satz init` behind Create,
  `satz import` from a live scope behind Import,
  `whoami`, `report-compliance` and everything else that reads a Google organization run
  as the person signed in with `gcloud auth application-default login`. satz reads that
  sign-in and satz-studio holds none of its own. Signed out, `satz init`
  still writes the directories and `config.toml`, says on its own stderr what it could
  not derive, and writes an estate file only if you stated a customer id.
- **The platform's webview.** Windows 10 and 11 ship WebView2. Linux needs
  `webkit2gtk-4.1` (Debian and Ubuntu: `libwebkit2gtk-4.1-0`; Ubuntu 22.04 ships only
  the 4.0 API and does not run it). macOS needs nothing, and is Apple silicon: there is
  no Intel build (ADR 0016).
- **Checkov, for Security.** `satz scan` runs Checkov from `PATH`, or through `uvx` when
  it is not there.
- **git, for preset updates.** `satz merge-presets` edits an estate only inside a git
  repository; the Overview offers to make one.
- **An agentic client, for the Agent destination.** Anything that speaks the Model
  Context Protocol. The Agent destination configures two: Claude Code (`claude`, the
  default) and Claude Desktop.
  satz-studio calls no model and holds no sign-in — the client brings its own, and
  what the app gives it is this estate's satz server.

  The configuration is satz's own: the Agent destination runs `satz mcp-config
  <estate> --client <client> --allow <ceiling>` and shows what it printed, and beside it
  the ceiling the client's file holds for the estate — the one the agent runs at. The
  ceiling is the one Settings holds for the agent; it bounds the satz server only, since
  an agent with a shell can run satz commands directly, and satz-studio's own session
  runs at `read,write` whatever it is. Saving Settings rewrites no client file.
  **Configure Claude Code** and **Configure Claude Desktop** run it again with
  `--write`, which merges satz's one key into the file that client reads — `.mcp.json`
  beside the estate, or Claude Desktop's own configuration file — and leaves every other
  server in it as it is. satz refuses its own key already there with other arguments, and
  the card shows that entry with **Replace it**, the run that writes the block over it. **Copy** puts the block on
  the clipboard.

  **Open in <client>** starts the command Settings names, in the estate's directory, in
  your terminal. A client that is not installed is said so, by name.

  Every other destination works without a client.

## Build and run from source

Rust 1.90 or newer (`rust-toolchain.toml` selects stable). On Linux the build needs
`libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev`.

```sh
git clone --recurse-submodules https://github.com/tjirsch/satz-studio.git
cd satz-studio
cargo install dioxus-cli@0.7.10       # or: cargo binstall dioxus-cli@0.7.10
dx serve --package satz-studio --hot-reload true   # the app, with hot reload
cargo test -p satz-studio-core        # the headless tests: no window, no network
```

The app is run through `dx`: it builds the component library's stylesheets into the app,
and a plain `cargo run -p satz-studio` opens a window without them.

A clone without `--recurse-submodules` has an empty `vendor/satz` and does not build;
`git submodule update --init` fills it. The tests read the pinned satz checkout and
`tests/fixtures`; the tests that drive the `satz` binary need it installed. Nothing in
the suite needs a network or a sign-in.

## Repository layout

| path | what it is |
|---|---|
| `Cargo.toml` | the workspace: two crates, `vendor` excluded, every dependency pinned once under `[workspace.dependencies]` |
| `release.toml` | cargo-release: the version bump, the commit, the tag `vX.Y.Z` and the push, in one step on `main` |
| `crates/satz-studio-core/` | the headless half: the estate directory, the document layer, the edit primitives and the write discipline, the provider schema and the view model, the satz driver (binary, CLI, `satz mcp` session, the configuration `satz mcp-config` prints), the agentic client it starts, settings, messages. No GUI dependency; tested on every runner |
| `crates/satz-studio/` | the Dioxus 0.7 desktop binary `satz-studio`: the window, the views, the Dioxus component library's components and theme, and the layout stylesheet |
| `vendor/satz/` | git submodule, pinned to a satz release tag. **The one pin:** satz-core as a path dependency, the presets, the smoke estates and the provider-schema fixture all come from this checkout |
| `vendor/satz-tree-sitter/` | the generated tree-sitter parser for Satz (`src/`), copied from the grammar repository at the commit named in `COMMIT`; `scripts/sync-grammar.sh` refreshes it and `crates/satz-studio-core/build.rs` builds it |
| `tests/fixtures/` | an estate directory over satz's smoke estates, its `config.toml` pointing into the submodule; a test that writes copies it first |
| `docs/` | [`architecture.md`](docs/architecture.md), [`ui.md`](docs/ui.md), [`verification.md`](docs/verification.md) and the decision records under [`adr/`](docs/adr/README.md) |
| `scripts/` | the privacy gate (`check-names.sh`), the wording check (`check-wording.sh`, over the patterns in `check-wording.txt`), the pin move (`move-pin.sh <tag>`: the submodule, the vendored grammar and the recorded reports), the daily read of the newest satz release's own files through the grammar and the document layer (`check-newest-satz.sh`), the satz installer CI runs on Linux and macOS (`install-satz.sh`, the newest satz release verified against its SHA-256 sidecar and held to `MIN_SATZ` or newer; the Windows job does the same in a PowerShell step of `ci.yml`), the verification harness (`e2e.sh`), the grammar refresh (`sync-grammar.sh`), the third-party license texts (`update-third-party-licenses.sh`, which writes `THIRD-PARTY-LICENSES.md` from `Cargo.lock` with `cargo about`; `about.toml` is its allow-list of licenses and its targets, `about.hbs` its layout) |
| `.github/workflows/` | `ci.yml` (once per commit — on a pull request, on the push to `main` that merges it, on a release tag, where `release.yml` calls it, and by hand — and once a day on `main` against the newest satz release, a failed daily run opening an issue: formatting, clippy, tests and a build of the app on Linux, macOS on Apple silicon and Windows; the verification harness and the third-party license texts against `Cargo.lock` on Linux), `release.yml` (the bundles of the three operating systems on a tag, built once the other two have passed on it) and `names-gate.yml` (the privacy gate over the tree and the commits, and the wording check over the tree: on a pull request, on the push to `main`, by hand, on a release tag, where `release.yml` calls it, and once a day on `main`, where `ci.yml`'s scheduled run calls it, so a failed daily check opens the same issue) |
| `.githooks/` | the hooks that run the gates locally: pre-commit runs the privacy gate and the wording check over what is staged, commit-msg the privacy gate over the message |

## Release

`cargo release patch|minor --execute --no-confirm`, run on `main`, bumps the workspace
version in `Cargo.toml`, commits it, tags it `vX.Y.Z` and pushes both; `release.toml`
is that configuration.

The tag runs `.github/workflows/release.yml`: it refuses a tag that is not the
workspace version, runs the checks of `ci.yml` and `names-gate.yml` on the tagged tree,
and only when they pass `dx bundle` on each runner and a GitHub release with the
bundles and a `.sha256` sidecar per file. The version in the file names is that same
workspace version. A manual run of the workflow builds the same bundles as workflow
artifacts.

| file | built on |
|---|---|
| `SatzStudio_<tag>_arm64.app.zip`, `SatzStudio_<version>_aarch64.dmg` | `macos-15` |
| `satz-studio_<version>_amd64.deb`, `satz-studio_<version>_x86_64.AppImage` | `ubuntu-24.04` |
| `SatzStudio_<version>_x64.msi` | `windows-2022` |

Every bundle carries `LICENSE`, `NOTICE`, `THIRD-PARTY-LICENSES.md` (the license text of every crate the app is built from), `LICENSE-Geist` (the typeface's), `LICENSE-dioxus-components` (the component library's) and `LICENSE-satz-tree-sitter` (the vendored grammar's): in `SatzStudio.app/Contents/Resources/`,
beside the executable in the MSI's install directory, and in `/usr/lib/SatzStudio/` from
the `.deb` and the AppImage.

The builds are not signed and not notarized. On macOS, Gatekeeper refuses the first
launch with "Apple could not verify “SatzStudio” is free of malware"; System Settings
→ Privacy & Security → "Open Anyway" lets it start, and so does
`xattr -d com.apple.quarantine SatzStudio.app` on the unzipped app. On Windows,
SmartScreen shows "Windows protected your PC"; "More info" → "Run anyway" installs.
The `.deb` and the `.AppImage` prompt nothing. The same bundle is built locally with
`dx bundle --package satz-studio --platform desktop --release` from the repository
root, under `target/dx/satz-studio/bundle/`; `docs/verification.md` is what is checked before a
tag.

The app does not replace itself with a newer release. Once per launch it reads the latest
satz-studio release on GitHub, and asks the satz in use, with `satz self-update
--check-only`, whether a newer satz is released — unless your satz config says
`self_update_frequency = "never"`. The window title shows the app's version and "update
available" for either. Settings is where either is acted on: it opens the new release's
page, where the bundle is installed as above, and runs `satz self-update`. It also says
what each look found, or why it failed, and looks again when asked.

## Contributing

[`CONTRIBUTING.md`](CONTRIBUTING.md) is the development setup, the checks CI runs and
what a pull request needs. [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md) applies to
everyone taking part. [`SECURITY.md`](SECURITY.md) is how to report a vulnerability —
privately, never in a public issue. [`CLAUDE.md`](CLAUDE.md) holds the working rules
for anyone changing this repository, person or agent.

## Privacy

This repository is public, history included. Nothing shaped like private data enters
it: no customer, company or person; no directory id, organization number, billing
account, tenant id, e-mail address or repository path that is not one of satz's
documented example values (`acme`, `example.com`, `C0example`, `123456789012`; the
table is `docs/examples.md` in the satz repository). `scripts/check-names.sh` is satz's
gate: it rejects those shapes in files and in commit messages, and CI runs it on every
pull request and on the push to `main` that merges it. Enable the hooks once per clone:

```sh
git config core.hooksPath .githooks
```

The app keeps no conversation and holds no sign-in, so nothing of that kind is in an
estate or anywhere else it writes.

## Planning

The repository carries no roadmap and no todo file. `README.md` and `docs/` say what the
app does; what is still to do is planned outside the repository.

## License

Apache License 2.0, see [`LICENSE`](LICENSE). [`NOTICE`](NOTICE) names the material
this repository bundles under other terms — the Geist typeface, the Dioxus component
library's components and theme, and the vendored tree-sitter grammar — ends with satz's own NOTICE verbatim, since satz-core is built
into the app, and travels with a redistribution.
[`THIRD-PARTY-LICENSES.md`](THIRD-PARTY-LICENSES.md) is the license text of every crate
the app is built from, generated from `Cargo.lock` by
`scripts/update-third-party-licenses.sh`. Every release bundle carries those three files
and the license texts of the font and the grammar.
