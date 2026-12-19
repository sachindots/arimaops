# ArimaOps Desk 2.3.0-3 · Chrome and voice

19 December 2026 · [Redacted Chrome and controller events](field-test/2026-12-19-chrome-voice.json)

Multiple supervised Antigravity Gemini sessions used real Chrome on GNOME Wayland at 125% scaling. A fresh offline profile displayed a local form. The observer checked trusted browser input and selection. The first attempt supplied no usable browser evidence. Later runs isolated the controls.

| Action | Evidence |
|---|---|
| Click | Before the fix Chrome reported a click above the field. The scaled target landed inside the text area at (263, 496). |
| Type | The initially empty field received all seven characters of `hello d`. |
| Ctrl+A | Chrome selected positions 0 through 7 of the prefilled field. |
| Ctrl+End | After the focus fix Chrome moved the caret from 0 to 7. |
| Manual Stop D | Both final prompts received focus. The operator pressed Stop D on Ctrl+Home. The controller logged cancellation, Chrome received no Home shortcut and the caret stayed at 7. Only the test harness disabled Allow once for that final prompt. |

The desktop controller now waits for the panel to hide after quota checks. It remaps the panel for each request and handles Stop on mouse press. Physical takeover and expired approvals ended earlier attempts. The tests cover this monitor setup. Recheck when changing compositor or monitor layout.

A local English speech sample passed through the D helper and Whisper. A separate microphone test used the real desktop voice button with screen sharing disabled. The operator used different wording from the sample and confirmed their editable transcript was correct. Voice drafts, stale responses, cancellation, readback requests, explicit sharing and the next turn were also checked with a simulated UI bridge.

The Rust suites passed 56 ArimaOps checks and 26 D checks. The interactive stdio fixture was skipped by the default Rust suite. All 59 JavaScript unit tests and the Screen Studio browser tests passed. Both crates passed strict Clippy. The installed package matched the unpacked build and opened in an isolated workspace.

# ArimaOps Desk 2.3.0-2 · Live Gemini click test

19 December 2026 · GNOME Wayland · [Redacted event sequences](field-test/2026-12-19-live-clicks.json)

An isolated scratch window counted GTK button-down and clicked events. The supervised harness used the ArimaOps desktop controller and the release D helper with Antigravity Gemini. It did not touch the owner's project workspace. No screenshots or typed contents are included in this report.

| Session | Allow once | Target clicks | Ending |
|---|---:|---:|---|
| Two successive targets | 2 | 2 | Physical mouse takeover |
| Repeat on first target | 1 | 1 | Physical mouse takeover |
| Stop with a pending request | 0 | 0 | GTK Stop D button activated by the test harness |

In each successful click, an approval preceded button-down and the scratch counter advanced once. The first two sessions were stopped by physical input. In a separate live session the harness invoked the Stop D button's GTK click signal while the action was pending. The worker terminated without a button-down or a released approval. A physical press on Stop D during this live run remains unverified. The initial attempt ended during mouse takeover before an approval, prompting a short delay after sharing begins.

The D workspace passed 53 tests including coordinate bounds and release on cancellation. ArimaOps passed 54 Rust tests with one interactive fixture ignored. Strict Clippy passed in both workspaces. The older report below describes the pre-integration build.

# ArimaOps Desk 2.3.0 verification

19 December 2026 · Ubuntu amd64

[Watch the 20-second Screen Studio walkthrough](ArimaOps-Screen-Studio.mp4). The final screen uses a simulated D action on a disposable display.

