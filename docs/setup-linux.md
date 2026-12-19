# ArimaOps on Linux (`.deb` / AppImage)

## 1. Install the `.deb` package (Ubuntu / Debian x86-64)

Download `ArimaOps-Desk-2.4.0-amd64.deb` and `SHA256SUMS` from the [v2.4.0 release](https://github.com/sachindots/arimaops/releases/tag/v2.4.0):

```bash
sha256sum -c --ignore-missing SHA256SUMS
sudo apt install ./ArimaOps-Desk-2.4.0-amd64.deb
```

Launch from your application menu (**ArimaOps**) or from a terminal:

```bash
arimaops
```

To expose the workspace on localhost for browser or remote access:

```bash
arimaops --serve-http 8765 /path/to/your/repo
```

## 2. Optional: Install coding agent CLIs

ArimaOps runs using the CLIs and logins you already have:

- **Claude Code:** `npm install -g @anthropic-ai/claude-code`
- **OpenAI Codex:** `npm install -g @openai/codex`
- **GitHub Copilot CLI:** `gh extension install github/gh-copilot`
- **Antigravity (`agy`):** install from the Antigravity CLI distribution

Open **Settings → Accounts** inside ArimaOps to check detected logins.

## 3. Recommended packages for isolated checks

```bash
sudo apt install -y bubblewrap git diffutils poppler-utils curl
```

## 4. Build from source

```bash
sudo apt install -y build-essential pkg-config libgtk-3-dev libwebkit2gtk-4.1-dev libjavascriptcoregtk-4.1-dev libvte-2.91-dev libsqlite3-dev
cd apps/desk
node build.cjs
cargo build --locked --release
```

To build the `.deb` yourself:

```bash
cd apps/desk
./packaging/build-deb.sh
```

## 5. Remove

```bash
sudo apt remove arimaops-desk
```

Your project state in `~/.local/state/arimaops-desk` is left intact unless you delete it manually.
