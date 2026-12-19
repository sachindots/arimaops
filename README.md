# ArimaOps · அரிமா

Run coding agents (**Claude Code**, **Codex**, **Antigravity**, **OpenCode**, **Gemini CLI**, **GitHub Copilot**) in isolated sandboxes on your own machine, track sprints on a Goal Board, and approve every merge yourself.

[Website](https://arimaops.tech/) · [Features](https://arimaops.tech/features.html) · [Case studies](https://arimaops.tech/case-studies.html) · [Product tour (1:14, 1080p60)](https://arimaops.tech/assets/video/tour.mp4)

[![ArimaOps Desk Goal Board and active sprint progress](site/assets/shots/ade-board.webp)](https://arimaops.tech/#tour)

## What it includes

- **Goal Board & Sprints:** Five columns (`Backlog`, `To Do`, `In Progress`, `Review`, `Done`), sprint progress bar, and one-click dispatch to any agent.
- **Daily Briefing & Takeover:** Completed yesterday and pending today on Home, with one-click takeover of the next item.
- **Isolated Runs & Markdown:** Separate worktrees or containers with diffs, automated checks, and GitHub-flavored Markdown (tables, checklists, blockquotes, copyable code blocks).
- **MCP, Plugins & Skills:** Auto-discovers local extensions from `~/.agents`, `~/.claude`, `~/.codex`, and `~/.gemini` without reading credentials or secrets.
- **ArimaOps HQ (optional):** Rust server for multi-agent Docker teams, role gates, spend caps, security scopes, and Android notifications.

## Run ArimaOps Desk (`apps/desk`)

Native desktop workspace built on Rust, GTK/WebKitGTK, and Preact.

```bash
cd apps/desk
node build.cjs
cargo build --release
```

## Run ArimaOps HQ (Docker)

From inside any git repository:

```bash
curl -fsSL https://raw.githubusercontent.com/sachindots/arimaops/main/install.sh | sh
```

Or try the browser demo with no Docker or accounts:

```bash
pnpm install
pnpm dev
```

Common HQ commands:

```bash
docker compose up -d
docker compose logs -f hq
docker exec arimaops-hq-1 arima-server migrate-v1 --dry-run --json
```

## Benchmarks & real run

Measured against our earlier Node HQ server (2 CPUs, 1 GB limit): **3 MiB** idle memory (Node: 78–95), **37.8k** req/s (Node: 15.2k), **14 ms** p99 latency (Node: 37 ms), **27 MiB** at 300 live connections (Node: 105). Full method: [docs/benchmarks.md](docs/benchmarks.md).

Real project run: [RoleFit case study](https://arimaops.tech/case-studies.html#rolefit) (6-agent Dev team, 6 merged PRs, 202 Vitest tests, 30 Playwright screenshots).

## Requirements

- **ArimaOps Desk:** Linux (GTK 3 + WebKitGTK), Rust toolchain, Node.js, and at least one agent CLI.
- **ArimaOps HQ:** Docker with Compose v2, `git`, optional `gh`, and your CLI login or API key.

## Your data

| Location | Contents |
| --- | --- |
| `.arima/` in your repo | Team, workflow, boards, and tasks |
| `~/.arima/` | Agent folders, projects list, users, devices, audit log, and encrypted key vault |

## Docs

- [Getting started](docs/getting-started.md)
- [How it works](docs/how-it-works.md)
- [Architecture](docs/architecture.md)
- [Android app](android/README.md)
- [Security](SECURITY.md)
- [Contributing](CONTRIBUTING.md)

## License

Code: MIT for the code ArimaOps started with, AGPL-3.0-or-later for files marked so, and a commercial licence for `ee/`; see [LICENSE](LICENSE). The ArimaOps name and logo are not covered by the license; see [TRADEMARKS.md](TRADEMARKS.md).
