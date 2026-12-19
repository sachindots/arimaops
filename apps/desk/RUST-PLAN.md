# ArimaOps Desk 2.0

## Wire contract

Inventory from desktop.py receive, workbench.py ReviewPool, runs.py handle, voice.py and tests/browser_desk.py. The unchanged page posts a JSON string to window.webkit.messageHandlers.desk.postMessage. Each packet has type and project id (including research_*). The host calls window.arimaEvent with an object. Missing optional fields use the 1.0 defaults. A failure returns error(message,id,readId?,run?,request?) or the operation-specific error below.

Bootstrap uses data-mode desktop and escaped JSON in #initial. Keys are at, projects (monitor rows plus agentsAllowed, suggestedCheck), notebooks, history (ratings and attempts outside the current set), workspaceControls, agents, providers, accounts, models, projectFolder, runs, voice, mic.

| Requests and fields | Events and fields |
|---|---|
| ready, focus, patch(data.fields/chats/drafts/removed,urgent) | dot, models(data), accounts(data,error), phone(mode), periodic feed(at,projects), stale(message), meta-sync(id,meta), decision(id,request,meta) |
| pick-folder, create-project(name,folder), init-project, open-project, disconnect-project | folder(path), opening(active), membership(id,projects,at,opened,book,fallback,runs) |
| allow-agents, run-start(provider,text,model,effort,request) | agents-allowed(id), run(run,request?) |
| run-reply(run,text,model?,effort?), run-stop(run,turn), run-check(run), run-diff(run), run-apply(run,tree,rev), run-undo/run-discard(run,rev) | run(run), run-diff(run,tree,diff,truncated), run-gone(run). Public runs omit underscore fields and redact private paths. Continue sends a reply. |
| account(op,provider,profile,label,method,model), ops refresh/check/add/login/logout/forget/model/default/limits/native-usage | accounts(data,error), models(data) |
| review(to,body,batch,session,accounts,route), stop(batch,provider,session) | dismiss(id), sent(id,batch,session,to,body,accounts,labels,models,route), stream(id,session,batch,provider,text), answer(same plus status) |
| tree, read/diff(path,readId), new-file(path) | tree(id,files,count), read(id,path,readId,reading,text,digest), diff(id,readId,diff), created(id,path) |
| edit(path,base,text,readId), check-edit(path,base,session,batch), save-artifact(session,batch,provider) | edited(id,path,readId,text,digest,error), checked-edit(id,path,session,batch,digest,verification,error), artifact-saved(id,session,batch,provider) |
| exercise(provider?,batch?,accept?), stop-trial | exercise(status,error?,trial results) |
| phone(mode off/status/decisions), speech(text,lang), dictate(start) | phone(mode), speech(active), voice(state listening/processing/off,text?,error?) |
| terminal, hide-terminal, agent-terminal(agent), preview(url), export(body) | native UI or error |

The browser adapter substitutes POST /packet, SSE GET /events and host-dialog(dialog,title,detail,button,input?) answered once by POST /dialog(id,ok,value). Only local Host and Origin on 127.0.0.1. No runtime changes to ui, public, build.cjs or JS tests.

## Migration and order

Use the original XDG state directory, workspace.sqlite3 (user_version 1, WAL FULL, notebook section rows, launches, folders, project_settings, runs, agent_access), profiles/profiles.sqlite3, profile homes and work/<run>/<project>. No schema changes. Preserve the transactional one-time workspace.json import. Refuse competing writers. For rollback close 2.0 and reopen with the previous package, retaining a closed-state backup. Test against disposable fixtures only. Leave Python in place until corresponding coverage passes.

1. storage.py and workspace.py → storage.rs and workspace.rs, reuse monitor.rs. Check legacy import, recovery, reservations, identity, creation and reopen.
2. accounts.py and CLI helpers from workbench.py → accounts.rs and process.rs. Profile boundaries, typed probes and quota fixtures.
3. runs.py → copies.rs, providers.rs, runs.rs and checks.rs. Verify private Git snapshots, denied paths, process lifetime, streaming turns, restart, conflict and reversible writes.
4. editor.py, artifacts.py, regression.py → editor.rs, artifacts.rs and checks.rs. trial.py and pilot.py → trial.rs and pilot.rs. Verify trusted inputs and sandbox failures.
5. Dot answers and workbench.py → existing UI rules plus review.rs and bridge events. Check local questions and chat boundaries.
6. companion.py → companion.rs, local authenticated service with single-use decisions.
7. voice.py → voice.rs. Check cancellation and local tools.
8. desktop.py, check-desktop.py → desktop.rs, bridge.rs and main.rs. GTK, WebKit, terminal.rs, dialogs, single instance and diagnostics.rs.
9. tests/browser_desk.py → http.rs with shared bridge, isolated state, browser and API checks.
10. Offline Debian packaging and end-to-end smoke test. Retain monitor modes and run JS tests.

