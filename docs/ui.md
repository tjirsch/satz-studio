# satz-studio UI

The window: what it is built of, how the parts talk, and which UI component of the Dioxus
component library each part is. The code is `crates/satz-studio/`; the library's
components are `src/components/`, the app's own parts `src/widgets/`, and the layout is
`assets/app.css`.

## 1. Structure

```
App (src/app.rs)            the stores, the app coroutine, the library's theme, the layout
│                           stylesheet, the typeface, the ⌘K listener on the window
└─ Shell (src/shell/)
   └─ EstateHost             one per open estate: owns the estate coroutine
      └─ Frame               the library's SidebarProvider
         ├─ AppSidebar       the primary destinations; Agent and Settings at the foot
         ├─ TopBar           the sidebar's fold, estate name and directory, reload, switch, close; the estate's status
         ├─ SatzBanner       satz missing, too old or not running; a notice while newer than the build
         ├─ Content          the view of `AppStore.nav`
         ├─ PathBar          Back, the next step's purpose and Next, while a step of the path shows
         ├─ DiagnosticsDrawer
         ├─ CommandPalette   over the window while `AppStore.palette_open`
         ├─ NoticeDialog     the first notice the estate holds, while `estate.notices_open`
         └─ ToastHost        what the stores report, as the library's toasts
```

`src/main.rs` opens the window (1280×840, at least 900×600) and initializes tracing from
`RUST_LOG`. `App` loads `Settings`; a settings file that does not parse, or that holds a
key the app does not read, is a full-screen refusal (`Fatal`) — never defaults. It shows
the file's path, each line it refuses with its number, its text and why
(`SettingsError::refused_lines`: every key the app does not take, and the line the parser
stopped at), and a link to the keys in the README (`SETTINGS_DOCS`), opened with the
system's browser and shown as text to be copied; it offers no action of its own.

### State

`src/state/mod.rs` holds one `#[derive(Store)]` root, `AppStore`, provided at the root
and read through the generated accessors (`app.nav()`, `app.estate().model()`),
so a log line re-renders the log and not the sidebar:

