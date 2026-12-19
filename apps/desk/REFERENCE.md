# ArimaOps Desk reference

Detail behind the [README](README.md). Task limits and privacy rules are there. This file covers accounts, chats, files, phone access, voice, storage and development.

## Accounts and usage

1. Open **Workspace settings → Accounts** or **Manage accounts** in a chat. System follows the existing CLI login, including any API key variables. Signing in or out of System can affect other programs. The app starts locally and runs status checks independently of project content. A successful local check does not guarantee identity, quota or network access.
2. Use **Add account**, select the provider's sign-in method, enter a profile label and choose **Create and sign in**. Confirm the command in the native dialog. Codex and Copilot offer browser and device login. Claude offers a subscription, SSO or separately billed Console. Antigravity offers a browser or manual code entry. Only use the provider terminal for codes. If interrupted, retry Sign in on the disconnected profile. **Check logins** refreshes status.
3. Choose **Use by default** for a verified profile in this project. **Send as** can override it for a single request. History is scoped to the selected profile. Replacing the login within a profile does not change that history boundary. Use a different profile for each identity. A manual quote or pasted text may contain other conversations.
4. **Workspace settings → Agents** saves an optional model ID per project and provider. Clear the field and save to restore the CLI default. Explicit task assignments win. Model IDs are requests, not verified entitlements. Check the approval before sending. Native terminals use their own configuration.
5. **Workspace settings → Usage** filters local activity by project and time. Counts cover the last 250 completed managed chat attempts per project, including failed and stopped requests. The duration includes CLI startup. Native terminals, pilot runs and work in other apps are excluded. Older activity is grouped under System.
6. **Read limits** asks for permission to contact Codex, Antigravity or Copilot via its CLI. The display uses recognized provider windows and reset times. Unrecognized responses stay unavailable. For Claude, use **Open CLI**, then type `/usage` and `/exit`. Google also has a native usage view. A rate limit stops the request. **Prepare retry** restores just the failed recipient's draft with automatic history off. Choose a profile and review it again. No background failover runs.

**GitHub Copilot** uses the standalone `copilot` CLI. The sign-in probe reads account metadata without starting a model session. A signed-in profile gets its own model and reasoning effort choices. A delayed or unavailable catalog leaves CLI default and Auto available. Set a chat model ID under **Agents**. The Copilot playbook route uses the CLI default. An environment or `gh` login must be changed at its source.

**Read limits** for the System Copilot profile still asks GitHub for the active `gh` account’s quota, including when only `gh` is installed. The card shows the agent login separately and warns when the reported names differ. Use `gh auth switch` to change the quota account. Named profiles and installations without `gh` read quota from the selected Copilot CLI profile. Changing a quota source does not transfer chat history.

Named Antigravity profiles request file-based login storage instead of the system keyring. A previously shared keyring login may need a new sign-in. Existing system credentials are not copied. New Codex profiles explicitly request file storage. Named profiles use separate home and XDG folders under the ArimaOps state directory, with dedicated Codex, Copilot or Claude configuration paths. They start without inherited API keys, plugins and most custom shell variables. These folders are not process sandboxes. Native CLIs can still use OS services, keyrings, browser sessions and project settings. Verify the intended provider identity before sending sensitive work.

Profile labels and project defaults live in `profiles/profiles.sqlite3`. The provider manages its own files, which may include credentials. Protect this directory when backing up the workspace. Sign out first if you want the CLI to clear its login. Removing a profile only removes its listing and keeps its folder, messages and usage history. Change any project defaults using the profile first, including disconnected projects after reopening them.

## Interactive replies

Choose an agent, type the request and open **Reply format** to add editable format instructions. Plain text remains the default. The same controls work with all four providers. No paid second request or additional model service is involved.

