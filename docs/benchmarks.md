# ArimaOps Desk Benchmarks & Real-Project Test

Measured on **ArimaOps Desk v2.4.0** (stripped Rust release binary) against a fresh clone of [`sachindots/exposecheck`](https://github.com/sachindots/exposecheck) (Go repository with real Git history, tests, and fixtures).

## Machine

- **CPU:** AMD Ryzen 7 5800H with Radeon Graphics (16 threads)
- **RAM:** 22.3 GiB
- **OS:** Linux x86-64

## Measured Numbers

| Metric | Value | Notes |
| --- | --- | --- |
| Release binary (`arimaops-desk`) | **6.21 MiB** | Stripped Rust binary |
| Self-contained UI (`public/index.html`) | **514.1 KiB** | Preact + Lucide + embedded Geist & Geist Mono |
| Cold startup to HTTP ready | **35.9 ms** | `--serve-http` against real Git repo |
| Idle RSS memory | **42.41 MiB** | `VmRSS` from `/proc/<pid>/status` |
| RSS under load | **45.19 MiB** | After 500 concurrent requests (concurrency 10) |
| SQLite base footprint | **4.0 KiB** | `workspace.sqlite3` (WAL mode) |
| HTTP `/` throughput (517.4 KiB HTML) | **32 req/s** | `p50: 311.5 ms`, `p95: 315.7 ms`, `p99: 318.5 ms` (500/500 HTTP 200) |

## Manual Real-Project Walkthrough (`exposecheck`)

Tested interactively in Chromium (`1440×900`) against the live `--serve-http` binary:

- **Home & Daily Briefing:** `exposecheck` detected cleanly on branch `main`; Daily Briefing card dynamically populated all 3 open sprint goals (`review`, `active`, `active`).
- **Files browser:** Real Go source (`main.go`, `internal/sockets/`, `internal/firewall/`, `testdata/`) browsed cleanly with Geist Mono rendering.
- **Goal Board & Sprints:** Created `Sprint 1 · Security Hardening`, added 5 real security goals across columns, moved a card `To Do → In Progress`, verified progress updated to `1/5 done · 20%`, **reloaded the page**, and confirmed full SQLite persistence.
- **Setup & Settings:** Stepped through all 4 Setup steps, all 6 Settings tabs, and the `Ctrl+Space` Dot overlay with **zero console errors and zero page errors**.

## Known Gaps & Next Improvements

These real findings came directly from the `exposecheck` walkthrough and benchmark:

1. **Private notes in Chats render raw Markdown:** Agent replies render full GFM Markdown (headings, tables, checklists, blockquotes, code blocks), while user-authored private notes still display plain text.
2. **HTTP `/` recomputes live repo snapshot per request:** Embedding the live state directly on every `GET /` causes `~311 ms` `p50` latency (`32 req/s`). Caching the snapshot or splitting `/api/state` will improve throughput substantially.
3. **Narrow file tree wrapping:** Long relative paths like `internal/report/testdata/mixed.json` wrap awkwardly inside the `Files` sidebar; truncation with a full-path tooltip will tighten layout.
4. **Board polish:** Drag-and-drop card reordering and inline goal editing are natural follow-ups to the current button-based column moves.