| Check | Observed |
|---|---|
| Rust | Strict Clippy and formatting passed. ArimaOps passed 47 unit, 2 CLI and 4 monitor tests. One interactive fixture remains outside the ordinary Rust runner. The companion D workspace passed 51 tests, including a stale and replayed permission check. |
| UI regression | 59 Node units, 180 Chromium checks across 1440, 1024, 390 and 320 pixels, 5 interactive journeys, 7 integration journeys, 5 phone checks and 21 task checkpoints passed. The existing stdio and local TLS MCP checks passed. |
| Screen Studio | On the packaged Rust server, tests/studio.cjs used a local generated release screen. The sample email was detected by OCR before masking and absent afterward. The exported pixel was RGB 6, 8, 10. Existing draft text was preserved. Checked narrow layouts, image import, shortcut, close confirmation and absence of live controls on HTTP. |
| GTK and D | On Xvfb, the packaged GTK app captured the colored root through DeskDive 0.3.0 without capturing itself. In separate native development runs a D stand-in sent a target frame and requested a click. The crosshair appeared. Stop prevented permission and Allow once delivered only the matching approval. A private D-Bus portal fixture returned an exact sample PNG on permission and no bytes on denial using the release helper. |
| Release | Compared the extracted app, D helper and embedded page with their build outputs. The local launcher reports 2.3.0. Restarted the test server on port 7490 with its existing field state. |

This pass used no live provider task, real monitor, real input target, system package installation or owner workspace. Real GNOME permission dialogs, compositor placement, Antigravity execution and physical takeover remain untested. The 20% guard uses provider samples and cannot predict what a running call will consume.

# ArimaOps Desk 2.2.0 verification

19 December 2026 · Ubuntu amd64

| Check | Observed |
|---|---|
| Package | Embedded UI rebuilt, formatting and strict Clippy passed. The extracted Debian executable and page matched the release build byte for byte. The packaged executable reported 2.2.0. No system installation. |
| Rust | 45 unit tests, 2 CLI tests and 4 monitor tests passed. One interactive fixture is exercised from JavaScript. |
| Node and Chromium | 59 units, 180 browser checks at 1440, 1024, 390 and 320 pixels, 7 integration journeys, 5 interactive journeys, 5 phone checks and 21 task checkpoints passed. |
| Documents | Real browser, Rust bridge and disposable project. Tested CSV missing cells, library persistence across reload, native PDF, image-only PDF with Tesseract, DOCX, a narrow form and adding to a task. |
| MCP | Cancelled discovery without dispatch. Explicitly approved tools/list and tools/call over local stdio and Streamable HTTPS on loopback. Checked the bearer token, session header, event stream and reviewed result. Test-only TLS trust was isolated in Bubblewrap. No public server was contacted. |
| Combined review | Stand-in providers completed a two-agent comparison followed by one Codex judge. The packet contained only that question and those answers. Separate checks covered limits and excluding attachments from implicit history. |
| Field | All 20 applied tasks reopened. Real local OCR read lot AW-47191-3 in an unseen certificate preview. Closing the picker left the task draft empty. |

Run `node tests/documents.cjs` after building the binary. Set ARIMA_SAMPLE_PDF, ARIMA_SCAN_PDF and ARIMA_DOCX for the optional document examples. The scan example should contain an Assay line. The DOCX example should include the words Sample report. Tests use browser mode and stand-ins for native dialogs. Interactive GTK file selection and third-party MCP deployments were not tested.

# ArimaOps Desk 2.1.1 verification

18 December 2026 · Ubuntu 26.04 amd64

| Check | Result |
|---|---|
| Release build | Cached Node modules, embedded page, locked offline Cargo release, formatting and strict Clippy passed. Package metadata, extracted launcher version, binary and HTML were checked with dpkg-deb and byte comparisons. |
| Rust | 47 passed across the main target, CLI and monitor. One interactive stdio fixture is ignored in the ordinary Rust runner and used by JS. Includes ignored links, nested dependencies, hourly limits, preview filtering, selected-file receipts and guarded Git commits. |
| Node | 58 unit tests, 5 interactive journeys, 6 integration journeys, 5 phone HTTP checks and the four-agent SQLite simulation passed. |
| Browser | 180/180 at 1440, 1024, 390 and 320 pixels on Chromium 159. The four panels were in the DOM before Preact opened the dialog. The test waits for the visible final question before measuring and quoting Copilot. |
| Tasks | 21 PASS checkpoints across the two CLI stand-ins. Chromium exercised Bubblewrap, restart, partial Apply, Undo and an explicit optional commit in a disposable Git project. The Rust test also rejected changed contents, staged files and repeat commits. |
| Field snapshot | All 14 earlier applied tasks opened. Ask agents created a direct-answer draft with the brief and four recipients. An offline Codex stand-in answered after 186.17 seconds. An applied task saved and reopened its check without rerunning it. An additional isolated browser pass exercised opt-in profile sharing, retry in the same comparison and an unsent task from research. |
| Field project | Real Copilot and Antigravity Gemini tasks for BatchGuard passed and were applied. With a dedicated Postgres 16 socket the Copilot copy passed 155 tests including six database cases and compiled TypeScript. The usual check was restored. The final release reopened all 16 applied tasks. See [field notes](field-test/2026-12-18-fde-project.md). |

