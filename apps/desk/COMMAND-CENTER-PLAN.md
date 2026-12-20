# Command center, @-mention chat, quieter compose, token budget

Status: plan, not built. 20 Dec 2026.

## What you asked for

1. A main command center dashboard.
2. A chat where `@claude`, `@copilot`, `@codex` and `@agy` send a message only to the agents you tag. The others never get that text.
3. A cleaner compose area. Today a four-agent chat stacks four rows above the text box, as in your screenshot.
4. Less token waste on simple requests.

## What the code does today

- **Privacy already holds at the wire.** Each agent runs as its own CLI process and gets only the draft. History is added only when the draft goes to a single agent, and then it holds just that agent's own last two exchanges (`continuity` in `ui/sessions.mjs`, `approved` in `src/review.rs`). An agent never sees another agent's replies unless you quote them.
- **Tagging is weak.** Only one tag works, and only at the start of the draft. A tag that disagrees with the picked recipients blocks sending with "This tag conflicts with the selected recipient".
- **Three habits waste tokens:**
  - Combined review is **on by default**: two or more recipients add an extra Codex request that rereads every answer.
  - Every message uses the CLI's default model, often the largest one.
  - Only the judge checks the 20% reserve. Normal sends spend an agent down to zero.
- **The four CLIs already take model and effort flags** (`src/providers.rs`: `--model`, plus `--effort`, `--reasoning-effort` or `model_reasoning_effort`). A cheaper tier is a flag choice, not new plumbing.

## The plan

### 1. Tags pick who gets the message

- When the draft starts with `@claude @copilot `, those tags become recipient chips and the text that follows is the message. This extends today's `tagged()` from one tag to several.
- Tags replace the current recipients, so the conflict error goes away.
- With no tag, the message goes to whoever you messaged last in this chat, the same as now. With nobody chosen, it is a private note.
- Typing `@` shows the signed-in agents as chips. Click one to add it.
- A tag in the middle of a sentence (`ask @codex about X`) stays plain text. A small "Add Codex?" button appears, so a passing mention never routes the message by accident.
- Every message you send shows who got it: `to Claude · Copilot`.
- The Rust side doesn't change for recipients. The native "Send this exact prompt?" dialog already names every recipient before anything leaves the machine.

### 2. Compose becomes one strip and one box

```
 ┌───────────────────────────────────────────────────────────────┐
 │ To (✳ Claude ×) (C Copilot ×) [+]     Quick ▾   ≈300 tokens ⚙ │
 ├───────────────────────────────────────────────────────────────┤
 │ why is the build slow?                                        │
 ├───────────────────────────────────────────────────────────────┤
 │ 📎  +                                       Review & send  ↑  │
 └───────────────────────────────────────────────────────────────┘
  ! Copilot is signed out. Sign in or remove it.     (only when there is a problem)
```

- **Placeholder:** "Message · type @ to pick agents". With no recipients it reads "Private note · type @ to ask an agent".
- **⚙ opens "Send options",** which holds everything that used to stack up:
  - Send as (account per agent, model)
  - Combined review (Off by default)
  - Include recent turns, with Preview
  - Reply format
  - Manage accounts
- **The four "System · Signed in" pairs leave the screen.** An agent shows up only with a red dot when it isn't signed in, or a "Once" badge when you switched its account for one message.
- **"Each reviewer starts with this draft and no prior chat" moves** into the Send options sheet.

### 3. Token budget, with no extra AI call to decide it

Every message gets a tier, shown as the `Quick ▾` chip:

