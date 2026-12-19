# ArimaOps Desk 2.3.0

ArimaOps is a desktop app for Ubuntu that gives coding tasks to the agents you already use, including Codex, Claude, Antigravity and GitHub Copilot. You type a request. The agent works in a private copy of your project. You read the changes and the check result, then decide whether to apply them.

The Rust desktop app runs locally and uses your existing CLI logins. Phone sharing and the browser test server are opt-in.

## Screen Studio

Open **Screen Studio** in the sidebar or press **Ctrl + Shift + D**. Choose **Try an example** to practice on a fictional release screen.

* **Capture & mark** takes one image. On Wayland the desktop portal lets you choose what to capture and may save an original copy. On X11 the optional `~/.local/bin/deskdive` reads the display once. You can also open, drop or paste a PNG, JPEG or WebP.
* Click to pin notes. Drag with **Cover** to hide private details. **Read text** uses local English Tesseract on the covered image. Check the extracted text before using it. Adding or undoing a cover clears the previous OCR result. **Save PNG** exports flattened covers and numbered pins. The original file stays unchanged.
* **Add to task draft** appends notes, pin locations and reviewed text. It preserves the existing draft and leaves sending to you. The image stays out of the draft. The sample and HTTP views have no live capture or control buttons.
* In the desktop app, choose **Control with D → Speak command** to dictate one English command. Speak for up to 15 seconds, then pause. **Cancel voice input** or switching windows discards that turn. The microphone closes before local transcription. Check the words and edit any mistakes. **Add by voice** extends a draft. **Review & share** starts the separate screen permission flow. Dictation cannot approve an action. After D replies, choose **Read reply** for English speech (up to 650 characters) or **Speak next command** for a fresh request.
* Voice input uses the default PipeWire microphone, `pw-record`, `whisper-cli` and the local D model at `~/.local/share/d-assistant/models/ggml-large-v3-turbo-q5_0.bin`. Set `ARIMA_WHISPER_MODEL` to an absolute model path to override it. Screen Studio passes audio through memory, keeps no recording and sends only the reviewed command with the screen when you authorize sharing. Readback uses `espeak-ng`.
* **Control with D** opens an independent live session. Covers on an imported picture cannot hide anything on your live monitor. Close sensitive windows and notifications first. D sends your request and monitor images to Google Gemini through the system Antigravity account. You need `~/.local/bin/agy`, Bubblewrap, GNOME Remote Desktop and ScreenCast portals and GStreamer with PipeWire and JPEG support.
* After the native permission check, select a screen and watch the D window. Keep the mouse still and wait for a crosshair. D waits two seconds after sharing starts before it begins monitoring for physical takeover. Confirm each click, scroll, typed string, shortcut or app launch. An amber crosshair shows the proposed pointer position on a recent frame. The screen may change before the action runs. Review the exact action and select **Allow once** or **Stop D**. Approvals expire after 30 seconds. Wait for the next request before moving the mouse. Physical input between requests can end the task. On GNOME the helper matches the selected display to its active pixel dimensions, including fractional scaling. Each session ends after one task, 40 actions or six minutes. Gemini usage is sampled before starting and every 30 seconds. Either window at 80% or missing data stops D. Provider metering can lag.

The Debian build includes the reviewed D helper. Source builds can use the matching `arimaops-hands` under `~/.cache/arima-build/target-d2/release` built from the sibling D workspace. D's existing tray and voice commands remain separate.

## Install

1. Close the older app first. Desk 2.3 uses the existing workspace and SQLite schema. Back up `~/.local/state/arimaops-desk` while the app is closed if you want a rollback copy.
2. Open **ArimaOps-2.3.0-3-amd64.deb** in the package installer on x86-64 Ubuntu 24.04 or later.
3. Start **ArimaOps** from Applications or run `arimaops`.

Install Bubblewrap (`sudo apt install bubblewrap`) if the package installer skipped it. Project checks and managed Copilot requests need it.