- **Ask me a question** supports a single static [A2UI](https://a2ui.org/specification/v0.9.1-a2ui/) ChoicePicker with two to six options. Select an answer to append it to your draft for the same provider and profile, then review before sending. Unsupported data remains plain text.
- **Create an artifact** requests one fenced text or code file. The preview is inert. **Save as…** uses the original saved reply and creates a new file with private permissions. Existing files are never replaced. A file remains in the chat only while its message is retained. Save it to keep a permanent copy.

This is a limited A2UI renderer and local export. It does not install an ADK runtime, manage ADK artifact versions or run generated code. See [PROVIDER-QA.md](PROVIDER-QA.md) for acceptance criteria and evidence.

## Draft with a playbook

Open a project, choose **Chats**, then **Draft with a playbook**. This prepares a message for one agent and never edits files. Choose one workflow and a model. Only the selected instructions and the evidence you type appear in the draft. Select **Open private draft**. Review the editable text. In the desktop app **Review & send** opens the native confirmation window before any provider is called. The assigned recipient is fixed for that chat. Ordinary chats still offer explicit parallel opinions.

Open a routed answer’s menu and select **Rate result**. Verify it against the current inputs first. Recommendations use local ratings across stored projects when at least five ratings exist for that profile and workflow. Unrated models use task defaults. CLI availability and model entitlement are separate. A missing model is reported as a failure. No substitute is launched. The model comparison shows recent duration, failures and explicit quality judgments separately. Manually entered benchmark references stay local to the project, model and workflow. Exact quota and cost are unknown. Recognized CLI usage-limit errors temporarily remove a host from suggestions until a new result supersedes the warning.

Open **Quick open → CSV bug-fix trial** and choose **Run local checks** on desktop. Inspect the failing observation, passing checks, version hashes and diff. Accepting the sample changes only an in-memory exercise. Choose an installed agent as the repair source to approve a single request with the bundled fixture. The answer must use the supported CSV operations. The Rust verifier accepts a limited grammar of CSV operations, tests the operations in memory and binds acceptance to the reconstructed source and verifier. On the browser demo, **Replay checks** displays a saved trace. To run the checks without a display, use the following command from the extracted folder.

```bash
./arimaops-desk --trial
```

The five portable instruction files live under playbooks. Edit the individual SKILL.md files and routes.json, then rebuild. No global plugin setup is needed. See DECISIONS.md for the model selection policy, source material, limitations and the next experiment.

### Skills and compact briefs

In **Draft with a playbook → Project skills**, enter a name and paste reviewed instructions. Save up to 32 skills per project, each up to 4,000 characters. Saving one keeps it private. Choose it under **Attach skill** to add the text to this draft. Read **Exact draft** before continuing. A pasted script remains text. The feature never installs a plugin. Changes to a saved skill do not rewrite existing chats.

For repetitive logs, you can remove adjacent identical lines in the task field. Check the result or use Undo. Do not use this for code or data where repetition matters. Counts are characters. Actual provider token usage and remaining subscription quota are unknown.

The Antigravity default profile uses the installed agy CLI after approval. The separate Neon profile remains manual. Choose the manual Antigravity profile to prepare a brief, copy it yourself and paste the response into **Manual reply**. This saves the exchange with an Imported label. The app cannot verify who produced it and keeps it out of automatic model scoring. No CLI starts during import.

## Command line

The installed command is `arimaops`. From a source folder, use `./arimaops-desk` with the same options.

| Command | Result |
|---|---|
| `./arimaops-desk /path/to/first /path/to/second` | Ubuntu workspace with one or more Git projects |
| `./arimaops-desk --dot` | Open Dot, starting the app if needed |
| `./arimaops-desk` | Reopen remembered folders and notebooks. No repository is required |
| `./arimaops-desk --phone /path/to/repo` | Opt in to a read-only board for this session |
| `./arimaops-desk --phone-decisions /path/to/repo` | Opt in to sharing pending request text and recording board decisions |
| `./arimaops-desk --check` | Check the native libraries, display connection and CLI discovery |
| `./arimaops-desk --monitor /path/to/repo` | The original read-only Git monitor served through a temporary local file |
| `./arimaops-desk --once /path/to/repo` | One JSON status sample |
| `./arimaops-desk --snapshot /path/to/repo > report.html` | Frozen private report with branch names and file paths |

The Rust binary uses GTK 3, VTE 2.91, WebKitGTK 4.1, SQLite, Git and diffutils. You need a graphical session to use the desktop UI. Python source checks use the project's external system interpreter. If necessary, run `chmod +x ArimaOps arimaops-desk`. Choose up to 12 trusted Git worktree roots. Supplying explicit paths opens a temporary set of repositories for this launch. The in-app folder picker saves persistent entries. A second launch brings the open window forward.

## Projects and conversations

- Expand a project to see its recent chats. Use search for titles or messages. Expand a branch count to see child sessions. Running and unread filters appear when relevant.
- **New chat** opens a local draft. The recipient selector starts on **Private note**. Start a draft with @Claude, @Codex, @agy or @Copilot followed by a space to select one recipient. In **Choose recipients**, select any subset of installed agents or choose **Compare all**, then **Done**. A comparison sends only the draft to each recipient. Edit the message, then select **Review & send**. The desktop confirmation shows the project, chat, recipients and outgoing text. Creating a chat sends nothing.
- **Branch** opens an empty child conversation. The menu beside a message can start a branch from a single editable quote. The parent link returns to the original thread. Drafts, replies and recipients stay separate. Use the chat menu to rename the conversation.
- Each CLI process starts fresh. Single-agent follow-ups can include up to two complete exchanges from this agent and profile in this chat, capped at 5,000 characters. Preview or disable history in the composer. Routed reviews, other providers, branches and multi-agent comparisons have no automatic history. The plus button adds instructions, a research brief or up to six recent messages to the draft. Private notes, pending responses and failed results stay out of recent context. Check any quoted text before sending it.
- **Compare replies** groups answers to the same question. Save your reasoning under **My decision**. It stays local to that chat. Agent names in the offline example label sample responses only.
- Each agent shows elapsed time and can be stopped separately. New replies stay with the chat that sent the request even when other projects are open. The inbox links back to the original chat. The app previews partial stdout when the selected CLI flushes it. Some CLIs buffer until completion. The transcript initially renders the most recent 24 messages. Use Show earlier messages for older entries. It does not stream model reasoning or read private terminal history.
- Previous single conversations and unsent text open in **Original discussion** or the initial chat. Interrupted requests are marked on restart and never automatically replayed. In desktop mode, drafts are saved locally after a short delay. Switching chats, submitting a request and closing the app flush pending edits.

## Code and run

1. Choose a trusted Git project and open **Files**. Choose **New file** to create an empty file in an existing folder. Existing paths, ignored files and hidden names are refused. Filter the file list. Click a path to read the file or select a passage to quote into a draft.
2. Open **Terminal** to start a real shell in the project directory. Use your normal build, test or development command. **+ Shell** opens another tab. Hide keeps shells alive. Type `exit` to close one. Ctrl+Shift+C and Ctrl+Shift+V copy and paste.
3. Select **Preview** and supply the local URL printed by your development server. The separate preview window has no ArimaOps bridge. The app you run may load remote resources. Only preview trusted local apps.
4. Select **Diff** to compare the working file with HEAD. **Edit → Review changes** shows the exact diff before saving. The app checks the source digest and filesystem metadata again. It refuses symlinks, hard links, read-only files and special metadata. The editor does not stage or commit. Concurrent external writers do not honor the application lock. Keep other writers paused during the final save. Up to ten recent paths per project reopen across restarts. Dirty editor buffers are not crash recovery files.
5. On a Python or JSON file up to 14,000 characters, **Ask for fix** prepares an editable prompt containing the file. Inspect it before dispatch. Choose the verification level before opening the private draft. **Check syntax & review diff** compiles Python without executing it or parses JSON in a disposable directory. A changed file or invalid syntax stops the proposal. The save dialog shows the candidate hash and diff. Your separate confirmation applies the change. Syntax alone cannot prove behavior.
6. Use the refresh buttons after external edits. The list covers at most 4,000 tracked and non-ignored untracked paths and displays up to 200 matches. It excludes certain common secret files. This cannot identify every sensitive file. The reader rejects symlinks, binary data and files above 160 KiB.

### Optional regression checks

For JSON, enter a JSON pointer such as `/limits/retries` and an expected value such as `3`. Use double quotes for strings. The expectation stays local. The original must fail and the candidate must pass. Both inputs must be valid JSON with unique keys. If these checks fail, no save is offered. A passing assertion proves only this value.

For a trusted Python module outside tests, opt into **Run isolated unittest checks**. This experimental path needs Linux user namespaces, Bubblewrap, prlimit and system Python. Confirm each isolated run separately from the eventual save. ArimaOps copies at most 500 eligible Python files totaling 4 MB, with a 160 KiB per-file limit. It runs standard-library unittest discovery under tests/ without network access, third-party packages, the live repo or your home directory. Tests must produce no extra standard output. A failing assertion must reproduce on the original, the same tests must pass on the proposed copy and the source manifest must still match at save. Zero tests, skips, imports that fail, timeouts and unavailable isolation stop the attempt. There is no automatic host execution or retry.

Use only trusted tests and inspect generated code. A test harness cannot guarantee an honest result from arbitrary Python. The build environment denied namespace creation, so a successful sandboxed run remains unverified. The bundled CSV trial and the JSON value check work independently of this option.

## Independent reviews

Write a note, quote a teammate's response or prepare a prompt from a research brief. Desktop mode can ask Claude, Codex, Antigravity and Copilot independently. Choose recipients, select **Review & send**, read the exact outgoing text and confirm in the native dialog. Each answer appears under its own name. **Quote** stages a handoff for another review. **Add to report** appends the selected answer to the project's report.

- Only explicitly selected text is supplied as the prompt by ArimaOps. The exact context appears in the confirmation. No background repo upload, web browsing request or autonomous conversation is initiated. Each managed review runs from a fresh temporary directory. The CLI flags request restricted operation. These flags are not an OS sandbox or a guarantee about third-party network traffic.
- Reviews require compatible installed CLIs and working logins. CLI software may add its own context and has its own network and retention policies. Do not submit sensitive material until you have verified the selected provider. Startup probes check CLI versions, logins and model availability without sending a model prompt.
- The host allows up to six concurrent managed answers, ten minutes per answer and 24,000 displayed characters per response. Output is read into memory and stops at 512 KB per stream. Terminal colour codes are removed. Failures and timeouts stay visible, and a timeout names the diagnosed cause, such as an unreachable provider, when the CLI reported one. **Stop** beside a reviewer stops the local process group. It cannot retract a submitted prompt. The process group also ends when an answer completes. A helper that detaches into its own session can outlive the request. No retries run automatically.
- Codex reviews ask the installed CLI for its feature list first, without a login or network request. ArimaOps then disables every listed feature among hooks, apps, plugins, shell, unified exec, multi-agent, memories, browser and computer use, in-app browser and automation, image generation and viewing, remote plugins, dependency installs, worktrees, the background daemon and unbounded reconnection. Codex rejects unknown feature names, so unlisted ones are never passed.
- Antigravity chat starts a new process in an empty directory. ArimaOps passes one JSON input through stdin, requests plan mode, disables slash commands and supplies session rules denying file, command, URL and MCP actions. It displays only the final successful response. These are requested client restrictions. We have not verified live enforcement. Check account history, hooks, plugins and telemetry settings before approving any sensitive input. See the [CLI reference](https://antigravity.google/docs/cli/reference/) and [permission rules](https://antigravity.google/docs/permissions/?tab=cli).
- Managed Copilot requests require Bubblewrap. Chats use a fresh read-only folder and an empty tool list. Tasks expose file search, reading and editing in the private copy. Shell, URL, memory, built-in MCPs and session sync are disabled. Desk runs the project check independently. Each task has its own Copilot session journal next to its worktree. Treat it like the source code and conversation. Discard removes both. No managed session appears in your normal Copilot session history.
- Use the native agent picker or run `agy`, `claude`, `copilot` or `codex` yourself in the terminal for interactive tools, web research, skills and plugins. Terminal sessions operate with normal user permissions. They can edit files and send data. Their transcripts are private to the terminal. ArimaOps does not automatically capture these conversations or enforce a writer lock on your shells.

## Market research and other non-code work

Choose Add project → New research project. Give it a name. Write a decision question under **Brief**, then collect dated URLs and excerpts under **Sources**. These URLs are plain text. Check **Include source notes** only when you want their text appended to the outgoing draft. Select **Ask agents → Open draft**, edit the message and choose recipients.

For a market assessment, have each reviewer distinguish facts, assumptions, gaps and a concrete test. Quote a disagreement for follow-up. Verify claims against the original material before using **Add to report**. Edit the synthesis under **Report** and choose **Export** for a Markdown file. A model answer is not a verified citation.

## Optional features

- **Read briefing** appears in Dot when the inbox has something waiting and eSpeak NG is installed. Choose Tamil or English and press Stop to interrupt. This is synthesized speech. No automatic listening or cloud voice model is enabled.
- **Dictate locally** in Dot appears only with arecord, whisper-cli and an absolute path to a locally installed multilingual model in the ARIMA_WHISPER_MODEL environment variable. Each tap captures up to six seconds. Cancel, closing Dot or losing focus stops capture. Transcription inserts editable text and cannot authorize actions. The local command parser understands a small set of Tamil and English phrases. This is an experimental input method, with no claim of reliable code-switching or real-time dialogue.
- **Talk to Dot** appears when both voice components are installed. Explicitly start a local conversation. Ask a short Tamil or English board question. The answers are rule-based and spoken in English. Dot captures at most three six-second clips. Stop by tapping **Stop conversation**, switching away, saying “stop” or “நிறுத்து” during the next recording, or reaching the 90-second limit. A blank transcript also ends the session. Voice cannot dispatch or approve a task. Transcription quality and delay depend on your model and hardware.

### Android companion

1. Select Workspace settings → Share status. Confirm the local listener and retain the temporary password. The browser board on 127.0.0.1 port 7463 uses username `dot`. It shows project names, status, counts and update time.
2. On your own private tailnet, direct Tailscale Serve HTTPS on the desktop to `http://127.0.0.1:7463`. ArimaOps never starts or modifies Tailscale. Check who in your tailnet can reach the host. Keep the listener private. Do not publish a public endpoint.
3. Install the included test APK on Android 9 or later. Enter your own desktop's full HTTPS address ending in .ts.net and the session password. The app does not verify that the tailnet belongs to you. Check the address before connecting. It updates every 15 seconds while open. Disconnect to forget credentials. Restarting the desktop changes the password.
4. For decisions, stop sharing and choose Allow decisions. This exposes the exact pending decision text to the authenticated Android client. Keep secrets out of requests. Confirm Approve or Decline on the phone. The decision updates the board only. Expired, conflicting or already used requests are rejected. If a connection drops during submission, refresh and check the desktop before any retry.
5. The APK uses a throwaway test signing key. New independently built APKs will require uninstalling the previous test build first. There is no production signing or updater. No phone, emulator or live tailnet was available for this release test.

## What stays local

- ArimaOps has no analytics SDK, public listener, Orca connection or background model call. Dot answers status questions from local data using fixed rules. Status and model discovery can contact providers. Tasks, approved chats and approved trials can consume usage. Reading limits requires confirmation. Dot cannot infer what a person did in a terminal or who wrote a file.
- The desktop stores notes, drafts, owner labels, selected file paths, decisions, research, ratings and the latest 100 messages per chat plus pending requests in unencrypted SQLite under $XDG_STATE_HOME/arimaops-desk/workspace.sqlite3 or ~/.local/state/arimaops-desk/workspace.sqlite3. Drafts, chat contents and project fields use separate rows. A record is capped at 8 MB. Draft writes are debounced by 300 ms. A forced exit can lose recent keystrokes. On first use the app imports the adjacent v0.5 workspace.json in a transaction and leaves the original untouched. Future edits in either version do not synchronize. Close all versions before switching or backing up the whole state directory. The state file is created with owner-only permissions. Keep private text out of drafts unless you want it stored there. Stop the app before moving or removing that file. Research shells start in a separate local folder per project. Dot chat, terminal output and the activity feed are session-only.
- Git status uses optional locks off, hooks disabled and no fetch. Git may invoke configured filters. Submodules and ignored files are excluded. Untracked directories are grouped. Unmerged entries are blockers. Ordinary uncommitted edits are not. The monitor caps output at 4 MiB per project and displays the first 120 paths with conflicts first. The change hint is not a patch identity.
- Tasks, their steps and their results are stored in the same database. Each private copy is a Git worktree under `work/` in the state folder and is removed when you discard the task. Deleting the state folder by hand leaves a stale worktree entry in the project. Clear it with `git worktree prune`.
- Board approvals record intent only. They never authorize file changes or launch an agent. A separate native confirmation is required to save an edit. The desktop permits one managed save per project. No automatic merge or external writer control is provided.

## Build and test

The desktop and test server share one Rust executable. The release embeds the checked-in public/index.html. The source build needs Rust, the cached crates, GTK 3, WebKitGTK 4.1 and SQLite development files, the GTK 3 VTE runtime and pkg-config. Run these commands in the source directory using the offline cache.

```bash
export CARGO_TARGET_DIR="$HOME/.cache/arima-build/target-copilot"
export TMPDIR="$HOME/.cache/arima-build/tmp"
export NODE_PATH="$HOME/.cache/arima-build/deps/node_modules"
mkdir -p "$TMPDIR" "$CARGO_TARGET_DIR"
node build.cjs
cargo build --offline
cargo test --offline
node --test tests/*.test.mjs
node tests/interactive.cjs
node check-agents.cjs
cargo build --offline --locked --release
```

The release executable is `$CARGO_TARGET_DIR/release/arimaops-desk`. For a separate package build, `./packaging/build-deb.sh` writes ArimaOps-2.1.1-amd64.deb in this directory. Run `node build.cjs` before compiling if you change the page. The package has no Python backend or dependency. Checking a Python project still requires its tools, including system Python for the optional syntax and unittest checks. The JavaScript runners invoke test-only Python launchers and fixtures by name. They are excluded from the package.

### Browser testing

```bash
session=$(mktemp -d "$TMPDIR/arima-browser-XXXXXX")
git init -q -b main "$session/project"
"$CARGO_TARGET_DIR/debug/arimaops-desk" --serve-http 7471 --state "$session/state" "$session/project"
```

Open http://127.0.0.1:7471 in a local browser. Omit the project argument to start with the saved folder list for that state directory. Use a disposable project. Changes you apply affect that project and real requests use your CLI accounts. The HTTP test interface has no password. Keep it on a trusted computer. Ctrl+C closes the server. In-page dialogs replace native confirmations and choosers. VTE terminals, sign-in terminals and native previews require the GTK app.

Run `npm run test:integration`, `npm run test:api` and `npm run test:browser` for the Playwright suites on a desktop with a local Chromium executable and Playwright Core. `ARIMA_DESK_BINARY="$CARGO_TARGET_DIR/release/arimaops-desk" node tests/tasks.cjs` runs the same journey with stand-in Claude and Copilot CLIs, Git and real Bubblewrap. Without that variable the launcher uses the executable in the source folder. The installed offline pilot is `arimaops --pilot`. Adding `--live` asks for confirmation before each synthetic Claude and Codex request.

### Test the providers

The simulated workflow covers all four providers. The preflight and live switches retain their original scope of Claude, Codex and Antigravity. Automated tests never invoke the real Copilot CLI.

Run `./check-agents.cjs --preflight` to check actual system CLI states through a disposable project and thread workflow without making a model request. Review the results in `agent-preflight.json`. A successful workflow can include blocked or signed-out providers. Look at each provider separately.

From the source folder, run `./check-agents.cjs` to test routing with stand-ins, or add `--browser` to watch the same test with simulated providers in Chrome. No provider work is sent in either mode.

**Live provider test** — Run `./check-agents.cjs --live` from your regular Ubuntu terminal to authorize one small request per signed-in system CLI. It opens a visible Playwright browser with an isolated profile and runs the desktop UI against the Rust bridge. It supplies a temporary Git folder instead of opening the native picker and approves only the exact prompts defined in `tests/support/briefs.json`. The checks use these assignments.

- Codex receives a synthetic Python checkout function and a request for a one-line fix and test.
- Antigravity receives an independent request for two shipping edge cases in a child chat.
- Claude receives a market-research question about salon appointment reminders, in a second project.

This consumes subscription usage where applicable. Provider software controls its own account, network and retention behavior. The project and notebook are disposable. The local report in `agent-check.json` records status, answer sizes and brief failure reasons. It does not retain prompts or agent responses. A completed turn indicates a reply arrived. Check the answer itself in the terminal. If a keyring cannot be read, ArimaOps leaves the request unsent and shows a distinct keyring warning. A previously saved chat name may still contain text from its first private note. Use Chat options → Rename chat to change it.

### Device checks

From the source directory run `./arimaops-desk --check-desktop` as your normal desktop user. It runs the offline tests, checks WebKit and a VTE child in a disposable window and runs Playwright where available. It writes desktop-check.json with short diagnoses. Exit code 0 means success, 1 means a failure and 2 indicates a blocked check. Use `arimaops --check` for display and CLI discovery without running tests.

See QA.md and RUST-PLAN.md for the checks actually run and remaining device tests.

The UI uses Preact, Lucide, a Griddy Icons lion and locally embedded Geist and Geist Mono fonts. See licenses/ and THIRD-PARTY-RUST.txt for terms.

## Project checks with a local database

An owner can opt in by starting a throwaway service and saving a command that points to its Unix socket. This works with the existing private network namespace. No port, host networking, provider shell permission or Docker mount is required in the check. A read-only bind of a filesystem still permits connections to reachable sockets. This is an opt-in recipe for a trusted project, not a socket allowlist. Use synthetic data and a separate database. Avoid production credentials and do not put secrets in the command, which is shown in task context.

On the host, with the Postgres 16 image already cached, choose a private directory outside the repository and outside /tmp. The example uses an ephemeral database, accessible through a Unix socket only. Stop the disposable container when done.

```bash
base="$HOME/.cache/arima-build"
mkdir -p "$base"
parent=$(mktemp -d "$base/check-XXXXXX")
mkdir "$parent/pg"
docker run -d --pull never --rm --network none --name arima-check-pg \
  --user "$(id -u):$(id -g)" -v "$parent/pg:/var/run/postgresql" \
  --tmpfs "/var/lib/postgresql/data:rw,uid=$(id -u),gid=$(id -g)" \
  -e POSTGRES_DB=batchguard -e POSTGRES_USER=batchguard -e POSTGRES_PASSWORD=batchguard \
  postgres:16 -c listen_addresses=''
docker exec arima-check-pg pg_isready -U batchguard
printf 'DATABASE_URL=postgresql://batchguard@/batchguard?host=%s/pg .venv/bin/python -m pytest -q && cd frontend && node_modules/.bin/tsc -b\n' "$parent"
```

Wait for readiness. Paste the printed command into **Edit project check**. Verify that the DB tests actually ran. Remove the database prefix before stopping the service with `docker stop arima-check-pg`. The socket path must fit the system Unix socket path limit.

## Working from research

**Ask agents** opens a draft addressed to the installed providers. Add an optional short profile in project settings, then choose whether to include it in a draft. Private notes remain separate. **Start a project from this research** carries the brief and report to a new project's unsent first task.

Each comparison starts fresh. In **Compare replies**, a failed recipient can be retried when the composer is empty and other replies have finished. Review and approve the original prompt again. The same comparison shows the latest attempt and the transcript retains the earlier one. Editing the question starts a separate turn. Stream previews are provisional and never qualify as a completed answer.

## Files and tools

Open the paperclip in a chat or reply, or **Files & tools** on the task composer. Choose options before selecting or dropping files. Text extraction runs locally. Edit the preview to remove unnecessary material or secrets. The original bytes are not attached to provider requests. Added excerpts become ordinary editable draft text and are retained in the local transcript when sent. A chat turn with the file or skill heading intact is excluded from automatic chat history. Project tasks run in the usual private working copy and may retain task context across replies.

| Tool | Input and behavior |
|---|---|
| Text | UTF-8 code and documents. Choose up to eight files per import, 6 MiB each. |
| PDF | Poppler reads up to six pages starting at the selected page. Choose another start page for the next section. Scans use English OCR. Force OCR for a PDF with a damaged text layer. |
| Image | English Tesseract OCR on PNG, JPEG, TIFF and WebP. Inspect every digit against the source. |
| Word | DOCX body text only, without macros, headers or embedded media. |
| Table | CSV and TSV can be imported directly or summarized with row, column and missing-cell counts. |
| Library | Up to 20 text snapshots per project. Import again to update a changed source. Removing an entry leaves previously copied excerpts in drafts and transcripts. |
| Skills | Up to 32 local instructions, 4,000 characters each. Import a Markdown file and select **Use as skill**, or enter text in **Skills**. Scripts are never executed by this importer. |

Each preview shows at most 60,000 characters. Trim it to fit the 16,000-character draft. Library items are stored in the workspace SQLite database. No file is automatically selected from the library. Conversion programs run inside Bubblewrap without the network. Install bubblewrap, poppler-utils, unzip, tesseract-ocr and tesseract-ocr-eng for the full document feature set. An extracted Ubuntu Tesseract 5 tree at ~/.local/opt/tesseract-5 also works. Keep the data and shared libraries together with the executable.

### MCP

1. Select **MCP** and enter an optional display name. For stdio, use the absolute path to an installed executable and a JSON array of arguments. For example, a local Node server can use /usr/bin/node with the arguments `["/absolute/path/to/server.cjs"]`. There is no implicit shell or package installation. The program runs with your OS permissions in an empty working directory, with HOME, a minimal PATH and LANG. Use only trusted executables and scripts. They can access your files and network.
2. For Streamable HTTP, use an HTTPS endpoint without credentials, query or fragment. The optional bearer token stays in the open form. Changing endpoints or closing the form clears it. The client uses system curl with TLS verification and does not follow redirects. The server can return JSON or a finite event stream. OAuth login, legacy SSE endpoints and server-initiated client requests are unsupported.
3. **Save server** stores the name, transport, address and argument list locally per project. Keep credentials out of those fields. **List tools** asks you to approve discovery. The list displays the first page returned by the server.
4. Select a tool, inspect its schema and supply a JSON object. **Review tool call** opens a separate confirmation showing the destination, tool and arguments. The server can perform side effects as soon as you approve. Each operation initializes a fresh session and runs once. Tool responses are limited to 1 MiB. Review text or structured output locally before adding it to a draft. Providers cannot invoke these connections automatically.

### Combined review

When at least two recipients are selected, choose a judge from the selected Codex, Copilot or Antigravity accounts. The confirmation names the judge and the additional disclosure. The reviewers start independently. The selected judge receives a fresh request after every original answer finishes. It receives the question and complete answers from that batch, including its own, without private notes or surrounding history. Stopping the judge does not stop the reviewers. Incomplete or truncated answers and combined packets over 64,000 characters skip the judge. The judge reads usage immediately before dispatch and pauses if a reported window is at or above 80% or usage is unavailable. This preflight does not cap the cost of an in-flight request or other manual agent activity.

Open **Compare replies** for the separate answers and combined review. **My decision** stays local. Retry of a failed original answer does not automatically resubmit a judge request.
