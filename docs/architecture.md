# satz-studio architecture

What satz-studio is built of and how its parts run, for people changing it. The
decisions behind the shape are in [`adr/`](adr/README.md).

## 1. Goal

satz-studio is a desktop app over [satz](https://github.com/tjirsch/satz). It runs the
interview satz's packs declare, edits the pack choices (the estate map) and the values
in the estate files through typed fields, runs satz commands, and sets an external agent
up on the estate and starts it. It runs no model itself
([ADR 0020](adr/0020-the-agent-is-an-external-client-that-studio-configures-and-starts.md)).
It edits what exists — an answer, a pack choice, an attribute value. Resources and
blocks are neither added nor removed.

## 2. Constraints

- **satz owns the estate.** The writers for answers (`satz_interview`), for pack
  switches (`satz_add_preset`, `satz_remove_preset`), for an entry of a list a pack
  declares (`satz_add_entry`, `satz_set_entry`, `satz_remove_entry`), for the prerequisites
  (`satz_update_prerequisites`) and for
  import ids (`satz adopt --execute --import`, the command a pack's notice names) are
  satz's; the app calls them, inside the delegated-write discipline of section 4b, and
  never re-implements them. What the app writes itself is one value inside its span,
  checked by `satz transpile --check` before it replaces the file. Beside the estate file
  it writes a reviewed pack into the estate's library as `<stem>.local.satz`
  (`review::place_private`, under the same lock and checked the same way), a new pack of
  the repository's own into `packs_dir` (`workload::create_pack`, under the same lock) —
  no `use` line: that line is the estate author's to write ([ADR
  0038](adr/0038-the-app-writes-no-use-line-and-shows-the-one-satz-names.md)) —, a palette
  command's report into `reports_dir()` (read into the log and removed), and satz's
  verified installer script into a temporary directory of its own (`satz::install`).
- **The app never touches `hcl_dir` or `interfaces_dir`.** The HCL code and the
  outgoing interface folders satz writes for other estates to read (`interfaces/outgoing/`)
  are satz's output, and the incoming interface folders an estate was given
  (`interfaces/incoming/`) are the estate's; the app reads the estate's `config.toml` to
  learn where they are and leaves both alone. The app does not write `config.toml`
  either; satz does, when the operator adds or removes a pack source (`satz pack-source
  add`, `satz pack-source remove`, its `[[pack_source]]` entries).
- **One identity per estate.** Every open estate has its own `satz mcp` child; the
  identity its live tools run as is what `satz_open` returned (`runs_as`), shown in the
  Overview's identity card and configured nowhere.
- **Fail fast, no degraded modes.** A satz older than `MIN_SATZ` is refused at startup;
  a settings file that does not parse, or holds a key the app does not read, is a
  full-screen refusal that names the file, each line it refuses and the documentation of
  the keys; a `schema_dir` without
  a schema is `SchemaStatus::Missing`; a file that changed on disk under an edit is
  refused, never merged; a JSON field satz removed fails the deserialization.
- **A refusal offers what can be done about it.** `SatzError::TooOld` carries the PATH of
  the binary it refused, so the banner and Settings can run `satz self-update` on that very
  binary — a too-old satz updating itself is the only way out of the refusal without
  leaving the window. satz owns its updater (it checks GitHub, verifies the sha256 sidecar
  and runs the installer), so the app runs the command and shows what it said rather than
  fetching anything; it passes `--no-open-readme`, because a successful update otherwise
  opens the documentation site in a browser, which is right on a terminal and wrong under a
  window. The operator's own `self_update_frequency` is never written. On Windows
  `satz self-update` checks but refuses to install, so there the update is satz's
  PowerShell installer, run by the app into the folder of that binary. With no satz at all,
  the banner and Settings run satz's own installer (`satz::install`, below). The app does
  not update ITSELF. It looks for a newer satz-studio release
  and offers its page.
- **The app copes with a newer satz and tells the operator**
  ([ADR 0014](adr/0014-a-newer-satz-is-a-notice-and-the-app-looks-for-releases.md)).
  `MIN_SATZ` is the oldest satz this build works with, and a satz below it is the one
  run-time refusal. `SatzBinary::built_against()` is the satz the build is built and tested
  against — the version of the submodule, read from its manifest as the crate builds —
  and `ahead_of_build()` says whether a located satz is past it by a patch or by a minor,
  satz's own reading of a release (satz ADR 0010, `vendor/satz/docs/adr/`): a minor is one
  after which an estate may need edits, be refused, or plan differently. A newer satz is
  `SatzStatus::Located` and every estate opens; the banner states the gap until the
  operator dismisses it for that version (`Settings.dismissed_satz`). Nothing refuses a
  newer satz, because CI installs the NEWEST satz release: on the day after a
  satz release every test that locates the real binary sees a newer satz, and a red run
  then is the alarm answered with a satz-studio patch release.
- **`MIN_SATZ` rises for a reason, not with the pin.** It may sit below the submodule's
  satz; `min_satz_is_not_newer_than_the_submodule` holds it at or below. It rises only
  when (1) a satz release breaks the app, which a satz-studio patch release answers the
  same day, or (2) the app starts using something a later satz introduced — a flag, a
  tool, a report field — whose tests are what make that version the requirement. A routine
  pin bump moves the submodule and the recorded reports and leaves `MIN_SATZ` alone:
  raising it with every bump would refuse a satz the app still works with and send the
  operator to update for nothing. The accepted cost is that the minimum is not run against
  itself: satz keeps only its five newest releases, so CI cannot install the minimum to test
  it, and the minimum rests on (1) and (2) rather than on a run against that exact
  version.
- **The app looks for releases on its own, once per launch** — never on a timer, the
  result kept for the session. It reads the latest satz-studio release from GitHub
  (`github::look_for_studio_update`) and runs `satz self-update --check-only` on the satz
  in use, because satz owns its updater. The satz check is skipped when the operator's satz
  config (`~/.config/satz/satz.toml`) says `self_update_frequency = "never"`: satz may not
  look unprompted, and the app does not look on its behalf. The window title carries the
  app's version and "update available" for either release; Settings is where either is
  acted on — the release page for satz-studio, `satz self-update` for satz — and the
  banner offers the satz-studio release while it names a newer satz. A look that fails says why in Settings and raises no toast.
- **Privacy.** The repository is public with its history: example values only, satz's
  gate on every commit. The app holds no sign-in and keeps no conversation: what it
  writes itself outside an estate is the settings file, the one-shot scripts it opens in
  the terminal (`<data dir>/satz-studio/run/`, each kept for a day and deleted by a later
  launch — `src/scripts.rs`), a palette command's
  report under `reports_dir()` while the log reads it, and satz's installer script in a
  temporary directory of its own while it runs. What satz writes outside an estate at the
  operator's request is the client's configuration file (`satz mcp-config --write`,
  section 4c), the decisions sheet at the path the operator chose, and a pack published
  into a folder source (`satz publish-pack`).
- **Offline tests.** Every unit test runs against
  `crates/satz-studio-core/tests/fixtures` and the pinned
  `vendor/satz`; the tests that drive the `satz` binary need it installed. Nothing needs
  a network or a sign-in.

## 3. Modules

Two crates in one workspace, satz pinned once as the submodule `vendor/satz`
([ADR 0002](adr/0002-a-separate-repository-with-satz-pinned-once.md)).

### `crates/satz-studio-core`: the headless half

