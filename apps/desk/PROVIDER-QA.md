# ArimaOps provider acceptance plan

The release question is whether someone can select an account, finish real work and return to the right project without losing a draft or sending it to another account. A green simulated journey alone never qualifies a release.

## 0.9.1 candidate · 17 December 2026

**Release held.** The desktop suite passed 14 of 18 stages. The three installed CLIs passed the empty-profile and login-flag checks. The real-status test never invoked a model. There is no live answer or account-switching sign-off.

| CLI | Empty named profile | System state observed in this session | Missing evidence |
| --- | --- | --- | --- |
| Claude Code 2.1.319 | Signed out. Subscription, SSO and Console flags recognized. | Signed out | Complete sign-in, verify the account, request a research reply |
| Codex 0.162.1 | Signed out. Browser and device options recognized. | Signed in locally. Network sockets denied. | Confirm the active account and obtain a checkout fix |
| Antigravity 1.5.32 | Signed out. Browser and manual code options recognized. | System keyring inaccessible | Complete sign-in, verify independent profiles and obtain a QA reply |

The Antigravity empty profile initially tried the desktop keyring. With file storage requested for named profiles it reported signed out without the keyring warning. This verifies the lookup behavior only. No token was transferred, no system login changed and no live quota was consumed.

### Evidence

- The packaged UI and Python service created a temporary Git project and a research project with three chats. SQLite reopen, note separation and disabled sends passed using real CLI statuses. This used an in-process UI harness and temporary folder selection.
- Simulated answers separately verified routing, model choice, alternate login actions, draft-preserving question buttons, inert code previews and export requests for all three providers. The native chooser was substituted in export tests. Actual writes to temporary files verified byte preservation, private permissions, cancellation and refusal to replace existing files or symlinks.
- 76 of 77 Python tests passed. One phone server test could not create a socket. All 28 JavaScript and 4 Rust tests passed. Real VTE child-process checks and the Git monitor passed.
- Four incomplete stages were the Python suite with the phone test, the phone HTTP suite with the same socket denial, desktop integration with a Chromium socket denial, and browser layout tests with a Python process creation error (EPERM). The separate native GTK check had no display. Screen layout and OAuth dialogs still need visual validation.
- The Ubuntu amd64 package was built and extracted. Its launcher passed dependency checks. The shipped backend, monitor and UI matched the source build byte for byte. Empty-profile, preflight and simulated journeys were repeated on that extracted copy. Version 0.9.0 remained installed.
- Candidate SHA-256 is `8bbdb7482f77c8d916a76eef0a83eaa2ae9b662253aadde44e060f007bf8110a`. See `TEST-RESULTS-0.9.1.json` for stage outcomes in the source workspace.

### Reproduce from the source folder

| Command | What it proves |
| --- | --- |
| `/usr/bin/python3 -B tests/cli_preflight.py` | Installed tools, empty profile behavior and login option names |
| `node check-agents.cjs --preflight` | Real CLI states and draft routing with provider sends disabled |
| `node tests/interactive.cjs` | Compiled interface behavior with simulated replies |
| `node check-agents.cjs` | Temporary project and thread workflow with substitute executables |
| `./check-desktop.py` | Approval bridge, native desktop availability and browser suites |
| `node check-agents.cjs --live` | Opt-in only. One synthetic request per eligible system login. May consume quota. Inspect content as well as transport success. |

## Reference and product decisions

I inspected the bundled main process in the local Orca Dev 1.4.310 AppImage (SHA-256 4bc84dc0a01143351d60af0409d3e4add540b364ff90f341c1ec213980ce986f) without running it, plus the [Orca settings reference](https://orca.dev/docs/settings), [Orca account guide](https://orca.dev/docs/agents/codex-hot-swap) and [Codex setup](https://orca.dev/docs/agents/codex). The local build separates account homes, uses a dedicated sign-in context for Google, and checks identity before accepting a new Codex or Claude login. Orca's settings reference describes switching the shared Antigravity login. ArimaOps instead requests separate file storage for each named Google profile. Confirm the identity independently before relying on separation. A CLI status check establishes less than an identity check.

ArimaOps implements per-project model IDs for managed chats and per-request profile choices. Automatic failover is deliberately off. Dynamic model discovery, verified account identities, synced plugin configuration and full Orca feature parity are outside this build.

The interactive renderer accepts a literal [A2UI ChoicePicker](https://a2ui.org/specification/v0_9/catalogs/basic/catalog.json) or a limited two-message A2UI surface. File export uses the local chat record. [ADK artifact versioning](https://adk.dev/artifacts/) and execution of generated code are not included.

| Workflow | ArimaOps target | Release evidence |
| --- | --- | --- |
| Start | Open the local desk immediately. Show installed tools separately from sign-in state. | Fresh workspace with no CLIs, with signed-out CLIs and with established logins |
| Connect | One add-and-sign-in action. Keep the native browser, device or manual code flow inside the selected CLI. | Complete, cancel, retry and verify the existing system login still works |
| Select | Per-project defaults plus a visible one-request override. Never silently switch subscriptions. | Use two different logins side by side, restart, then compare the recipient, continuity and billed account |
| Recover | Distinguish keyring failure, unknown status, signed out, missing binary, usage limits and transport failures. Keep the draft. | Force each failure and count actual requests |
| Work | One code project, a separate research project and three independent threads. | One useful answer per CLI, correct attribution after restart and no private note leakage |
| Interact | Each provider can ask a question and produce a file in chat. | Choice becomes an editable draft. Inspect and save a file, cancel a save, reject unsafe paths and verify file contents. |

## Test order

1. Run the source and desktop checks in a disposable directory. Exercise real CLI status commands with empty homes. No keys, provider prompts or personal workspaces belong in this stage.
2. Test setup via **Workspace settings → Accounts**. Try a blank and duplicate label. Cancel at the confirmation, cancel mid-login, then complete a login. Reopen the desk and recheck. Compare each CLI's own signed-in identity privately. Check both browser and alternate flows. No secrets or browser URLs in evidence.
3. Set Work on project A and System on project B. Override one request to Personal. Compare the native review text, reply attribution, next selection and included history. Block a missing profile and a switch while an agent terminal is open. A wrong-account send is a release blocker.
4. Run the disposable project journey. In the code project save a private note, request a checkout fix from Codex and branch into Antigravity QA. In the research project ask Claude for interview questions. Return to each thread after restart. Check actual answer content, pending/failed counts and restored drafts.
5. Repeat structured replies for all three providers. Test an unknown component, a question that resembles a command, a stale account, an existing draft and a file containing markup. No click should execute code, send text, fetch a URL or silently overwrite a file.
6. Recheck the extracted Debian package, including desktop startup and sign-in dialogs. Repeat with a normal unlocked desktop before marking OAuth, real replies or a release as passed.

Record **pass**, **fail**, **blocked** or **untested** separately per provider. Record CLI versions, selected profile type, request count, result and failure category. Never include login contents, raw provider diagnostics or user projects.