For source builds and browser testing, see [REFERENCE.md](REFERENCE.md#build-and-test). The binary embeds the same page for GTK and the browser. The browser command requires a separate state folder and serves only on 127.0.0.1.

## Use GitHub Copilot

Install GitHub Copilot CLI (`copilot`) and check **Workspace settings → Accounts**. Sign in there or use `copilot login` in a terminal. Desk reads sign-in status without making a model request. Use **Usage → Read limits** to check your plan. On System, that view uses the active GitHub CLI (`gh`) login when available. Check that it matches your Copilot login.

Choose **Copilot** in the task composer or Dot. In a chat or Research desk, start with `@Copilot ` or use **Choose recipients**. Select any group or **Compare all**, choose **Done**, then **Review & send**. Each reviewer receives the same draft independently.

## Files, plugins and the judge

Choose **Files & tools** on a new task or the paperclip on a task reply or chat. Drop files into **Files** and edit the local preview. **Add to draft** inserts the selected text. Read it before you start a task or send a chat. **Save to library** keeps a copy of the extracted text for this project. **Skills** stores reusable instructions, including reviewed Markdown. **MCP** connects to trusted local programs and HTTPS endpoints with separate approval for discovery and each tool call.

In a multi-agent chat, **Combined review** selects a judge from the recipients. It defaults to Codex when available. Choose **Off** for independent answers only. Confirming a judged comparison authorizes an additional usage check and one request containing your question and the other agents’ answers, including the judge’s first answer. Open **Compare replies** for the individual answers, combined review and a private decision.

See [document and MCP setup](REFERENCE.md#files-and-tools) for optional dependencies, storage and limits.

## First five minutes

1. Choose **Create project** to start a new folder, or **Open a folder** for a Git project you have.
2. Type what you want done and press Enter. The row under the box picks the project, agent, model and effort.
3. The first task in each project asks **Let agents work in this project?** Choose **Allow and start**. You are asked once per project.
4. Watch the steps. Reply to change direction, or press **Stop**.
5. Read the changes, then choose **Apply to project**. **Undo** takes them back out until you send another reply.

Apply changes the working files only. For a conflict, open the task and use **Choose files** to uncheck the conflicting paths. The selected files apply together, and Undo affects only those files. The previous check covered a different set of changes. Review skipped edits before continuing the task.

**Commit…** is a separate optional action after Apply. It creates an unsigned local commit with your Git identity and ends Undo. The starting snapshot must match HEAD and the index must be clean. Use Git directly for hooks, signing or a project with unrelated changes. Desk never pushes.

## Dot

Press **Ctrl+Space** in the app to open Dot from any screen. Type a task and press Enter, or use a short command:

| Type | What happens |
|---|---|
| `What changed?`, `What is blocked?`, `Which agents are running?` | Answers from this computer. No agent is called. |
| `stop`, `apply`, `undo` | Acts on the task Dot is showing. `apply` shows the changes first. |
| `open Tea shop` | Goes to a project or task. |
| `new project Tea shop` | Starts the new project form. |
| `remember call the printer` | Opens a private note with that text. |

Anything longer becomes a task. If Dot cannot tell a question from a task, it asks. Press **Esc** to close Dot while work goes on, or **Esc twice** to stop the task it was showing.

To open Dot from anywhere in Ubuntu, go to **Settings → Keyboard → Custom Shortcuts** and add the command `arimaops --dot`.

## Project checks

A check is one command, such as `npm test` or `python3 -m unittest`. ArimaOps suggests one when it recognises the project. It runs the check itself after every turn, in the private copy, with a separate network namespace and read-only host files. Root dependencies and Git-ignored `node_modules` and `.venv` up to three path components deep are mounted without changing the originals. Filesystem Unix sockets outside the sandbox's private temporary directory can still reach local services. See the [disposable Postgres check](REFERENCE.md#project-checks-with-a-local-database). Only run trusted checks.

A failed check does not block you. Choose **Fix the check** to send the output back to the agent, or apply anyway.

## What agents can and cannot do

- They work in a separate copy made from your current files, uncommitted edits included. Up to four tasks run at once, for at most 30 minutes a turn.
- Secret files such as `.env`, private keys and `credentials.json` are never copied. If an agent creates one, it is listed as not included and is never applied.
- If your project changed in the same place meanwhile, nothing is applied and ArimaOps tells you which file.
- Codex and Antigravity can run commands inside their own sandbox. Claude and Copilot have file tools only in managed tasks. Desk runs the project check separately.
- The agent sends what it reads to its provider, under your account. ArimaOps adds no analytics.
- Codex can read files anywhere your account can, including secrets elsewhere in your home folder. Its sandbox blocks writing outside the copy and network access, not reading.

If ArimaOps closes or crashes, running agents end with it. The task shows **Interrupted** and keeps its files. Choose **Continue** to pick it up.

## The rest of the app

| Place | Use it for |
|---|---|
| **Chats** | Asking without changing files. Compare answers from several agents, or branch a tangent. |
| **Files** | Reading, editing and comparing files. |
| **Notes** | A brief, sources and a report for a project, plus private reminders. |
| **Terminal** | A normal shell, or a native agent with its own tools and permissions. |
| **Inbox** | Blockers, approvals, reminders and unread replies from every project. |
| **Quick open** (Ctrl+K) | Any project, task, chat, file or action. |
| **Workspace settings** | Accounts, models, phone access and usage, including limits for Codex, Antigravity and GitHub Copilot. |

## If something looks wrong

| You see | Do this |
|---|---|
| Usage limit reported | Choose **Try with** another agent, or wait for the limit to reset. |
| Signed out, or login needs checking | Choose **Sign in** or **Accounts** under the request box. |
| Check could not run or Copilot could not start safely | Check that Bubblewrap is installed and allowed to create namespaces. |
| The agent ended without an answer | One of its actions may have been blocked. Reword the request or try another agent. |
| Network access is blocked | Start ArimaOps from Applications, not from inside another tool. |

## More

- [REFERENCE.md](REFERENCE.md): accounts, chats, file editing, phone access, voice, storage, building and testing.
- [QA.md](QA.md): what was tested for this release, and what was not.
- [DECISIONS.md](DECISIONS.md): why it works this way.
- `ArimaOps-Layout.html`: a click-through tour with made-up data. Open it in a browser.

The UI uses Preact, Lucide, a Griddy Icons lion and embedded Geist and Geist Mono fonts. See `licenses/` and `THIRD-PARTY-RUST.txt` for terms.