| module | responsibility | main public types |
|---|---|---|
| `src/estate.rs` | an estate directory as satz sees it: `config.toml` read into `ToolConfig` with satz's defaults — an omitted `yaml_dir` is `satz`, `interfaces_dir` `interfaces`, `include_dirs` `[".", "satz"]`, `packs_dir` `packs`, each held to satz's `src/settings.rs` at the pinned submodule by a test — and resolved against its own directory; `discover` walks a folder for every `config.toml` (depth 6, at most 200, skipping `hcl/`, `interfaces/`, `target/`, `evidence/`, `node_modules/` and dot-directories); `estates` lists the `.satz` files in `yaml_dir` that declare an `estate`, skipping a checked temp file (`is_checked_temp`); `loader` resolves `use "…"` as satz does (the file's directory, then `include_dirs`); `pack_of_use` names the pack of `packs_dir` a `use` path reads, by the file `loader` would read — the `use` line of a pack is satz's own, `use_line` in `WorkloadPacksReport`; `estate_path` resolves an estate's name as satz resolves one on the command line; `schema_dir`, `presets_dir`, `packs_dir`, `hcl_dir`, `yaml_dir` and `outgoing_dir` (`<interfaces_dir>/outgoing`) are the resolved directories; `params` and `deployment_mode` read the resolved params without a schema, `scope` adds the estate file's own local values to them — what a `{name}` in the file resolves to, and `acknowledged` asks satz's own rule whether those params acknowledge a pack's notice; `HclState::read` answers two facts about `hcl_dir` and no more — `main.tf` is there, so the estate has been transpiled here, and `.terraform` is there, so the tool's init has run | `EstateDir`, `ToolConfig`, `EstateError`, `HclState`, `declares_an_estate` |
| `src/cst/` | the lossless document layer over the vendored tree-sitter grammar ([ADR 0003](adr/0003-the-document-layer-is-the-tree-sitter-grammar.md)); `grammar.rs` exposes the built parser, `build.rs` walks the tree into nodes with byte spans — a header is `estate NAME`, `pack NAME [version "…"] [multiple]` — `multiple` the pack's word that it may be used several times, each a named use (satz's ADR 0109) — or `interface "NAME"`, the header of an interface file satz writes into an interface folder, whose name is kept without its quotes and is no value; a `params { … }`, an `inputs { … }` and a `locals { … }` block (a file's local values, satz's ADR 0105) are three node kinds with the same entries — no resource, and no edit targets a local value — and `when [not] NAME` on an attribute or a block is that node's `Cond` — its span, its name, whether it is negated — which the model carries as written (`AttrRow::when`, `ResourceNode::when`), the edit's proof compares, and no edit writes; a `use` carries `named NAME` where it is a named use (`NodeKind::Use::named`, `UseLine::named`) — `uses.rs` and `render.rs` read the pack lines and write values | `Cst`, `Node`, `NodeKind`, `Span`, `UseLine`, `UseState`, `TypedValue`, `StyleCtx`, `scan_uses`, `render_value`, `style_of`, `grammar::language` |
| `src/edit/` | the edit primitives and the write discipline (section 4b): `apply.rs` the splice and its proof, `commit.rs` the temp file and the rename, `check.rs` the two checkers, `snapshot.rs` the delegated write — `delegated_write` is the write lock, the record and `Snapshot::delegate` with `McpChecker`, the one path every delegated write of the app takes | `Edit`, `EditSession`, `Proposed`, `Committed`, `Rollback`, `Checker`, `CheckFailure`, `McpChecker`, `CliChecker`, `Snapshot`, `Delegated`, `NotLanded`, `Cause`, `Restore`, `delegated_write`, `sha256_hex` |
| `src/schema.rs` | the provider schema as `satz update-schema` writes it, the types lifted from satz's `src/schema.rs`; `load_all` reads every `*.json` in `schema_dir` and is `SchemaError::Missing` for a directory that is absent or holds no resource type; `AttrType` decodes Terraform's type expression and prints it in Terraform's spelling | `ResourceRegistry`, `AttrType`, `BlockSchema`, `AttributeSchema`, `SchemaError` |
| `src/model/` | the view model, built pure and rebuilt after every commit and reload: `outline.rs` classifies the blocks as satz's `EstateResolver` and `is_child` do, `params.rs` joins the `params { }` block with the questions — a dotted param whose first part names a top-level `use … named <name>` belongs to that named use (`ParamRow::named`, a `NamedUse` with its name and path; satz's ADR 0109) and is joined with the use's question by its dotted subject, a `p = none` is `SourceValue::None`, declared with no value (satz's ADR 0106), and a `locals { }` block is never a row — and holds `answer_kind`, the shape an interview answer is typed in — satz's own, read off the report (for a param every file declares `none`, the shape satz reads from where it is read, its ADR 0108), else text, `value.rs` decodes a string as satz's lexer reads it, and `hcl_blocks` reads the file's `hcl` statements with whether each carries a `trust` reason. The packs are satz's `PacksReport`, carried as `satz_presets` returned it, with the phase comment above each `use` line by its number ([ADR 0018](adr/0018-the-packs-view-shows-satzs-pack-graph.md)) | `EstateModel`, `ResourceNode`, `ResourceKind`, `AttrRow`, `ParamRow`, `NamedUse`, `ParamKind`, `SourceValue`, `StrPart`, `EditMode`, `HclBlock`, `SchemaStatus`, `answer_kind` |
| `src/entries.rs` | a list with an `entries` statement as the window edits it ([ADR 0040](adr/0040-a-value-is-edited-over-its-grammar-node-and-a-list-with-entries-through-satz.md)), pure: `EntryList::build` joins `satz interfaces`' declaration and resolved rows with the estate's own value of the list (`SourceValue::Obj` carries an object's keys and values) and the contributions `EstateDir::contributions` reads through satz-core's `estate_contributions`, into columns — the key first — and rows whose `Origin` is the estate's own, a pack's contribution or neither, each cell written, a default or a read kept as written; `commented_items` says which items hold a comment; `Form` is a dialog's fields, and `add_args` and `set_args` work out the arguments of `satz_add_entry` and `satz_set_entry` from it — only what changed, an emptied field unset, a new key the `rename` only once the form unlocked it | `EntryList`, `EntryRow`, `Origin`, `Cell`, `Form`, `Input`, `Contributed` |
| `src/git.rs` | what `satz merge-presets` needs from git: it edits the estate file in place and asks `git status` in the estate file's directory for the undo, refusing outside a work tree or without git. `WorkTree::read` asks `git rev-parse --is-inside-work-tree` in that directory — a repository above it counts — and answers `Inside`, `Outside` with git's own words, or `NoGit`; `init_steps` are `git init -b main`, `git add -A` and one commit naming the estate; `run` streams one git command's lines and is cancellable | `WorkTree`, `GitError`, `init_steps`, `run` |
| `src/satz/binary.rs` | where satz is and which version: the Settings override, `PATH`, `~/.local/bin/satz` (`satz.exe` on Windows — `home_bin_dir` and `in_dir`, the folder the installer writes too); the gate that refuses a satz older than `MIN_SATZ`, the oldest satz this build works with; `built_against` is the submodule's satz version, and `ahead_of_build` reads a satz past it as a patch or a minor ahead and refuses nothing | `SatzBinary`, `MIN_SATZ`, `Ahead` |
| `src/satz/self_update.rs` | what `satz self-update --check-only` printed, read narrowly: the `Latest version:` line against the version of the satz asked, and the `Release:` line when there is one — an output without the line is an error quoting it; `unprompted_checks_allowed` reads `self_update_frequency` from the operator's `~/.config/satz/satz.toml` as satz reads it, a missing file or key being `always` and a file that does not parse an error; `home_dir` is the home directory satz keeps its config under on every platform — the profile folder on Windows, where no `HOME` is set — which the launch check and the `~/.local/bin` lookup both read | `SatzRelease`, `read_check`, `unprompted_checks_allowed` |
| `src/satz/install.rs` | satz's own cargo-dist installer, for an operator with no satz and, on Windows, for an update: `Installer` names the two — `satz-installer.sh` under `sh`, `satz-installer.ps1` under `powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -File` — with their `.sha256` sidecars, and `for_this_system` picks one. The installer and its sidecar are the assets of ONE `releases/latest` object, so a release published between two downloads cannot pair them; `VerifiedInstaller::verify` is the only way to hold the script, and only on a matching SHA-256; `run` writes it under its asset name into a private temporary directory and runs it with `SATZ_INSTALL_DIR` naming the folder the caller gives, `SATZ_NO_MODIFY_PATH=1` (the installer otherwise adds its folder to `PATH` in the shell profiles or the Windows user `PATH`, and `locate` searches `~/.local/bin` without it) and stdin closed, streamed and cancellable | `Installer`, `VerifiedInstaller`, `InstallError`, `fetch_verified` |
| `src/satz/export.rs` | the decisions sheet and the workbook: `formats` reads the values of `--format` from the installed satz's `satz questions --help` — the `Possible values:` block, each with satz's own line — and a help without one is an error, never an empty list; `args` is `questions <estate> --format <format> --out <file>` and nothing else; `destination` gives a chosen path the format's extension when it has none, so the file the app opens is the file satz wrote; `written` refuses a file that is missing or empty after a clean exit | `QuestionsFormat`, `formats`, `parse_formats`, `args`, `destination`, `written` |
| `src/satz/cli.rs` | `satz --config <dir> <args…>` in the estate's directory, stdout and stderr streamed line by line and cancellable, by the one streaming helper the installer's run shares; `help` reads a command's long help; `json_report` runs a reporting command with `--format json` and an `--out` of its own and types the file it wrote; `json_verdict` does the same for a command whose exit status is a verdict on what it judged (`review-preset`), returning the report with the status, and a non-zero exit that wrote no file is an error; `json_stdout` reads a report a command prints as JSON on stdout with `--format json` and no `--out` (`scan`, `pack-source list`, `get-pack`, `update-pack`, `detach-pack`, `publish-pack`), with the exit status beside it, and a non-zero exit whose stdout is no report is an error carrying stderr; `run_in` is the same streaming without a `--config`, in a working directory of its own, for the one command that runs before a `config.toml` exists; `output` runs a command to its end with both pipes held whole, for one whose whole output is the answer, and `help` is that call with `--help` | `SatzCli`, `CliLine`, `Output` |
| `src/satz/import.rs` | `satz import` as a typed thing: `plan` decides from the directory alone whether `satz init` runs first; `ImportShape` picks the flags and `ImportOptions::argv` renders only the chosen shape's; `satz_files` / `written_since` read back what the run wrote; `ImportReport` splits satz's report into sections | `ImportShape`, `OnCollision`, `ImportOptions`, `ImportPlan`, `Written`, `ImportReport` |
| `src/satz/init.rs` | `satz init` as a typed thing: `InitOptions` renders the flags it was given to argv and passes nothing for a field left blank, so a blank field is the instruction to derive; with `--from` it sends the interface folders and `--name` and none of the organization's flags; `check_target` refuses a directory that is not there; `existing` names what a directory already holds that the run would meet (`config.toml`, `.gitignore`, the estate files of its `yaml_dir`, an earlier copy of a `--from` folder), and `force` sends `--force`; `refusal` is satz's first `error:` line of a refused run; `created` reads what a finished run left, because `init` names the estate file after a customer id it may have derived and the name is not knowable in advance | `InitOptions`, `check_target`, `existing`, `refusal`, `created` |
| `src/satz/mcp.rs` | one `satz mcp` child per estate, spoken to with rmcp over stdio; every rmcp type stays inside this file. A tool's refusal is a `ToolOutcome` with `is_error`; a JSON-RPC `invalid_params` error in place of a result — a tool name satz does not serve — is `SatzError::InvalidParams` naming the tool | `McpSession`, `ToolOutcome` |
| `src/satz/timeout.rs` | the time limits on the calls to satz that are bounded by nature and hold the write lock or keep the window waiting — `VERSION` for `satz --version`, `OPEN` for each of the MCP `initialize` and `satz_open`, `CHECK` for the check of a write — and `within`, which answers `SatzError::TimedOut` naming the call and the limit once it has passed (section 4b) | `VERSION`, `OPEN`, `CHECK`, `within` |
| `src/satz/session.rs` | one session per open estate: the CLI runner, the MCP child rooted where `satz mcp-config` roots a client's server and started at `Allow::STUDIO`, the write lock every writer takes, the identity from `satz_open`; `apply` and `bootstrap` as a one-shot script in the OS terminal, its paths single-quoted for `sh` (`sh_path`) and double-quoted with `%` doubled for `cmd.exe` (`cmd_path`) | `EstateSession` |
| `src/satz/reports.rs` | serde mirrors of what a reporting command writes with `--format json` and satz returns as `structuredContent`: unknown fields ignored, missing required fields fail; the questions report round-trips a recorded output of the pinned satz. `Finding` is satz's own list of what the transpile found after the front end — a `CompileSummary` carries the warnings and infos it did not refuse on, a `Refusal` the ones it did; `kind` is the kebab-case word satz writes, kept as a `String` so a kind satz adds is carried instead of failing the result. `NoticeRow` is what a pack asks to be run once it is on, with the param that acknowledges it; `severity` is required and typed — `error` is the one that holds up every command writing to the organization — so a notice without one, or with a word satz adds, fails the report rather than reading as one that holds nothing up, and an interview report without `notices` fails too. A `QuestionRow` carries `required` for a choice and `empty` for a question that says what `""` means, and for a question of a named use (satz's ADR 0109) its `named` use and the pack's own name of its `param`, its `subject` being the dotted name the estate binds and an answer is keyed by — `group()` is the heading satz's interview puts the question under, the pack or `web — packs/vm.satz`, and `label()` the name it is shown by; a `NoticeRow` of a named use carries its `named` and the dotted `param`, an `Unmanaged` line its `named`, a `RequestRow` of a named use's list its `named` and the dotted `param` `satz_add_entry` takes, and a `ScanFinding` the `named` use that wrote the resource; a choice that is not required is answered `NO_BRANCH` (`none`, every option `false`) as well as by an option, `bound_option` and `bound_label` read which one an answered choice carries, and `shown` writes an empty answer with its meaning beside it, as satz does. `PacksReport` is `satz_presets`: one `PackRow` per node of satz's pack graph — its role, gate, answer, default and value, where its `use` line stands (`PackLine`, at its line number), whether it creates its resources (`deploys`), what it `requires` (each a `Requirement` with `met`), what it is `required_by` and `excludes`, its notices, what it `contributes` to another pack's list params and the transpile's messages about it — the `use` lines the graph does not know, the `use` lines of the interface files satz wrote for the organization's estate (`interfaces`), and the messages with the pack as `subject` and the command that answers each as `fix`. Every field satz always sends is required, and a line state satz adds fails the report; it round-trips a recorded `satz presets --format json` of the smoke estate. `AddPackArgs`, `RemovePackArgs` and `PackChange` are the arguments and the result of `satz_add_preset` and `satz_remove_preset`. `MergeReport` is `satz_merge_presets`: its events (`MergeEvent`, tagged by `kind`; an event kind satz adds fails the report, an outcome word satz adds is carried), its `MergeCounts`, `attention` and the notices it opened; `lines()` is the report as the command log shows it, in sentences; it round-trips a recorded merge of the smoke estate. `PackReview` is `satz review-preset --format json`: the pack, the estate it was folded into, the resources it writes (`emits`) and its messages, every field required; `passed()` is satz's verdict — no message is an error; it round-trips two recorded reviews of the pinned satz, one clean and one broken. `InterfacesReport` is `satz interfaces --format json`: every export (`ExportRow` — its interface, absent for a core export, `how` as `ExportHow`, a word satz adds failing the report, the value, the type of an `all` map, the targets, the attach points, the description and `file:line`) and every interface (`InterfaceRow` — `common`, `uses`, the count of its own exports, `file:line`, and `named`, the named use whose interface it is, sent only for one); `core()` and `of(name)` select the rows; `list_params` is every list param (`RequestRow` — the list param, the field that keys an entry, the fields an entry may carry, the pattern the whole of a field's value matches where the `entries` statement sets one (`patterns`; `fields_shown()` writes `<field> ~ <regex>` as satz's text report does), the entries it holds, the description and `file:line`); it round-trips a recorded report of the smoke showcase. `PrerequisitesResult` is `satz_update_prerequisites`: the report and the lines written; `PrerequisitesReport` reads `workload` and, for a workload estate, `needed_roles` (`NeededRole` — where it is granted as `RoleScope`, the roles any one of which meets it, the permission, the resource types) and `needed_apis` (`ApiNeed`, on the delegation's infrastructure project), all required, so a report of a satz before 0.110.0 fails; `needed_by_scope()` groups the roles in reading order and `needed_text()` is the plain-text list the Overview copies; it reads a recorded report of the workload fixture (`tests/fixtures/workload/`). `PacksReport::works_in` is the `EstateMode` satz names for the estate, and `has_presets()` — an organization's estate, or any estate whose report holds a pack — is the rule the Presets destination and the compliance commands are shown by. `AddEntryArgs` and `EntryAdded` are the arguments and the result of `satz_add_entry`. `WhoamiReport` is `satz_whoami`: the sign-in, what the estate's live commands run as, the project its calls are billed to, and the permissions tested. `ScanReport` is `satz scan --format json`: Checkov's counts and each failed check (`ScanFinding`) with the Satz line that declared its resource | `QuestionsReport`, `QuestionRow`, `InterviewArgs`, `InterviewReport`, `NoticeRow`, `PrerequisitesResult`, `PrerequisitesReport`, `NeededRole`, `RoleScope`, `ApiNeed`, `OpenReport`, `CompileSummary`, `Finding`, `FindingSeverity`, `Refusal`, `PacksReport`, `PackRow`, `PackRole`, `PackLine`, `Requirement`, `RequirementKind`, `Unmanaged`, `AddPackArgs`, `RemovePackArgs`, `PackChange`, `MergeReport`, `MergeEvent`, `MergeCounts`, `PackReview`, `InterfacesReport`, `ExportRow`, `ExportHow`, `InterfaceRow`, `RequestRow`, `EstateMode`, `AddEntryArgs`, `EntryAdded`, `WhoamiReport`, `ScanReport`, `ScanFinding` |
| `src/satz/review.rs` | `satz review-preset` and the two places a reviewed pack goes ([ADR 0019](adr/0019-the-pack-review-runs-the-cli-and-places-a-private-pack-as-a-local-fork.md)): `review` runs `satz --config <estate dir> review-preset [--against <estate>] --format json --out <file> -- <pack>` through `json_verdict` (the pack after the word that ends the options, `END_OF_OPTIONS`, so a path that starts with `-` is the pack and no flag), holds the exit status to the report's own verdict (`SatzError::Verdict` when they disagree) and keeps the bytes it judged, refusing a pack that changed while satz read it; `diagnostics` turns each message of `satz review-preset` into the app's message at its `file:line`. `local_name` is `<stem>.local.satz` — a `.local.satz` keeps its name, a `.diff.satz` is refused — and `upstream_name` is `presets/<stem>.satz`. `place_private` writes the reviewed bytes into `presets_dir` under that name: refused when the pack changed since its review or the library is missing, nothing written when the file holds these bytes already, refused when it holds anything else; the file is created with `create_new`, the estate is checked with it in the library, and a refusal or a checker that could not run removes it again | `ReviewedPack`, `review`, `review_args`, `diagnostics`, `local_name`, `local_target`, `upstream_name`, `place_private`, `Placed`, `PlaceError` |
| `src/satz/mcp_config.rs` | `satz mcp-config <estate> --client <client> --allow <ceiling>`, which is where the configuration an agentic client reads comes from: `args` is that argument vector, with `--write` for a write and `--write --force` for the one refusal that asks for it; `run` hands back what satz printed, the block on stdout and its notes on stderr; `outcome` is the line a write ended on, for the toast; `refusal` is satz's own stderr where satz refused, unreworded; `force_would_answer` is whether satz's refusal is the one `--force` answers, by the sentence satz prints; `server` reads the one server of the printed block and `root` its `--root`, the root the app's own session takes ([ADR 0022](adr/0022-the-mcp-root-is-the-one-satz-mcp-config-renders.md)); `target_file` is the file satz's notes say a write goes to, and `written` reads satz's key there against the printed entry — absent, the same, another entry, or unreadable ([ADR 0021](adr/0021-the-settings-ceiling-is-the-agents-and-studio-writes-at-its-own.md)) | `Client`, `Run`, `Printed`, `Server`, `OnDisk`, `Written`, `args`, `run`, `outcome`, `refusal`, `force_would_answer`, `server`, `root`, `target_file`, `written` |
| `src/satz/project.rs` | the interface plane through the CLI ([ADR 0023](adr/0023-the-interfaces-tab-reads-and-writes-through-the-cli.md)): `interfaces` is `satz interfaces <estate> --format json` typed as `InterfacesReport`, and `said` is satz's reason when it refuses; `outcome` is the process result of a satz command that writes the estate file as the call of a delegated write reads it — a non-zero exit a `ToolOutcome` with `is_error` and satz's stderr sentence (`sentence`: the banner and `error: ` dropped), a zero exit what satz printed | `interfaces`, `outcome`, `said`, `sentence` |
| `src/satz/scan.rs` | `satz scan <estate> --format json`: Checkov over `hcl_dir`, the report typed and held to the exit status — non-zero exactly when a check failed ([ADR 0035](adr/0035-security-is-a-destination-of-hints-on-the-estates-own-resources.md)) | `args`, `scan` |
| `src/satz/workload.rs` | workload packs and their pack sources through the CLI ([ADR 0024](adr/0024-workload-packs-are-a-tab-of-estate-and-a-workload-estate-has-no-presets-destination.md), [ADR 0030](adr/0030-pack-sources-are-satzs-and-the-window-adds-them-through-satz.md)): `sources` is `satz pack-source list --format json` typed as `PackSourcesReport`, each row's place a GitHub repository or a folder and a row naming both or neither refused; `add_source` and `remove_source` are `satz pack-source add` and `remove`, satz's stdout the answer and its stderr the refusal, a source's name and a pack's id each passed after `--`, the word that ends the options, since an id is a file name in a pack source and a name is typed and either can start with `-` (`positional`; `cli::with_flags` puts the `--format json` the runner adds before that word) — a chosen folder is passed relative to the estate's directory where a relative path exists; `list` is `satz packs --source <name> --estate <the open estate> --format json` typed as `WorkloadPacksReport` — each row with what the pack declares (`PackParam` with its question's prompt and why, `PackListParam`, `PackExport` with its description) and every interface value it reads (`PackRead`) matched against that estate by satz, with the description of the export that gives it (satz's ADR 0100), and the interface folders the estate uses (`InterfaceFolder`: the name, the organization's estate that wrote it, its exports as `FolderExport`, each with its description); `list_local` is `satz packs --local --estate <the open estate> --format json`, the same report over the packs of `packs_dir` alone with no pack source read — no network, `sources` empty, a fetched pack `edited` or `not-checked` by its row's sha256; `get`, `update` and `detach` are `satz get-pack --source <name> --estate <the open estate>`, whose installed packs name the reads the estate does not give, `update-pack` (each pack from the source its `origin.toml` row names, only the ones fetched from one source with `--source`) and `detach-pack` with `--format json`, read from stdout by `SatzCli::json_stdout` with the exit status beside the report — `update-pack` exits non-zero when a pack needs attention, and the two are held together; `create_pack` writes a new pack of the repository's own, `packs_dir/<id>.satz` from `new_pack_text` — refused when the file is there or `new_pack_id` refuses the name — and formats it with `satz fmt`, removing it again when satz refuses it ([ADR 0031](adr/0031-the-pack-review-is-in-the-palette-and-a-new-pack-opens-in-the-systems-editor.md)); `publish` is `satz publish-pack <id> --source <name> --estate <the open estate> [--force] --format json` typed as `Published` — the repository's own pack copied into a folder source after `review-pack`'s bar and recorded as fetched from it (satz's ADR 0099) —, `folder_sources` the sources it writes, and `PublishRefusal::read` reads satz's refusal as another file at the target, the review bar, or anything else | `NewSource`, `NewPlace`, `Which`, `sources`, `add_source`, `remove_source`, `list`, `list_local`, `get`, `update`, `detach`, `publish`, `publish_argv`, `folder_sources`, `published_text`, `PublishRefusal`, `new_pack_id`, `new_pack_text`, `create_pack` |
| `src/satz/mod.rs` | the capability ceiling — `Allow::STUDIO`, `read,write`, is the app's own session's — and the one error type of the driver; `SatzError::Printed` is satz output the app does not read, quoted | `Allow`, `SatzError` |
| `src/agent.rs` | starting the agentic client on the open estate ([ADR 0020](adr/0020-the-agent-is-an-external-client-that-studio-configures-and-starts.md)): `locate` is the configured client's first word on `PATH`, told apart from a line naming none, and `start` runs it in the estate's directory through the one-shot script the terminal hand-off uses, the directory quoted as that script quotes it. The configuration that points it at the estate is satz's, `src/satz/mcp_config.rs` | `AgentError`, `DEFAULT_AGENT_COMMAND`, `locate`, `program`, `script_text`, `start` |
| `src/github.rs` | the latest release of a repository through GitHub's unauthenticated REST API, always `releases/latest` and never a tag; `look_for_studio_update` compares satz-studio's with the running version and downloads nothing; a 403 or 429 from the API is `RateLimited` with the reset, a connection that fails is `Unreachable`, a 404 is `NoRelease` | `Release`, `Asset`, `GithubError`, `StudioUpdate`, `latest_release`, `download`, `look_for_studio_update` |
| `src/editor.rs` | opening a pack's file for its author ([ADR 0033](adr/0033-a-pack-opens-in-the-editor-setting-or-the-systems-text-editor.md)): `argv` is the Editor setting's `words` — or the platform's text editor, `open -t`, `xdg-open` or `notepad`, when it is empty — with the file last; `normalize` resolves `.` and `..` by the path's text and checks the file is there; `validate` refuses a program that is not on `PATH` and is not a program at the path given; `open` starts the command without a terminal and reports one that does not start or exits with a failure, with the last line it wrote to standard error | `EditorError`, `Platform`, `words`, `argv`, `shown`, `validate`, `normalize`, `open` |
| `src/scripts.rs` | the one-shot scripts the app opens in the OS terminal, under `<data dir>/satz-studio/run/`: `fresh` hands out the path of a new one, named for itself by `name` (`<prefix><unix millis>-<process id>-<count>.sh`, `.cmd` on Windows), after `sweep` deleted the ones last written more than `KEPT` (a day) before — a younger one is never deleted, and one that cannot be deleted is logged and left | `fresh`, `name`, `sweep`, `KEPT` |
| `src/settings.rs` | `<config dir>/satz-studio/settings.toml`: a missing file is the first run, a broken one is an error, and so is one with a key the app does not read (`deny_unknown_fields`: the error names the key and lists the ones read), while a key left out takes its default; seven fields and no sign-in among them — the satz path, `dismissed_satz` (the satz release newer than the build whose notice the operator dismissed, which permits and refuses nothing), the MCP ceiling an agent's configuration is written with, `agent_command`, `editor` (the command line a pack's file opens in, empty for the system's text editor), the theme and the folder the Start screen opened last; `data_dir` is where the one-shot scripts go | `Settings`, `Theme`, `settings_path`, `data_dir` |
| `src/diag.rs` | the one type for a message in the window, `Diagnostic`: `Diagnostic::from_finding` turns one of satz's messages into it — the severity mapped, the `kind` carried, a relative file resolved against the estate's directory, the group's header in front of the message — and `parse_satz_output` reads what satz prints: its messages in the layout it gives a reader (a group's title, per message a row of severity, kind, `file:line` and subject with the message and `fix:` indented under it, a block of rows sharing one text, the footer of counts) as one message per row with the same text `from_finding` builds, and around them `file:line: msg`, `satz: line N: msg`, the severity prefixes, the banner dropped, an indented line continuing the one above | `Diagnostic`, `Severity`, `DiagSource`, `parse_satz_output` |

