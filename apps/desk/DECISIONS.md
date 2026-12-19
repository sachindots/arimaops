# ArimaOps · Product and engineering decisions

## GitHub Copilot · 18 December 2026

The owner chose GitHub Copilot as the fourth agent in 2.1. It shares the Rust task and review engines, consent, profile selection, approvals and recovery. A single recipient can use recent approved turns from the same profile. Comparing any two, three or four agents sends the same draft separately. The recipient picker stages the selection until Done.

Managed Copilot tasks allow file tools. Desk owns the check and all changes to the original project. The npm launcher starts a separate native process, so a Bubblewrap PID namespace ties both to Desk. An isolated home holds each task’s resumable session apart from interactive history. The existing GitHub CLI quota view remains available independently of the agent login. The CLI contract and offline verification record are in [RUST-PLAN.md](RUST-PLAN.md#copilot-agent).

## Rust desktop · 18 December 2026

The owner chose Rust for the full 2.0 backend. GTK and the loopback test server share the packet handler, storage and task engine. The UI, bridge contract, state location and SQLite schema stay compatible. The browser adapter substitutes in-page dialogs for native prompts. VTE uses the installed GTK 3 library through a small FFI module. The CSV exercise checks a restricted grammar with Rust's csv crate. Python source verification uses the external project toolchain when selected.

## What changed in 1.0 · 17 December 2026

These decisions replace any older text below that disagrees with them.

- **Agents may edit, but only a private copy.** Up to 0.9.1 an agent could only answer in text. A real Codex task therefore wrote nothing. An agent now works in a Git worktree made from a snapshot of the current files.
- **Consent once per project, then Start is the approval.** A dialog before every request trained people to click through it. The first task in a project asks whether agents may work there. After that, pressing Start sends the request. Chats still show the exact text before sending.
- **Applying is a separate step.** The person reads the diff and the check result first. Apply changes the working files only. It stops if the result changed after it was opened, or if the project changed in the same place.
- **ArimaOps runs the check, not the agent.** An agent saying that tests pass is not evidence. The check runs without network access and cannot write outside the copy. Installed packages are visible to it because `npm test` cannot work without them.
- **Claude edits without running commands.** Its command sandbox cannot start on this Ubuntu setup. Running commands without one would break the private-copy promise, so it gets file tools only.
- **Dot is a place to start and steer work.** It opens with Ctrl+Space, recognises a small set of exact phrases on this computer and treats everything else as a task. Dot makes no model call of its own. A phrase it is unsure about leads to a question, never a guess.
- **Home replaces the mission board.** Work that needs a person comes first, then running work, then finished work.

Tasks are capped at four at once and 30 minutes a turn. Revisit both with real use.

---

16 December 2026 · Desktop 0.8.0 · Local trial

## The product

Dot helps one person coordinate software, research, writing and market work across projects. A project has a goal and decisions. Each task has an outcome, owner, allowed actions, inputs, verification and a stop condition. A conversation helps a person work on a task. The task record remains authoritative when a chat ends or a model changes.

The previous ArimaOps application stays separate. The desktop still opens on the mission board. Show recent conversations under their project and keep Dot available without a permanent column. Screen 04 is the task detail in the desktop app. The focused task is attached to its owning chat. Eligible branches can ask for a second opinion. Private notes remain outside outgoing history.

## Model selection

1. Filter by permitted operation, approved data, supported CLI and user account. A CLI on PATH does not prove a particular model is available. If a model cannot run, report the problem. Never silently send to a different vendor.
2. Compare similar work. Prefer the actual model version, reasoning effort, tool set and task category. When only an alias is available, show that uncertainty. Do not claim an alias represents an immutable model version.
3. With little data, use a transparent task default. A short reversible draft can go to Haiku. A reproducible code defect can start with the user's Codex default. Reserve broader reasoning for ambiguous, high-impact changes. For an independent opinion choose a fresh reviewer, ideally different from the author.
4. Keep public benchmarks separate from personal evidence. Track the benchmark, version, harness, date and source. Do not merge incompatible runs. Provider API prices cannot predict subscription quota. A missing quota is unknown, never unlimited.
5. In this release the app retains a separate history of explicitly rated answers, including projects outside the active window. A positive outcome means the user verified the current inputs and accepted the result with little or no correction. Incorrect results or major rework count against it. Cancellations, private notes, simulated exercises and unrated responses do not count. A profile with at least five ratings needs a majority of positive results to be suggested ahead of an untested option. If every eligible profile has a poor record, Dot asks for an explicit selection. These thresholds are provisional UI heuristics. The counts do not establish statistical confidence. Scores use requested profiles. Manual testing is still required. No model sees the rating history.
6. Later, retain independent outcome records rather than relying on rolling chat history. Track blocked attempts, outright failures, rework, latency, quota pressure and cost per verified outcome. Keep quality ahead of raw speed. Include failed attempts in reliability metrics to avoid survivorship bias.

## Shared instructions and integrations

The five original playbooks in this release use one instruction source per task. Each has a purpose and an observable result. Planning and independent verification draw on pstack. A narrow, maintainable repair and removing unnecessary complexity draw on Ponytail. The originals remain installed and unmodified. There is no dependency on a vendor-specific command or on either plugin.

Only the selected instructions and the user's chosen text enter a new draft. A text playbook cannot grant tool access. Managed requests are routed to approved recipients. Antigravity default is an explicit choice with session-scoped tool denials. Live verification is pending. Neon remains a separate manual import. No global plugin installer, executable hooks or automatic third-party tools are included.

Keep the Elephant–Goldfish split for independent opinions. Give the author the approved project context and give reviewers a frozen brief, selected evidence and relevant decisions. Exclude the author’s conversation. Present disagreements to the user. Keep model size selection independent of the reviewer role.

Evaluate Microsoft TokenEconomizer later in a disposable test project. Compare verified outcomes, rework, latency and total usage including any extra model calls. Do not enable transcript processing, model-powered hooks or tool pruning silently. A universal capability catalog can describe availability per host. An unsupported capability remains unavailable.

## First engineering trial

The offline CSV exercise runs actual Python checks against two bundled versions in temporary directories. It demonstrates a regression, verification and single-use acceptance. Choose either the predefined repair or a managed request for a constrained CSV repair. It never lets a model execute arbitrary code. The browser demo replays the same captured output.

The separate real-file path proposes a replacement for one Python or JSON file, parses it in an isolated Python invocation and requires inspection before application. A syntax check does not establish behavior. A user-defined JSON pointer can demonstrate failure and success locally. The experimental Python gate compares a limited standard-library suite on disposable copies and refuses execution without namespace isolation. Full dependency-aware repository tests remain future work. Use one managed writer per repository. Record the starting input digest, permitted files and exact verification command. Apply the proposed edit only inside the disposable copy. Review the tested diff before any application to a working repository. Check the original input again just before applying. A changed base invalidates that approval. Separate reviewers receive the same frozen evidence and remain read-only.

Do not run generated code on the host simply because it lives in a temporary directory. A disposable copy protects a working tree from ordinary edits. It does not isolate credentials, network, processes or filesystem access. Validate containment before enabling generated execution.

## What the reading changed

The user-provided review book on GPT-6.3 Astra, Codex and agent architecture is a reference, not an instruction set. These are the engineering choices drawn from it.

| Chapters | Decision |
|---|---|
| 3–5, 21–22 | Select a model and reasoning effort per task. Keep the conditions behind reported scores. |
| 6–9 | Persistence does not widen permissions. Record an action ID before external effects. After a crash, reconcile unknown outcomes before any retry. |
| 10–15 | Load narrow instructions on demand. State the outcome, constraints and verification up front. Distinguish advice, queued follow-ups and explicit steering. |
| 16–18 | The host enforces permissions. A failed check or timeout stops the attempt. Store a precise defect and proposed next action. Only the user approves another try. Invalidate only checks whose inputs changed. |
| 19–20 | Include conflicting sources, insufficient evidence, malformed references, tool failure, stale approval and duplicate actions in testing. |
| 23–24 | Pilot a reproducible bug first. No large agent graph, perpetual manager loop or automatic migration. |

## Memory and voice

Keep notes private unless promoted to a dated decision or scheduled reminder. A reminder never launches a task. Let the user see any context before it is shared. Dot can recommend an owner, model and tools. The user approves assignment, reassignment, external calls and edits.

The optional local voice experiment supports short Tamil or English board questions and English synthesized responses. A foreground session is capped at three clips and 90 seconds. Losing focus or tapping Stop interrupts it. No transcript reaches a provider. Dictation into the editable composer stays separate. Natural bilingual speech and reliable interruption by talking over a response require device trials.

Measure interruption delay, response onset, task and agent names, language switching, corrections and unintended dispatches. The initial targets are under 300 ms for stopping playback, under 1.5 seconds median to start an ordinary response and zero unapproved actions. These targets have not been measured.


## Release boundaries

The Android app is a companion. Status sharing and remote decisions require separate opt-in. A single-use board ticket allows only recording the visible request. Agent dispatch, retries, edits, shells, secret storage and project history stay off the phone. Revalidate the desktop request before each write and refuse stale desktop forms.

Skills are project-scoped text picked explicitly per assignment. Manual Antigravity imports remain separate from model ratings. Exact duplicate lines may be removed with Undo before the draft is created. Automatic prompt compression, executable plugin installation and external telemetry remain off.