| Tier | Picked automatically when | Claude | Codex | Copilot | Antigravity |
|---|---|---|---|---|---|
| Quick | ≤ 400 characters, no code block, no attached file | Haiku | default model, low effort | low effort | default |
| Standard | everything else | CLI default (today's behavior) | default | default | default |
| Deep | over 4,000 characters, or a fix/review/research playbook | Opus | GPT-6.3 Astra, high | default | default |

- **You can always override.** Click the chip to change the tier for one message. A model you pinned for the project in Accounts always wins over the tier.
- **The tier table lives in `routes.json`** (a new `tiers` block), so it is edited in one place.
- **Combined review defaults to Off** and is not offered on Quick.
- **Your 20% rule applies to every send, not just the judge.** An agent whose last read usage is at 80% or more is left out of that send, and the confirm dialog says so: "Codex skipped: 84% used, 20% reserve kept". Claude's usage can't be read, so Claude is sent and marked "usage unknown". The check uses saved readings only and never contacts the provider on its own.
- **The strip shows a token estimate:** characters ÷ 4 × recipients, plus the judge when it's on. It is labeled ≈ because it is an estimate.
- **Tasks use the same tiers.** When a task's model and effort are left on Auto, the tier fills them in, so "add one line to the README" doesn't run on the biggest model.
- **Each message and task saves its tier and estimate,** so the dashboard can total today's spend without a new store.

Rust owns the policy: `review::pick(tier, provider, pinned, routes)` and `review::reserve(usage)` (renamed from `check_reserve`). Both `prepare` (chat) and run start (tasks) call them. The UI sends only the tier you see; Rust checks that it is one of the three names and maps it.

### 4. Command center replaces the top of Home

```
 Command center                                               Sun 20 Dec
 ┌ Claude ──────┐┌ Codex ───────┐┌ Antigravity ─┐┌ Copilot ─────┐
 │● signed in   ││● signed in   ││● signed in   ││○ sign in     │
 │usage unknown ││▓▓▓▓▓░|░ 62%  ││▓▓░░░░|░ 21%  ││▓▓▓▓▓▓|▓ 84%  │
 │1 running     ││idle          ││2 running     ││held · reserve│
 │≈6k today     ││≈9k today     ││≈2k today     ││0 today       │
 └──────────────┘└──────────────┘└──────────────┘└──────────────┘
 [ Task composer: project ▾  agent ▾  tier ▾  model ▾  …   Start ]
 ┌ Needs you (3) ───────────────────┐┌ Running (3) ─────────────────────┐
 │ Apply · BatchGuard · 3 files     ││ Codex · fix flaky test     02:14 │
 │ Approve · Desk inbox             ││ Antigravity · research     00:40 │
 │ Failed reply · Copilot  [Retry]  ││ Claude reply · "why slow"   …    │
 └──────────────────────────────────┘└──────────────────────────────────┘
 ┌ Today ───────────────────────────┐┌ Projects ────────────────────────┐
 │ Done 4 · Pending 2               ││ BatchGuard   ● working           │
 │ 7 of 11 sends were Quick         ││ Desk         ◌ needs you         │
 └──────────────────────────────────┘└──────────────────────────────────┘
   | = the 80% line where your 20% reserve starts
```

The dashboard answers three questions: who is working, what needs me, and what it is costing. Every panel reads data the app already has:

- account profiles and saved limits
- the inbox queue
- runs
- pending and failed chat replies
- `dailyDigest`
- the tier and estimate saved on each message

On wide windows it is two columns; on narrow ones, one.

## Build order

Each step is tested before the next one starts.

1. **Stop the waste first.** Combined review defaults to Off, and the reserve check covers every recipient. Small Rust and JS changes, with tests.
2. **Tiers.** Add the `tiers` block to `routes.json`, `review::pick`, `tier` in chat sends and task starts, the JS `tierOf` suggestion, and the chip. Tests on both sides.
3. **Tags.** Several leading tags, the `@` chips, the "Add Codex?" hint, and the `to …` label. Remove the conflict block.
4. **Compose strip and Send options sheet** (`ui/projects.jsx`, `ui/accounts.jsx`, CSS).
5. **Command center** (`ui/tasks.jsx` `Home`, CSS).
6. **Prove it in the field workspace with real agents:**
   - Tag two agents and check that only two replies come back and the other two CLIs never start.
   - Check that the confirm dialog shows Haiku and low effort for a Quick message.
   - Push one agent over 80% and check that it is skipped.
   - Take screenshots at 1600 px and 900 px.
   - Run the full suites, then rebuild the .deb.

## How it was designed

Two designs were drafted in parallel.

- **A (base) extended today's shape:** recipients stay in the chat, the policy is a pure Rust function, and spend is totaled from saved messages.
- **B redesigned it from scratch,** with per-agent "lanes" built only in Rust, a spend ledger file with daily allowances, and the Recipients sheet reduced to inserting tags.

The plan above uses A as the base and takes three pieces from B:

- the clickable tier chip, instead of A's `#deep` hashtag
- the 80% line on each agent's usage bar
- the `to …` label on sent messages

Rejected from B:

- **Rust-only prompt building with history for every agent in a group send.** It is a large rewrite, it raises tokens on group sends (the opposite of the goal), and the confirm dialog would show four different prompts.
- **The ledger file and daily allowances.** It is a new store with guessed limits, and totals from messages answer the same question.

Rejected from A: mirrored recipient and tier parsers in both JS and Rust. The UI sends the recipients and tier it shows, and the native confirm dialog already makes you approve both.

## Decisions for you

- **Mid-sentence tags:** plain text with an "Add Codex?" button (this plan), or route automatically?
- **Quick models:** Haiku for Claude, low effort for Codex and Copilot. Or name your own.
- **An agent at 80% or more:** skip it and say so in the confirm dialog (this plan), or block the whole send?

## Not covered

- **Real token counts:** Claude's CLI reports usage in its final event, and Copilot reports premium requests. Reading those would replace the ≈ estimate for those two. It's a good follow-up, but not needed for the savings.
- **Antigravity:** not yet checked whether it accepts `--effort low`. If it rejects the flag, Quick changes nothing for Antigravity.
