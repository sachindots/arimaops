# ArimaOps · அரிமா

A local-first **Agentic Development Environment (ADE)** built on Rust. Run **Claude Code**, **Codex**, **Antigravity**, and **GitHub Copilot** in isolated copies of your Git repositories, track sprints on per-project Goal Boards, review diffs and rendered Markdown, and approve every change yourself.

[Website](https://arimaops.tech/) · [Docs](https://arimaops.tech/docs/) · [Features](https://arimaops.tech/features.html) · [Releases](https://github.com/sachindots/arimaops/releases/tag/v2.4.0) · [Tour (1:14)](https://arimaops.tech/assets/video/tour.mp4) · [How-To Video (1:31)](https://arimaops.tech/assets/video/howto.mp4)

[![ArimaOps Desk Goal Board and active sprint progress](site/assets/shots/ade-board.webp)](https://arimaops.tech/#tour)

## Downloads (`v2.4.0`)

| Platform | Download | Setup Guide |
| --- | --- | --- |
| **Linux (x86-64)** | `.deb` / `.AppImage` on [v2.4.0 release](https://github.com/sachindots/arimaops/releases/tag/v2.4.0) | [setup-linux.md](docs/setup-linux.md) |
| **macOS** | `.dmg` on [v2.4.0 release](https://github.com/sachindots/arimaops/releases/tag/v2.4.0) | [setup-macos.md](docs/setup-macos.md) |
| **Windows** | `.msi` / `.exe` on [v2.4.0 release](https://github.com/sachindots/arimaops/releases/tag/v2.4.0) | [setup-windows.md](docs/setup-windows.md) |

## What's Inside

- **Goal Board & Sprints:** Five columns (`Backlog`, `To Do`, `In Progress`, `Review`, `Done`), sprint progress bar, priority tags, and one-click dispatch to any agent.
- **Daily Briefing & Takeover:** Completed yesterday and pending today right on Home, with one-click takeover of the next pending item.
- **Isolated Runs & Markdown:** Private repo copies with diffs, check output, and GFM Markdown (tables, checklists, blockquotes, copyable code blocks).
- **Guided Setup & Settings:** 4-step setup wizard and full-page Settings for folders, accounts, agents, extensions, and quota usage.
- **MCP, Plugins & Skills:** Auto-discovers local extensions from `~/.agents`, `~/.claude`, `~/.codex`, and `~/.gemini` without reading credentials or secrets.

## Benchmarks (`v2.4.0`)

Measured on AMD Ryzen 7 5800H (16 threads, Linux x86-64) against a real clone of `exposecheck`:

- **Binary:** `6.21 MiB` stripped Rust binary
- **UI bundle:** `517.0 KiB` self-contained HTML (Preact + Lucide + embedded Geist fonts)
- **Cold startup:** `33.8 ms` to HTTP ready
- **Memory:** `42.40 MiB` idle RSS (`46.21 MiB` under 500 concurrent requests)
- **HTTP `/` (cached):** `1,344 req/s`, `2.95 ms` `p50` (42× faster than uncached)
- **Full report:** [docs/benchmarks.md](docs/benchmarks.md) · **User Guide:** [arimaops.tech/docs](https://arimaops.tech/docs/)

## Repository Layout

```text
apps/desk/      Native Linux ADE (Rust + GTK 3 + WebKitGTK + Preact)
apps/desktop/   Cross-platform Tauri v2 desktop app (macOS, Windows, Linux)
docs/           Platform setup guides and benchmark report
site/           Product website deployed to arimaops.tech
```

## Build from Source

```bash
# Linux native (ArimaOps Desk)
cd apps/desk
node build.cjs
cargo build --locked --release

# Cross-platform launcher (Tauri v2)
cd apps/desktop
cargo tauri build
```

## License

Code: MIT for the code ArimaOps started with, AGPL-3.0-or-later for files marked so; see [LICENSE](LICENSE). The ArimaOps name and logo are not covered by the license; see [TRADEMARKS.md](TRADEMARKS.md).