Use cached serde/serde_json, sha2, tempfile, signal-hook, rusqlite, regex, anyhow, libc, rand, base64, chrono, url, GTK 0.18 and webkit2gtk 2.0. Use standard threads, pipes, channels and loopback sockets. The final dependency set includes Axum, Tokio, tokio-stream, csv, subtle, shlex and javascriptcore-rs, with tower for in-process route tests. GTK 3 VTE has a local soname but no cached crate so use the C ABI. No downloads. Build with CARGO_TARGET_DIR=$HOME/.cache/arima-build/target-arima and TMPDIR=$HOME/.cache/arima-build/tmp. Run cargo test --offline and record evidence at each stage.

## Limits

No live account calls during development. Record unavailable hardware, sandbox restrictions and any incomplete ports below as discovered. Python project tests may require an external interpreter inside isolation. No Python application backend in the package.

## Progress

- Inventory complete before Rust edits. Confirmed installed GTK 3, WebKit 4.1 and libvte-2.91.so.0.
- Storage and workspace passed cargo test --offline (7). Tested JSON upgrade, interrupted reply recovery, rollback of invalid patches, duplicate launches, folder replacement and Git status.
- Accounts passed cargo test --offline (10). Profile defaults survive restart, mismatched providers fail closed, synthetic windows and disabled buckets are filtered. No live quota request.
- Runs passed cargo test --offline (17). Verified raw working bytes, filtered secrets, unchanged index and HEAD, rollback, merge conflicts, provider events, revision checks, restart, Apply and Undo. The installed bwrap refused namespace creation. The isolation test verified no external write and no fallback.
- Editor, artifacts, checks and CSV trial passed cargo test --offline (22). Tested Unicode names, links and overwrite refusal, syntax without execution, duplicate JSON keys, exact sample diff and single-use acceptance. The CSV grammar executes through Rust csv, so the tests hash identifies the Rust verifier. Optional .py compilation and isolated unittest use the system project toolchain.
- Dot and reviews passed cargo test --offline (24) and node --test tests/*.test.mjs (9 files). The local question parser and Inbox remain in the unchanged page. Added exact history reconstruction, profile filtering, restricted review subprocesses and the pilot.
- Companion passed cargo test --offline (25). Board HTML escapes names, pending text stays out of status, and expired or reused tickets are refused. Using cached Axum and Tokio for both loopback transports.
- Voice passed cargo test --offline (26). Bounded local clips, playback and cancellation wired. No microphone recording or user speech attempted.
- GTK and shared bridge passed cargo test --offline (27). GTK 3, WebKit 4.1 and VTE linked. xvfb-run could not bind X sockets, and --check reported display disconnected. Native input, dialogs and VTE child behavior remain unverified.
- Browser mode passed cargo test --offline (29), including the actual Axum router in memory. GET / returned the desktop seed and EventSource shim, /events returned SSE, /packet created a Git project and /dialog authorized file creation once. Host and Origin mismatches refused.

- Compatibility checks passed cargo test --offline (34 tests plus a stdio fixture launched separately), including an actual SSE body, simultaneous decisions, malformed legacy import, a simulated microphone clip, replacing a file with a directory and restoring after failed Undo. The three-provider journey used temporary CLI stand-ins, real Git, checks with a bwrap test double, SQLite, concurrent replies, redirect, stop, four slots, manual check feedback, Apply, Undo and continuation. node check-agents.cjs passed with two projects and three conversations, including draft recovery. The old bridge test also passed against Rust after letting its receiver skip periodic feed events.
- Upgrade rehearsal used the 1.0 modules with a disposable HOME under $TMPDIR/upgrade-J2ABIh. The previous store wrote a draft, notes, pending reply, project registration, launch, profile and model selection. The old Copy implementation created a working task with an uncommitted edit. Starting 2.0 with --serve-http 7471 --state "$stage/state" reopened the data before the bind failed. Both databases reported integrity_check ok. The draft, profile, defaults and task session survived, the reply and run became interrupted, and the changed file appeared with one addition and one deletion. No schema change or owner state access.
- Packaging rehearsal built the release binary and Debian archive offline. The VTE runtime was available through its installed C ABI. No missing crate or NEEDS.md. Desktop diagnostics now have a Rust entry point and a GTK, WebKit and VTE self-test. The JS runners hard-code Python paths, so the source tests keep small launchers, browser-only data and a fake CLI. No test adapters ship in the package.

- Packaging complete. With the environment below, cargo build --offline, cargo test --offline, cargo fmt --check, cargo clippy --offline --all-targets -- -D warnings and cargo build --locked --release --offline passed after removing the Python backend. 39 Rust tests passed, including both desktop page configurations, the single-instance Dot signal, shutdown with an active CLI, a dirty index and stash, an offline pilot and live monitor recovery. One interactive stdio fixture is excluded from the ordinary test count and ran through node check-agents.cjs. All 9 files passed node --test tests/*.test.mjs. The release executable is also available as ./arimaops-desk.
- ./packaging/build-deb.sh produced ArimaOps-2.0.0-amd64.deb. Extracted with dpkg-deb, verified the executable and public/index.html byte-for-byte, checked the desktop entry and inspected dependencies and files. No Python files or Python package dependencies. The extracted arimaops launcher printed 2.0.0. --check found all three CLI names and reported display disconnected. The offline pilot with apply on stdin verified the saved bytes and checks.
- ./arimaops-desk --check-desktop exited 2. The approval and storage checks, desktop controls and interactive replies passed. GTK, WebKit, VTE, Playwright integration, phone and layouts were blocked. An earlier direct launch of Chromium reported setsockopt EPERM. The phone listener also reported EPERM.

### Final smoke test on 18 December 2026

```bash
export CARGO_TARGET_DIR="$HOME/.cache/arima-build/target-arima"
export TMPDIR="$HOME/.cache/arima-build/tmp"
export NODE_PATH="$HOME/.cache/arima-build/deps/node_modules"
D=$(mktemp -d "$TMPDIR/arima-smoke-XXXXXX")
echo "$D"
mkdir "$D/home"
git init -q -b main "$D/project"
printf 'ArimaOps test project\n' > "$D/project/README.md"
env HOME="$D/home" ./arimaops-desk --once "$D/project"
env HOME="$D/home" ./arimaops-desk --serve-http 7471 --state "$D/state" "$D/project"
```

The temporary directory was $TMPDIR/arima-smoke-hct2zb. The sample reported project 93023714319d7933 on main with unborn HEAD, README.md untracked, zero staged paths and zero conflicts. The server initialized the disposable databases and exited 1 with `ArimaOps: Cannot bind the local browser test server: Operation not permitted (os error 1)`. No listening browser session was established. Git status remained `?? README.md`. Read-only PRAGMA integrity_check reported ok for workspace.sqlite3 and profiles/profiles.sqlite3.

```bash
cargo test --offline --bin arimaops-desk http::tests::browser_contract -- --exact
cargo test --offline --bin arimaops-desk companion::decision_transport -- --exact
```

Both passed. The first served the embedded page in memory, read the two opening events followed by membership from the actual SSE body, created a real repository and file, rejected a repeated dialog response and verified a saved notebook field. The second checked authentication, Origin rejection and competing phone decisions. One decision succeeded and the other returned 409.

Remaining release verification needs an Ubuntu graphical session with local sockets, user namespaces and a working Bubblewrap installation. Native dialogs, VTE interaction, successful sandbox execution, real browser and phone connections, microphone and playback, account sign-in, live usage limits and real agent work were not verified. The test coverage is grouped by behavior and does not establish a one-to-one pass of all historical Python and device tests. The owner workspace was never opened.

### Hands-on acceptance by Claude · 18 December 2026

Driven in a browser through `--serve-http` with real CLIs and a temporary state folder: created a project; a Codex task failed with the real usage limit and offered Try with Claude; Claude wrote two files; the suggested check ran in bwrap and passed; Apply put the files on disk unstaged; Undo took them out; a reply continued the task and the check re-ran; an Antigravity task ran commands and its failed check offered Fix the check; Dot answered What is blocked locally; a chat to Antigravity answered after the exact-prompt dialog; Usage read Codex, Antigravity and Copilot limits. A copy of the owner's workspace opened with its chats, schema and rows unchanged. `--check-desktop` passed every section on the real Ubuntu session, and the GTK window opened and answered the bridge.

Added afterwards: `arimaops --usage [copilot|codex|antigravity]` prints the same limits as JSON, because D read them through the deleted accounts.py. The settings footer now says 2.0.

## Copilot agent

### Progress

- Read the release notes, wire contract, provider adapters and task, review and UI paths. Inspected the installed 1.0.128 help, bundled SDK, API and event schemas, and the supplied JSONL capture. Verified the local headless protocol with a disposable signed-out home. No model prompt or owner account was used. Builds use `target-copilot` and `tmp` under `~/.cache/arima-build`.
- Stage 1 · Rust provider and accounts. Added framed CLI probes, login and profile isolation, model discovery, managed task and text-only chat commands, session continuation, file steps, safe error mapping and routes. The npm launcher spawns a subprocess, so Bubblewrap protects the worktree and ends descendants when Desk dies. The CLI accepts piped stdin in prompt mode. The stand-in checks flags, exercises the four-agent review, a failed check and repair, diff, Apply, Undo, limits and authentication failures. `cargo fmt`, strict offline Clippy, `cargo test --offline` (41 passed, one stdio fixture ignored), the 9 Node unit files, demo interface, interactive, simulated check-agents and 62 walkthrough checks passed. The Rust journey substitutes the sandbox launcher. Real namespace and browser checks remain for the desktop.
- Stage 2 · Preact and journeys. Rebuilt the page and layout guide with the cached modules. Added agent and model pickers, sign-in and usage, @Copilot, playbooks, file fixes, terminal and a multi-select with Compare all. Extended the browser journeys, stdio host and simulated account, task and chat coverage. Format, strict offline Clippy, 41 Rust tests (one fixture ignored), all 9 Node unit files, interface, interactive, check-agents and the 62 walkthrough checks passed. The compiled UI and Rust bridge each exercised all seven comparisons including Copilot. An initial offline release build succeeded. The sandbox denied the Tasks and phone loopback sockets, Chromium startup for integration and a Playwright fixture spawn (EPERM). Continue with isolation, CLI error and account edge cases, docs and final release checks.
- Stage 3 · Isolation, recovery and release. Narrowed write approval to the private mount, covered startup failures, split replies, signed-out status, unlimited quotas and the selected model and effort in Dot. Exited a disposable host during a live task, reopened its SQLite database in a new process, resumed and discarded the task. Format, strict offline Clippy, 42 Rust tests (one fixture ignored), 9 Node files, interface, interactive, check-agents and 62 walkthrough checks passed. The same four socket or browser suites remained blocked. A Bubblewrap smoke command confirmed namespace creation is denied. The optimized 2.1.0 executable in target-copilot passed version, manifest and exact embedded page checks. Finish by checking unique test session IDs and real-mount assertions in the browser fixture.
- Stage 4 · Final test fixtures and handoff. The stand-in now emits timestamped, linked envelopes and a unique private session ID per task. Resume checks for the matching session directory. The browser journey asserts that the installed CLI directory and Git pointer are read-only. Rebuilt both UI artifacts. Format, strict offline Clippy, 42 Rust tests (one stdio fixture ignored by the default runner), all 9 Node test files, interface, interactive, four-agent simulation and 62 walkthrough checks passed again. Tasks, integration, Playwright and phone remain blocked as described in [QA.md](QA.md). The locked offline release reports 2.1.0 and embeds the rebuilt public/index.html byte for byte. SHA-256 is `8fe56754f91aa09a0e3bdead8af84ba4e3a0b06a3082f7b07b612e8a42ce6cf4` at `$HOME/.cache/arima-build/target-copilot/release/arimaops-desk`. No package or source-folder executable was replaced.

### Copilot CLI contract for 1.0.128

Source material was the installed CLI help, the packaged SDK, `schemas/api.schema.json`, `schemas/session-events.schema.json`, the bundled changelog and the supplied single-word JSON Lines capture. The capture verified a successful text turn. Tool and failure envelopes in tests follow the schema. No online turn was made.

- **Discovery and login** use `copilot --version`, `copilot login` and `copilot login --device-code`. The desktop terminal runs `copilot` directly when the user opens an interactive agent. Interactive use has normal account permissions.
- **Account data** uses `copilot --headless --no-auto-update --stdio --disable-builtin-mcps` with Content-Length framed JSON-RPC 2.0, an empty parameter object, a 15 second timeout and a 2 MiB read limit. `auth.getStatus` returns `isAuthenticated`, `authType`, `login` and optional `statusMessage`. `models.list` supplies `models[].id`, `name`, `policy.state`, `supportedReasoningEfforts` and `defaultReasoningEffort`. `account.logoutCurrent` is the experimental CLI method for signing out the active managed login. `account.getQuota` supplies `quotaSnapshots` for named profiles or when gh is missing. System limits and `--usage copilot` retain `gh api --hostname github.com /copilot_internal/user`. These probes never submit a prompt.
- **Managed requests** pass the prompt over stdin in the supported piped form of prompt mode so text stays out of process arguments. The common options are `-s --output-format json --no-auto-update --sync-session=off --no-ask-user --no-custom-instructions --disable-builtin-mcps --disallow-temp-dir`. Optional choices append `--model ID` and `--reasoning-effort LEVEL`. Continuing a task appends `--resume SESSION_ID`.
- **Permissions** use `--deny-tool` with `shell`, `url`, `memory`, `read(.git)`, `read(.git/**)`, `read(.env)`, `read(/tmp/desk/**)`, `write(.git)`, `write(.git/**)` and `write(.env)`. Tasks add `--allow-tool 'write(/tmp/project/**)'` and `--available-tools` with `builtin:view`, `builtin:glob`, `builtin:grep`, `builtin:rg`, `builtin:create`, `builtin:edit`, `builtin:str_replace`, `builtin:str_replace_editor` and `builtin:apply_patch`. Chats add `--deny-tool read write --available-tools=`. No blanket allow, additional directories or folder trust.
- **Isolation** uses `bwrap --die-with-parent --unshare-pid --ro-bind / / --dev /dev --proc /proc --tmpfs /tmp`, `--dir`, `--ro-bind-try` for the account config, gh config and CLI package cache, `--bind` for the task worktree and session journal, `--ro-bind` for the worktree Git pointer or the empty chat folder, then `--chdir /tmp/project --`. The two /tmp paths are inside the private namespace. The host build uses the requested cache directories. The system filesystem is mounted read-only, so this still requires a trusted CLI. Tool permissions limit reads. HOME, TMPDIR, XDG_CONFIG_HOME, XDG_CACHE_HOME, GH_CONFIG_DIR, COPILOT_HOME and COPILOT_CACHE_HOME point at scratch paths during the managed request. The environment allowlist sets NO_COLOR=1, COPILOT_AUTO_UPDATE=false, COPILOT_TELEMETRY_DISABLED=true, COPILOT_DISABLE_LOGIN_SHELL_ENV=1, COPILOT_DISABLE_RESUME_AUTO_CD=1 and USE_TGREP=false.
- **JSON Lines** take the private session ID from `session.start.data.sessionId` or `result.sessionId`. `assistant.message.data` carries content, model, phase and toolRequests. Only a final_answer or unphased message without tool calls supplies the answer. Split messages use chunkIndex and chunkCount. Commentary is a task step. toolRequests and `tool.execution_start` use name or toolName, arguments and toolCallId. `tool.execution_complete` closes the step using toolCallId and success, with fileEdits[].path for affected files. Git computes the actual diff. `session.error` or `error` uses errorType, errorCode, providerErrorCode, providerErrorType, statusCode and message for classification. Startup diagnostics and stderr are classified without displaying their contents. Success requires exactly one `result` with exitCode 0, successful process exit and no reported error.
- **Ignored events** include `session.resume`, `user.message`, `assistant.message_start`, `assistant.message_delta`, `assistant.turn_end` and `session.usage_checkpoint`. They neither establish completion nor provide a verified reply. Events bearing a subagent ID, reasoning, raw tool input bodies, tool result content and usage payloads stay out of the UI.

## Desk 2.1.1 field fixes

The copy link scan now respects Git ignores. Checks can see installed packages in nested projects. Prompts identify installed dependencies, Claude auto-memory is disabled and hourly limits have a distinct error. Research drafts address installed agents directly, the chat deadline is ten minutes and the saved check stays editable after Apply.

Built the embedded page with the cached Node modules and rebuilt the release with Cargo locked and offline. The initial binary matched the field executable byte-for-byte. The comparison test now waits for the visible final question before reading the open dialog. All 180 viewport checks passed. See QA.md for the other release checks.

### Final 2.1.1 behavior and verification

- A run-apply request may include a nonempty skip array of reviewed file names. Revision and tree checks still apply. A temporary Git index restores omitted paths from the base, including rename partners. The remainder must match the selected change list. Only the resulting tree and patch enter the applied receipt. The full-copy check is cleared. Undo preserves skipped project files and reopens the full copy for review.
- The optional run-commit action requires the current revision, applied tree, branch and HEAD. It verifies a clean starting tree, exact working result and an unchanged ordinary index. It prepares an index separately, locks the destination, creates an unsigned local commit, updates the ref against its expected old value and ends Undo. No automatic commit or push.
- A pending diff no longer swallows a project check. Checks can use a dedicated filesystem socket with the network namespace intact. The tested Postgres 16 recipe is in REFERENCE.md. Claude and Copilot keep their existing file-only managed tools and Desk runs the saved command after the turn. No additional shell permission was approved.
- Comparison retries retain separate request IDs and only replace a matching failed slot. Research can include an owner profile by explicit choice or carry the brief and report to a project draft. The task picker keeps model and effort per provider and indicates model discovery. A filename heuristic highlights potential same-provider evaluation.
- Claude chat requests now use verbose stream JSON with partial messages and require one successful final result. Previews use Claude text deltas, Antigravity agent response deltas and Copilot final-answer deltas identified by message ID. Tool input, reasoning and subagent messages are excluded. The final parsers still decide success. These transport changes were exercised with stand-ins.
- Final run passed strict Clippy, formatting, 47 Rust tests plus the separate JS-driven fixture, 58 Node units, 180 browser checks, 5 interactive, 5 phone and 6 integration journeys and both real-sandbox task journeys. See QA.md for the scope of desktop and field evidence.

## 2.2.0 · 19 December 2026

- The document request carries a ticket, display filename, base64 bytes, start page and optional force or summary flag. The mcp request carries a transport, destination, arguments, optional bearer token and optional tool call. Both return a utility event with the matching project and ticket plus a result or error. Up to three utilities can run at once. Only explicitly saved text and non-secret server settings enter the project notebook.
- The chat review request optionally names a selected judge. After confirmation, the backend reserves one extra review slot, collects complete responses for that batch and checks the account reserve before dispatch. A separate Judge message identifies its provider and can be stopped independently. It stays outside the side-by-side grid.
- The schema and working-copy model are unchanged. Local utilities use the Rust bridge, Bubblewrap for document readers and explicit native confirmation for each MCP operation.

## 2.3.0 · Screen Studio

- GTK injects screenTools and consumes studio packets in the desktop host. The HTTP and phone adapters have no studio handler. A single session owns its worker, cancellation flag and GTK review window. The window handles one-shot approval IDs without passing them to JavaScript.
- A Wayland snapshot uses the interactive portal through D. X11 runs one isolated DeskDive MCP session with a fixed desktop_observe request. Image editing happens in memory. Covers are rasterized before the existing offline document reader sees the image. Only an explicit draft action saves reviewed text.
- Live control requires the reviewed handshake from the D helper. Use the system Antigravity login. Check Gemini's five-hour and weekly windows before opening a session and periodically during it. Missing data or 80% use blocks further work. The reviewed command has a 40-action limit and six-minute deadline. D requires a matching single-use approval for every input and includes a recent frame and normalized coordinates for pointer actions.
- Build with the sibling D workspace available. The Debian script builds its private arimaops-hands executable offline and installs it beside arimaops-desk. No system service, tray entry, workspace migration or background screen capture is added. Run node tests/studio.cjs with Playwright, Chromium and English Tesseract installed.

## 2.3.0-2 · Reviewed pointer input

The D helper adapts DeskDive's MIT-licensed coordinate conversion and click sequence from commit bc80d713c0e3aa8a2ee52a1d7a1c20fdf4eec08e. The GNOME RemoteDesktop portal delivers motion, press and release. The GTK approval panel comes forward for review and gets out of the way of the authorized action. The helper acknowledges pointer delivery only after release. A target application can still ignore a delivered click.

The 2-second pause after portal consent lets the user finish selecting a monitor before takeover detection starts. The per-action gate, 30-second approval expiry and Stop D remain in effect. Launching the packaged helper without the reviewed handshake does not start a control task.
