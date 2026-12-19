# ArimaOps on macOS (`.dmg`)

## 1. Download and install

Download the macOS `.dmg` installer from the [v2.4.0 release](https://github.com/sachindots/arimaops/releases/tag/v2.4.0), open it, and drag **ArimaOps** into **Applications**.

## 2. First launch (unsigned open-source build)

Because open-source releases are not Apple-notarized yet, macOS Gatekeeper may block the first launch. Run this once in Terminal:

```bash
xattr -cr /Applications/ArimaOps.app
```

Then open **ArimaOps** from Applications.

## 3. Choose how to run

- **Built-in ADE Workspace:** click **Open Built-in Workspace** to explore the full Goal Board, Sprints, Markdown, Setup, and Settings interface immediately with no server required.
- **Connect to a Linux Desk host:** run full native sandboxed agent runs on any Linux machine or VM, then connect over SSH:

```bash
# On the Linux host:
arimaops --serve-http 8765 ~/your-repo

# On macOS (tunnel port 8765 securely):
ssh -L 8765:127.0.0.1:8765 user@your-linux-host
```

In the ArimaOps launcher, enter `http://127.0.0.1:8765` and click **Connect**.

## 4. Installing agent CLIs (optional)

```bash
brew install node gh git
npm install -g @anthropic-ai/claude-code @openai/codex
```

## 5. Build the macOS app from source

```bash
cd apps/desktop
cargo install tauri-cli --version "^2" --locked
cargo tauri build
```

The installer appears at `apps/desktop/src-tauri/target/release/bundle/dmg/`.