`build.rs` builds `vendor/satz-tree-sitter/src/parser.c` (and `scanner.c` when the
grammar has one) with `cc` into the crate; `COMMIT` beside it names the grammar commit,
and `scripts/sync-grammar.sh` refreshes the copy from a clean checkout.

`Cst::parse` never fails on text satz accepts. Text satz rejects still yields a tree, an
`ERROR` or `MISSING` token becoming an `Error` node where it stands, so a broken file
still shows; the `Err` case is a node kind the vendored grammar produces and the walk
does not map. `Cst::lower` hands the same text to `satz_core::satz::parse`, the
authority on meaning. `scan_uses` yields every `use` line: the active ones from `Use`
nodes, the commented ones from comment nodes in the exact shape satz's `pack_line`
writes (`// use "<path>"[ as <key>][ named <name>][ when <gate>]`, nothing else on the line), each
with the comment block above it as its phase. `render_value` escapes as satz's lexer
reads: `\` as `\\`, `"` as `\"`, a newline as `\n`, `{` as `{{` and `}` as `}}`, because
satz-core reads a doubled `}` as one brace.

### `crates/satz-studio`: the window

Dioxus 0.7 on the webview renderer
([ADR 0001](adr/0001-dioxus-desktop-on-the-webview-renderer.md)), built from the Dioxus
component library and in its look
([ADR 0034](adr/0034-the-window-is-built-from-the-dioxus-component-library.md)): the
library's components, copied in by `dx components add`, are `src/components/`, the parts
of the app's own built from them are `src/widgets/`, and `assets/app.css` lays both out.
The app is run through `dx`, which builds the components' stylesheets into it.
`docs/ui.md` is the window's own page. `src/main.rs` opens the window; `src/app.rs` loads `Settings` (a
file that does not parse is the `Fatal` page), provides the `AppStore` and starts the
app coroutine. State is one `#[derive(Store)]` root in `src/state/mod.rs`, `AppStore`,
with six stores nested in it — `EstateStore`, reset when an estate opens or closes,
`CreateStore`, `ImportStore`, `UpdateStore`, `StudioLookStore` and `InstallStore`; the
fields are listed in `docs/ui.md`. `EstateStore::started` holds the `Running` keys of the
actions a control started and satz has not answered: the click marks the key
(`src/state/running.rs`, `start`) before it sends, so a second click sends nothing; the
estate coroutine clears it when the action ends — inline at the end of the loop's turn,
or, for a command that streams in a task of its own, when that task ends — whatever the
outcome ([ADR 0042](adr/0042-a-control-that-starts-a-satz-command-shows-it-runs.md)).
Every side effect that touches an estate or the satz
the app runs goes through one of two coroutines, and the stores are written from there.
The exceptions write no estate file: the Agent view runs `satz mcp-config` itself
(section 4c), and the Start screen, the review card and Settings open the OS's file
dialogs and folders from the view.