| field | what it is |
|---|---|
| `settings` | the `Settings` as saved; the Settings view edits a draft and saves it whole |
| `satz` | `SatzStatus`: `Unknown` while locating, `Located(SatzBinary)` — at the build's satz or newer, which runs; `satz_notice` reads a newer one for the banner —, `TooOld { path, found, required }`, `Missing(why)` (nothing found), `Unusable(why)` (found, and it does not run or prints no version). `binary()` answers for `Located` alone, which is what every way of opening an estate asks |
| `update` | the `UpdateStore`: the `satz self-update` run — `log`, `running`, `installs` (the run is not a `--check-only` one: while it runs no estate is opened, and none is started while an estate is open — `update_refused`), `command`, `outcome` — and `found`, what the last `--check-only` run found (the launch check or one asked for), kept for the session and cleared when an update installs; `not_checked` says why no check ran at launch |
| `studio_look` | the `StudioLookStore`: `looking`, and `outcome` — the latest satz-studio release compared with this build, or why the look failed — made once at launch and again when asked, kept for the session |
| `install` | the `InstallStore`: the run of satz's installer — `log`, `running`, `command`, `outcome`, reset when a run starts; the download and the SHA-256 check lead the log |
| `root`, `estates`, `discovering` | the folder the Start screen walks and every `config.toml` under it with the estates beside each |
| `open`, `opening` | the `OpenEstate` (its `Arc<EstateSession>`, main file, `runs_as`, deployment mode) and the estate a session is being opened on |
| `nav` | the `View` the window stands on |
| `focus` | the place in `nav` a link just led to (`Focus`: a question, a param, a pack, a preset), set by `go_to` and held until the view shows it; leaving that view drops it |
| `door` | the `Door` of the Start screen the pane below its door row belongs to: `Create`, `Import` or `Open` |
| `palette_open` | the commands palette is over the window |
| `palette_review` | the palette opens on its pack review rather than its first command: a message of the reviewed pack was chosen in the drawer |
| `toasts` | what waits to be shown as a toast (`VecDeque<Toast>`); `ToastHost` takes each and hands it to the library's toasts |
| `messages` | every error and warning the window reported that is not a message of the estate already, in full, newest last and at most 50 (`MESSAGES_KEPT`): `toast` adds one for each error and each warning (`kept_as`), `toast_message` adds none, their toast is only their count, and the Messages drawer lists them until "Clear the window's messages" or until an estate closes or opens (`try_close_estate`). `listed_messages` is the drawer's list — the estate's messages, the reviewed pack's, then these — and the top bar's count is its length |
| `drawer_open` | the Messages drawer |
| `create` | the `CreateStore`: the one `satz init` run behind the Create door — `log`, `running`, `command`, `outcome`, and `ready` (the estate the run made and the window did not open: another estate was open when the run ended, or opening it was refused or failed), reset when a run starts. What `init` derives from the sign-in is in these lines while the window shows them and in the estate satz wrote; it reaches no file of the app's own |
| `import` | the `ImportStore`: the one `satz import` run behind the Import door — `log` (the `satz init` that runs first on the two-step path included), `running`, `command` (one command line, or the two), `outcome`, `ready` (as the Create door's), and `report`, satz's own import report split out of the run's lines (`ImportReport`); what a live import prints of what it read as the person signed in stays in these lines and in the estate satz wrote |
| `estate` | the `EstateStore`: `model`, `cst` (the main file's document tree as read at the last reload — the views slice a value's source text and a line's text from it), `questions`, `interview` (what the last `satz_interview` call returned; `rename_to` is read from it), `diagnostics` (the messages the drawer lists), `command_log`, `running`, `writing` (the write in flight on the estate file, by the name of the call that makes it; with `running`, `packs_busy`, `reviewing` and `configuring` it is what keeps the estate from being closed — `close_refusal`), `last_command`, `outcome`, `loading`, `hcl` (the `HclState` of `hcl_dir`: whether `main.tf` is there and whether it has been initialized), `work_tree` (whether git holds the estate file's directory in a work tree — `None` until the first reload has asked), `export_formats` (the formats `satz questions --help` lists, read when the session opens, or why they could not be read), `last_export` (the format and the file of the last export, which "Export again" writes over), `review` (the pack the palette's pack review judged last — the bytes it judged and satz's report — or the pack and why its review failed; a reload leaves it, and the drawer shows its messages until it is closed), `reviewing` (the review or the placement that is running, in the words the refusal to close says it in; `None` when none is), `interfaces` (what the estate publishes, from `satz interfaces` at every reload, or satz's reason it could not say; `None` until the first reload), `contributions` (the entries the estate's packs add to its lists, `contributes_<list>`, read by satz-core's `estate_contributions` at every reload), `entry_change` (what satz said to the last entry write an entry table asked for: `Ok` once on disk, `Err` with satz's refusal; the table sets `None` as it asks), `notices` (the notices the window holds — what `satz_interview`, `satz_add_preset` and `satz_merge_presets` opened and the estate has not acknowledged), `notices_open` (the notice dialog is raised), `needed` (what a workload estate's resource types need from the organization's team, as `satz_update_prerequisites {report_only: true}` lists it, or why it could not; `None` until "Needed roles" asks and while it is read again), `pack_sources` (the estate's pack sources as `satz pack-source list` names them, or satz's reason; read when the Packs view first stands and after a source is added or removed), `source_change` (what satz said to the last `satz pack-source add` or `remove`: the source's name, or its refusal), `workload_packs` (the packs as `satz packs` listed them against `pack_source`, or satz's reason; `None` until a source is chosen), `local_packs` (the packs of `packs_dir` as `satz packs --local` listed them, read when Packs first stands and after every pack command), `pack_source` (the name of the pack source the list was read from, and the one a fetch reads), `pack_update` (what the last `satz update-pack` reported), `pack_publish` (what satz said to the last `satz publish-pack`: its report or its refusal), `packs_busy` (the pack command that is running — a list, a fetch, an update, a detach, a publish, a new pack, a pack source read or changed — in the words the refusal to close says it in, "a pack is being fetched"; `None` when none is), `configuring` (the client whose configuration `satz mcp-config --write` is writing, by its label; the one field the Agent view sets rather than the estate coroutine, taken back when the write ends or its view is left), `sign_in` (the `SignIn` of the Apply destination: `Checking`, `Known` with satz's `WhoamiReport`, or `Refused` with satz's words; `None` until Apply asks), `scan` (the last `satz scan` of the estate, or satz's refusal; `None` until Security's "Scan" asks), `scanning` (a scan is running) and `started` (the `Running` keys of the actions a control started and satz has not answered yet — marked by the click through `start`, cleared by the estate coroutine when the action ends, whatever its outcome; see "Running commands" below) — reset when an estate opens or closes |

`DiagnosticSelection(Signal<Option<Diagnostic>>)` is a second context: the drawer sets
it when a row is clicked, the estate views read it.

### Coroutines

Every side effect that touches an estate or the satz the app runs goes through one of
two coroutines; the stores are written from there and nothing blocks in an event handler.
The exceptions write no estate file: the Agent view runs `satz mcp-config` itself (below),
and the Start screen, the review card and Settings open the OS's file dialogs and folders
from the view.

- **The app coroutine** (`src/state/app_actions.rs`, `AppAction`) locates satz at
  startup (`SatzBinary::locate` with the Settings path), walks `last_root` if there is
  one, and then serves `LocateSatz`, `Discover(folder)` (the walk, the config parse and
  each estate's `deployment_mode` on a blocking thread; the folder becomes
  `Settings.last_root`), `OpenEstate { config, estate }` (`EstateSession::open`, at the
  window's own ceiling, `read,write`), `CloseEstate`, `CreateEstate { dir, options }`,
  `CancelCreate`, `ImportEstate { dir, options, init }`, `CancelImport`, `CancelUpdate`
  and `SaveSettings` (the file, then satz again; no client configuration is rewritten).
  At startup, after locating satz, it looks for releases once ([ADR
  0014](adr/0014-a-newer-satz-is-a-notice-and-the-app-looks-for-releases.md)): the latest
  satz-studio release into `studio_look`, and `satz self-update --check-only` on the satz
  in use into `update.found` — unless the operator's `~/.config/satz/satz.toml` says
  `self_update_frequency = "never"`, which puts the reason in `update.not_checked`. A look
  started at launch raises no toast when it fails; a run the operator asks for does.
  `UpdateSatz` refuses a second run while one is running. On Windows, where
  `satz self-update` checks but does not install, `UpdateSatz` without `check_only` runs
  satz's PowerShell installer instead (`install::update_by_installer`), verified as for
  an install and run with `SATZ_INSTALL_DIR` set to the folder of the satz in use, and
  calls the update done only if the satz then located is the release it installed. `DismissSatzNotice(version)`
  writes the version into `Settings.dismissed_satz`, which hides the banner's notice for
  that satz version and changes nothing else. `LookForStudioUpdate` reads the latest
  satz-studio release again from a task of its own, one look at a time. `InstallSatz` runs satz's installer
  (`state/install.rs` over `satz::install`) — `satz-installer.sh` under `sh`, or
  `satz-installer.ps1` under `powershell -File` on Windows — while the status is `Missing`
  and Settings name no satz path — the installer writes `~/.local/bin/satz`
  (`satz.exe` on Windows), which the search does not look at while a path is set —
  streams it into `install.log`, locates satz again, and calls the install done only if
  satz is then found; `CancelInstall` stops it.
  `OpenEstate` puts the window on `View::Overview` when the session opens and
  `CloseEstate` puts it back on `View::Start` — the window has nowhere to stand without
  an estate, so closing one IS switching estates.
  `CreateEstate` checks that the target is there, runs `satz init` in it through `SatzCli::run_in` —
  with the interface folders after `--from` and an optional `--name` when the form's
  "A workload, from interface folders" is chosen, which sends none of the organization's
  flags ([ADR 0029](adr/0029-presets-and-packs-are-two-destinations.md)) —
  from a task so the loop stays free for `CancelCreate`, streams the lines into
  `create.log`, and then reads what the run left with `init::created`: one estate is
  opened, none is the outcome saying `init` had no customer id to name a file after, and
  a non-zero exit carries satz's first `error:` line whole (`init::refusal`) rather than a
  status number.
  `ImportEstate` decides from the directory whether `satz init` runs first
  (`import::plan`), checks the source, runs the one or two commands from a task so the
  loop stays free for `CancelImport`, streams both into `import.log`, and opens the one
  estate the run wrote (`written_since`). `CancelUpdate` stops a running `UpdateSatz`.
- **The estate coroutine** (`src/state/estate_actions.rs`, `EstateAction`) is started by
  `EstateHost` with the session and lives as long as the estate is open. On start and on
  `Reload` it reads `hcl_dir` into `estate.hcl`, asks git whether the estate file's
  directory is in a work tree (`WorkTree::read`) into `estate.work_tree`, calls
  `satz_questions` and `satz_presets` over the session, `satz interfaces` through the CLI
  into `estate.interfaces` (no MCP tool serves it; a failure is satz's reason there and a
  message of source `interfaces` in the drawer),
  reads the main file, parses it, resolves the params, reads the estate's contributions
  (`EstateDir::contributions`, into `estate.contributions`) and loads the schema on a
  blocking thread, builds the `EstateModel`, and writes the model, the questions and the
  messages. A reload that built a model then runs `satz_transpile_check` and adds
  what the transpile found — a prerequisite the estate does not declare, a required
  argument the provider wants, raw HCL nobody has reviewed — as messages of source
  `check`. It is skipped when the front end already refused (the refusal has said why,
  and the check would say it twice) and when the reload follows a write, whose own check
  has just run and whose messages are carried in.
  `RunCommand(args)` runs `satz --config <dir> <args…>` in a tokio task and streams its
  lines, ANSI stripped, into `command_log` from a local task, so the loop stays free for
  `CancelCommand`. A `RunCommand`, a `RunNoticeCommand` or an `InitRepository` refused
  because a command is running leaves that command's cancel token in place, so
  `CancelCommand` still stops it. `OpenInTerminal(args)` writes the one-shot script
  (`EstateSession::external_command`) and opens it in the OS terminal. `Close` drops the
  session and puts the window on the Start screen as it stands; `Switch` does the same
  with the Open door showing.
  `CheckSignIn` is the Apply destination entered with no answer held, or its "Check
  again" pressed: `satz_whoami` over the session, online, in a task of its own, into
  `sign_in` — satz's report typed as `WhoamiReport`, or its refusal in its own words; a
  second one while one is checking is dropped.
  `PackSources(SourceOp)` is the pack sources of the Packs view: `List` reads
  `satz pack-source list` into `pack_sources`; `Add` and `Remove` run
  `satz pack-source add` and `remove` under the write lock, put what satz said into
  `source_change`, and read the list again. `Packs(PackOp)` is a pack command, one at a
  time (`packs_busy`): `ListLocal` (`satz packs --local`), `List(source)`
  (`satz packs --source <name>`), `Get` (`satz get-pack`, Fetch on a row), `Update`,
  `Detach` (`satz detach-pack <id>`, "Keep as own…" confirmed) and `Publish`; `Update`
  and `Publish` are below.
  `ReadNeeded` is the Overview's "Needed roles" pressed: `needed` is cleared and
  `satz_update_prerequisites {report_only: true}` read into it in a task of its own —
  the report typed as `PrerequisitesReport`, a report without `workload`,
  `needed_roles` and `needed_apis` a failure the dialog shows, never an empty list.
  `InitRepository` is the Overview's repository row pressed: `git init -b main`,
  `git add -A` and one commit naming the estate (`git::init_steps`), run in the estate
  directory one after the other through `git::run`, streamed into `command_log` like a
  command and cancelled like one, stopping at the first step git refuses with git's own
  last line as the outcome. It is refused before git runs when the estate directory has
  no `.gitignore` — `git add -A` would commit the Terraform state and the provider schema
  with the estate — and when the estate file is outside the estate directory; when git
  already holds the directory it runs nothing. The commit takes git's configured
  identity: the app sets none, so without one the refusal in the log is git's. The run
  ends by asking git again, so the row goes when the repository is there.

  The estate is written from this coroutine only, every write under
  `EstateSession::write_lock`, verified by `satz transpile --check` and followed by a
  reload:

  - `Answer { subject, value }` is satz's own writer: `Snapshot::take` of the main file,
    then `Snapshot::delegate` around `satz_interview {answers: {subject: value}}` (for a
    `oneof` the value is the chosen option's param name), with `McpChecker` on the real
    path. A refused tool call is satz's own sentence in a toast and in the drawer (the
    brace refusal included); when satz had changed the file before it refused, or a call
    that returned no result had, the bytes are put back and the sentence ends "satz
    refused and had changed `<file>`; the file is back as it was". A check that refuses
    restores the bytes, puts its messages in
    the drawer — they stay through the reload that follows — and an error toast counts
    it; a check that passes puts the messages it reported there instead, so a
    warning shows at its line beside the write that landed. `AcceptDefaults` is the
    same call with `accept_defaults: true`.
  - `CommitEdit(Edit)` is the app's writer: `EditSession::open`, `apply(&[edit])`,
    `Proposed::commit(&McpChecker)`. An edit the document layer refuses (`EditError`)
    is a toast and nothing was written; `Rollback::Check` is messages in the drawer and a toast as
    above; `Rollback::ChangedOnDisk` is the toast "changed on disk — reloaded". A commit
    that lands carries the check's own messages into the drawer, as an answer does.
  - `AddPack(AddPackArgs)` and `RemovePack(RemovePackArgs)` are satz's own pack logic
    under the same delegated-write discipline: `satz_add_preset` binds the pack's gate
    true (an option of a choice sets its siblings false) and uncomments its line, or
    writes it where the pack graph places it — the map's line as much as any other;
    `satz_remove_preset` binds the gate false and leaves the line. A switch satz refuses —
    a pack it needs is off, a pack that needs it is on, a line not gated on its gate —
    is satz's sentence in a toast and a message in the drawer, beside what the
    reload's check says of the file, and the file is compared with its record and put
    back as an answer's is. A switch that lands says what it switched and
    what it opened, and raises the notices it opened as an answer does. The app writes
    no pack line itself.
  - `Entry(EntryOp)` is an entry of a list with an `entries` statement, through satz's
    own writer under the same discipline: `Add(AddEntryArgs)` is `satz_add_entry`,
    `Set(SetEntryArgs)` `satz_set_entry`, `Remove(RemoveEntryArgs)` `satz_remove_entry`
    ([ADR 0040](adr/0040-a-value-is-edited-over-its-grammar-node-and-a-list-with-entries-through-satz.md)).
    What satz said goes into `entry_change` before the reload — `Ok` for a write that
    landed and passed its check, else satz's refusal as `NotLanded::message` renders it,
    or "not written — …" for a check that refused the file — and the entry table's dialog,
    which set it to `None` as it asked, closes on `Ok` and shows the refusal.
  - `WritePrerequisites` is the same delegated write over `satz_update_prerequisites
    {report_only: false}`: satz works out offline which roles the estate account
    lacks and which APIs a project its resources' calls are billed to does not enable
    — the infrastructure project, or the project a resource sits inside — and writes
    both into the estate, naming rather than writing an API for a project a pack
    declares; in a workload estate it writes APIs on its own projects alone, its roles
    being the organization's to grant. `delegated_write` is the one implementation the two share.
  - `RunNoticeCommand(args)` is the command a pack's notice names — `satz adopt
    <estate> --execute --import`, which puts the live ids into the estate file and binds
    the notice's param — as a delegated write whose call is the CLI: the lines stream into
    `command_log` while it runs, the main file is recorded before and checked after, a
    non-zero exit is satz's refusal with the bytes put back where satz had changed them,
    and `CancelCommand` kills the child. The outcome under the log says whether it landed
    and the check passed, and the toast is the last line satz printed.
  - `MergePresets` calls `satz_merge_presets`, which reconciles the estate's library
    with upstream. The log gets the report as sentences (`MergeReport::lines`): one per
    pack the merge changed or would change, satz's warnings, notes and prerequisites,
    the counts, and each notice it opened with the command that notice names. What the
    preset library no longer carries (`presets/dropped-files.txt`, satz's ADR 0103) is
    removed when the estate does not use it, forked and the estate repointed when it
    does, and a fork of it is kept as the estate's own file; a file in the presets
    folder that is not the library's, a fork or an adoption delta is a warning. A report
    with `attention` — what makes `satz merge-presets` exit non-zero — is a failed
    outcome, as a command that exits non-zero is, and each thing that needs a person
    (`MergeReport::needs_you`: a pack forked, adopted, deferred, refused or skipped, a
    dropped pack the estate uses forked, a warning, prerequisites still missing) is an
    error toast of its own; without `attention`, each warning (`MergeReport::warnings`)
    is a warning toast. A refusal is satz's own text; a report the app cannot type is a
    failed outcome and a toast.
  - `ReviewPack { pack, against }` runs `satz --config <estate dir> review-preset <pack>
    --format json`, with `--against <main file>` when `against` is set, on a task of its
    own so the loop stays free (`review::review`, [ADR
    0019](adr/0019-the-pack-review-runs-the-cli-and-places-a-private-pack-as-a-local-fork.md)).
    The result replaces the last review in `estate.review`; the toast is satz's verdict
    with the errors of a pack that does not clear the bar or the warnings of one that
    does (`review_verdict`), and the drawer opens when a message is more than an info. A
    review that failed keeps the pack and satz's reason. A second review while one runs
    is refused with a toast.
  - `PlacePrivate` places the reviewed bytes in `presets_dir` as `<stem>.local.satz`
    under the write lock (`review::place_private`), the estate checked by
    `satz_transpile_check` with the file there. Placed, the toast names the file and
    the placed file is reviewed where it now stands; already there with these bytes,
    the toast says nothing was written; a file of that name holding other text, a pack
    edited since its review, or a missing library is refused with a toast; a check that
    refuses removes the file again, and its messages join the drawer.
  - `CloseReview` drops the review, and its messages leave the drawer.
  - `Packs(PackOp::Publish { id, source, force })` runs `satz publish-pack <id> --source
    <source> --estate <the open estate> [--force]` under the write lock
    (`workload::publish`); the report is a toast (`published_text`) and, like the
    refusal in satz's words, is kept in `pack_publish` for the dialog; then the list is
    read again from the listed source, the published one when none was listed.
  - `NewPack(id)` writes a new pack of the repository's own under the write lock
    (`workload::create_pack`: `packs_dir/<id>.satz`, `pack <id with _> version "0.1"`
    and an empty `params` block, formatted by `satz fmt`, refused when the file is
    there), then opens the file with `edit_file` — the Editor setting's command, or the
    system's text editor when it is empty ([ADR
    0033](adr/0033-a-pack-opens-in-the-editor-setting-or-the-systems-text-editor.md)).
    It writes no `use` line ([ADR
    0038](adr/0038-the-app-writes-no-use-line-and-shows-the-one-satz-names.md)): the new
    pack's row shows the line satz names for it, like any pack the estate does not use.
  - `Packs(PackOp::Update { which, from, take_upstream })` runs `satz update-pack`, with
    `--source <from>` when the Manage dialog asks it for one source's packs; that source
    is listed after it.

An error from either — a refusal, a missing binary — is counted in an error toast and
listed in full in the drawer, and where it concerns the estate it is also a message there
or an outcome under the log.

### Views

The window is ordered by the job. With an estate open the
sidebar reads **Overview, Presets, Packs, Decisions, Estate, Apply, Security, Documents**, then Agent and
Settings at its foot; with none open it carries Settings alone and the window stands on
the Start screen. Presets and Packs stand before Decisions because a pack is what DECLARES a
question: a pack switched on opens the questions it asks, so the questions
Decisions lists are what the two have just let in. An estate created here
lands on Decisions rather than Overview — a skeleton has nothing else yet — and every
other door lands on Overview; the sidebar's order is the same for all of them. An estate is
an organization's estate or a workload estate, as satz's presets report names it
(`works_in`: `organization` or `workload`) ([ADR 0032](adr/0032-an-estate-is-an-organizations-or-a-workload-estate-and-a-pack-shows-its-declarations.md)).
Presets is the destination of an estate that holds the preset library; Packs is every
estate's ([ADR 0029](adr/0029-presets-and-packs-are-two-destinations.md)). A workload estate has no
Presets destination. The whole sidebar is the path through an estate — Estate between the questions and Apply, for a value no question asks for — and while one of its views shows, the path bar stands at the window's foot (`PathBar` in `src/views/path.rs`, `.path-bar`; the anatomy is under Shell) ([ADR 0028](adr/0028-apply-is-one-destination-and-starts-with-who-is-signed-in.md), [ADR 0037](adr/0037-estate-is-a-step-of-the-path-before-apply.md)). The kind is a row of the
Overview's identity card, "Kind", one badge — "Organization's estate"
(`Building2`) or "Workload estate" (`Package`) — and no sentence, with the
interface folders a workload estate reads under "Delegated by". Estate has three tabs for every
estate. Apply offers a workload estate its own steps — `transpile --check`,
`update-prerequisites`, `transpile`, `hcl-init`, `plan`, `apply` — and names the bootstrap
and the state's move as the organization's;
Documents offers the compliance commands where the preset library's catalogs are.

**Decisions and Presets/Estate are not duplicates, and this is the rule that says so:**
Decisions is the WORKLIST — what the estate has not decided yet, one question at a time,
with what each costs to change later. Presets and Estate are the STATE — which packs the
file runs, which params it binds, which resources it declares. A param that answers a
question is editable in both: the question is where the choice is explained,
the file is where it lives. It is the same rule as "one fact, one place" — a param that
is a pack's gate in satz's pack graph shows in Presets and not in Estate, because there it
is a pack switch and not a value.

| view | file | what it does |
|---|---|---|
| Start | `src/views/estates.rs` | the way in: a row of three door cards (`state::Door`) over the pane the chosen door opens. **Open** is the folder (typed, or picked with the OS dialog) walked six levels deep, with "Rescan" (secondary) walking it again, one card per `config.toml` with its estates — an icon button "Show in the file manager" in the card's head opening its folder —, each estate with its deployment mode and an Open button; the open estate is marked and can be closed. It is where the window stands with no estate open, and where closing one returns it |
| Create | `src/views/create.rs` | the **Create** door: the folder the new estate goes in, picked or typed, refused while it is not there or its `config.toml` does not parse; a folder that already holds an estate's files (`init::existing`: `config.toml`, `.gitignore`, the estate files of its `yaml_dir`, an earlier copy of an interface folder under `interfaces/incoming/`) gets one warning line under the field — "This folder already holds an estate's files: …", and what satz does with each kind — and a `Switch` "Rewrite the estate file", off by default and not drawn over a folder that holds none, which adds `--force` to the run; Create stays enabled either way; what the estate is for as a toggle group, "An organization" or "A workload, from interface folders"; for a workload estate, the interface folders a delegation was given (`--from`) and an optional name (`--name`); for an organization's estate, "What satz cannot derive" (customer shortname, default region), the Terraform tool as a toggle group, the Google provider set as a switch, extra providers as a tag list, and, under "From your sign-in, unless you state them", the customer id and the billing account as overrides, empty by default and each saying which live call answers it when it is left blank — the workload folder is no field: the interview asks `workload_folder_name` under Decisions; the command line as it will run; Create and Cancel; and the run log with stdout and stderr distinguished, a line saying what satz derives is printed there and kept nowhere else, and the outcome, which says what became of the estate (`arrival_outcome`): a badge "created <estate>" for the estate that opened; "created <estate> — it is ready to open; <open estate> stays open" when another estate was open as the run ended, which a finished run never replaces (`arrival`); and wrapped under the log's head, in the error color, satz's whole first `error:` line when the run refused (`init::refusal`) or "created <estate>, and it was not opened: <reason>" when the estate was made and did not open. For an estate that was made and not opened the log card carries "Open <estate>" (`LogIn`), which opens it (`CreateStore::ready`) |
| Import | `src/views/import.rs` | the **Import** door: the folder the import runs in, picked or typed, with a line saying which of the two things will happen — `satz import` alone, or `satz init` first because the folder holds no `config.toml`; the source as a toggle group over the three shapes (state document, live scope, Terraform HCL) with the source field and its picker below, each shape saying in its supporting line what it reads — the state one that it is `tofu show -json` output and not a raw `.tfstate`; then the flags of that shape alone (only/exclude/all, the collision rule, the customer shortname, the output file and `--verbose` for state and live, and the organization for the state and HCL shapes — `--organization`, which satz needs to write an estate from a state or a configuration that names no organization, and from every wrap-all import; wrap-all for HCL); the Terraform tool and the provider-schema switch when the init half runs; the command line, or both of them, as they will run; Import and Cancel; and, beside the log, satz's report split into what it wrote, what it skipped, the params it could not derive and its warnings — the attributes an apply would reset and the asset types Cloud Asset Inventory does not serve among them — with "Check it transpiles" running the palette's `transpile --check` on the estate that opened (`EstateAction::RunCommand`, into the shared log) and opening Apply The outcome badge says what became of the estate as the Create door's does — "imported <estate>", "imported <estate> — it is ready to open; <open estate> stays open", or "imported <estate>, and it was not opened: <reason>" in the destructive variant — and for an estate that was written and not opened the log card carries "Open <estate>" (`ImportStore::ready`). |
| Overview | `src/views/overview.rs` | the identity card first — which estate this is, by its own answers: `identity()` opens with Short name, Customer, Customer ID and Organization ID (`customer_shortname`, `customer_longname`, `customer_id`, `customer_organization_id`) read from the model's `params` — the file's own `params { }` block, whether or not the estate uses the `estate_core` pack — each reading its value, "not set" where the file does not set it (never a pack's default), "empty" where it is `""` — an empty value, which is one — "no value — must be provided" where the file declares it `none` (satz's ADR 0106; `satz init` writes `none` for what it could not derive), and "not read yet" until the model is built; then the other rows the `estate_core` pack declares, out of the questions report, in a written order (Domain, then the infrastructure, the estate account and its estate account user group, the engine and the region), a core subject the order does not name under a label made from its own name, an unanswered one saying so rather than showing the pack's default, and `deployment_mode` left to the State row below it — the four subjects above are never a question row, so each shows once; then the Kind row, one badge, "Organization's estate" (`Building2`) or "Workload estate" (`Package`), from `works_in` of satz's presets report and no sentence, or "not known until the estate file is read" (`KIND_UNKNOWN`) while there is no model — the file is not read yet, or does not parse — and then the estate is taken for neither kind (`mode_of`, `presets_of`): no bootstrap row, no repository row, neither prerequisites row, no Presets destination; for a workload estate the Delegated by row, one line per interface folder it uses, from `delegated_by` of satz's presets report (`delegated_by_lines`): the folder's name in monospace, the organization's estate that wrote it, the estate account with who may act as it and where its calls are billed when the folder carries one, and "exports" with the first five names (`EXPORTS_SHOWN`), then "and N more" (text `Button`) opening a `Dialog` titled with the folder that lists every export ([ADR 0032](adr/0032-an-estate-is-an-organizations-or-a-workload-estate-and-a-pack-shows-its-declarations.md)); for a workload estate the Prerequisites row, "Roles are the organization's to grant" and "Needed roles" (text `Button`), which sends `EstateAction::ReadNeeded` — `satz_update_prerequisites {report_only: true}`, offline — and opens a `Dialog` titled "Needed roles": a `Progress` while it reads, satz's refusal in the error color, or the estate account the roles are for, the roles under one heading per place they are granted (`needed_by_scope`: on the project, on the folder, at the organization, on the billing account, in the Google Workspace admin console), each alternative in monospace with the resource types that need it, then "APIs on the delegation's infrastructure project", each API with its project and the types that need it; "Copy" (secondary) puts `needed_text()` on the clipboard — the account, then one line per role and per API with where it is granted or enabled and what needs it — and "Close" (ghost) lowers it. A workload estate's roles are not checked by satz (its ADR 0101), so the list is information for the organization's team and never an item of "Still to do"; then the Runs as row, `runs_as_row()` over what `satz_open` reported, telling apart the cases `satz whoami` does — the estate account impersonated by the signed-in identity in cloud mode, the signed-in identity itself in local mode with the `satz migrate --mode cloud` that switches it, and the signed-in identity in cloud mode because the estate declares no estate account; then the file, directory, state, schema and HCL rows, and a badge counting the rows without a value — not answered, not set or `none`. Below it "Still to do": what the estate owes, derived on every render by `owed()` over `Facts` — the estate not in a git repository (so `satz merge-presets` refuses and no preset update can land; git's own words, and "Create the repository" running `InitRepository`) or git not installed (said, with nothing to press), the bootstrap unconfirmed ("Check the bootstrap"), questions unanswered, the estate map off or absent, the pack graph's messages about the packs the estate uses (the first one's sentence, and Presets as the destination), the pack lines with no gate that no message covers — a `use` line without its `when <gate>` switches the pack on whatever the estate answers — no provider schema, packs whose notice is open — counted from the transpile's own `notice` messages, with "Show the notices" where this session opened them and nothing to press where it did not, the drawer carrying each with its command and its param — prerequisites the transpile found undeclared ("An API is not declared" for a workload estate, whose roles satz does not check), raw HCL without a `trust` reason, an HCL directory that has not been transpiled or not been initialized — each row with what to do about it: a destination, a command run here, or a terminal hand-off. That card is not drawn when the list is empty — the top bar's status button says that nothing is owed; below it, once something has run, the shared command log follows. |
| Decisions | `src/views/interview.rs` | the questions report one question at a time, unanswered first with a "Show answered" switch: the pack's name when the pack changes, in the theme's focus blue and monospace, as the trigger of the library's `Collapsible`: a `Ghost` `Button` holding the name and a chevron that points down while the description is closed and up while it is open, with `aria-expanded` and a `title` saying what it does; it opens the pack's description beneath it, and every new card starts with it closed (`.interview__pack`, `.interview__pack-name` in `assets/app.css`, where the name, the app's own text inside the button, keeps the blue; the trigger's box, `.interview__pack-toggle`, starts the button's inline padding early, so the name and the description under it stand on the edge the card's text has) — for a named use (`use "…" named <name>`, satz's ADR 0109) the heading `web — packs/vm.satz`, as satz's interview heads a use's questions, each card of the use then named by the pack's own name of its param (`param`, `QuestionRow::label`) and answered by the dotted subject, `web.vm_zone`, which the hint under the field names (`QuestionRow::group`) — the prompt in bold at the size of the card's other text (`.interview__prompt`), the `why`, the marks (`src/widgets/marks.rs`, below): the reversal mark "edit", "state surgery" or "recreate" (`History`, outline), the blast mark "blast: none", "blast: low" or "blast: high" (`Sparkles`, destructive when high) and, for a recreate or a high blast, "one-way" (`DoorOpen`, destructive) — each badge of the card, the state badge included, with a tooltip that says what it means in a whole sentence (`state_tip` in `src/views/interview.rs`; `reversal_tip`, `blast_tip` and `ONE_WAY_TIP` in `src/widgets/marks.rs`, in satz's words for `reversal` and `blast`: an edit is one line, one apply; state surgery is a rename plus `state mv`; a recreate destroys and recreates resources; blast is what the change costs the running organization) — the recommendation when it differs from the offer, the field in the shape `answer_kind` reads off the report — the `shape` the pack declares the param with, else the offered value's, which is the order satz's `parse_answer` reads an answer in, else text, so a param a pack declares `[]` is a list whatever it offers — as a switch, a number field, a tag list or a text field that refuses a brace with satz's sentence; a tag list takes several values typed at once with commas. A question whose param is declared as a map shows no field and says the value is written into the estate's params by hand; an answered question whose value the estate file writes as something only the file can express — a named read (`${{interface.rag-store.project_id}}`), a reference to a param, a string that interpolates — shows no field either (`InFile`, `in_file` in `src/views/interview.rs`, which read the value from the estate file, since the questions report carries it decoded or resolved): "Answered in the estate file: a named read: `project_id` from the interface folder `rag-store`.", the param's line as the file writes it in a monospace block, and a ghost button "Edit in Params" (`Code`) that opens Estate → Params scrolled to the param's row, where its Satz source is edited; its state badge and its row in the list say the value as the file writes it, and its button reads Next; a param every pack declares `none` (satz's ADR 0106) offers nothing, is blocking and takes the shape of the default another file gives, else the one satz reads from where the param is read — the provider schema's type of the attribute, a list where an `each` reads it, a bool in a `when`, text inside a string (satz's ADR 0108) — else the question's `recommend`, else text; a `oneof` as one `Button` per option — `Secondary` for the chosen one, `Outline` for the others, each saying `aria-pressed` — with the chosen option's `why`, starting on the option the estate binds, else the pack's default; a `oneof` that is not `required` has a **None** button after its options, which answers `none` — every option bound `false` — and which the card starts on when the estate binds no option of an answered choice or satz offers `none`. A question whose `empty` says what `""` means takes an empty field as its answer: Accept is enabled on it, and the field's supporting line, the card's state badge and the list say the meaning beside `""`. The card has one primary button, and it reads **Accept** (`Check`) or **Next** (`ArrowRight`) (`primary` in `src/views/interview.rs`): on a question not answered it reads Accept whether or not the value was changed — accepting the offered default writes it — and is disabled while the field has a problem, while it is empty on a question that offers nothing, while no option is chosen, and while a write is in flight; on an answered question, or one not asked, it reads Next while the field holds the written value, or the options the bound one, and Accept as soon as the value differs — putting the value back returns it to Next. Accept writes the card's value (one `Answer` action) and moves to the next question; Next moves and writes nothing. Changing the field or picking an option writes nothing: a keystroke, a switch flip and a badge added to or removed from a list only change what the card holds, and the field losing focus writes nothing either (`ON_BLUR` and `ON_CHANGE` in `src/views/interview.rs`, over `commit_on_blur` and `commit_on_change` of `TypedField`) — Params and Resources keep saving on blur, on a flip and on a list change, where that saves a value into the file being edited. Enter in a text or number field is the keyboard form of the primary button: it does what the button reads, and nothing while the button is disabled. Beside the primary button, the ghost button **Skip** on a question not answered, which moves on without writing; an answered question has no Skip. A question with no field has no primary button: its ghost button reads Skip, or Next where the question is answered or not asked. **Back**, a ghost button, returns to the question last left, switching "Show answered" on when that question is answered. A link to a question — "Asked in Decisions" on an Estate → Params row, the "asked" mark of a param in a Packs row's params — opens Decisions with that question on the card (`Walk::go_to`, `Focus::Question`), switching "Show answered" on when it is answered, leaving the question the card was on for Back, and scrolling the list to its row. The card follows its question by subject: Accept moves the walk over the report as it stands before the write, so the reload that takes the answered question out of the unanswered block leaves the card on the question after it — not one further, not back at the top — and a question that leaves the walk hands its place to the one that took it. A reload that changes the value a card starts on starts that card afresh (`card_key`). Accepting the last open question empties the walk, and Back returns to it. Back, Skip and the primary button stand in an action bar below the question, outside its scroll: the pack header and the card scroll above it, the bar stays in view and at the same place on every question — Back at the leading end, Skip and the primary button at the trailing end, on the theme's surface (`.interview__actions`, `.interview__scroll` in `assets/app.css`), spanning the question's column; "Accept n defaults"; the list beside the card always, never only with the switch on — the switch decides what is IN it, unanswered alone or every question — each row its prompt, subject and answer, an option of a listbox (`ActionRow`, `RowRole::Option`) that Tab reaches, a click, Enter or Space putting that question on the card, and the one on the card selected — tinted with the theme's focus blue and outlined in it, in light and dark (`[data-slot="item"][data-selected="true"]` in `assets/app.css`; the library's `Item` has no selected variant), and, where the filter leaves nothing, the row that says so ("No unanswered question…"). The view fills the content area and does not scroll: the walk scrolls and the list scrolls, each to its own height, so a long list never moves the question; the walk takes two thirds of the width and the list one at every window width, and the question's text flows across the whole of its card — in a window under 1100px the two stack, the view scrolls as a whole again, and the action bar sticks to the bottom of the window while its question is in view. The progress bar carries the count and the completion in one line — "n of m answered · n open · n need a value · n one-way doors" while a question is open, "n of m answered · nothing open — bootstrap and apply will not refuse this estate for an open question" once none is: the bar is the one counter — no separate card says every applicable question is answered, and the question card carries no second count. Then the `rename_to` card when the last `satz_interview` returned one. |
| Presets | `src/views/map.rs` | the destination of an estate that holds the preset library ([ADR 0029](adr/0029-presets-and-packs-are-two-destinations.md)): satz's pack report (`EstateModel::packs`, from `satz_presets`) and nothing the app derives. The map first: a badge with its line and "Run merge-presets" beside it while it is switched on, else a card saying its line is commented out (with the line) or absent, with "Switch the map on" (`AddPack`). When the presets carry no pack graph, satz's `note` is a card of its own. Then every pack whose line the file carries, in the file's order under the phase its line stands under (the phase comment's first line, from `EstateModel::phases`; a line without one joins the section open at that point, and a line above which no phase comment stands is under "No phase", `NO_PHASE_HEADER`), then every pack the file has no line for under "Not in this file", then the `use` lines the graph does not know under "Not in the pack graph", each a card with its path and line and no switch — a named use (satz's ADR 0109) with an outline badge "named <name>" (`Tag`) and a line saying its params are bound as `<name>.<param>`. A pack's card: its path and a badge with its line state — active, ungated, commented out, absent, forked or misplaced, with the line number, a filled circle when the pack is switched on, and destructive for ungated and misplaced — the question that asks its gate, where the questions report has one, the gate as satz reports it (`use_budget = true (answered true)`, or the default), the fork the line names, a line gated on another param, and a switch bound to whether it is switched on: on is `AddPack`, off is `RemovePack`. The core pack and a pack whose line is written by hand carry no switch and say why. Below, what it needs, each with whether it is met — every requirement that is not, and the met ones the tree does not already draw — with "Switch on" (`AddPack` of that pack) on one that one pack meets; what needs it; what it excludes; its notices with the command and the param that acknowledges it; and the transpile's findings about it, each with the command satz names for it. A card whose line is ungated or misplaced and that carries no finding says what that state means and the edit that answers it (`line_note`): an ungated line names its gate, the `when <gate>` to write on it and the comment that takes the pack off; a misplaced one says the line stands outside the block the pack graph places the pack in. satz reports `ungated-pack` only while the file declaring the gate is switched on, so with the map off that sentence is the only word about a line no answer switches off — and where satz does speak, its finding stands there instead. A finding about no pack the report has a row for stands above the sections. The requirements make a tree of the same cards (`sections(report, phases)`, a pure function): a pack hangs below the pack that alone meets its first requirement (`parent_of` — a requirement several packs can meet, the billing permissions' choice of a security-group model, hangs a card nowhere, and neither the map nor the core pack is a parent); a card nothing hangs from and that hangs from nothing stays a cell of its section's grid; a card others hang from is a block across the whole grid row — a `ConnectorTree` with the card at the top and the packs that need it below, in section order, recursing (the audit-log archive → the central alerts → the findings mail is three levels). A child hangs under its parent wherever its own line stands, and leaves its phase: a section left with nothing is not shown, and a child whose phase is not its parent's carries that phase's first line as a caption above its card. A connector is solid for a gate or a `requires` requirement and dashed for a data one — the child reads params the parent declares — whose caption names them ("reads `…`"); where the child is switched on while its requirement is not met, the connector and the trunk leading to it are in the error color and the caption reads "switched on while `<pack>` is off". The title carries a help button at its top-right corner whose dialog holds what a switch and merge-presets do; the lead under the map is two lines. A pack card's question `why` is behind a help button at the card's top-right corner. A link to a preset from an Estate → Params heading scrolls its card into the middle of the view (`Focus::Preset`); a preset card has no description to open. The pack review is not here: it is an entry of the commands palette ([ADR 0031](adr/0031-the-pack-review-is-in-the-palette-and-a-new-pack-opens-in-the-systems-editor.md)) |
| Packs | `src/views/packs.rs`, `src/views/workload_packs.rs`, `src/views/pack_sources.rs`, `src/views/publish_pack.rs` | every estate's workload packs ([ADR 0029](adr/0029-presets-and-packs-are-two-destinations.md), [ADR 0030](adr/0030-pack-sources-are-satzs-and-the-window-adds-them-through-satz.md), [ADR 0031](adr/0031-the-pack-review-is-in-the-palette-and-a-new-pack-opens-in-the-systems-editor.md), [ADR 0032](adr/0032-an-estate-is-an-organizations-or-a-workload-estate-and-a-pack-shows-its-declarations.md)): a two-line lead that says what a pack is — a template to take and adapt —, then up to three cards, each with a help button (`HelpButton`) at its top-right corner whose `Dialog` holds the rest of what the card means. **Pack sources** is one line, `sources_summary` of `satz pack-source list` read when the view first stands ("1 pack source: satz", "3 pack sources: satz, team, …") and the source listed, with "Manage" (text `Button`) opening a `Dialog`: an `ItemGroup` with one two-line `Item` per source — a leading cloud or folder icon, its name as headline and where it is as supporting text, the built-in `satz` first and marked built in —; choosing one runs `satz packs --source <name> --estate <the open estate>` — a GitHub source is a network read, never made unasked — and closes the dialog; each row's trailing icon buttons update the packs fetched from it (`update-pack --all --source <name>`) and, for a configured source, remove it after the confirming `Dialog` (`satz pack-source remove`); "Add a source…" turns the dialog into the form — a `Field` for the name, a two-item `ToggleGroup` "GitHub repository" / "Folder", then the repository, "Branch or tag" and "Folder of the repository" text fields, or "Choose a folder…" with the OS dialog and the chosen path — whose Add runs `satz pack-source add` and returns to the list on satz's write; a refusal stands in the dialog in an error block as satz says it. **In this estate** lists the packs of `packs_dir`: first every one the estate's active `use` lines read (`EstateDir::pack_of_use` over the document tree), in their order, then the other files a listing names (`here_rows`). A pack the estate uses under names (`use "…" named <name>`, satz's ADR 0109) is one row carrying an outline badge "named <name>" (`Tag`) per named use, in the order of its lines, whose tooltip says its params are bound as `<name>.<param>` and what it creates is addressed `<name>__<label>`. When the view first stands, and after every pack command — a list, a fetch, an update, Keep as own, a publish, New pack — `satz packs --local --estate <the open estate>` lists the packs here (`PackOp::ListLocal`, `workload::list_local`): no pack source is read, so nothing goes over the network, and every row has its state, its origin, its badges and its params at once; a listed source's row wins for every pack its report names, the local one stays for the rest. Its head carries "Update all" — the card's one secondary button — while a pack has an update available, "New pack…" (ghost), a `Dialog` with a `Field` for the name, checked by `new_pack_id` with the problem as the field's supporting text, whose Create sends `NewPack`, and "Reload" (`RefreshCw`, icon button), which reads the estate again (`EstateAction::Reload`) and the packs — the listed source's list where one is listed (`PackOp::List`), the local one otherwise (`PackOp::ListLocal`), the local one after either — the way a pack written in an external editor after New pack or Edit is seen, since the window cannot tell when the editor is done with it; it is a button and not the window's focus because a focus would run `satz packs`, a network read for a GitHub source, on every return to the window. **Available** lists what the listed source holds beyond them. Each of the two lists is one grid whose column tracks all its rows share (`PackList`; `.wpacks__list` in `assets/app.css`, each row a `subgrid`, `.wpacks__row`), so a column starts at the same place in every row and is as wide as its widest cell, no width written down: the name with its chevron and its change dot (`.wpacks__name`) | the version and the row's marks (`.wpacks__facts`) | the Interfaces toggle | the Params toggle | the origin, which takes the width left over (`.wpacks__origin`) | the actions, at the right edge (`.wpacks__row-actions`). A row without one of the toggles, or without an origin, leaves that cell empty and the columns after it stay in line. The name's column grows to 24rem and gives way first when the list is narrow: a name longer than its column is cut with an ellipsis and whole in its `title`. What stands under a row's line — the description, the open panel, the line to write, an edited pack's difference — spans all the columns and gives the columns none of its own width (`contain: inline-size`), so a long description wraps under the row instead of widening the shared columns and squeezing the name's column to nothing. The list's width decides its form (a container query on the box around it, `.wpacks__list-box`): under 52rem the origin stands on a line of its own under the version, in every row; under 42rem there are no columns and a row is a wrapping line, its actions at the right edge of the line they land on. The order in the document, and so the keyboard's, is the same in all three. A row is one line: the id, in the theme's focus blue and monospace — for a pack whose description the questions report carries (`pack_description` of a question the pack asks, matched to the row by the path its `use` line reads, `pack_descriptions` in `src/views/workload_packs.rs`; `satz packs` reports none, so a pack the estate does not use, or one that asks nothing, has a plain id), the trigger of a `Collapsible` of its own: a `Ghost` `Button` with the id and a chevron, down while closed and up while open, with `aria-expanded`, closed when the row first stands, opening the description on a line of its own under the row's head (`.wpacks__about`, `.wpacks__description` in `assets/app.css`); the trigger's box starts the button's inline padding early (`.wpacks__toggle--name`), so every id, with a description or without, and the opened description start at the row's left edge; a link to the pack from an Estate → Params heading scrolls its row into the middle of the view and opens the description (`Focus::Pack`) —, the change dot beside the id of a pack that changed (`ChangeDot`, [ADR 0041](adr/0041-a-pack-that-changed-carries-a-dot-on-its-name.md): a small filled circle in the error color whose tooltip and `aria-label` say which change it is and what it means — "Update available: …", "Edited here: …", "Gone from source: …" (`change`); a pack that is current, the repository's own, unchanged since it was fetched or not compared with the listed source carries no mark), the version (the source's beside it where it differs), the "unmet read" mark (`UnmetBadge`: `TriangleAlert`, destructive) where a read of the pack is neither given by an interface folder of the estate nor set by the estate (`WorkloadPackRow::has_unmet_read`), with a tooltip naming each value not given, the param it would fill, and the two ways to give it — the param set in the estate's params, or an interface folder that exports the value (`unmet_tip`), "Interfaces (2 ↓ / 8 ↑)" on every row satz listed — fetched or only available — the disclosure of what flows through the pack, seen from the pack: the trigger of the library's `Collapsible`, rendered as a small ghost `Button` as wide as what it holds (`.wpacks__toggle`) reading "Interfaces", then in parentheses the count of the distinct values the pack reads (`folder.value` or `value`) with a down arrow and the count of its exports with an up arrow (`flow_counts`), and a trailing chevron. It opens the panel under the row, across the row's width (`PackFlow`, `.wpacks__panel`): a block on the theme's surface holding two tables with aligned columns (`.wpacks__table`, a plain HTML `table`: the library offers no table), each under a heading with its arrow. **Incoming** (`incoming`) has the columns Value read — the value in monospace (`folder.value` or `value`) with the description of the export that gives it —, From — the interface folder that meets the read (`FolderInput`, the folder in monospace, "written by <estate>" from the report's `interface_folders`; a read several folders meet stands under the first of `met_by`), "set by the estate" (`SlidersHorizontal`) for a read whose param the estate sets, or "not given" with satz's reason, in the error color —, Feeds — each param the read fills, in monospace, with its question's prompt and `why` — and Marks — the "unmet read" mark on a value not given, satz's reason its tooltip; its rows go by folder in the order the pack first reads from each, then set by the estate, then not given, and a value read for several params is one row. **Outgoing** (`export_groups`) has the columns Export (monospace), Interface ("core" first, then each interface in monospace, in the order the pack names them) and Description. A side with nothing says "nothing". beside it "Params (n)" on every row satz listed that declares a param or a list param — n counts both (`param_count`), so a pack with a list param alone does not read "Params (0)" — the same small ghost `Button` with a chevron, opening in the same place under the row (`PackParams`, `.wpacks__panel`): a table with the columns Param (monospace), Default (monospace, or "none — must be provided") and Marks — the "asked" mark (`AskedBadge`: `MessageCircleQuestionMark`, outline, the question's prompt and `why` its tooltip) where a question asks for the param — then under "List params" a table with the columns List param, Key, Fields and Defaults (`a = 1, b = "x"`, or "none"), as the `entries` declaration states them; the estate's own values are not shown there. For a pack the estate uses, each param's name is a `Link` button that opens Estate → Params scrolled to the param's row — through the first use that binds it: the flat name for a flat use, `<name>.<param>` for a named use — and its "asked" badge stands in a `Link` button that opens the question's card in Decisions (`param_links`, `ParamLink`); a param the estate does not bind, and every param of a pack it does not use, is plain text, and its badge is not a link. The two toggles share the row's one `Collapsible` and its one open panel (`Panel`, `PanelToggle`): opening one closes the other, a second press closes the row, and each says its own `aria-expanded`. The two toggles and the origin stand side by side on the row's line, each in its column; where it comes from ("Own pack", or the source with the short commit of a GitHub source), and its actions — Fetch and Update as text buttons, Show the difference, Take the source's file…, Keep as own… (the last two behind the confirming `Dialog`), Store in a pack source… (`FolderUp`, on an "Own pack" row alone) and Edit as icon buttons; Edit opens the file in the Editor setting's command, or the system's text editor when it is empty — `open -t` on macOS, `xdg-open` on Linux, `notepad` on Windows — with `..` resolved out of its path and without waiting for the editor (`edit_file`, `satz_studio_core::editor`, [ADR 0033](adr/0033-a-pack-opens-in-the-editor-setting-or-the-systems-text-editor.md)); a command that does not start or exits with a failure is the toast "<file> did not open with <command>: <error>. Set an editor in Settings → Editor." Store in a pack source… opens a `Dialog` (`PublishDialog`): a supporting line saying what `satz publish-pack` does, then a `Radio` per folder source of `satz pack-source list` (`folder_sources`: name and folder; a GitHub source and the built-in `satz` are not offered), the first chosen; Cancel (ghost) and Store (primary) run `PackOp::Publish`. With no folder source the dialog says so and its secondary "Add a source…" closes it and opens the pack sources' add form. satz's report closes it, and the toast says what it did (`published_text`); a refusal keeps it open in an error block — review-pack's bar as its error lines and the `satz review-pack` command that lists every message, anything else as satz said it. Another file of that id in the folder adds "Overwrite…" (ghost), which shows a line naming that file and turns the actions into Cancel and Overwrite (destructive), the second run with `--force`. A pack satz's report gives a `use_line` and the estate does not use — fetched, own or here — carries under its row the line to write (`UseLine`, `.wpacks__use`, [ADR 0038](adr/0038-the-app-writes-no-use-line-and-shows-the-one-satz-names.md)): the supporting text "Write this line into the estate file <file>:", or "Write this line into the estate file <file>, and replace <name> with the use's name:" for a line that ends in `named <name>` (`takes_a_name`, a pack whose header says `multiple`), over the line in monospace, "Copy" (`Copy`, ghost button, `copy_to_clipboard`) and Edit (`Pencil`, icon button) on the estate file through `edit_file`; a row without a `use_line` shows none — the app composes no path. An edited pack's difference is a monospace block, `wpacks__diff`, under its row |
| Estate | `src/views/estate.rs` | the estate in three tabs, `ParamsPane`, `ResourcesPane` and `InterfacesPane`, with the counts on each — the interfaces' count is the interfaces the estate declares, `…` before the first reload and `!` when satz could not say. A message chosen in the drawer opens the Resources tab, where its line is. The Interfaces tab is a tab and not a destination. A block or an attribute satz writes under a condition carries it as a badge, `when use_key`, in the tree and on the row: the value is edited as any other, the condition is read. |
| Estate · Params | `src/views/params.rs` | one row per `ParamRow` — its first column right-aligned against the field, its first line level with the top of the field's box: the param's name, with the one-way mark and "Asked in Decisions" before it on its line, and "line <n>" under it, small and muted (`.param-row__title`, `.param-row__line`), the same on a named use's row and a list's row with its entry table — grouped by the asking question's pack (else "estate") — a named use's dotted params (`web.vm_zone`, satz's ADR 0109) under the use, headed `web — packs/vm.satz` (`NamedUse::heading`); a group's heading is a `Link` button where the app can place its pack — the file a named use's line reads, else the `from` of the group's question (`group_file`) — opening Packs scrolled to a workload pack's row with its description open, or Presets scrolled to a library preset's card (`pack_place`; the name keeps the heading's blue, size and monospace, `.params__group-name`), and plain text where neither view lists the file (the estate's own group, the map, a file elsewhere); a param a question asks carries a `Link` button "Asked in Decisions" (`MessageCircleQuestionMark`) beside its name that opens Decisions with that question on the card (`asked_in`), and a link to a param — "Edit in Params" on a Decisions card, a name in a pack's params — opens this tab scrolled to its row; a named use's param is shown by the pack's own name of the param (`ParamRow::own_name`) with the dotted name as its tooltip, and committed by the dotted name like any other param: a typed field by `ParamKind` in value mode, or the Satz source in source mode — a row whose value carries a `{param}` or `${…}` opens there, with its parts as badges — a `${…}` written as the file writes it, `${{…}}`, its tooltip saying a named read by its export and its interface folder, the short form by its export, anything else a Terraform reference — and a value there is never refused for a brace; the row is then one grid of shared rows (`.param-row--source`): the name beside the value's parts, "line <n>" beside the explanation (`SourceLine`, `source_explanation`) directly under them, each pair on one baseline, then the source field under them in the right column; the explanation is in the field's supporting font: what the value is when only the file can write it — a named read, a Terraform reference, the value of a param, a string that interpolates, a list holding one of those, an object (`value_in_words`) — else "a string keeps its quotes, a bare name is a param reference", and "a value is needed" in the error color while it is empty; the line is cut with an ellipsis where it does not fit, the whole in its title, and the attribute rows of the resources view carry the same line; the question's `why` as a tooltip, the "one-way" mark (`OneWayBadge`), a raw-line toggle showing the line; a param the file declares `none` shows a `none` badge among its parts and "no value — must be provided" under an empty field in the shape its question is answered in (`answer_kind`), and the value typed there replaces the `none`; a commit on Enter, blur, a switch flip or a list change is `CommitEdit(Edit::ReplaceParam)` with a `TypedValue` in value mode and `TypedValue::Raw` in source mode. A list with an `entries` statement — a param `satz interfaces` reports among its list params, a named use's by its dotted name (`entry_list`) — is no field and has no source mode: its row holds the entry table (`EntryTable`, below; [ADR 0040](adr/0040-a-value-is-edited-over-its-grammar-node-and-a-list-with-entries-through-satz.md)), and its tools are the raw-line toggle alone. A `locals { }` block's values are the file's own (satz's ADR 0105): never a row and never edited by the app — nothing binds or asks them, and a `{name}` that reads one resolves to it (`EstateDir::scope`) The row's two tool buttons carry a `Tip`: the source toggle (`<>`) says "Edit the Satz source: the value as the estate file writes it — a string with its quotes, a reference to a param, a named read." and, pressed, "Back to the typed field: edit the value itself, satz writes its quotes."; the line toggle says "Show the line of the estate file this value stands on, as written." and, pressed, "Hide the line of the estate file." In source mode the tools span the row's lines, so their height never stretches the first text line. |
| Estate · Resources | `src/views/resources.rs` | two panes: the tree of `ResourceNode`s (an icon per kind, a resource's name, `use` lines as leaves, branches collapsed below depth 2, a badge with the count of required attributes not written) and the selected node's card: kind, type, line, the missing required names, then one row per `AttrRow` — a typed field by `AttrType` (string, number, bool, a list of one of them; everything else and `Unknown` in source mode), locked rows dimmed with the reason (`import-id`, computed, not in the schema), source mode with its badges; a commit is `CommitEdit(Edit::ReplaceValue)`. Without a schema every row is locked and the header carries "Run update-schema". A row clicked in the drawer selects the node at its line An attribute row's source and line toggles carry the same `Tip`s as a Params row's. |
| Estate · Interfaces | `src/views/interfaces.rs` | what the estate publishes for other estates to read, as `satz interfaces` reports it, and nothing the app derives: a lead line saying what is shown, where a transpile writes each interface folder and how delegated access is given — an entry of the list param `delegations` of `presets/delegation.satz`; for an estate that declares no export and no interface, one card saying it publishes nothing; else an card **core** — "every interface carries these" — with the core exports; then one card per declared interface in the report's order: its name, a `common` badge (`Globe`) with "In the library every project's folder carries" where satz marks it common, "Of the named use <name>: its own folder, never common." where it is the interface of a named use (`InterfaceRow::named`; its name is `<name>-<interface>`, satz's ADR 0109), its `file:line`, a "uses" row of badges (`Waypoints`) naming the interfaces it uses, and its own exports, or a line saying it declares none and carries the core exports and those of the interfaces it uses; each interface that is not common has a ghost button "Show folder", which opens its outgoing interface folder, what the last transpile wrote under `interfaces/outgoing/`, in the file manager. An export is a row: its name, a badge for how an estate reading it holds it — `static` (`Type`), `lookup` (`Search`) or `map · <type>` (`Braces`) for an `all` map — a badge `attach <type>` (`Link`) per attach point, its `file:line` at the row's end, then the value in a monospace block and its description. `file:line` is text: an export line is no resource node, so it selects nothing. Last, when the estate's packs declare list params, a card **Lists that take entries** (`Inbox`): a line saying a pack declares what an entry of its list is, that the table under each list adds, changes and removes this estate's own entries (`satz add-entry`, `set-entry`, `remove-entry`) and that a workload's team asks for one in a request file, `contributes_<list param>`, checked with `satz check-request`; then one block per list param declared with `entries` — its name, a badge `key <field>` (`Key`), how many entries it holds, its `file:line`, the fields an entry may carry in a monospace block — `<field> ~ <regex>` for a field the declaration gives a pattern — and its description, then its entry table (`EntryTable`), the same one its row in Params holds; this card is the one place for a list the estate does not bind yet, whose first entry is added here. A named use's list is named as the estate binds it, `<name>.<list>` (satz's ADR 0109), and says it is that use's list, which this estate binds and no request file adds to; its table writes by that name. While the first reload runs the tab is a progress card; when satz refuses the estate it is satz's reason in the theme's error color |
| Apply | `src/views/apply.rs` | the estate's way to the organization ([ADR 0028](adr/0028-apply-is-one-destination-and-starts-with-who-is-signed-in.md), [ADR 0043](adr/0043-apply-is-the-workflows-phases-each-a-card-with-its-commands.md), [ADR 0044](adr/0044-apply-is-two-groups-the-first-setup-and-every-change.md)), from the top: the sign-in card, a `Card` whose header is the headline with a chevron and "Check again", its lines a `Collapsible` under it, open when the card needs attention — nobody is signed in, or the estate cannot run (`sign_in_open`) — and closed otherwise — `satz_whoami` online, sent when the view is entered and no answer is held for the estate and by "Check again" (ghost button): its first line says who is signed in, that nobody is, or that somebody is and the estate cannot run (`sign_in_headline`), then one line with an icon per thing checked — the account the estate runs as, the project its calls are billed to, the permission test (`sign_in_lines`) — or satz's refusal in its own words with the sign-in command and a primary "Sign in" that runs it in the OS terminal (`agent::start`). Under it, for a workload estate and an estate whose kind is not known, the sentence that says why the bootstrap and the state's move are not offered (`steps_note`) — for the unknown kind, "The kind of this estate is not known until the estate file is read: the bootstrap and the state's move to another backend are an organization's estate's, and are not offered until then." Then the phases in two groups (`GROUPS`, offered by `groups`: a group with a phase offered, a phase offered when its commands are the estate's steps — `phases`, `apply_steps` in `src/views/commands.rs`, the rule the palette reads too): **First setup** — "Once, for the organization's estate: the bootstrap creates the state bucket, and the state moves into it." — with Bootstrap and Move the state, offered to an organization's estate alone, and **Every change** — "After every change to the estate — a preset or a pack switched on or off, a param changed, a role or an API declared: the check, the HCL code, the plan and the apply." — with Check, Transpile and initialize, and Plan and apply. A group is a `Collapsible` (`.apply__group`): its header line (`.apply__group-head`) is a mark — `CircleCheck` for a first setup that is done, `Landmark` for one that is not, `Repeat` for every change — the toggle, an `h2` around a `Ghost` `Button` with the title (`.apply__group-title`) and a chevron, and beside it its sentence, or for a first setup that is done the reason, "state in the state bucket" (`group_reason`, `.apply__reason`); opened, its phase cards. The first setup is done when the estate binds `deployment_mode = "cloud"`, as read when it opened (`first_setup_done`, the Move phase's status and the fact the Overview's bootstrap row rests on); done, it is closed, else open, and every change is open (`group_open`); a group the operator opened or closed stays so while the view stands. Each group's phases are numbered from 1 in their order, one `Card` each. Each card is a `Collapsible`: its header line is `CircleCheck` when every badge of its status says done (`phase_done`), the toggle "<n> · <title>" with a chevron and its status as badges that wrap inside the card (`status`: `Outline` with `CircleCheck` for done, `CircleDashed` for not done, `Destructive` with `CircleAlert` for an error), under it a hint with `CircleArrowRight` where the app knows the phase before is not done (`next_hint`); opened, its `CardDescription` — the sentence of what the phase is for and when it is needed — and its commands. Within its group, a phase is open by default when its status says it failed, and so is the first phase whose status says it is not done; the others are closed — a phase all done is its header line alone — and when nothing in every change points at a phase, Check is open (`opened`, asked per group). A card the operator opened or closed stays so while the view stands; one nobody toggled follows its default as the state changes. First setup, **1 · Bootstrap** — "The one-time first setup of the organization, done as you with your own rights — once, for the organization's estate, before its first apply." — no status (the bootstrap leaves nothing the app reads); commands `bootstrap --dry-run`, `bootstrap`. **2 · Move the state** — "Moves the state between this computer and the state bucket — once, for the organization's estate, after the bootstrap." — status "state in the state bucket" for `deployment_mode = "cloud"`, "state on this computer" for `local` or none bound (satz takes local), as read when the estate opened; command `migrate`. Every change, **1 · Check** — "Whether the estate transpiles and declares the roles and APIs it needs — first, and after every change." — status "transpiles" or "does not transpile", and "rights declared" / "rights not declared" ("APIs …" for a workload estate, "prerequisites …" for one of unknown kind, `prerequisites_badge`); where the transpile found prerequisites missing, "The prerequisites are not declared" ("An API is not declared" for a workload estate, whose roles are the organization's to grant and never written here), the messages and "Write them into the estate" (`EstateAction::WritePrerequisites`); commands `transpile --check`, `update-prerequisites` (`--report-only`, fixed). **2 · Transpile and initialize** — "Writes the HCL code and prepares its folder for OpenTofu — after every change to the estate." — status "main.tf written" / "not transpiled" and "initialized" / "not initialized" (`HclState`, read at every reload), the `hcl_dir` path in monospace beside `FolderCog`, cut with an ellipsis and whole in its `Tip`; hint "Fix the errors first: the estate does not transpile, and Messages says why." while it does not; commands `transpile`, `hcl-init`. **3 · Plan and apply** — "Shows what would change in the cloud, then carries it out — after every change, once the HCL code is written and initialized." — status "the last plan ran without error" or "the last plan failed" when the log's last command is `plan` and it has ended (`last_plan`), else none; hint "Transpile first: the hcl folder holds no main.tf yet." or "Initialize first: hcl-init has not run in the hcl folder."; commands `plan`, `apply`. Each command is a `CommandRow` (`src/views/commands.rs`): an `Outline` `Item` with the command's icon, its name, one line of what it does and on the right the copy button — a `Ghost` `Button` of `ButtonSize::Icon` with `Copy`, `aria-label` and `Tip` "Copy the command for a terminal" (`CopyCommand`), which copies `terminal_line`: the arguments the button sends after `cd <estate directory> && satz --config .`, so a relative path in a field names the file the app would use, each word quoted where a shell would read it otherwise (`quote`), a reporting command's app file replaced by `--out -`; disabled while the fields make no command — and its button, and under that line a `Collapsible`, closed at first, "Options and command line" ("Command line" for a command without options) that opens to its fields (`CommandFields`, the deck's: a flag as a `Switch`, a choice as a toggle group, a value as a text field), the command line they build in monospace — `prepare`, the `build_args` vector the button sends, updated as a field changes; the button is "Run" (`CommandButton` on `Running::Command(args)`, with "Cancel" while it runs; disabled while another command runs) or, for `apply`, `bootstrap` and `migrate`, "Run in terminal" (`EstateAction::OpenInTerminal`). The shared `CommandLog` stands under the last phase. |
| Security | `src/views/security.rs` | hints on what the estate declares ([ADR 0035](adr/0035-security-is-a-destination-of-hints-on-the-estates-own-resources.md)): a lead line, then one `Card`, "Checkov scan" — its description counts the last scan (`summary`: Checkov's version, the resources it read, failed, passed and skipped), or says what the scan reads, or, while nothing is transpiled (`HclState::transpiled`), that the transpile on Apply writes it; its `CardAction` is "Scan" (primary) or "Scan again" (secondary), disabled while one runs and while nothing is transpiled, which sends `EstateAction::Scan`: `satz scan <estate> --format json`, Checkov over `hcl_dir`, with an indeterminate `Progress` while it runs. Its content is satz's refusal in the error color, "No check failed.", or an `ItemGroup` with one outlined `Item` per resource in the report's order (`ScanReport::by_resource`): `ShieldAlert`, the resource address in monospace as title, "declared at <file>:<line>" — with ", written by the named use <name>" for a resource a named use wrote, whose line serves every use of its pack — or "not traced to a block of the estate" as description, and under it one line per failed check — an outline `Badge` with Checkov's id, its words, and an extra-small ghost "Guideline" (`ExternalLink`) that opens Checkov's page in the browser. The last scan is held for the open estate until the next one; nothing is written, no sign-in is asked, and no control number is shown |
| Documents | `src/views/documents.rs` | what the estate hands to people as a file ([ADR 0027](adr/0027-documents-is-a-destination-of-its-own.md)): a lead line and three `Card`s, each a `CardTitle` and a `CardDescription` over its content. The first is "Decisions sheet" (`src/views/export.rs`, `ExportCard`), whose text names its two uses — signed before an organization is touched, kept as the record after the apply: a toggle group of the formats the installed satz lists in `satz questions --help`, starting on `markdown` — the decisions sheet — when satz offers it, with satz's own line for the chosen one under it; "Export…" opens the OS save dialog in the estate's directory on `<estate>-decisions.<ext>` and sends `Export { format, out }`, which runs `satz questions <estate> --format <format> --out <file>` into the shared log and opens the file once it is there and not empty; after one, "Export again" writes the same format over the same file and the card names both. A help the app cannot read is the card's text and a toast, and Export is not offered. Under it "Compliance", the `COMPLIANCE` deck — `require` and `report-compliance` — or, for an estate without the preset library's catalogs, the card's description alone saying where its compliance is reported, or no card at all while the estate's kind is not known (`estate_presets`); and "Written by an agent", an `ItemGroup` with one outlined `Item` per skill of satz's (`AGENT_DOCUMENTS`: the estate's documentation, the security review) — its icon, title and text, then the skill's command and a secondary "Start in <client>" that runs `<client> "/<skill>"` in the estate's directory in the OS terminal (`skill_command`, `agent::start`); the app does not check that the skill is installed and reads nothing back ([ADR 0028](adr/0028-apply-is-one-destination-and-starts-with-who-is-signed-in.md)) |
| Agent | `src/views/agent.rs` | configuring an agentic client on the open estate and starting it: a lead card saying the app runs no model and that the ceiling bounds the satz server only, with the Settings ceiling as a badge, then one card per client — **Claude Code** and **Claude Desktop**. Each card holds what the client's file holds for the estate — "not configured", "configured: <ceiling>", or another entry in a block in the theme's warning color with "Replace it" — then the block `satz mcp-config <estate> --client <client> --allow <ceiling>` printed, satz's notes under it in the secondary color, and the row "Configure <client>" and "Copy"; the Claude Code card also carries "Open in <client>", which runs the configured command in the estate's directory in the OS terminal. "Configure <client>" runs the same command with `--write`: the line satz ends on is the toast and all of satz's words stand in the card. One configuration is written at a time: while a write runs (`EstateStore::configuring`, held by the view's `Configuring` guard) "Configure <client>" and "Replace it" are disabled on both cards, a write asked for another way is answered with the toast "the configuration of <client> is already being written", and the estate is not closed (`close_refusal`). A refusal stands in the theme's error color in that card, as satz wrote it, and only the one refusal satz answers with `--force` — its own key already there with other arguments — offers "Replace it". A command that is not configured disables "Open in <client>" and says Settings names the client; one that is not installed is an error toast naming it A refusal of `--write` stays in the card and is also raised as an error toast, "satz mcp-config for <client>: <refusal>", which Messages keeps. |
| Settings · releases | `src/views/satz_release.rs` | the half of the Settings satz card that is about releases (`SatzReleaseActions`): what the launch looks found for satz and for satz-studio, or why a look failed, or that the satz check did not run and why; "Look for a satz-studio update", one look at a time; and, while no satz is found, "Install satz" with the installer's log. The banner offers the same actions while satz is unusable or newer than the build; here they always are |
| Settings | `src/views/settings.rs` | every `Settings` field as a form, in four cards: **satz** — the path with the detected version, "Update satz", "Check only" and the run's log — "Update satz" disabled while an estate is open, under the sentence "Close <estate> first: an update replaces the satz its session runs on." (`update_refused`), which the action answers with too when it arrives another way; "Check only" installs nothing and stays; a satz path that differs from the saved one while an estate is open is not saved either — the field says "Close <estate> first: another satz binary replaces the satz its session runs on." in the error color and Save is disabled until the path is the saved one again, every other setting being saved with an estate open (`satz_path_refused`, which `save_settings` answers with too, as an error toast "settings not saved: satz binary: …") — `SatzReleaseActions`, and the capability ceiling of the agent's satz MCP server — written into a client's configuration when Configure is pressed on the Agent page, bounding the satz server and not an agent's own shell; the app's own `satz mcp` runs at `read,write` whatever it holds; **Agent** — the command line of the agentic client the Agent destination starts, with where that client is on `PATH` under the field, in the error color when it is not installed or not named; **Editor** — the command line a pack's file opens in from Edit and New pack, the file its last argument; empty, the field's placeholder and the line under it name the system's text editor; set, the line reads "runs <command> <file>", and a program that is neither on `PATH` nor a program at the path given turns the line into "not saved: …" in the error color and disables Save, and `save_settings` refuses it as well; **Appearance** — the theme; and below them the actions row with the file, "Show file", Discard and Save. Save writes the file and locates satz again. There is no sign-in and no engine here: the app runs no model |
| Commands | `src/views/commands.rs` | not a destination: `PALETTE` is the table of every satz command the app runs, and `CommandDeck` renders any group of them — the list, the chosen entry's argument fields (a reporting command's format as a toggle group), the command line as it will run with the copy button at its right (`CopyCommand`, as on Apply's `CommandRow`; `.commands__line`), Run and Cancel — or "Open in terminal" for an entry the OS terminal runs — and `CommandLog`, the streamed log with stdout and stderr distinguished, followed by the file a reporting command wrote where the app named it. `CommandPalette` is every entry in a dialog over the window, on ⌘K / Ctrl+K, with `ONE_CLICK` — `whoami`, `transpile --check` and `questions`, palette entries run at their defaults — as one click each under the heading "One click"; an entry that runs in the OS terminal says "in your terminal" under its name in the list. Every entry opens in the format a person reads: `text` where satz offers it, `markdown` where it does not (`report-compliance`); `json` stays a choice in the format picker, and no entry fixes a format in its fixed words — `update-prerequisites` runs `--report-only` in satz's text. The log shows what satz printed, and the file a reporting command wrote, as satz wrote it. `APPLY` (`APPLY_WORKLOAD` for a workload estate) and `COMPLIANCE` are the groups the destinations gather, `APPLY` in the order Apply shows it: the first setup's commands, then every change's. A deck's list is a listbox (`ItemGroup` with `role: "listbox"`) of `ActionRow` options: each entry is a tab stop that Enter and Space choose as a click does, the chosen one `aria-selected`; in the palette (`CommandDeck { focus }`) the chosen entry takes the keyboard focus when the dialog opens. For an estate that holds the preset library the palette's list ends with "Review a pack for the preset library" (`REVIEW_LABEL`, `CommandDeck { review }`), whose work area is the pack review card (`src/views/review.rs`, `PackReviewCard`, [ADR 0031](adr/0031-the-pack-review-is-in-the-palette-and-a-new-pack-opens-in-the-systems-editor.md)): "Choose a pack…" opens the OS file dialog on `.satz` files, in the folder of the last pack reviewed, else the estate's `presets_dir`, and runs `ReviewPack`; the switch "Judge it inside <estate>" adds `--against` the open estate, for a pack that estate uses. A review shows the pack's path, satz's verdict as a badge ("clears the bar", or "does not clear the bar yet" in the error color), the counts of errors, warnings and notes, "Review again" and "Close", the estate it was folded into and what the pack creates ("· creates …"); then the messages as a list — each with its line or "the whole pack" and the command satz names for it, clicking one sets the drawer's selection — beside the pack's text with line numbers, the selected message's line marked and scrolled into view. Below, the two destinations as cards. **Upstream** says sending it is manual until satz ships contribute-pack and lists what the pull request to the satz repository takes: the file as `presets/<stem>.satz` or in the folder of its kind, a clean review (checked, or in the error color while an error stands), a changelog row, and no organization in the file — the review reads a private shape as an error, and each one becomes a param; "Copy the path" and "Open the folder". **Private** says the pack stays in this estate's library under the `.local.satz` name updates never touch, that a missing prerequisite row still goes upstream, names the file it goes to and offers "Place in the library" (`PlacePrivate`); a pack that is already the library's own file says so instead, and a name that cannot be a pack (`.diff.satz`) says why. A failed review is an error-colored row with the pack, satz's reason, "Review again" and "Close" The palette offers an estate the steps Apply offers it, by one rule (`apply_steps`, which `palette_ids` and the Apply destination both read): a workload estate's palette, and that of an estate whose kind is not known, leave out `bootstrap --dry-run`, `bootstrap` and `migrate`; the pack review is left out unless the estate is known to hold the preset library (`estate_presets`). The copy button awaits the clipboard write (`copy_to_clipboard`): the toast reads "Copied" once it has resolved, and "not copied: <reason>" as an error when the webview rejected it or the script did not run (`copied`). `CommandRow` is one command laid out whole — what Apply's phases hold — and shares `CommandFields` and `prepare` (the `build_args` vector and its command line) with the deck, and `action_of` (the log, or the OS terminal for an external entry), so a command builds the same line and runs the same from either. |

A destination that works on an estate shows a card with a button to the Start screen
while none is open (`NoEstate` in `src/shell/placeholder.rs`). No control of the window
leads there: with no estate open the sidebar carries Settings alone, the banner's button
opens Settings, and closing an estate puts the window on the Start screen.

## 2. The component library

The window is built from the Dioxus component library,
<https://github.com/DioxusLabs/components>, and takes its look
([ADR 0034](adr/0034-the-window-is-built-from-the-dioxus-component-library.md)): styled
UI components over Dioxus's own unstyled, accessible primitives (`dioxus-primitives`).
The library documents its components at <https://dioxuslabs.github.io/components/>; what
follows is how this app uses them.

### The library's code (`src/components/`)

`dx components add <name>`, run in `crates/satz-studio`, copies a component's source and
its stylesheet into `src/components/<name>/` and the theme into
`assets/dx-components-theme.css`; `dx components update` replaces them. The copied code
stays as published and is never edited by hand; `src/main.rs` allows the variants and
sizes it brings and the app does not use. The UI components copied in are the ones the app
uses: `badge`, `button`, `card`, `collapsible`, `dialog`, `input`, `item`, `label`,
`progress`, `radio_group`, `sidebar` (with `separator`, `sheet` and `skeleton`, which it
is built from), `switch`, `tabs`, `toast`, `toggle_group` and `tooltip`.
`dioxus-primitives` is not on crates.io: the root `Cargo.toml` pins it to one commit of
the library's repository, and that pin moves together with `dx components update`. A new
control is a library component first; where a view needs something no component offers,
the answer is a part of the app's own built from library components (below), never a
changed copy of one.

The components' stylesheets are CSS modules that `dx` builds into the app, so the app is
run and bundled through `dx` (`dx serve`, `dx bundle`); a plain `cargo run` opens a window
without them.

### The look

- **Theme.** The library's, unchanged (`assets/dx-components-theme.css`): neutral greys,
  blue for focus, and red, amber and green for state, as CSS variables that each hold a
  light and a dark value. `Settings.theme` puts `data-theme="light"` or `"dark"` on the
  document root; `system` sets nothing, and the theme follows `prefers-color-scheme`.
  The window has no brand color.
- **Layout.** `assets/app.css` is the one stylesheet of the app's own. It arranges
  library components — the top bar over the view, the path bar and the drawer under it,
  the columns and rows inside a view — and gives the app's own elements (the tree, the
  connector tree, the command log, the banner, the monospace blocks) colors from the
  theme's variables. It aims no rule at a library component's class: `dx` renames the
  components' classes when it builds, so a rule aimed at one would not match. Four
  rules reach a library UI component by the attributes it writes. A card's content
  (`data-slot="card-content"`) stands its children in a column with a 12 px gap, and a
  card that is one row — the Agent lead, the map card, the empty
  states — puts its class on the content and lays that out as a row. A badge
  (`span[data-style][padding="true"]`, the attributes the library's `Badge` writes) keeps
  its words on one line and its width beside what wraps around it, since the badge is
  one line high and wrapped words would run over its border. The sidebar's wrapper
  (`[data-slot="sidebar-wrapper"]`) gets its unfolded width, `--dx-sidebar-width` with
  `!important` (under Shell). And a row that is clicked — the `ActionRow` widget over the
  library's `Item`, `[data-slot="item"]` with `role="option"` or `role="button"`: a
  command in the palette, a question of the Decisions list, a message in the drawer, a
  pack source — gets a pointer cursor, a background while the pointer is over it, and,
  for the selected one (`data-selected="true"`), a background, a border color and a text
  color from the theme's variables, its description (`data-slot="item-description"`) a
  text color. The library styles no selected state on an `Item`, and a list that holds a
  selection has to show it: this is CSS of the app's own, and the one place the
  stylesheet sets colors on a library component. The rule for all of it: the library component, its style and its layout first; where a requirement needs CSS of the app's own, the
  change says so, writes it here, and this paragraph names it. A class given to a library `Card` replaces the card's own, so
  a card that needs a class of the app's carries it on its header or content, never on the
  `Card`; the Presets cards carry none. Apply's groups and cards need these arrangements of the app's own: a group is a column of its header line and its phase cards with the view's gap (`.apply__group`), its header line holds its mark, its title (`.apply__group-title`) and its sentence (`.apply__reason`), which wraps under the title on a narrow window (`.apply__group-head`), a card whose body is a `Collapsible` keeps the card's gap between its header and its opened content (`.apply__phase`), a phase's header line holds its toggle and its badges, which wrap inside the card (`.apply__phase-head`), a toggle's box is as wide as its name and chevron (`.apply__toggle`, `.command-row__toggle`), the `hcl` folder's path is one line cut with an ellipsis, its tooltip's trigger shrinking with it (`.apply__hcl`, `.apply__dir`), the hint is an icon beside its sentence (`.apply__next`), and a command's expand stands across its row under the command's line, its fields and its command line in a column (`.command-row`, `.command-row__body`, `.command-row__cli`). The deck's command line takes the width beside its copy button (`.commands__line`).
- **Icons.** Lucide line icons from `dioxus-icons` (`dioxus_icons::lucide`), one
  Dioxus component per icon, sized where it is used: `Check { size: 16 }`. Where an icon is
  chosen per entry it is chosen by the entry's id, in one function beside the table:
  `View::icon` and `Door::icon` (`src/state/mod.rs`), `Owed::icon` and the icon of a
  remedy's command (`src/views/overview.rs`), `CommandSpec::icon` (`src/views/commands.rs`,
  held to one icon per entry by `every_entry_has_an_icon_of_its_own`), and
  `AgentDocument::icon` (`src/views/documents.rs`).
- **Typeface.** Geist, the variable font, bundled as `assets/fonts/Geist-Variable.ttf`
  with its license beside it and declared in `src/app.rs` with `font-display: block`;
  the app works offline. Code and values are in the system's monospace face.

### Which library component each part is

| part of the window | library component |
|---|---|
| the destinations | `Sidebar` with `SidebarMenuButton`, `SidebarMenuBadge` for the counts, folding to icons (`SidebarCollapsible::Icon`) |
| every action | `Button`: `Primary` for the one a card or a dialog is for, `Secondary` beside it, `Ghost` for the quiet ones and the icon buttons (`ButtonSize::Icon`), `Outline` for Cancel of a running command and for an option of a `oneof` that is not the chosen one, `Destructive` for Overwrite and Remove, `Link` for "and N more" and for a link to another view — a pack's name heading its params in Estate → Params, "Asked in Decisions" on a param, a param's name and its "asked" mark in a pack's params (`Focus`, `go_to` in `src/state/mod.rs`) |
| a count, a state, a key, an export's kind | `Badge` (`Outline`; `Destructive` for an error; `Secondary` for a count on a button) |
| a mark on a question or a param — "recreate", "state surgery", "edit", "blast: high", "one-way", "asked", "unmet read" | `Badge` with a Lucide icon and a short word, never one without the other, its whole sentence in a `Tooltip` (`src/widgets/marks.rs`); `Destructive` for what warns — "one-way", "blast: high", "unmet read" —, `Outline` for the rest, the same on a Decisions card, an Estate → Params row and a Packs row and its panels |
| a pack that changed — behind its source, edited here, gone from its source | the app's `ChangeDot` beside the pack's id, the one mark that is not a badge ([ADR 0041](adr/0041-a-pack-that-changed-carries-a-dot-on-its-name.md)) |
| every card | `Card`, `CardHeader`, `CardDescription`, `CardContent` |
| every list of rows to choose from — the drawer's messages, the palette's entries, the Decisions list, a review's messages, the pack sources | `ItemGroup`, `Item` through the app's `ActionRow` (`ItemSize::Sm`; a tab stop with a role, Enter and Space, `data-selected` and `aria-selected` or `aria-current` on the chosen one), `ItemMedia`, `ItemContent`, `ItemTitle`, `ItemDescription`, `ItemActions`; a list that is read and not clicked — Security's resources, the Documents agent rows — is the plain `Item` |
| a choice of a few — the theme, the capability ceiling, the Terraform tool, the kind of estate, the kind of source, a command's choice field, an export's format | `ToggleGroup`, `ToggleItem`, single-select by keeping one pressed |
| the folder a pack is stored in | `RadioGroup`, `RadioItem` |
| the Estate destination's three tabs | `Tabs`, `TabList`, `TabTrigger` |
| every dialog — the palette, the notice, a help text, a confirmation, a form | `Dialog`, `DialogTitle` |
| what flows through a pack and the params it declares, opened one at a time under its row | one `Collapsible` per row, two `CollapsibleTrigger`s rendered as `Ghost` `Button`s — "Interfaces (2 ↓ / 8 ↑)" and "Params (n)" — with a chevron, `CollapsibleContent`; the tables in it are plain HTML tables laid out by `assets/app.css` (`.wpacks__table`), since the library offers no table |
| a pack's description, opened under its name on a Decisions card and on a Packs row | `Collapsible`, `CollapsibleTrigger` rendered as a `Ghost` `Button` with the pack's name and a chevron, `CollapsibleContent` |
| Apply's sign-in card, each group and each phase's card, opened under its header; a command's options and command line, opened under its line | `Collapsible` around the card's or the group's header and content, `CollapsibleTrigger` rendered as a `Ghost` `Button` with the headline, the group's title, the phase's number and title, or "Options and command line" ("Command line" for a command without options), and a chevron, `aria-expanded` from the library; `CollapsibleContent` around the `CardContent` or the fields |
| a list with an `entries` statement | `EntryTable` (below): a plain HTML table — the library offers none — with `Button`s, `Tip`s and a `Dialog` |
| something running | `Progress` without a value |
| a field's label, a line of text | `Label`, `Input` (inside `Field`) |
| an on/off value | `Switch` (inside `SwitchRow`) |
| a tooltip | `Tooltip`, `TooltipTrigger`, `TooltipContent` (inside `Tip` and `SourceTags`) |
| what the stores report | the toasts of `ToastProvider` |

### Running commands

A control that starts a satz command shows that it runs ([ADR
0042](adr/0042-a-control-that-starts-a-satz-command-shows-it-runs.md)). While its command
runs it is a `CommandButton` with the spinner (`LoaderCircle`, `.spin`) in place of its
icon — a text button keeps its label, an icon button swaps its icon — disabled and
`aria-busy="true"`, so a second click does nothing; a switch shows the spinner after its
label. The control knows its own command by the `Running` key of its action
(`src/state/running.rs`): `start(app, handle, action)` marks the key and sends, and sends
nothing when the key is marked already; `is_running` reads it. A control whose command
would conflict is disabled: Run and every one-click command while a command runs in the
log (`running`), every writer of the estate file while a write is in flight or waiting
(`estate_writes`), every pack control while a pack command runs (`packs_busy`). A dialog
whose button started the command stays open, its Cancel disabled, until satz answers.

| control | command | what says it runs |
|---|---|---|
| A phase's "Run" in Apply, the palette's Run, a one-click command (palette), an Overview remedy, Estate → Resources "Run update-schema", Import's "Check it transpiles" (shown on the `transpile --check` row of Apply's Check phase, where it lands) | `RunCommand` | `Running::Command(args)` on the button with those arguments; the others disabled while `running` |
| the notice dialog's "Run it" | `RunNoticeCommand` | `Running::Command(args)`; disabled while `running` |
| the notice dialog's "I ran it", Decisions' Accept, the Decisions list row of the question being written | `Answer` | `Running::Answer(subject)`; every writer disabled while `estate_writes` |
| Decisions' "Accept N defaults" | `AcceptDefaults` | `Running::AcceptDefaults` |
| Apply's "Write them into the estate" | `WritePrerequisites` | `Running::Prerequisites` |
| a field of Estate → Params and Estate → Resources (commits on Enter and blur) | `CommitEdit` | `Running::Param(name)`, `Running::Value(node)`: the field disabled, the spinner beside its line number |
| a Presets switch, "Switch the map on", a requirement's "Switch on" | `AddPack`, `RemovePack` | `Running::Pack(path)` |
| Presets' "Run merge-presets" | `MergePresets` | `Running::MergePresets` |
| an entry table's Save, Add and Remove (in their dialogs) | `Entry` | `Running::Entry(list)`; the dialog stays open |
| the pack review's "Choose a pack…", "Review again", "Place in the library" | `ReviewPack`, `PlacePrivate` | `Running::Review(pack)`, `Running::PlacePrivate`; all disabled while `reviewing` |
| Packs: a row's Fetch, Update, the difference, "Take the source's file…", "Keep as own…", "Store in a pack source…"; "Update all", "New pack…", Reload; a source's Update and Remove; Store or Overwrite in the publish dialog; Add in the add-source dialog | `Packs`, `NewPack`, `PackSources` | `Running::Packs(op)`, `Running::NewPack(id)`, `Running::Sources(op)`; all disabled while `packs_busy` |
| Documents' "Export…" and "Export again" | `Export` | `Running::Export(file)` |
| Overview's "Create the repository" | `InitRepository` | `Running::InitRepository` |
| Security's Scan | `Scan` | `scanning` |
| Apply's "Check again" | `CheckSignIn` | `SignIn::Checking` |
| Agent's "Configure <client>" and "Replace it" | `satz mcp-config --write` | `configuring` naming that client |
| Create, Import | `CreateEstate`, `ImportEstate` | `create.running`, `import.running` |
| "Update satz", "Check only" (Settings, banner) | `UpdateSatz` | `update.running`, which of the two by `update.installs` |
| "Install satz", "Look for a satz-studio update" | `InstallSatz`, `LookForStudioUpdate` | `install.running`, `studio_look.looking` |

### The app's own parts (`src/widgets/`)

What the library has no UI component for, built from its parts:

| part | built from | what it is |
|---|---|---|
| `Field` | `Label`, `Input` | one labelled line of text, with one line under it that explains the field or, in the error color, says what is wrong with the value; `monospace` and `password` are its two variants; `onenter` and `onblur` are what a field commits on; with `label_hidden` — in a row that names its value at its start (`.param-row`, `.attr-row`) — the label is the input's accessible name and is not drawn |
| `SwitchRow` | `Switch`, `Label` | a switch with its label beside it, as one row; with `running` it is disabled and the spinner stands after its label |
| `CommandButton`, `Spinner` (`command_button.rs`) | `Button`, Lucide `LoaderCircle` | the button of a control that starts a satz command: `icon` and the label as children; with `running` the spinner (`.spin`) stands in place of the icon, the label stays, and the button is disabled and `aria-busy` — a click while it runs does nothing; `disabled` is what else holds the command back. `Spinner` is the spinner alone, beside a field whose write runs ("Running commands" above) |
| `EntryTable` (`entry_table.rs`) | `Button`, `Badge`, `Tip`, `Dialog`, `DialogTitle`, `Field`, `SwitchRow`, `TagList`, `Label` | a list with an `entries` statement ([ADR 0040](adr/0040-a-value-is-edited-over-its-grammar-node-and-a-list-with-entries-through-satz.md)), on its row in Estate → Params and under it in Estate → Interfaces: a plain table (`.entry-table__table`) with one row per entry in satz's order, contributions included, and one column per declared field, headed by the field's name, the key first (`entries::columns`); a cell is the value in monospace — a value the entry does not write in the secondary color with the tooltip "Not written in the entry: the declaration's default.", a value that reads something (a named read, a param, an interpolation) as written, in italics, with the tooltip "Reads a value, kept as written: change it in the estate file." The last column holds, for an entry the estate writes, the icon buttons Edit (`Pencil`) and Remove (`Trash2`); for an entry it does not change, the mark "fixed" (`FixedBadge`: `KeyRound` and the word, an outline `Badge`, as every mark is an icon and a word) whose tooltip says why (`fixed_tip`) — for one a pack contributes (satz's `estate_contributions`) "Added by <file> through `contributes_<list>` — changed in that file, not in the estate's params.", for one written in neither "Not written in the estate's params — it comes from <file>'s default; bind the list in the estate's params to change its entries.", the file being the one that declares the list. The file is in the tooltip rather than beside the mark, so the column stays one short mark wide. "No entry yet." stands for an empty list; under the table a secondary "Add entry" (`Plus`). Add and Edit open one `Dialog`, titled "Add an entry to <list>" or "Edit <key> of <list>": the list's description, "This entry holds comments: Save writes it without them." where a comment stands inside the entry, then the fields on a two-column grid (`.entry-form`, laid out by `app.css` with CSS subgrid over each field's own label, input and line): every label right-aligned in the left column, every input left-aligned in the right, the line under a field under its input, so all pairs meet at one vertical line; below a 600px window the fields stack, label over input, as everywhere else. One field per declared field, the key first and labelled "<field> (names the entry)" — typed when an entry is added; for an existing entry its value, locked, with "The key names the entry." under it (`KEY_HINT`) and a ghost "Rename key…" beside it, which shows "Renaming recreates everything built from this entry — its resources are destroyed and created under the new key." (`RENAME_WARNING`, in the error color) with "Keep the key" (ghost) and "Rename" (`Destructive`); "Rename" turns the key into a monospace `Field` labelled "<field> (names the entry), renamed", the warning under it — a `SwitchRow` for a yes or no, a `TagList` for a list, a monospace `Field` otherwise — with "matches <pattern>", "empty takes the entry's <field>" or "empty takes <default>" under it, and for a field satz generates (`generated` of the list) "a new entry left empty gets one drawn by satz, <template>" (`field_hint`) — the form sends no empty field, so `satz_add_entry` draws it; a field the entry writes as a read is its text, labelled, with "reads a value, kept as written: change it in the estate file" under it. A field the entry does not write opens empty, a switch at the value it takes. Cancel (ghost) and Add or Save (primary, `Check`), disabled with the reason beside it — "an entry is named by its <key>", "nothing changed" — while there is nothing to send. Add sends `satz_add_entry` with every field given a value and a switch that differs from its default (`entries::add_args`); Save sends `satz_set_entry` with the key naming the entry and only what changed: a new value is set, a field the entry writes and the form empties — or a switch turned back to its default — is unset and takes the default again, a new key typed after the unlock is the rename (`entries::set_args`). Remove asks first in a `Dialog` "Remove <key> from <list>?" whose Remove (`Destructive`) sends `satz_remove_entry`. The dialog stays while satz works and closes when the write is on disk; a refusal stands in it as satz said it ("satz refused:", `Refused`) and nothing is written. After a write the estate reloads as after any edit |
| `ReversalBadge`, `BlastBadge`, `OneWayBadge`, `AskedBadge`, `UnmetBadge` (`marks.rs`) | `Badge`, `Tip` | the marks: a badge with an icon and a short word — "edit" / "state surgery" / "recreate", "blast: none" / "blast: low" / "blast: high", "one-way", "asked", "unmet read" — and the whole sentence as its tooltip, one look for one meaning in every view |
| `ChangeDot` (`change_dot.rs`) | `Tip` | a filled circle of 8px in the theme's error color (`.change-dot`, `--primary-error-color`, the fill of a destructive badge), centered on the line of the name it stands beside: the thing changed and needs a look. Its text — what changed and what that means — is its tooltip and its `aria-label` (`role="img"`), so the mark is not its color alone. The library has no notification dot |
| `TagList` | `Badge`, `Button`, `Field`, `Tip` | the values of a list, each a badge with a button that takes it out — the value on one line at the badge's size, cut with an ellipsis where it is longer than the row and whole in its tooltip — and a field that adds one on Enter or blur, several with commas |
| `SourceTags` | `Badge`, `Tooltip` | a value as the estate file writes it: the literal text as code, and each `{param}` and each `${…}` reference as a badge whose tooltip says what it stands for — what a param resolves to, or that nothing binds it, and for a `${{…}}` the named read or the Terraform reference it is (`reference_in_words`); `value_in_words` says a whole value only the estate file can express in words, for the Decisions card |
| `TypedField` | `SwitchRow`, `Field`, `TagList` | one field in the shape satz reads a value in (`FieldKind`: bool, number, list, text) over a `Draft`; a brace in a text and a non-number in a number field are refused under the field with satz's sentence, and `oncommit` fires only for a draft without a problem — on Enter, on a switch flip and a list change unless `commit_on_change` is off, and on blur unless `commit_on_blur` is off |
| `HelpButton` | `Button`, `Dialog` | a `Ghost` icon button with a question mark at the top-right corner of a card or a view, named "About <title>", opening a dialog that holds what the two lines of lead leave out, with one Close button |
| `ActionRow` (`RowRole::Button`, `Option`; `selected`, `focus`), `activates` | `Item` | the library's `Item` as a row that is clicked, operable by keyboard: a tab stop (`tabindex="0"`) with a role, running `onaction` on a click and on Enter and Space (`activates`; Space does not scroll the list), and saying whether it is the selected one. `RowRole::Button` is a row that does something — `role="button"`, `aria-current="true"` on the selected one (a message in the drawer and in the pack review, a pack source); `RowRole::Option` is a choice of a list that holds a selection, inside an `ItemGroup` given `role: "listbox"` and an `aria-label` — `role="option"` with `aria-selected` (the command decks, the Decisions list). `selected` also writes `data-selected`, which the stylesheet reads for the Decisions list. With `focus` the row takes the keyboard focus when it is mounted (`onmounted`, `set_focus`); a focus the webview refuses is a warning toast. The `Item` is not edited: it is rendered through its own `as`, which hands back the attributes it would write, so the row keeps the library's class, `data-slot` and focus ring. A button inside a row stops its own key and click there (the pack sources' "Update" and "Remove") |
| `Tip` | `Tooltip` | a tooltip around a control, its trigger a `span` so a button inside it is not nested in the library's trigger button; its `align` is the library's (`ContentAlign`, centered unless given) — the library places a tooltip beside its trigger and does not move it back inside the window, so a control at the window's right edge gives `End` and its tooltip grows to the left (the row tools of Estate → Params and Estate → Resources, a param's `why`, the path bar's forward button) and the path bar's back button gives `Start`; its content carries `tip__content`, as every tooltip of the window does (a param's `why`, `SourceTags`): as wide as its words up to `min(28rem, 90vw)`, then wrapped — the library positions the content inside the trigger's box, so without it a tooltip in a narrow cell was squeezed to a letter or two per line |
| `Tree`, `TreeItem` | plain elements, Lucide chevrons | a nested list with a disclosure per branch; a row takes an `icon`, a supporting text and a `trailing` slot at its end |
| `ConnectorTree`, `ConnectorBranch` (`ConnectorLine::Solid`, `Dashed`; `error`, `trunk_error`, `label`) | plain elements | boxes joined by right-angle connectors: a root box, then per branch a vertical trunk from the parent and a horizontal branch into the child box, recursing through `branches`. The connectors are 2 px borders on the tree's own elements, the error variant in the theme's error color — nested lists and absolutely placed spans, no SVG and no measuring, so a tree cannot cross itself and follows every resize and zoom. The branch meets its box 32 px below the box's top. A `label` is one line of 20 px above the box. No disclosure: every branch is shown |

The banner (`SatzBanner`) and the door cards of the Start screen are the app's own
arrangements of library `Button`s and `Card`s, laid out in `assets/app.css`. A door card
is a button to the keyboard too: a tab stop with `role="button"`, opened by a click,
Enter or Space (`activates`), the open door's `aria-pressed` "true".

### Shell

- **Sidebar:** the library's `Sidebar`, beside the view, folding to icons: the top
  bar's first button folds and unfolds it, and a folded entry shows its name on hover.
  Unfolded it is 9.6rem wide, 60% of the library's 16rem: the library sets its widths
  inline on the wrapper, and `[data-slot="sidebar-wrapper"]` in `assets/app.css` overrides
  `--dx-sidebar-width` with `!important`, the one stylesheet rule that outranks an inline
  declaration. A name that does not fit is cut with an ellipsis, by the library's own rule
  on the entry's label; the folded width is the library's 3rem.
  The primary destinations in the order the work happens — Overview `LayoutDashboard`,
  Presets `Boxes` (an estate with the preset library only), Packs `Package`, Decisions
  `MessageCircleQuestionMark`, Estate `FileText`, Apply `Rocket`, Security `Shield`,
  Documents `ScrollText` —
  and, in the sidebar's footer, two secondary destinations, Agent `Bot` and Settings
  `Settings`. Overview carries the count of what
  the estate owes and Decisions the count of unanswered questions. With no estate open
  the primary group is empty and the footer carries Settings alone: there is nothing to
  work on, and the window stands on the Start screen. Opening an estate is what the Start
  screen does, and switching one is the top bar's action. The Interfaces view is a tab of
  Estate ([ADR 0023](adr/0023-the-interfaces-tab-reads-and-writes-through-the-cli.md));
  an estate without a preset library has no Presets destination
  ([ADR 0029](adr/0029-presets-and-packs-are-two-destinations.md)).
  `crates/satz-studio/src/state/mod.rs` holds `View::PRIMARY`, `View::SECONDARY` and
  `View::primary`, which leaves Presets out for such an estate. The library's sidebar
  turns into a sliding panel below 768 px of window width; the window's smallest width is
  900 px, so it stays beside the view.
- **Top bar:** a plain header of library buttons: the button that folds the sidebar,
  the estate's file name and directory — "satz-studio" while no estate is open — and beside them — not at the bar's far end —
  what acts on that estate: reload, "Switch estate", "Close estate", and a spinner while
  a reload runs. "Switch estate" and "Close estate" are disabled while something runs in
  the estate, and their tooltip then names it (`close_refusal`, `leave_title`). A
  command, or a write in flight on the estate file: "Close estate — <command> is
  running: the estate stays open until it has ended. Cancel stops it." A pack command
  (`packs_busy`), a pack review or placement (`reviewing`) and the write of a client's
  configuration from the Agent destination (`configuring`): "Close estate — a pack is
  being fetched: the estate stays open until that has ended.", and likewise "the packs
  are being listed", "a pack is being updated", "a pack is being detached", "a pack is
  being published", "a pack is being created", "the pack sources are being listed", "a
  pack source is being added", "a pack source is being removed", "a pack is being
  reviewed", "a pack is being placed in the preset library" and "the configuration of
  <client> is being written". A running command is the one named where several run,
  since Cancel reaches it. Closing unmounts the estate's coroutine and its views,
  which would kill the running satz with no check and no restore. The same refusal
  answers every other way an estate is closed (`try_close_estate`): the Start screen's
  "Close", an estate opened over the open one, and an action that arrives while the
  button was still enabled — as a toast. Then, at the far end, the estate's status and
  the drawer toggle, "Messages", with the count of what the drawer lists
  (`messages_now`): the estate's messages, the reviewed pack's and the window's own. The
  status is a `Ghost` `Button`: a check mark in the
  theme's success color while the estate owes nothing ("Nothing still to do"), a list icon
  with a `Badge` holding the count otherwise ("N items still to do") — the name is its
  tooltip and what a screen reader reads. It opens the Overview, where the list is;
  `owed_now` in `src/views/overview.rs` is the one derivation it, the sidebar's Overview
  count and the Overview's card read. On the Start screen it is not there. Close returns
  the window to the Start screen as it stands; Switch returns it there with the Open door
  showing, so the estates it has found are in front of you.
  Beyond that status the bar carries the estate's ADDRESS and nothing else: what the estate IS —
  the customer it stands for, whom its commands run as, its deployment mode, its schema,
  how far its HCL has been taken — is the Overview's identity card, so each fact has one
  place. Neither version is here: the window title carries satz-studio's, a newer release
  of either is the banner's business, and Settings holds the satz binary with its update
  buttons, the release page and the look-again.
- **Path bar:** while Overview, Presets, Packs, Decisions, Estate, Apply, Security or Documents shows, the
  window's foot — below the scrolling content and above the Messages drawer, so it never
  scrolls away — carries at its right edge a `Ghost` `Button` "← <step>" to the step
  before and a `Primary` `Button` "<step> →" to the next; each button's tooltip, opening
  upward, says what its step is for. `next_after` and `previous_before` in
  `src/views/path.rs` walk the same order both ways, and an estate without presets skips
  Presets in both. The steps are the sidebar's primary destinations, in its order
  (`STEPS` is `View::PRIMARY`). The first step has no previous button, the last no next.
  Agent, Settings and the Start screen have no bar.
- **Commands palette:** every entry of `PALETTE` in a dialog over the window, opened
  with ⌘K (Ctrl+K on Windows and Linux) — it has no entry in the sidebar — and closed with
  Escape, a click outside it or the same key. Its list is a listbox whose entries are
  options (`ActionRow`): the chosen entry takes the keyboard focus when the palette
  opens, Tab and Shift+Tab move between the entries, and Enter or Space chooses the
  focused one as a click does. The listener is installed on the window in
  `src/app.rs`, which mounts once: a keydown inside a text field never reaches a handler
  above it, and a listener per estate would leave one behind on every switch.
- **Notice dialog:** what a pack asks to be run once it is switched on. A pack can name
  one command to run when it goes into an estate — `satz adopt` for the CIS org-policy
  packs, so every policy that is already live is in the state before the apply — and
  satz returns that notice in the report of the write that opened it (`satz_interview`,
  `satz_add_preset`, `satz_merge_presets`). The window holds them and raises a dialog over whatever
  destination the operator is on, one notice at a time, headed by the pack — and, for a named use's notice, which is acknowledged per use, "named <name>" after it, its param the dotted `<name>.<param>` — and carrying
  its sentence, the command as satz writes it, and what binding the notice's param
  means. Its actions are **Later** (lowers the dialog, the notice stands), **Run it**
  (the command in the app's log, over the Overview where that log stands beside the
  notice's own row, or in the OS terminal where the app runs that command)
  and **I ran it** (binds the param `true` through `satz_interview`, which is what an
  acknowledgement is). Run it is a delegated write: the main file is recorded before the
  command and checked after it, and put back when the check or satz refuses. A command the app will not run — one that is not satz's, one that
  quotes a word, one carrying a placeholder other than `<estate>` — is shown with the
  reason in place of the button, and is the operator's to run. A notice leaves the
  window when the estate binds its param, whoever bound it: every reload asks satz
  (`EstateDir::acknowledged`) over the estate's own params, so `satz adopt --execute
  --import`, which binds it itself, takes the dialog away too.
- **Banner:** while satz is being located, a `Progress` without a value across the
  window (`.banner--progress`); while satz is missing, too old or does not run, a full-width error banner
  on every view naming the fix, with "Try again" and "Settings": for a too-old satz
  "Update satz" (`satz self-update`, satz's PowerShell installer on Windows; disabled
  while an estate is open, whose session runs on the satz an update replaces); for none at
  all "Install satz" — satz's own installer, checked against the SHA-256 its release
  publishes, writing satz into `~/.local/bin` and leaving the `PATH` and the shell profile
  alone — unless Settings name a satz path, where the banner says to correct or clear it.
  While satz is newer than the build, a notice banner instead, and every estate opens:
  "satz X is installed; this satz-studio was built and tested against satz Y", then satz's
  own reading of the difference — a patch: "satz says nothing an estate needs changes"; a
  minor: "satz says an estate may need edits, be refused, or plan differently". Under it,
  what the launch look found for satz-studio: a newer release (with "Open satz-studio X",
  its release page in the browser), that this is the latest release, or why the look failed
  — GitHub not reachable, or the API's hourly limit of the unauthenticated address with when
  it resets — with "Look for a satz-studio update" to look again. "Dismiss" hides the notice
  for that satz version; the next newer satz shows it again. The look downloads nothing and
  installs nothing.
- **Window title:** `satz-studio <version>`, then "— update available: satz-studio Y" and
  "— update available: satz Y" for what the launch looks found. The title bar is not
  clickable; Settings is where either is acted on, and the banner offers the satz-studio
  release while it is naming a newer satz.
- **Messages drawer:** a bottom drawer, collapsed to its header, listing the open
  estate's messages, those of the pack the palette's pack review judged, and the errors
  the window reported ([ADR 0036](adr/0036-an-error-toast-is-a-count-and-findings-holds-the-text.md)),
  grouped Errors, Warnings, Notes, each with `file:line` relative to the estate directory,
  its source (`satz review-preset` for a review's, `satz-studio` for the window's), and —
  for one of satz's messages — a badge naming the check that raised it
  (`unadopted-pack`, `missing-required`, `pack`, …). A row shows the first line of its
  text and is a button the keyboard reaches (`ActionRow`); clicking it, or Enter or Space
  on it, sets the selection, shows the whole text under it when there is more
  than one line, and opens where its line is (`destination`): a line of the main file in
  Estate, a message about the reviewed pack in the palette, opened on its pack review
  (`Go::Review`). The window's errors and warnings are kept in `AppStore::messages`,
  newest first in the list and at most `MESSAGES_KEPT` (50), with an estate open or none;
  closing an estate and opening one empties the list (`try_close_estate`), so an estate
  reopened after an edit shows what satz says of it now. An error or a warning that is a
  message of the estate already — what a reload's check found, a write satz refused or
  rolled back — raises its toast through `toast_message` and is not kept: the next reload
  is what updates the message. One whose text a message carries is listed once
  (`listed_messages`). A refusal a dialog or a card also shows — a publish satz refused,
  a pack source it refused, an `mcp-config --write` it refused — is raised through
  `toast` as well, so it is counted and kept here. While there are any, "Clear the
  window's messages" (ghost, `X`) empties that list.
- **Toasts:** what the stores report is a toast of the component library (`ToastHost`
  inside the `ToastProvider` of `src/app.rs`). Every toast's text is the library's
  description, at body weight, and its title is left empty (`plain`): the library sets a
  title in its heading weight, which a whole sentence does not read well in, so the
  notices and the counts look alike. A notice is its own text and leaves by
  itself after five seconds. Errors and warnings are not quoted: the ones that arrive
  together are one toast that is their count and nothing else — "1 error", "2 errors ·
  3 warnings", "1 warning" (`count_title`), the library's error toast when there is an
  error, its warning toast otherwise — and it leaves after eight seconds; `toast` keeps
  each error's and each warning's text in `AppStore::messages` for the drawer, and
  `toast_message`, for an error or a warning that is a message of the estate already,
  keeps none. A reload raises
  a toast only when the estate has an error, and then counts every error and warning the
  drawer lists. Either can be closed before.
- **A merge that needs a person:** `satz_merge_presets` reports `attention` when a pack
  was forked, adopted, deferred, refused or skipped as a local edit, a fork's delta moved,
  upstream warned, or prerequisites are still missing or not written. Each of those
  events is an error of its own, in the words the log prints it
  (`MergeReport::needs_you`), prefixed `merge-presets:`, and the outcome under the log
  lists them under "merge-presets needs you:".

### The agent handoff

satz-studio runs no model
([ADR 0020](adr/0020-the-agent-is-an-external-client-that-studio-configures-and-starts.md)).
The Agent destination gives an external client the estate on screen, and Settings names
that client; there is no sign-in and no engine anywhere in the window.

- **What the cards show** is what satz printed. Each card runs `satz mcp-config
  <estate> --client <client> --allow <ceiling>` when the view opens and again when the
  estate or the ceiling changes, and renders its stdout as the block and its stderr as
  the notes under it. The binary and the root in that block are satz's own; the window
  states neither. The ceiling is the one Settings holds for the agent, and the lead card
  carries it as "Settings: <ceiling>"; it bounds the satz server only, since an agent
  with a shell can run satz commands directly
  ([ADR 0021](adr/0021-the-settings-ceiling-is-the-agents-and-studio-writes-at-its-own.md)).
- **What the client runs at** is read from its file after every run of the card: the
  file satz's notes name, and satz's key in it, against the block on screen. "not
  configured" when the file or the key is not there; "configured: <ceiling>" when the
  key holds that block; and, when it holds another entry — the ceiling Settings held
  when it was written, another binary, another root — "configured: <ceiling on disk>" in
  a block in the theme's warning color naming the file and both ceilings, with "Replace
  it", the `--write --force` run. A file satz's key cannot be read from is said in the
  theme's error color. Saving Settings rewrites no client file; the file changes when Configure or
  Replace is pressed.
- **Configuring a client.** "Configure Claude Code" and "Configure Claude Desktop" run
  the same command with `--write`, which merges satz's key into the file that client
  reads and leaves every other server in it alone. The toast is the line satz ended on —
  written, added, replaced or unchanged — and the card holds all of it. A refusal stands
  in the card in the theme's error color, word for word as satz wrote it; where satz's own
  refusal names `--force`, "Replace it" under it runs `--write --force` — offered once,
  by the on-disk state when that already shows another entry — and nothing else in the
  window passes that flag.
- **Copying.** "Copy" puts the block satz printed on the clipboard, for a client
  configured by hand.
- **Starting the client.** "Open in <client>" runs the configured command in the estate's
  directory, in the OS terminal, the way `apply` and `bootstrap` are run. The button is
  disabled and reads "No agent configured" while Settings name none; a command that is
  not installed is an error toast naming it. There is no terminal in the window, nothing
  is supervised, and the estate is re-read when the window comes back to the front.

How the cards are laid out: the lead is a `Card` whose content is one row (`.agent__lead`
in `assets/app.css`) — an icon, the text and a `Badge` with the ceiling; each client card
holds the block satz printed and its notes as monospace blocks on the theme's surface
(`.agent__config`, `.agent__notes`), what the client's file holds as a `Badge` beside a
line naming the file (`.agent__state`, `.agent__differs`, the latter with "Replace it"
under it), and a refusal as a block in the theme's error color inside the card that raised
it (`.agent__refusal`), with the run that answers it.

## The smoke walk

The manual check of the estate views, over a copy of satz's own smoke estate — a
scratch folder holding `vendor/satz/tests/smoke/yaml/*.satz` under `yaml/` and a
`config.toml` like `tests/fixtures/smoke/config.toml` with `yaml_dir = "yaml"` and the
other paths absolute into `vendor/satz`, because `satz mcp` opens only an estate file
inside the directory holding its `config.toml` — and over a skeleton written by
`satz interview <dir>/yaml/new.satz --create`, which is the estate every pack line
starts commented in. Every write is checked by `satz transpile --check` through the
estate's `satz mcp` child. No step needs a sign-in of any kind; the first runs
`satz init`, which reads the sign-in of whoever is signed in where there is one, and
step 12 needs an agentic client installed and step 18 needs `checkov` on `PATH` or
`uvx`. Nothing in the walk changes a live
organization: `bootstrap` and `apply` are read as command lines, never run.

0. **Create.** Estates → Create → a folder and a customer id → Create. The window lands
   on **Decisions**, not on Overview: the skeleton has 18 questions of its own and nothing
   else yet. Overview's identity card opens with the short name, the customer, the
   customer id and the organization id as the skeleton's `params { }` block has them —
   the customer id given, a param `satz init` wrote as `none` reading "no value — must be
   provided" — and carries
   the rest of those questions as rows below, each reading "not answered"; the badge in
   its header counts every row without a value.
1. **Import.** Import → an empty folder → Terraform HCL → a directory
   holding a `.tf` file. The card under the folder says satz init runs first; the
   preview shows both command lines. Import → the log carries both runs, the report
   card names the file satz wrote and every block it promoted or wrapped, and that
   estate is open in the top bar. Choose "State document" and point it at a raw
   `.tfstate`: the field turns red with satz's own sentence and Import stays disabled.
   On "State document" and "Terraform HCL" the Organization field is there, and the
   preview carries `--organization <n>` once it holds a value; on "Live scope" the field
   is gone.
2. **Open.** Open → the folder → Open. The window lands on Overview; the top bar shows
   the file and its directory, with reload, switch and close beside them. The first card
   on the view is the identity card: whose estate it is, by short name, customer,
   customer id and organization id, read from the file's `params { }` block, then the
   domain, the infrastructure it names and the service account it runs as, each one
   the estate's own answer and an unanswered one saying so; below them whom the live
   calls run as, the deployment mode, the schema with its provider and type count, and
   what the HCL directory holds.
   The sidebar carries the owed count on Overview and the unanswered count on Decisions.
3. **Read what is left.** The Overview's "Still to do" card lists a row per thing and
   nothing else. An estate made in a folder outside any repository carries "The estate
   is not in a git repository" first; "Create the repository" streams `git init -b
   main`, `git add -A` and the commit into the log and the row goes (with no git
   identity configured, the log ends in git's own refusal and the row stays). Answer a question (step 4) and the questions row loses one; answer the
   last and the row goes. Point the estate at an empty `schema_dir` (step 9) and the
   schema row appears with "Run update-schema" on it. An estate that owes nothing shows
   no card of rows, and the top bar's status turns to the green check mark, "Nothing still
   to do"; with something owed it carries the count, and pressing it opens the Overview.
4. **Answer a question.** Decisions → the first open question: the primary button reads
   Accept and Skip stands beside it. Type into the field: nothing is written, and the
   button still reads Accept. A list question that offers nothing — the access-approval
   pack's `access_approval_notification_emails` on an estate that uses it — is a tag
   list with "no default — at least one value is needed" and Accept disabled; one address
   and Enter adds the badge and writes nothing, then Accept writes
   `access_approval_notification_emails = ["…"]`, a list of one. Accept: the toast says "1 answer written"; the file has one new line in
   `params { }` (`git diff` shows nothing else: no rewritten line, comments and alignment
   intact); the question count on the sidebar drops by one; a message the transpile had
   raised for that param is gone from the drawer; the card is on the question that
   followed, and the answered one has left the list. Press Back: the switch goes on and
   the card returns to the question just answered, its badge reading "answered: …", its
   primary button reading Next and no Skip. Type into the field: the button reads Accept;
   restore the value and it reads Next again. Press Next: the card moves on and nothing
   is written. Shrink the window's height until the question does not fit: the question
   scrolls and the bar with Back, Skip and the primary button stays below it.
5. **Switch the map on, then a pack.** On the skeleton: Presets → "Switch the map on" →
   the line `use "presets/estate-map.satz"` is uncommented and the map's questions are
   open. Switch the budget pack on → `use_budget = true` lands and satz uncomments
   `use "presets/organization-budget.satz" when use_budget`; switch it off →
   `use_budget = false` and the line stays active, the badge reading "active" without
   the fill. Switch the billing permissions on → refused: the toast and the drawer carry
   satz's sentence naming the security-group models it needs, and the file is as it
   was. The audit-log archive card is a block across the grid with the central alerts
   and Sentinel hung below it and the findings mail below the central alerts, each with
   the phase it left as a caption; Sentinel's connector is dashed and names the params
   it reads. Switch the archive on, then the central alerts; switch the archive off →
   refused, naming the central alerts that need it, and the file is as it was. Narrow the window to its minimum and widen it again: the connectors stay joined to
   their cards.
6. **Edit an attribute.** Estate → Resources → a resource → a string row → change it → Enter.
   The toast names the file; the line shows the new value with its `=` column where it
   was; the rest of the file is byte-identical.
7. **Type a brace.** Estate → Params → a text row in value mode → type `{x}` → the field turns
   red with "braces interpolate in a Satz string — if `{x}` is what you mean, write
   that param by hand" and nothing is sent; the source-mode toggle is where an
   interpolation is written.
8. **Break a value.** Estate → Params → source mode on a row → replace the value with a
   bare name nothing binds → Enter. The toast says "not written — line N: …"; the drawer
   shows the check's message at that line, source "check", and it stays after the
   reload; clicking it in the drawer opens Estate → Resources with the node at that line
   selected; the file is byte-identical to before.
9. **Missing schema.** Point a copy's `schema_dir` at an empty directory and open it:
   the Overview carries the schema row and its "Run update-schema", the identity card
   says "none in <dir>", and Estate → Resources locks every row with "no schema".
10. **The palette and the two halves of the bootstrap.** ⌘K opens the commands palette over
    whatever destination is showing; Escape closes it. Apply → Every change → 1 · Check →
    `update-prerequisites` runs `--report-only` and prints the gap; where the transpile
    found one, the Check card offers "Write them into the estate" and the toast counts the
    lines written. Apply → `apply`, `migrate` and `bootstrap` offer "Run in terminal" and
    no Run; in the palette "Open in terminal"; `bootstrap --dry-run` runs here. Every
    command's line in Apply, and the palette's command line, carries the copy button
    ("Copy the command for a terminal" on hover); pasted into a terminal in another
    directory, the line runs — `questions` prints its report there (`--out -`). **Do not
    run a real `bootstrap`** against an organization you are not prepared to change.
11. **Leave the estate, two ways.** The top bar's "Switch estate" returns the window to
    the Start screen with the Open door showing and the estates it found listed; "Close
    estate" returns it there as it stands. Either way the sidebar carries Settings alone.
    While a command runs — start `plan` from Apply — both buttons are disabled and their
    tooltip names the command; after Cancel, or once it has ended, they are enabled again.
12. **Set an agent up on the estate.** Agent → the lead card says the app runs no model
    and that the ceiling bounds the satz server only, with "Settings: <ceiling>" as a
    badge, and each client card shows the block satz printed with its notes under it; the
    Claude Code card reads "not configured". "Configure Claude Code" → the toast is satz's
    line, `.mcp.json` is beside the estate's `config.toml`, its `mcpServers.satz.args`
    holding the estate's directory and that ceiling, and the card reads "configured:
    <ceiling>". Press it again → "unchanged" and the file's mtime does not move. Lower the
    ceiling in Settings → Save: `.mcp.json` is unchanged. Agent → the Claude Code card
    reads "configured: <the old ceiling>" in the block in the warning color, naming the file and
    both ceilings, with "Replace it"; "Replace it" writes the new ceiling into the file
    and the card reads "configured: <new ceiling>". With the ceiling at `read`, answer a
    question in Decisions: it is written, since the window's own `satz mcp` runs at
    `read,write`. Put `{` in the file and press
    "Configure Claude Code" → satz's refusal says it is not valid JSON, no run is offered,
    and the file is untouched. "Copy" puts the block on the clipboard. "Open in claude" → a
    terminal opens in the estate's directory with Claude Code running, and `/mcp` there
    lists the satz server. Clear the agent command in Settings → Save → the button reads
    "No agent configured" and is disabled; set it to a name nothing installs → the field
    turns red under Settings and the button raises an error toast naming it.
    **Do not press "Configure Claude Desktop"** on a machine whose Claude Desktop
    configuration you are not prepared to have satz's key merged into.
13. **A satz newer than the build, and the release looks.** At launch the window title
    reads `satz-studio <version>`, and Settings → the satz card says what the satz check
    and the satz-studio look found (with `self_update_frequency = "never"` in
    `~/.config/satz/satz.toml`, the card says the satz check did not run and why). Write a
    script that answers `--version` with a version one patch past the build's satz (the
    version `vendor/satz/Cargo.toml` names, X.Y.Z below) and hands everything else to the
    installed satz — `#!/bin/sh`, then `if [ "$1" = --version ]; then echo 'satz
    X.Y.Z+1'; else exec ~/.local/bin/satz "$@"; fi` — make it executable, and set it as
    the satz binary in Settings → Save. The notice banner names that version and the
    build's satz and says it is a patch release, with the satz-studio look's sentence under
    it; the Open door opens the smoke estate's copy. "Dismiss" → the banner goes and
    `settings.toml` reads `dismissed_satz = "X.Y.Z+1"`. A second script like it answering
    `satz X.Y+1.0`, set as the satz binary → Save: the notice is back and says it is a
    minor release. Clear the path → Save, and the installed satz is in use again.
14. **Export the decisions.** Documents → the "Decisions sheet" card offers the
    formats `satz questions --help` lists (`text`, `markdown`, `pdf`, `json`, `xlsx` at
    the pinned satz), on `markdown` with nothing under it, on `xlsx` with satz's line "a
    workbook: the catalog a customer fills in and sends back". "Export…" → the save
    dialog opens in the estate's directory on `<estate>-decisions.md` → Save: the log
    shows the `satz questions … --format markdown --out …` line, the toast names the
    file, and it opens in the application the system gives Markdown. Pick `xlsx` →
    Export… → Save: the workbook opens in the spreadsheet application. Answer a
    question, then "Export again": the same file is written over and opens with the
    answer in it.
15. **Review a pack, then place it.** Copy
    `crates/satz-studio-core/tests/fixtures/review/team-access.satz` to a scratch folder
    and open the estate step 0 created, whose library is its own. ⌘K → "Review a pack for the preset library" → "Choose a pack…" →
    the copy. The toast reads "the pack does not clear the bar yet" with its errors
    counted, and the drawer opens with them — not formatted and the membership among them
    — and the notes, each from `satz review-preset`. Close the palette and click the membership in
    the drawer: the palette opens on the review with the membership's line marked in the pack's text. The Upstream card
    says sending it is manual until satz ships contribute-pack, the clean-review
    line in the error color; "Copy the path" puts the path on the clipboard, "Open
    the folder" opens the scratch folder. The Private card names
    `<presets_dir>/team-access.local.satz`; "Place in the library" → the toast names
    the file, the review now names the placed file, and the Private card says it is the
    library's own. Edit the scratch copy, review it, and place it again: refused, the
    fork in the library holds other text. "Close": the card's review and the drawer's
    review messages go. Review `vendor/satz/presets/organization-budget.satz`: "the
    pack clears the bar", the drawer stays closed.
16. **Read the interfaces.** Open the copy's `showcase.satz` → Estate →
    "Interfaces (6)": the core card lists `infra_folder` and the other core exports,
    `folders` and `buckets` with a `map · <type>` badge; `audit` carries the `common` badge;
    `archive` reads "uses audit" and its `archive_project_id` an `attach
    google_project_iam_member` badge; `orders-events` and `billing-events`, which the
    showcase's top-level `each` writes, carry no `common` badge, read "uses audit" and
    export `topic`; `reports-bucket` and `scratch-bucket`, the `bucket` interface of
    `showcase-bucket.satz` once per named use, carry no `common` badge, read "Of the
    named use reports" and "Of the named use scratch" and export `bucket_name` and
    `bucket_location`. Last, the card "Lists that take entries" carries the list param `event_topics`
    with the badge `key name`, its entry count, `showcase.satz:<line>`, the fields
    `name ~ [a-z][a-z0-9-]*, retention ~ [0-9]+s` and the description the showcase gives
    it, over its entry table: the columns name, retention, subscription, dead_letter; the
    rows `orders` and `billing`, `billing`'s retention `604800s` in the secondary color;
    Edit and Remove on each; "Add entry" under it.
17. **A workload estate's needed roles.** Copy `crates/satz-studio-core/tests/fixtures/workload/`
    beside satz's `tests/corpus/project/interface.satz`, its `config.toml`'s paths made
    absolute, and open `workload.satz`. Overview → the Kind row reads "Workload estate";
    the Prerequisites row reads "Roles are the organization's to grant" and "Needed
    roles". "Needed roles" → the dialog shows a progress bar, then the estate account,
    "On the project" with `roles/storage.admin` and the others, "On the folder" with
    `roles/resourcemanager.folderAdmin or roles/resourcemanager.folderCreator` for
    `google_folder`, and "APIs on the delegation's infrastructure project" with
    `storage.googleapis.com on acme-infra-001`. "Copy" → the toast reads "Copied", and the
    clipboard holds the account's line and one line per role and per API. "Still to do"
    has no item about roles; Apply's Check card reads "APIs declared".
18. **Scan the estate's own resources.** In the same copy, before a transpile: Security →
    the card says nothing is transpiled yet and "Scan" is not offered. Apply → run
    `transpile`, then Security → "Scan": a progress bar, then the card counts the scan,
    and each resource with a failed check is a row with "declared at workload.satz:<line>"
    and its checks, each with Checkov's id and words. "Guideline" opens Checkov's page.
    With no `checkov` on `PATH` and no `uvx`, the card shows satz's refusal naming both.
19. **Edit a list's entries.** Open a copy of `showcase.satz` → Estate → Params: the row
    `event_topics` holds the entry table, not a source field. "Add entry" → name `audit`,
    retention `60` → Add stays in the dialog with "satz refused:" and the pattern
    `[0-9]+s`, and the file is unchanged; retention `600s` → Add closes the dialog, the
    estate reloads and `audit` is a row. Edit on `orders` → retention `3600s` → Save:
    the row reads `3600s` and `orders-audit` is still its subscription. Edit on `audit`:
    its name stands locked under "name (names the entry)"; "Rename key…" shows the
    warning, "Rename" unlocks it → `audit-log` → Save renames the row. Edit on
    `audit-log`, empty retention → Save: the cell reads `604800s` in the secondary color
    and the key is unchanged. Remove on `audit-log` → the dialog asks →
    Remove: the row is gone. Estate → Interfaces → "Lists that take entries" shows the
    same table under `event_topics`, and `reports.bucket_archives` with "No entry yet."
