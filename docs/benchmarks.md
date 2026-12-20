# ArimaOps Desk Benchmarks & Real-Project Test

Measured on **ArimaOps Desk** (stripped Rust release binary) against a fresh clone of [`sachindots/exposecheck`](https://github.com/sachindots/exposecheck) (Go repository with real Git history, tests, and fixtures).

## Machine

- **CPU:** AMD Ryzen 7 5800H with Radeon Graphics (16 threads)
- **RAM:** 22.3 GiB
- **OS:** Linux x86-64

## Measured Numbers (Before & After HTTP `/` Cache)

| Metric | Before Cache | After Cache | Notes |
| --- | --- | --- | --- |
| Release binary (`arimaops-desk`) | `6.21 MiB` | **`6.21 MiB`** | Stripped Rust binary |
| Self-contained UI (`public/index.html`) | `514.1 KiB` | **`517.0 KiB`** | Preact + Lucide + embedded Geist fonts |
| Cold startup to HTTP ready | `35.9 ms` | **`33.8 ms`** | `--serve-http` against real Git repo |
| Idle RSS memory | `42.41 MiB` | **`42.40 MiB`** | `VmRSS` from `/proc/<pid>/status` |
| RSS under load (500 reqs, conc 10) | `45.19 MiB` | **`46.21 MiB`** | Stable under burst load |
| SQLite base footprint | `4.0 KiB` | **`4.0 KiB`** | `workspace.sqlite3` (WAL mode) |
| HTTP `/` throughput (520 KiB HTML) | `32 req/s` | **`1,344 req/s`** | **42× faster** (`500/500` HTTP 200) |
| HTTP `/` `p50` latency | `311.5 ms` | **`2.95 ms`** | **105× lower** (1.5s TTL + event/POST invalidation) |
| HTTP `/` `p95` latency | `315.7 ms` | **`10.67 ms`** | **30× lower** |

## Manual Real-Project Walkthrough (`exposecheck`)

Tested interactively in Chromium (`1440×900`) against the live `--serve-http` binary:

- **Home & Daily Briefing:** `exposecheck` detected on branch `main`; Daily Briefing card dynamically populated open sprint goals (`review`, `active`, `active`).
- **Files browser:** Real Go source (`main.go`, `internal/sockets/`, `internal/firewall/`, `testdata/`) browsed cleanly with single-line path truncation and hover tooltips.
- **Goal Board & Sprints:** Created `Sprint 1 · Security Hardening`, added 5 real goals across columns, moved a card `To Do → In Progress`, edited title & priority inline, verified progress updated (`1/5 done · 20%`), **reloaded the page**, and confirmed full SQLite persistence. Drag-and-drop moves work between columns with visual drop highlighting.
- **Chats & GFM Markdown:** Saved a private note containing headings, bold, italic, strikethrough, blockquote, checked/unchecked checklists, table, and a fenced Go code block — verified DOM (`tables: 1`, `blockquotes: 1`, `checkboxes: 2`, `codeBlocks: 1`, `whiteSpace: "normal"`).
- **Setup & Settings:** Stepped through all 4 Setup steps, all 6 Settings tabs, and the `Ctrl+Space` Dot overlay with **zero console errors and zero page errors**.

## Resolved from Initial Walkthrough

1. **Private notes in Chats now render full GFM Markdown** (tables, checklists, blockquotes, code blocks with Copy).
2. **HTTP `/` response cache** (1.5s TTL, invalidated immediately on every broadcast event and POST) raised throughput from `32 req/s` to **`1,344 req/s`**.
3. **File tree path truncation** (`<span class="truncate">`) prevents long paths from wrapping mid-word.
4. **Goal Board drag-and-drop & inline card editing** added alongside keyboard `<` / `>` move controls.