- **the app coroutine** (`src/state/app_actions.rs`, `AppAction`): `LocateSatz`,
  `Discover`, `OpenEstate`, `CloseEstate`, `CreateEstate`, `CancelCreate`,
  `ImportEstate`, `CancelImport`, `UpdateSatz`, `CancelUpdate`, `DismissSatzNotice`,
  `LookForStudioUpdate`, `InstallSatz`, `CancelInstall`, `SaveSettings`; at startup it
  locates satz, makes the two release looks and walks `last_root`;
- **one coroutine per open estate** (`src/state/estate_actions.rs`, `EstateAction`),
  started by `EstateHost` in `src/shell/mod.rs` with the `Arc<EstateSession>` and
  living as long as the estate is open: `Reload`, `RunCommand`, `RunNoticeCommand`,
  `CancelCommand`, `OpenInTerminal`, `Answer`, `AcceptDefaults`,
  `WritePrerequisites`, `CommitEdit`, `AddPack`, `RemovePack`, `Entry` (`EntryOp`: `Add`, `Set`, `Remove`),
  `MergePresets`, `ReviewPack`, `PlacePrivate`, `CloseReview`, `Packs`, `NewPack`,
  `PackSources`, `CheckSignIn` (`satz_whoami`, for Apply's sign-in card), `ReadNeeded`,
  `Scan`, `InitRepository`, `Export`, `Close`, `Switch`.

Beside the stores, `src/state/` holds `pace.rs` — the sentences the banner, the window
title and Settings say about satz and satz-studio releases, `satz_notice` among them, as
pure functions —, `install.rs` — satz's installer as the window runs it: the guard, the
log, the cancel, and satz located again afterwards —, `toast.rs` — what the stores have
to say to the operator, waiting to be shown — and `ansi.rs`, which removes escape
sequences from the lines satz prints. `src/shell/placeholder.rs` is the card of a
destination that works on an open estate, shown while none is open.

A reporting command of the palette takes one `--format` and one `--out`, both required,
and writes one file instead of printing (satz's ADR 0021); the commands `SatzCli::json_stdout`
reads print their report on stdout. The app names the destination: the file the
command's own `--out` field names, which is the estate's and stays, else one under
`reports_dir()` — the app's directory in the system temporary directory — which
`RunCommand` reads into the log after the streamed lines and removes. The palette writes
no estate file: a write from it would hold no write lock and reload no model. So
`update-prerequisites` — the one command in the palette the ADR leaves on the console,
in satz's default text — and `merge-presets`, which write the estate file by default,
run with `--report-only` fixed, and `get-presets` is offered without the `--force` that
overwrites the packs the estate uses. The writing runs are the locked actions': the
prerequisites in Apply, as `EstateAction::WritePrerequisites` — `satz_update_prerequisites
{report_only: false}` through the delegated-write discipline of section 4b — and the merge
in Presets, as `EstateAction::MergePresets` under the write lock and followed by a reload.

A pack can name one command to be run once it is switched on — its `notice`, which the
estate acknowledges by binding the notice's param `true` (satz's ADR 0033). satz returns
the notices a write opened in that write's own report, once, and the app holds them:
`queued()` puts what `satz_interview`, `satz_add_preset` and `satz_merge_presets` returned into
`EstateStore::notices` and raises the dialog of `src/shell/notices.rs`. What takes one
away is the estate binding its param, and satz decides that — every reload asks
`EstateDir::acknowledged` over the params it has just folded — so "I ran it" (an `Answer`
binding the param) and `satz adopt --execute --import` (which binds it itself) both end
the same way. `RunNoticeCommand` is the notice's own command run in the app: `satz adopt
--execute --import` writes the estate file, so it is a delegated write of section 4b whose
call is the CLI — streamed into the log while it runs, under the write lock with the main
file recorded before and checked after — followed by a reload.

`apply`, `bootstrap` and `migrate` run in the user's own terminal
([ADR 0006](adr/0006-apply-and-bootstrap-run-in-the-users-terminal.md),
[ADR 0012](adr/0012-migrate-hands-off-to-the-terminal.md)); `bootstrap --dry-run` is a
separate palette entry that creates nothing and runs in the app, which is what the
Overview's bootstrap row offers.

The shell (`src/shell/`) is the sidebar with its badges, the top bar with the
estate's name and directory, the actions beside them (reload, switch, close) and at its
end the estate's status — `owed_now` in `src/views/overview.rs`, the one derivation the
sidebar's Overview badge and the Overview's card read too — and the drawer toggle, the path
bar at the foot of a step's view (`PathBar` in `src/views/path.rs`), the `SatzBanner` while satz is missing, too old or does not run, and as a notice while it is
newer than the build, the Messages drawer, the commands palette, the notice
dialog and the toasts host.

The Start screen is the way in, and the only one: a row of doors (`state::Door`) over
the pane the chosen door opens. **Create** (`src/views/create.rs`) is the `satz init`
form and its run log; **Import** (`src/views/import.rs`) is the `satz import` form, its
plan and satz's report; **Open** (`src/views/estates.rs`) is the folder walk and its
estate cards. A door is one `Door` variant, one card in the row and one arm of the
view's `match`, so another way in joins by being added in those three places.

With an estate open the window is ordered by the job: **Overview**, **Presets**, **Packs**,
**Decisions**, **Estate**, **Apply**, **Security**, **Documents**, then Agent and Settings at the foot of
the sidebar — Presets and Packs before Decisions, because a pack is what declares a question. Overview
(`src/views/overview.rs`) says which estate this is — the short name, the customer, the
customer id and the organization id from the file's own `params { }` block (the model's
`params`), then the answers its other `estate_core` questions carry (`identity()` over
both), and derives what
it still has to do from its own state on every render — `owed()` over `Facts`, pure and unit-tested — and shows nothing
when the list is empty; nothing about how the estate reached the app is remembered, so
created, imported and opened estates show the same list. That includes the repository:
`satz init` makes none, and `satz merge-presets` refuses outside one, so whether git
holds the estate file's directory is read at every reload (`WorkTree::read`) and an
estate outside a repository owes one from its first minute, with `InitRepository` —
`git init -b main`, `git add -A`, one commit, streamed — as the button that makes it.
The app runs git only when that button is pressed, and sets no identity for the
commit. The Security destination (`src/views/security.rs`) reads `satz scan <estate>
--format json` (`satz_studio_core::satz::scan`) as a `Scan` action of the estate
coroutine when "Scan" is pressed, holds the report or satz's refusal in the estate store
until the next scan or the estate closes, and lists the failed checks by resource; it
writes nothing ([ADR 0035](adr/0035-security-is-a-destination-of-hints-on-the-estates-own-resources.md)). The Documents destination carries the export card (`src/views/export.rs`), once:
the decisions sheet or the workbook, written by `satz questions --format <format> --out
<file>` as an `Export` action of the estate coroutine, which runs it like any command
into the shared log, then checks the file is there and not empty and opens it. The
formats are read once per session from `satz questions --help`, so the picker is the
installed satz's own set; a help the app cannot read is a toast and the card's text. Commands is not a
destination: `PALETTE` is a table; `CommandDeck` renders any group of it, so Documents
gathers its own and the palette over the window (⌘K) holds them all, and `CommandRow`
lays one command out whole, which is how Apply holds its commands — one card per phase
of the walk ([ADR 0043](adr/0043-apply-is-the-workflows-phases-each-a-card-with-its-commands.md)),
the phases in two groups, the first setup and every change
([ADR 0044](adr/0044-apply-is-two-groups-the-first-setup-and-every-change.md)).
Both build the arguments with the same `build_args`, so a command runs the same from
either, and both copy it for a terminal through the same `terminal_line` — the
`command_line` of those arguments, with `--out -` in place of the app's own report file.
The palette carries the pack review (`src/views/review.rs`), as its entry "Review a pack
for the preset library" for an estate that holds the library ([ADR
0031](adr/0031-the-pack-review-is-in-the-palette-and-a-new-pack-opens-in-the-systems-editor.md)): `satz review-preset` over a pack
file the operator chooses, its messages in the drawer and beside the pack's text, and
the two places a reviewed pack goes — upstream by a pull request the card describes,
private as a `.local.satz` in the estate's library. `docs/ui.md` is the whole map, including
which component of the Dioxus component library each part of the window is
([ADR 0034](adr/0034-the-window-is-built-from-the-dioxus-component-library.md)).

## 4. Runtime views

### 4a. Creating, importing and opening an estate

An estate is created once, or imported once out of what already exists, and opened every
time after that. All three end in the same place: an `EstateSession` on one `.satz`
file.

**Create** is `satz init` in a folder that holds no estate yet. The Create form builds
an `InitOptions`, `check_target` refuses a folder that is not there, `init::existing`
names what the folder already holds that the run would meet — `config.toml` and
`.gitignore`, which satz keeps, as it keeps the schemas; every estate file in the
`yaml_dir` the run writes into, of which `--force` (`InitOptions.force`, the form's
"Rewrite the estate file") rewrites the one the run writes and no other file; an earlier
copy of a `--from` folder under `interfaces/incoming/`, which satz replaces — and the
form warns rather than refuses; a run satz refuses writes nothing, so a corrected run
needs no `--force`, and `SatzCli::run_in(bin, dir, argv, …)` runs the command with the folder
as its working directory and **no `--config`** — `init` is what writes `config.toml`, so
there is no file for a `--config` to name, and satz refuses `--config <dir>` for a
directory without one. The lines stream into `AppStore.create` the way a command's stream into the estate's log.

`init` is live and runs as the person signed in: what the form did not state it derives
from that sign-in — the customer's domain and first administrator from the signed-in
identity, the directory id and organization id from an `organizations:search`, the
billing account from `billingAccounts.list` — and prints where each value came from.
Those values are the customer's. They are written into the estate satz creates, shown in
the run log while the window holds it, and put nowhere else: not in `Settings`, not in a
file of the app's own.

When the run ends, `init::created(dir)` READS what it left — `EstateDir::open` plus
`estates()` over the folder. The estate's name is never predicted: `init` names the file
after the customer id, which it may have derived. Exactly one estate is opened as below.
None is the honest answer that `init` had no customer id, stated or derivable, and wrote
the directories and the config without an estate file; the run log carries what satz
said and the folder is left as satz left it. A refused run's outcome is `init::refusal`
over its stderr: satz's first `error:` line whole, or the last line when it printed none.

**Import** is `satz import`, and it is two commands rather than one. `satz import`
imports INTO a project: run in a directory that holds no `config.toml` it refuses and
creates nothing. `import::plan(dir)` is that decision — `ImportPlan::Import` for a
directory that already holds one, `ImportPlan::InitThenImport` for one that does not —
and it is read from disk in the runner, never taken from the form, so a form filled in
before the folder changed cannot run an `init` over an estate or skip one that is needed.
The two-step path runs `satz init` first with the Terraform tool and the provider-schema
set the form carries, then the import, both through `SatzCli::run_in` and both streaming
into `AppStore.import`.

The SOURCE decides the shape and the shape decides the flags. `ImportOptions::argv`
renders `--from <shape>` for every shape, `--only`, `--exclude`, `--all`, `--on-collision`, `--customer-shortname`,
`--output` and `--verbose` for a state document or a live scope, `--organization` for a
state document and Terraform HCL — satz writes no estate from a state or a configuration
that names no organization, nor from any `--wrap-all` import, without it, and refuses it
on a live sweep, which reads the organization from its root — and `--wrap-all` for
Terraform HCL — never a flag of another shape. `--into` is not among them: importing only what an open estate
does not already declare grows an estate that is open, which is not what this door does.
The source is checked in two halves. `ImportOptions::check_source_exists` is the cheap
one the form asks on every keystroke: the source is there, and a live scope is one.
`ImportOptions::check_source` adds the state shape's own — satz reads what
`tofu show -json` writes and tells it from a raw `.tfstate` by `values.root_module`, and
answering that means parsing the document, which for a real organization is megabytes. So
the runner asks it once, before a child is spawned, and the form states the requirement
under the field; the refusal is not learnt by failing a run.

What the run wrote is READ BACK. The file name differs by shape — `discovered.satz` from
a state document or a live scope, `imported-hcl.satz` from Terraform — and `--output`
moves it again, so
`ImportOptions::write_dirs` names the directories this shape writes into, `satz_files`
hashes the `.satz` files there before the import, and `written_since` answers the files
that are new or whose bytes changed. The hash rather than a listing is what makes a
second import over the same `discovered.satz` read as a file written. Exactly one written
file declaring an estate is the estate that opens; a written file that declares none is a
converted pack and opens nothing, which the outcome says; no written file at all is a
failure whatever the exit status was.

`satz import` has no `--format json`, so the report is its console output.
`ImportReport::of` splits the streamed lines — everything on stdout, plus the stderr
lines satz marks `warning:`, `error:` or `import:` — into what it wrote, what it skipped
with the reasons and levers satz names, the params it could not derive with satz's own
reason for each, its warnings, and the rest, in order. The warnings are satz's
`warning:` and `error:` lines and the two losses it reports as `import:` blocks, each
with the indented lines under it: the attributes the provider schema names that the
estate does not carry, which an apply would reset, and the asset types Cloud Asset
Inventory does not serve, of which nothing is in the estate. It rewrites no line and drops
none: a section that stops matching moves its line to `rest`. A live import also prints
what it read as the person signed in — an organization id, a directory id, a billing
account, an administrator's address. That is the same class of value `init` derives and
the same rule holds: into the estate satz wrote, into the run log the window shows, and
nowhere else.

**Open** is the folder walk:

1. The Start screen walks a folder with `EstateDir::discover`; each `config.toml` is
   opened and its estates listed with their `deployment_mode`, on a blocking thread.
2. `SatzBinary::locate(override)` takes the Settings path when it is set (a path that
   does not exist is `SatzError::NotFound` naming it), else `satz` on `PATH`, else
   `~/.local/bin/satz` (`satz.exe` on Windows) — the lookup that finds a satz installed
   while the app runs, whose `PATH` is the one it started with; the first candidate that exists is run with `--version` and
   held to `MIN_SATZ`, and the search never continues past a candidate that exists but
   does not run. `SatzError::TooOld` is the banner naming the version found and
   `satz self-update`; `NotFound` is `SatzStatus::Missing`, whose banner offers satz's
   installer; any other failure is `SatzStatus::Unusable`. A satz that is located is
   `SatzStatus::Located`, whatever newer release it is, and only `Located` opens an
   estate; `satz_notice` is the banner's notice for a satz past the build's.
3. `EstateSession::open(bin, dir, main)` resolves `main` as satz resolves a name on the
   command line, makes it absolute, and asks satz for the root: `satz --config <dir>
   mcp-config <main> --client claude-code --allow read,write` prints the server a client
   starts, and its `--root` — the directory holding `config.toml`, canonicalised — is the
   root (`mcp_config::root`,
   [ADR 0022](adr/0022-the-mcp-root-is-the-one-satz-mcp-config-renders.md)). The window
   and every client it configures work under the same boundary. The session then spawns
   `satz mcp --root <root> --allow read,write` through `McpSession::open`: `read,write` is
   `Allow::STUDIO`, what the window's own writes need, whatever ceiling Settings holds for
   the agent ([ADR
   0021](adr/0021-the-settings-ceiling-is-the-agents-and-studio-writes-at-its-own.md)). An
   estate file outside its config directory is refused by satz at `satz_open`, naming
   the root.
4. `McpSession::open` initializes and calls `satz_open {config, estate}` for the
   `OpenReport` with `runs_as` and `deployment_mode`. The child's stderr is read to its
   end into a backlog of the last 256 lines. A child that has exited is
   `SatzError::Closed` on the next call; an initialize that fails is `SatzError::Mcp`
   carrying what satz said before it died.
5. The estate coroutine's `Reload` builds the model: `HclState::read(hcl_dir)`;
   `WorkTree::read` of the estate file's directory; `satz_questions` and `satz_presets`
   over the session for the `QuestionsReport` and the `PacksReport`, and `satz
   interfaces` through the CLI for the `InterfacesReport` — no MCP tool serves it, and a
   failure is satz's reason in the Interfaces tab and a message in the drawer; then,
   on a blocking thread, the main file read, `Cst::parse`, `EstateDir::scope` (the params
   and the file's own local values) and
   `ResourceRegistry::load_all(schema_dir)`; then
   `EstateModel::build` over the main file, its tree, the schema, the params, the two
   reports and the messages so far,
   where `schema` is `Result<&ResourceRegistry, &Path>`
   and the `Err` arm becomes `SchemaStatus::Missing`. A reload that built a model then
   runs `satz_transpile_check` and folds the transpile's own messages into the
   drawer's — a prerequisite the estate does not declare, a required argument the
   provider wants, raw HCL nobody has reviewed are data satz has and the app has no
   other way to learn. It is skipped when the front end already refused, whose message
   the check would only repeat, and when the write the reload follows carried messages
   from its own check, which are folded in instead; a write whose check reported nothing
   is checked again by the reload. The same build runs after every commit
   and on the top bar's Reload; no file watcher runs.

The model is derived, never guessed: a key the schema does not know is `Unknown` and
read-only. satz's own `private` in a resource's body is typed as satz reads it, a bool,
and is never a provider argument. `ResourceNode.missing_required` lists the schema's required attributes and
blocks the node lacks, minus what satz derives from the position. An `AttrRow` is
locked when it is `import-id`, computed-only, or inside an `Unknown` block; a value
carrying an interpolation, a reference or an object is edited in `EditMode::Source`. A
`ParamRow` joins its question. `answer_kind` is the shape an interview answer is typed
in, read off the questions report: the `shape` satz publishes per row — what the pack
declares the param with — else the shape of the value the interview offers, which is
the order satz's own `parse_answer` reads an answer in. The app derives no shape of its
own; two derivations of one fact disagree one day, and then the app writes an answer
satz refuses. satz offers no empty value — except to a question whose `empty` says what
`""` means, where `""` is offered, accepted and counted as the answer — so a param a pack
declares `[]` offers nothing and is still a list; a param declared as a map has no typed field, since satz answers
one only by an edit to the estate's params. `tests/e2e_answer_shapes.rs` holds every
question of every pack under `vendor/satz/presets` to its declaration, read from the
pack's own text — satz's `shape` and that reading are two readings of one fact, and the
test is that they agree. A param that is a gate in satz's pack report, and every option
of a `oneof`, is no param row: the Presets view switches the one, the Decisions view
answers the other.

The packs are satz's, not the model's. `EstateModel::packs` is the `PacksReport`
`satz_presets` returned — every node of the pack graph satz ships with the presets, the
estate's line for it, whether it creates its resources, what it needs and what needs it, and the
transpile's messages about it — and `EstateModel::phases` is the comment block above each
`use` line, active or commented, by its line number: the one thing the view reads from
the file, to put a pack under the phase its line stands under. The app keeps no pack
table, parses no pack file and derives no dependency; what a pack needs is a
`Requirement` satz states, with whether it is met, and a pack the view hangs below
another is one whose requirement that other pack meets alone ([ADR
0018](adr/0018-the-packs-view-shows-satzs-pack-graph.md)). A `use` of a file the graph
does not know is `unmanaged`, and its gate, where it has one, is a param like any other.
`tests/e2e_pack_edges.rs` holds the model's report to what `satz presets --format json`
writes for the same estate, on the skeleton as written and interviewed with packs on.

A pack the operator writes is judged the same way: by satz. The pack review in the
commands palette runs `satz review-preset` over a pack file anywhere on disk, through the CLI with the estate's
config, since `satz mcp` is confined to the estate's root ([ADR
0019](adr/0019-the-pack-review-runs-the-cli-and-places-a-private-pack-as-a-local-fork.md)).
The review — the bytes it judged and satz's report — is kept in the estate store, not
the model: a reload leaves it, and the drawer shows its messages beside the estate's
own until the review is closed. Placing the pack privately writes the reviewed bytes
into `presets_dir` as `<stem>.local.satz` under the write lock, checks the estate with
it there and removes it on a refusal; it never writes over a file of that name that
holds other text.

### 4b. The write discipline

Every writer takes `EstateSession::write_lock` first and holds it across the check and
the rename: a view edit, an interview answer, a pack switched, an entry added to a list
param, the prerequisites written, a notice's `satz adopt`, a pack placed in the library
and the merge (`satz_merge_presets`). The commands that write `packs_dir` take it too —
`satz get-pack`, `update-pack`, `detach-pack`, `publish-pack` and a new pack
(`workload::create_pack`) — and so do `satz pack-source add` and `remove`, which make
satz rewrite the estate's `config.toml`; these run under the lock with no record and no
check of the estate, their result being satz's own report or refusal. The lock is a
mutex of the `EstateSession`, inside the app's process: an agent that writes the
estate does it through its own `satz mcp`, outside this window and outside this lock, and
the estate is re-read when the window comes back to the front.

The calls to satz that are bounded by nature and that hold this lock or keep the window
waiting have a time limit, named in one place (`src/satz/timeout.rs`, `within`): `satz
--version` when the binary is located (`VERSION`, 15 seconds), each of the two steps that
open a session — the MCP `initialize` and `satz_open` (`OPEN`, 60 seconds each) — and the
check of a write, `satz_transpile_check` through `McpChecker` and `satz transpile
--check` through `CliChecker` (`CHECK`, 120 seconds). A call that passes its limit is
`SatzError::TimedOut`, whose sentence names the call and the limit — "satz did not answer
`satz_transpile_check` within 120 seconds" — and it is dropped: a child started for it is
killed, a request on the session is left unanswered. A check that timed out is
`CheckFailure::Failed`, so the write is rolled back like any failed check — the temp file
removed, or a delegated write's bytes put back — and the lock is released for the next
writer; a binary that prints no version in time is `SatzStatus::Unusable` with that
sentence; a session that does not open in time is the error the open reports. A command
that legitimately runs long and that the person can cancel has no limit: the streamed
commands of the palette, an import, `satz init`, the command of a notice, a scan and a
pack fetch. satz's own writers on the session (`satz_interview`, `satz_add_preset`,
`satz_remove_preset`, `satz_update_prerequisites`, the entry tools) have none either: a
writer cut off at a limit could still be writing the file the record is put back over.

The document layer writes values and params, and nothing else: no `use` line, and no
list with an `entries` statement, which satz's entry tools write. A pack
the estate does not use shows the line satz names for it in the Packs view, for the
estate's author to write ([ADR
0038](adr/0038-the-app-writes-no-use-line-and-shows-the-one-satz-names.md)).

A value edit, `Edit::ReplaceValue { node, value }` or `Edit::ReplaceParam { name,
value }`:

1. `EditSession::open(path)` refuses a file that is not `.satz`, makes the path
   absolute, and records the bytes, their sha256 and the `Cst`. The estate coroutine's
   `commit_edit` opens it with `EditSession::open_as_seen(path, seen)` under the write
   lock, `seen` being the text of the tree the views hold from the last reload: the
   `node` of an `Edit::ReplaceValue` is an index into that tree, so a file that is not
   that text byte for byte is `EditError::ChangedSinceRead` — nothing is written, the
   estate is read again, and the edit is made once more on what the file holds.
2. `EditSession::apply(edits)` renders each value with `render_value` in the
   `style_of` its node and splices it over the node's span only; a param the block does
   not bind is appended before its `}` as satz's `bind` appends it, and the params block
   is then laid out by `satz_core::fmt::format`, the rest of the file untouched — what
   `bind` does after an append, so both write the same bytes. The proof is in two
   parts: `satz_core::satz::parse` must accept the new text (`EditError::Syntax`), and
   the new tree must equal the old one in a walk of node signatures where each edited
   value stands as a hole and each appended param as one entry; any other difference
   is `EditError::ChangedElsewhere` naming the line. The layout is held to the same
   walk against the text before it. Two edits on one node, one inside another, and two
   appends of one name are refused.
3. `Proposed::commit(&dyn Checker)`: a sha256 on disk that is not the session's is
   `Rollback::ChangedOnDisk`, no merge; the text is written to `<stem>.studio-tmp.satz`
   beside the file, so `use` and `include_dirs` resolve identically and the name keeps
   the extension satz's CLI reads (it refuses any other); `Checker::check(tmp)` runs;
   a refusal deletes the temp file and is `Rollback::Check` with every message
   re-pointed from the temp path to the real one (`Diagnostic::repoint`); a checker
   that could not run deletes it and is `CommitError::Satz`; the hash on disk is
   compared with the session's a second time, since the check took its time — a file
   written meanwhile deletes the temp file and is `Rollback::ChangedOnDisk`, the other
   write kept; the temp file is renamed over the real one, which is read again and
   hashed — a hash that is not the written text's is `CommitError::Overwritten`;
   `Committed { path, sha256, summary }` is the next session's snapshot.

`McpChecker` calls `satz_transpile_check {estate, leave_questions_open: true}` over the
session and types its `CompileSummary`; `CliChecker` runs `satz --config <dir> transpile
<path> --check --leave-questions-open --format json`. Both leave the estate's unanswered
questions to the interview: the check judges the write, and an answer leaves the next
questions open (satz's ADR 0114) — the check after a reload, which does not leave them open, still names each one in the Messages drawer. The CLI
check prints the same `CompileSummary` on stdout and exits 1 on a
refusal. Both read satz's messages as data rather than the sentences it renders them
to — one `Diagnostic` per message, at the file and line it names, with its `kind` — and a
message's relative `file` resolves against the estate's directory, the one `--config`
names. A structured payload of a shape the app does not read is `CheckFailure::Failed`,
never a guess, and so is a zero exit whose stdout is not a summary. A refusal that
never reached the transpile carries no messages, and its text — what satz printed as
`error: …` — is read as satz's output. A test holds both to the same verdict, the same
summary and the same `(file, line, kind, message)` set.

What a check that passed reported reaches the drawer too: after a write lands — a
value edit, an answer, a pack switched — `Committed.summary.findings` reaches the drawer
at their lines, so a warning satz raised is visible beside the change that raised it.

A delegated write is satz's own writer on the real file: an entry of a list with an
`entries` statement added, changed or removed is `satz_add_entry`, `satz_set_entry` or
`satz_remove_entry` — the only writers of such a list, so the window never splices one
([ADR 0040](adr/0040-a-value-is-edited-over-its-grammar-node-and-a-list-with-entries-through-satz.md));
an answer or a `oneof` choice is `satz_interview`, a pack switched on is `satz_add_preset` — its gate bound true, an
option's siblings false, its line uncommented or written where the pack graph places
it, the map's as much as any other — and a pack switched off is `satz_remove_preset`,
which binds the gate false and leaves the line; an entry of a list a pack declares is
`satz_add_entry`; `satz_update_prerequisites
{report_only: false}` writes the roles and APIs the estate lacks. `Snapshot::take(path)`
records the bytes before the call, and `Snapshot::delegate(call, &dyn Checker)` runs the
call and decides what stands, whatever the call comes to (`Delegated`):

- the call landed: `Snapshot::verify` checks the real path and is `Landed` with the
  `Committed` on a pass; a refusal, or a checker that could not run, writes the recorded
  bytes back and is `RolledBack`;
- satz refused the call (`is_error`), or the call returned no result — the session
  died, the server answered with an error in place of one: `NotLanded` with its `Cause`,
  and `Snapshot::restore_if_changed` compares the file with the record byte for byte. A
  file that differs, or is gone, gets the recorded bytes back (`Restore::Restored`); one
  that is the same is `Restore::Untouched`; a write-back that fails is `Restore::Failed`
  with its path. A tool that refuses has not necessarily written nothing, so the
  comparison runs on every refusal.

The recorded bytes go back through `<file name>.studio-restore` beside the file and a
rename over it, so the estate file is whole at every moment; the name does not end in
`.satz` and declares no estate while it stands. The record is of the main file alone.

`NotLanded::message` is what the operator reads: satz's sentence (or the tool's name
and the error), followed, when the bytes were put back, by "satz refused and had
changed `<file>`; the file is back as it was". It is a toast and a `DiagSource::Tool`
diagnostic in the drawer, beside what the reload's own check says of the file.
One delegated write has a command rather than a tool as its call: the command a pack's
notice names, `satz adopt <estate> --execute --import` (`RunNoticeCommand`). It streams into the estate's log while it runs, Cancel kills the
child, and its record covers the main file — an `"import-id"` satz writes into another
file the estate uses, a `.local.satz` fork in the library, and what `--import` puts into
the Terraform state stay as satz left them. It maps the process result to a
`ToolOutcome` (`project::outcome`) — a non-zero exit is `is_error` with satz's stderr
sentence, a zero exit what satz printed — and runs inside the same `edit::delegated_write`
as every tool: the write lock, the record, the check with `McpChecker` on the real path,
the recorded bytes back on a refusal. It is satz's own writer on the real file, so it is
no second way to write a file.

`satz_merge_presets` is outside this discipline: it writes the library as well as the
estate file, so a record of the estate file alone cannot put the estate back — restoring
it over a repointed fork would point the estate at the changed upstream pack — and
satz runs it only inside a git work tree, whose history is its undo. It still runs under
the write lock and is followed by a reload; the palette's `merge-presets` reports only.
`EstateDir::estates` never lists a checked temp file; this repository's `.gitignore`
carries the suffix, an estate's does not.

### 4c. The agent handoff

satz-studio runs no model
([ADR 0020](adr/0020-the-agent-is-an-external-client-that-studio-configures-and-starts.md)).
The Agent destination (`src/views/agent.rs`) configures an external client on the open
estate and starts it; nothing is remembered between sessions.

- **The configuration is satz's.** `satz mcp-config <estate> --client <client> --allow
  <ceiling>` prints the block that client reads on stdout and its notes on stderr, and
  the app runs it through the CLI runner like any other command
  (`satz::mcp_config::args`, `SatzCli::output`). The binary is the satz that printed it,
  by absolute path, and the root is the estate's own directory: both are satz's to
  resolve, and the app passes neither. The ceiling is `Settings.mcp_allow`, written out
  on every run; it is the agent's alone, and it bounds the satz server, not an agent
  that has a shell of its own
  ([ADR 0021](adr/0021-the-settings-ceiling-is-the-agents-and-studio-writes-at-its-own.md)).
- **What the client runs at is read from its file.** After every run the card reads the
  file satz's notes name (`mcp_config::written`) for satz's key and compares that entry
  with the block satz printed for the setting: not configured, configured at the ceiling
  shown, or another entry with "Replace it" — the `--write --force` run. Saving Settings
  writes no client file.
- **Writing it** is the same command with `--write`: satz merges its own key into the
  file that client reads — `.mcp.json` beside the estate for Claude Code, Claude
  Desktop's own configuration file for Claude Desktop — and leaves every other server in
  it as it is. satz refuses its own key already there with other arguments, and the card
  shows that refusal and offers the `--write --force` run; the app never passes `--force`
  on its own. A file satz cannot parse is refused with no run offered, because `--force`
  does not answer it. Neither file is an estate file, so the write discipline of section
  4b does not reach them — nothing under `yaml_dir` is touched.
- **What satz says is what the operator reads.** `mcp_config::refusal` is satz's stderr
  where satz refused, word for word; `mcp_config::outcome` is the line the run ended on,
  which the toast carries while the card carries the whole of it.
- **The view makes these runs itself**, not through the estate coroutine: they write no
  estate file and take no write lock, so there is nothing for the coroutine's discipline
  to hold. Each card runs the command when it opens and again when the estate or the
  ceiling changes.
- **Starting the client** is `agent::start`: the command line's first word is looked
  up on `PATH` (`agent::locate`), so a client that is not installed is named rather
  than failing out of sight, and the line is then run from a one-shot script in the OS
  terminal, the way `apply` and `bootstrap` are
  ([ADR 0006](adr/0006-apply-and-bootstrap-run-in-the-users-terminal.md)) — the default
  client is a terminal program. Nothing is supervised and nothing is read back.
- **What the agent writes** reaches the window the way an `apply` does: `EstateHost`
  reloads the estate when the window regains focus, and the top bar's reload is there
  for the rest.

## 5. Deployment and CI

`crates/satz-studio/Dioxus.toml` names the bundle identity and the six files every bundle carries,
`LICENSE`, `NOTICE`, `THIRD-PARTY-LICENSES.md` (the license text of every crate the app is built from), `LICENSE-Geist` (the typeface's), `LICENSE-dioxus-components` (the component library's) and `LICENSE-satz-tree-sitter` (the vendored grammar's) (`bundle.resources`, which dx resolves against the directory it runs in — the
repository root — and copies under the file name alone, so no two may share one); `dx bundle --release --platform desktop` produces the
bundle per OS, and `.github/workflows/release.yml` runs it on a release tag (the README's
Release section). The webview is a runtime dependency: WebView2 on Windows,
`webkit2gtk-4.1` on Linux.

`.github/workflows/ci.yml` runs `core` on `ubuntu-24.04` once per commit — on a pull
request for a branch, on the push for `main` (a branch push alone runs nothing, since its
pull request already runs the jobs on the branch merged into `main`), on a manual
dispatch, and on a `v*` tag, where `release.yml` calls it as a reusable workflow
(`workflow_call`) and its bundle jobs wait for it: the
desktop crate's system libraries, then `scripts/install-satz.sh`, then
`cargo fmt -p satz-studio-core -p satz-studio -- --check` (the two packages;
`vendor/satz` is satz's own), `cargo clippy --workspace --all-targets --locked -- -D
warnings`, `cargo test --workspace --locked --no-fail-fast`, `scripts/e2e.sh --ci` (the
verification harness, `docs/verification.md`) and `cargo build -p satz-studio --locked`,
then `cargo fetch --locked` and `scripts/update-third-party-licenses.sh --check` with the
cargo-about version the script names, which fails when `THIRD-PARTY-LICENSES.md` is not
what `Cargo.lock` generates or a dependency's license is not on `about.toml`'s
allow-list.
`install-satz.sh` downloads the cargo-dist installer of the newest satz release with
its SHA-256 sidecar, refuses an installer without one, and refuses a release below
`MIN_SATZ`; a tag given as its one argument installs that release instead. It follows
the newest because satz keeps only its five newest releases, so an installer asset
pinned by tag is gone within days, and a red run the day satz releases is the alarm that
the app has fallen behind. That is why nothing refuses a newer satz and no test that
locates the real binary asserts it is at the build's satz exactly. It
also writes the runner's satz config (`self_update_frequency = "never"`) when none
exists, so no update check reaches GitHub while the tests drive satz. `platforms` (`macos-15`,
`windows-2022`) runs the same formatting, clippy, test and build steps on the same
events, and neither the harness nor the license check; on Windows a PowerShell step does what `scripts/install-satz.sh` does, through
satz's `satz-installer.ps1`: the sidecar check, the run the app makes (`powershell -File`,
`SATZ_INSTALL_DIR`, `SATZ_NO_MODIFY_PATH=1`), the `MIN_SATZ` floor and the satz config. macOS is Apple silicon alone, in CI and in `release.yml`
([ADR 0016](adr/0016-macos-is-apple-silicon-alone.md)): an Intel Mac gets no bundle.
Linux and Windows are x86_64.
A `schedule:` trigger runs both jobs once a day on `main` (05:17 UTC), so a satz release
that breaks the app is seen the day it ships rather than on the next pull request, and so
is a toolchain or runner-image change. On that run alone `core` also runs
`scripts/check-newest-satz.sh`: the newest satz release's own files through the vendored
grammar and the document layer (`tests/grammar_pin.rs`, `tests/cst_roundtrip.rs`,
`tests/cst_tree.rs`), so a form satz adds to the language is seen before the pin moves.
On that run alone a third job, `names`, calls `names-gate.yml`: the names and the wording
checks over the whole tree. The trigger needs no token from the satz
repository. A scheduled run whose jobs fail runs a last job, `report`, the only one with
a write permission (`issues: write`): it opens the issue "The daily CI run against the
newest satz release failed" with the run's link, or comments on it while it is open, so
a breakage that lasts several days is one issue. GitHub disables a schedule in a
repository with no activity for 60 days; the Actions tab then offers to enable it again.
`.github/workflows/names-gate.yml` runs `scripts/check-names.sh` over
the tree and over the commits a pull request adds, or the push to `main` that merges it,
and `scripts/check-wording.sh` over the tree. It runs on a pull request, the push to
`main` and a manual dispatch, and is called twice: by `release.yml` on a release tag, and
by `ci.yml`'s scheduled run once a day on `main`. It has no schedule of its own, because
a workflow's failed scheduled run reports nowhere: called as a job of `ci.yml`, a daily
names or wording failure fails `report`, which opens the same issue, with one job that
writes issues in the repository rather than two. The three runs that add no commit —
the manual one, the daily one, the tag's — judge the tree and the wording and skip the
commit step.

`.github/workflows/release.yml` has four jobs. `version` refuses a tag that is not `v`
and the workspace version. `checks` is `ci.yml` and `names` is `names-gate.yml`, each
called as a reusable workflow on the tagged tree. `bundle` needs all three, so no bundle
is built or attached from a tree a check failed on. The checks are called rather than
repeated or waited for: two workflows triggered by one tag run side by side and cannot
depend on each other, and a copy of the commands would drift from `ci.yml`. `checks`
grants `issues: write` because `ci.yml`'s `report` job asks for it, though it runs on a
schedule only; `bundle` alone holds `contents: write`.

`scripts/move-pin.sh <tag>` moves the satz pin and what moves with it: the submodule
`vendor/satz`, the vendored grammar to the commit that satz names
(`tests/grammar_pin.rs` holds the two together) and the recorded reports under
`crates/satz-studio-core/tests/fixtures/` that one satz command writes. It commits
nothing.

## 6. Decisions

The records are in [`adr/`](adr/README.md), and its `README.md` is the one index: every
record with its status and the record that supersedes it. The sections above link the
record behind each part they describe.

## 7. Not built, and why

- **No embedded terminal.** `apply` and `bootstrap` hand stdio to tofu and to the
  human; tofu's approval prompt is the safety step. `EstateSession::external_command`
  writes a one-shot script under `<data dir>/satz-studio/run/` holding `cd '<estate>'`
  and `'<satz>' --config . <args…>`, and `open_in_terminal` opens it with the OS
  terminal. A script's name is its own — `<unix millis>-<process id>-<count>.sh`, `.cmd`
  on Windows (`scripts::name`) — so two written in one millisecond, or by two windows,
  are two files. The app does not supervise the terminal, so nothing deletes a script
  when its window closes: every new script deletes the ones last written more than a day
  before (`scripts::sweep`, `scripts::KEPT`), never a younger one, which a terminal that
  just opened may still be about to read; a script that cannot be deleted is logged
  (`tracing::warn`) and the launch goes on. The Unix script ends by printing "satz exited
  with <status> — press Enter to close" and waiting for Enter before it exits with satz's
  status: a Linux terminal started with `-e` closes its window when the command ends, and
  Terminal.app does when it is set to, and a failed `apply` would take its error with it.
  On Windows the script runs under `cmd /k`, which keeps the window, and every `%` in an
  argument or a path is doubled (`cmd_quote`, `cmd_path`), which is how a batch file
  reads a literal percent sign. The app learns nothing from the terminal;
  `-auto-approve` is never passed.
- **No pack logic of the app's own.** Which packs an estate uses, what each needs and
  what a switch writes are satz's pack graph, read through `satz_presets` and changed
  through `satz_add_preset` and `satz_remove_preset`. The app keeps no table of packs, reads
  no pack file for its dependencies, and writes no pack line itself.
- **No second parser.** The document layer is the tree-sitter grammar and meaning is
  `satz_core::satz::parse`. A grammar gap is fixed in the grammar repository.
- **No agent of the app's own.** satz serves the tools over MCP and the operator's own
  client drives them; the app writes that client's configuration and starts it. No
  model is called, no sign-in is held, no conversation is kept
  ([ADR 0020](adr/0020-the-agent-is-an-external-client-that-studio-configures-and-starts.md)).
- **No merge.** A file that changed on disk under an edit is refused and reloaded.