The timed chat used a local process. No live Claude request was made. Partial replies were tested with synthetic events. The same-author reminder uses filenames and agent names. No native GTK, hardware phone, microphone, package installation or upgrade test was performed in this pass. No access to the owner's live workspace.

# ArimaOps Desk 2.1.0 · Copilot agent

The offline candidate is `$HOME/.cache/arima-build/target-copilot/release/arimaops-desk`. The executable in the source directory and installed state were left alone. The CLI contract and stage results are in [RUST-PLAN.md](RUST-PLAN.md#copilot-agent).

## Offline checks · 18 December 2026

- The signed-out metadata protocol was inspected in a disposable home. The supplied 1.0.128 capture showed a successful text response. No live model request or real Copilot account was used in tests.
- Rust exercised consent, working edits, protected files, model and effort, live file steps, session continuation, redirect, check failure and repair, diff, stale approval rejection, Apply, Undo, Stop, four occupied slots and cleanup. The recovery test exited a disposable host mid-turn and reopened the same workspace in another process. The fake CLI and sandbox wrapper validate arguments. The real namespace boundary remains unverified.
- The compiled Preact tests covered Dot, tag routing, account setup, editable questions, artifacts and all seven Copilot comparison groups. The Rust bridge separately exercised those groups. Simulated replies arrived out of order and per-recipient Stop was checked. The four-agent stdio workflow reopened SQLite with independent chat histories.
- The sandbox denied the browser and phone loopback sockets, Chromium crash reporting socket setup and Playwright’s synchronous Python fixture launcher. Both Python page fixtures built directly. Bubblewrap reported that namespaces were disallowed.

## Checks on the owner’s desktop

1. Use a disposable project and a separate state folder as described in [browser testing](REFERENCE.md#browser-testing). Run `ARIMA_DESK_BINARY="$CARGO_TARGET_DIR/release/arimaops-desk" node tests/tasks.cjs`, `node tests/integration.cjs`, `node tests/playwright.cjs` and `node tests/phone.cjs`. The tasks suite uses Git, SQLite, real Bubblewrap and stand-ins for the providers. It kills the disposable server, verifies child exit and continues the interrupted task.
2. With an authorized live login, compare the Copilot identity under Accounts with the active gh identity under Usage. Refresh the login and verify that no premium request was made. Check the available models and effort choices. Check browser and device sign-in with a disposable profile in GTK if available.
3. In a scratch Git repository, use a new task to create a greeting file. Confirm that the original remains untouched. Add `grep -q world greeting.txt` as a project check after asking for a greeting without “world”. Use **Fix the check**, inspect the diff and verify Apply and Undo against Git status and HEAD. Check that a reply remembers the task across restart and the normal Copilot history stays separate.
4. Use a synthetic research prompt with **@Copilot** and compare selected recipients. Check the approval text, isolation, Stop, a fresh playbook review and the per-project default account. Live sends can consume quota. Never use secrets as test evidence.

# ArimaOps Desk 2.0.1 verification

18 December 2026 · Ubuntu 26.04, x86-64

The offline Rust tests cover the desktop protocol, projects, SQLite recovery, profiles and usage parsing, edits, task lifecycle, approvals, the local monitor and the phone API. The three-provider tests use stand-in executables. The unchanged page passed the Node tests, the desktop controls test and the three-chat simulation. See [RUST-PLAN.md](RUST-PLAN.md#progress) for commands and observations.

This environment denied socket creation, display access and Bubblewrap namespaces. Browser and phone HTTP requests ran against the routers in memory. No successful network listener, graphical session, physical phone, microphone or live provider request was verified here. The sandbox failure path refused to run a check on the host.

Before a release, exercise the packaged GTK app with real VTE tabs, sign-in, limit checks and audio on Ubuntu. Verify tasks, continuation after a crash, redirects, Apply, Undo and a real isolated project check through the loopback test server. Check phone sharing and decision replay from a trusted device. The 1.0 evidence below is historical.

## Claude's checks on the real desktop · 18 December 2026, afternoon

| Area | Result |
|---|---|
| Suites | `cargo test` passed. 52 Node tests, 3 simulated provider UIs, 3 phone HTTP decisions, 176 Playwright checks at four sizes and 5 integration journeys passed. |
| Tasks end to end | On 2.0.0 `tests/tasks.cjs` failed at "Fix the check": after a check the page reloads the diff for about 0.2 s, and the reply box ignored Enter while that diff loaded. 2.0.1 lets a reply overtake a loading diff (task page, Dot and the action guard). The unchanged test then passed all nine stages three times in a row: the sandboxed check and its fix, apply and undo, redirect, Esc stop, the four-task limit and a crash with restart. |
| Speed, small workspace | Window 0.28 s, page usable 0.8 s. Memory 258 MB counted once across processes (PSS). An Antigravity process of about 230 MB ran beside it at start. |
| Stress | 12 Git projects and 48,000 messages (13.5 MB database). Window 1.0 s, page usable 1.7 s. arimaops 400 MB and WebKit 315 MB resident. |
| Browser mode under load | Server ready in 0.75 s. One page load 0.49 s (12.9 MB). Chromium usable in 0.8 s with a 31 to 46 MB JS heap. Twenty loads at once are served one after another: the last took 8.3 s. |

Not run on 2.0: the 17-point acceptance with real Codex, Claude and Antigravity, a SIGKILL of the native window, and the old-version upgrade timings.

# ArimaOps Desk 1.0.0 verification

17 December 2026 · Ubuntu 26.04, x86-64 · Built by GPT-6.3 Astra and Claude, tested by Claude

| Area | What was checked |
|---|---|
| Automated stages | 20 of 20: 151 Python, 52 JavaScript and 4 Rust tests, Clippy, 176 Playwright layout and journey checks at 1440, 1024, 390 and 320 pixels, and the phone API. |
| Tasks end to end | `tests/tasks.cjs`: real backend, Git, SQLite, files and Bubblewrap in Chromium with a stand-in agent. Covers first run, consent, review, apply, undo, a failed check and its fix, redirect, stop, the four-task limit, a crash and the restart. |
| Native window | `tests/native_task.py`: the GTK window on a private X screen with real key presses. Ctrl+Space, a typed task, consent, apply, undo, Esc twice and a clean close. Passed from source and from the extracted package. |
| Real agents | A 17-point acceptance judged by files on disk, not by what the agent said. Codex, Claude and Antigravity each 17 of 17 on this code, running at the same time, with a test suite that needs an installed package. |
| By hand | Projects created and built through the browser with real Claude. One task was interrupted by a crash, continued from Dot, checked, applied and run. |
| Upgrade | Workspaces from 0.8.0, 0.9.0 and 0.9.1 opened in the 1.0.0 package. 60 chats, 6,003 messages and 3 drafts kept each time. |
| Install | Upgraded from 0.9.1 to 1.0.0 with apt on the target computer. The installed files match the tested package. |
| Crash and backup | SIGKILL left the database intact and ended running agents. An online backup restored with identical counts. |
| Speed | Window in about 0.5 s. 554 MB of memory with one project, 688 MB with 12 projects and 48,012 messages. Software rendering on a private screen. |

## Defects found while testing 1.0

| Found | Change |
|---|---|
| In 0.9.1 a real Codex task wrote no files, because agents could only answer in text. | Tasks now run in a private copy. |
| Agents kept running after ArimaOps crashed. | They now end with the app. |
| `npm test` always failed on a project with dependencies, because the copy leaves out `node_modules`. | The check sees installed packages and cannot change them. |
| The isolated Python check never started on a normal desktop. Its process limit counted every program the person had open. | The limit applies inside the sandbox. A new test uses the real sandbox. |
| An Antigravity turn that ended silently was shown as answered. | It is shown as failed, with a likely reason. |
| A review by GPT-6.3 Astra found 12 groups of defects, each shown with a failing test. They include committed secrets entering the copy, Git filters changing file contents, a failed write leaving files half applied, and Stop or Discard acting on a newer turn. | Fixed, with 47 new tests. |
| After that review, adding a line near the top of a file blocked an agent's change further down, with a wrong reason. | Such files are merged from their known starting point. Edits to the same lines still stop. |
| Changes to `.env.example` were dropped. | Placeholder files are kept. Real secret files stay excluded and are listed. |

## Not verified

- Tasks on Ubuntu 24.04. Older Bubblewrap there uses a read-only view of installed packages, covered by one test.
- Spoken questions with a real microphone, the Android companion on a phone, and several real accounts per provider.

Rerun with `/usr/bin/python3 tests/stages.py --desktop-only`.

---

# ArimaOps Desk 0.9.1 verification

17 December 2026 · Independent rerun on Ubuntu 24.04 with sockets, a display and a regular user

**All 18 automated stages pass. All 6 device checks and 4 local checks pass.** The four stages marked unsuccessful in the earlier run failed because that sandbox denied sockets and process creation, not because of defects. Evidence is in [TEST-RESULTS-0.9.1-verified.json](TEST-RESULTS-0.9.1-verified.json).

| Area | Evidence |
|---|---|
| Automated stages | 77 Python, 28 JavaScript and 4 Rust tests. Clippy, phone HTTP (5), desktop integration (5) and 164 Playwright UI checks at four widths. The UI rebuilt byte-identical to the shipped public/index.html. |
| Native desktop | GTK/WebKit window launched from source. Board, Workspace settings (General, Agents, Accounts, Usage) and a project view were inspected in screenshots. Accounts showed a signed-out Claude CLI and missing Codex and agy correctly. |
| Device checks | `./check-desktop.py` as a regular user: 6 passed, 0 failed, 0 blocked. `tests/local_checks.py`: English and Tamil speech, Bubblewrap-isolated Python regression and the native board passed. |
| Defect fixed | `check-agents.cjs --browser` (the same path as `--live`) stopped at "Return to the parent thread". The sidebar button's accessible name includes its status dot ("Checkout QA Unread"), and the test matched only "Checkout QA". The simulated DOM hid this. The test now matches the project in the sidebar with an optional status. The report also records "browser startup" when Chromium cannot open. |
| Upgrade | Workspaces written by 0.8.0 and 0.9.0 (3 projects, 60 chats, 6,003 messages, drafts and pending requests) opened in 0.9.1 with integrity ok and no loss. Pending requests became interrupted and showed as Review failed. |
| Crash and backup | Killing the app with SIGKILL left SQLite intact. Relaunch restored every chat and draft. An online SQLite backup taken while the app ran restored into a fresh state folder with identical counts. |
| Performance | Window mapped in about 0.5 s. Resident memory for the app and its WebKit processes was about 510 MB with one project and 745 MB with 12 projects, 480 chats and 48,012 messages (14.8 MB database, 0.07 s store load). Measured with software rendering under Xvfb. |

Rerun lifecycle checks with `/usr/bin/python3 tests/lifecycle_checks.py <folder with extracted 0.8.0/ and 0.9.0/ debs>`.

**Live providers passed** on 17 December 2026 at 03:51 UTC on your desktop: `./check-agents.cjs --live` with real Claude, Codex and Antigravity sign-ins. All three answered (505, 94 and 544 characters), and the workflow passed: 2 projects, 3 chats, independent context and SQLite reopen. Codex returned the correct shipping fix and assertion. See `agent-check.json`.

**Still open:** switching between multiple real accounts and the Android companion on a phone.

## Exploratory testing · 17 December 2026

Real Claude Code 2.1.351 and Codex 0.162.1 binaries with empty disposable profiles, a permissive copy of the agent host with hostile fake providers, real Chromium against the real Python backend, and direct attacks on the phone server and file layer. No provider account was used.

| Found | Change and evidence |
|---|---|
| Codex 0.162.1 enables browser use, computer use, image generation, remote plugins, dependency installs, worktrees, a background daemon and unbounded reconnection by default. Managed reviews disabled only seven older features, which contradicted "no browsing requested". Codex also exits on unknown feature names, so a hard-coded list breaks when a release drops one. | `codex features list` is read once per binary, locally and in under a second. ArimaOps then disables the listed features from the full deny list. The real binary accepted all 23 flags and `codex features list` confirmed them off. `tests/test_hardening.py` covers filtering, fallback and a hung list. |
| A dropped network left Codex at "Reconnecting… waiting for network" until the three-minute timeout. The app then showed "Time or output limit reached". | With unbounded reconnection off, the real CLI failed in 31 s and the app showed "Provider unreachable". Any timeout now reports a recognized cause from the CLI diagnostics. |
| A runaway CLI wrote 188 MB to a temporary file between two 0.1 s checks against the 512 KB limit. | Output now goes through pipes into memory and stops at the limit. The same flood used no disk. |
| Background helpers started by a CLI kept running after a normal answer. | The CLI's process group now ends on every exit path. A helper that calls setsid can still escape. That needs OS containment such as a systemd scope. |
| ANSI colour codes from a CLI appeared in answers. | Removed from answers and live previews. HTML stays inert text. |
| With a reply format selected, the chat title became the hidden format instructions. | Titles now come from your own text. Covered in `tests/sessions.test.mjs`. |
| Refused paths showed raw errors such as "[Errno 40] Too many levels of symbolic links". | Plain wording for symlinks, missing folders, long names and existing files. |
| Every dropped phone connection printed a full traceback to the log. | Dropped connections are quiet. Other failures log one line without request details. |

**Held up under attack:** script tags, `onerror`, SVG `onload`, iframes and `javascript:` links in replies, project names, A2UI labels and artifacts all rendered as inert text, with no dialogs and no remote image requests. Choosing an A2UI option only filled the draft. Double-clicking **Review & send** sent once. A reply stayed in its own chat after switching projects, and the other project's draft survived. **Stop** recorded a cancellation. The file layer refused `.env` files, keys, symlinks, symlinked folders, hard links, traversal, hidden and ignored names, bidirectional-control names and replacing existing files. Tamil file names worked. The phone server refused wrong credentials, traversal, cross-origin and wrongly typed posts, extra or oversized fields and replayed tickets. A decision recorded exactly once. The server stayed responsive with 150 stalled sockets and 200 concurrent requests. It rejected a 64 KB header with 431. Claude's 11 managed flags and three sign-in methods exist in the real CLI. Empty profiles reported signed out for both CLIs.

After these changes: 18 of 18 stages (88 Python, 29 JavaScript, 4 Rust, 164 Playwright UI checks), 6 of 6 device checks, 4 local checks, the real-browser agent journey and the lifecycle checks passed. The UI bundle changed, so rebuild the package with `./packaging/build-deb.sh` before installing. The previous 0.9.1 deb predates these fixes.

---

# ArimaOps Desk 0.9.1 verification (earlier run)

17 December 2026 · Candidate held for live provider and native UI checks

See [provider acceptance plan and results](PROVIDER-QA.md) and [stage evidence](TEST-RESULTS-0.9.1.json). The 0.9.0 records below describe an earlier run.

---

# ArimaOps Desk 0.9.0 verification

16 December 2026 · Ubuntu x86-64 · Release candidate

**15 of 17 automated stages passed.** The desktop integration and Chromium UI suites could not launch Chromium. Local socket creation was denied. The in-app browser could not reach the temporary preview. The native GTK window was unavailable. The account screens have no visual sign-off.

| Area | Evidence |
|---|---|
| Test suites | 69 Python, 24 JavaScript and 4 Rust tests passed. Rust lint and packaging checks passed. |
| Profile selection | On-disk defaults survived restart. The approval bridge rejected unknown profiles, preserved a draft on decline, displayed the one-time switch, and passed the selected home to the worker on approval. |
| Authentication | Each installed CLI reported a new empty profile as signed out. Additional login and logout commands were tested with substitutes. No provider credentials were entered, copied or revoked. |
| Isolation | A real VTE child saw its own home and did not inherit the parent sentinel variable. Synthetic reviewers ran concurrently with their assigned environments. This does not establish OS-level isolation. |
| Usage | Tests covered synthetic Codex stdio and Google usage records, disabled buckets, reset times, unavailable data, limited responses and no automatic retry. Live quotas and the interactive Claude usage screen remain unverified. |
| Interface | The simulated desktop ran both repository and research flows, including profile creation, account choice, usage, retry preparation and history separation. Five Playwright HTTP phone tests passed. |
| Package | The Rust monitor, self-contained UI and Android 0.7 test companion built. The phone companion does not manage accounts. |

The current run is in TEST-RESULTS.json. Earlier reports are retained for comparison.

---

# ArimaOps Desk 0.8.0 verification

16 December 2026 · Ubuntu x86-64 · Release candidate

**15 of 17 automated stages passed.** The two browser stages failed during Chromium startup. The execution environment rejects local Unix sockets. The native GTK display was unavailable. No result below establishes a live provider response or a rendered native window.

| Area | Evidence |
|---|---|
| Python, JS, Rust | 60 Python, 21 JavaScript and 4 Rust tests passed. Clippy passed. |
| Interface | Simulated DOM exercised 29 scenes at two widths, folder connect and disconnect, CLI selection, three-recipient selection, file creation and phone controls. |
| Workspace | Temporary repositories survived database reopening. Replacement detection, recovery, symlink refusal, no overwrite and retention of notebook data passed. A VTE PTY accepted shell input. |
| Agent routing | Three stand-in executables waited for one another. Each got the exact approved brief in its own working directory. The parser rejected duplicate, partial and unsuccessful Antigravity results. Installed clients accepted help with the proposed flags. |
| Desktop service | A separate headless run drove the GLib service, Git and SQLite. A synthetic JSON repair failed before and passed after. Declining preserved source bytes. Approving saved the tested digest. Both chats survived reopening. |
| Phone | All five Playwright HTTP scenarios ran on loopback. The Android 0.7 test companion built and passed JVM transport checks, APK signing verification and alignment. No physical device or live tailnet was tested. |
| Voice | English and Tamil WAV generation passed. Microphone and conversational latency were not tested. |
| Open issues | Local isolated Python regression could not create a Bubblewrap namespace. The session could not resolve provider addresses. The prior live pilot stopped at Claude authentication. No provider retry ran. |

The machine-readable current run is in TEST-RESULTS.json. The prior report below is retained for defect history only.

---

# ArimaOps Desk 0.7.1 test report

16 December 2026 · Linux x86-64 · Android companion 0.7

**Release decision** — Suitable for a supervised pilot with disposable projects. Live provider responses, desktop rendering, audio input, isolated Python execution and the Android device experience are still unverified.

## Defects found and fixed

| Problem reproduced | Change and regression evidence |
|---|---|
| Selecting Claude in the CSV trial threw a JavaScript reference error. The review button never appeared. | Removed the call to a function defined only in the planner. The integration test now selects Claude, cancels, approves, verifies the generated scratch diff and accepts it. |
| Claude returned an API error on standard output. The app only examined standard error and suggested checking login or flags. | The adapter now reads bounded diagnostics from both streams, reports the failure category and keeps Claude text out of live previews until a successful exit. Tests cover usage limits, unavailable networks, rejected options, authentication, filesystem restrictions and other failures. |
| A fast child process could exceed the output cap and exit between polling intervals. | The adapter rechecks output size after exit. A synthetic executable returning 520,000 characters must be rejected. |

## Automated evidence

The original 0.7 package passed 16 stages despite the CSV selection defect. The new release includes a seventeenth stage that connects Chromium to the real desktop handlers. The machine-readable results and SHA-256 hashes are in TEST-RESULTS.json inside the ZIP.

| Coverage | Result |
|---|---|
| Playwright Chromium 158 | 160 checks passed. 29 scenes and 11 workflows at each of 1440 × 900, 1024 × 720, 390 × 844 and 320 × 640. |
| Python, JavaScript and Rust | 37 Python, 20 JavaScript and 4 Rust tests passed. Rust lint passed. |
| Desktop integration | Five workflows passed through Chromium, GLib, Python, a temporary Git repository, local subprocesses and SQLite. The native window transport, confirmation responses and provider executables were substituted. |
| Mobile HTTP service | Five Playwright API scenarios passed on loopback, including read-only sessions, stale requests and simultaneous duplicate submissions. |
| Shell and Git | A real VTE shell accepted input. Two temporary worktrees reported changes, disappeared and recovered. |
| Android | JVM checks passed for address validation and transport behavior with simulated HTTPS and JSON. APK build, signing verification and alignment passed. |
| Local speech | eSpeak NG generated nonempty Tamil and English WAV audio. Voice controls used simulated transcripts. |

### What the connected test proved

1. Declining the first trial made zero provider calls. Approving a second, synthetic trial reproduced the bug and checked the proposed repair in scratch space.
2. A selected JSON file reached the designated test provider. The private expected value stayed out of the prompt. Declining the save preserved the original. Approving the tested diff changed only the disposable file.
3. Both reviewers received the same explicit brief, without the private note. The selected decision survived reopening SQLite.
4. A usage-limit response did not trigger a retry. The next draft survived reopening.
5. An outside edit invalidated an issued phone ticket. A fresh ticket recorded a decision in SQLite and disabled the outdated desktop form. Replaying the ticket failed. The decision neither ran an agent nor changed the file.

## What remains open

| Attempt | Observation |
|---|---|
| Claude Code 2.1.319 | The installed CLI reported a signed-in account. A single request through the original adapter asked Haiku to correct a synthetic JSON object. It exited with an API error after about nine seconds. DNS checks also failed. No valid answer was received. |
| Antigravity 1.5.31 | An isolated profile without account credentials requested login and timed out. This does not establish whether the normal user profile works. Automatic Antigravity dispatch remains disabled. |
| Native desktop | GTK, VTE and WebKitGTK were detected. No graphical display was accessible. The virtual display could not open its sockets. Chromium results do not prove the GTK window works. |
| Python regression isolation | Bubblewrap could not create the required namespaces. The attempt stopped. No unisolated fallback ran. |
| Android and Tailscale | No device or live tunnel test ran. The environment had no KVM device. No tailnet settings were changed. |
| Voice conversation | Microphone capture and recognition were not tested. Audio synthesis does not establish comprehension, latency or natural code-switching. |

## Reproduction

From the extracted ArimaOps-Desk directory with dependencies installed, run `npm run test:stages -- --report local-results.json`. For the connected workflow alone run `npm run test:integration`. On a graphical Linux host, run `/usr/bin/python3 tests/local_checks.py` to check the native board, WAV generation and Python isolation.

The local checks contact no provider by default. The optional `--claude` flag sends one synthetic example to the signed-in Claude account and may consume quota. The help text shows the exact prompt. Device acceptance still requires testing with a private tailnet, a real Android client and an explicitly enabled microphone.
