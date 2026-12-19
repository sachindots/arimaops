# ArimaOps on Windows (`.msi` / `.exe`)

## 1. Download and install

Download either the `.msi` or `.exe` installer from the [v2.4.0 release](https://github.com/sachindots/arimaops/releases/tag/v2.4.0) and run it.

> If Windows SmartScreen warns about an unrecognized publisher (unsigned open-source build), click **More info → Run anyway**.

## 2. Choose how to run

### Option A — Built-in ADE Workspace (instant)
Open **ArimaOps** and click **Open Built-in Workspace** to try Goal Boards, Sprints, Markdown rendering, Setup, and Settings immediately.

### Option B — Full native agent sandboxes via WSL2 (recommended)
ArimaOps Desk's sandboxed execution uses Linux `bubblewrap` and Git worktrees. Run the Desk backend inside WSL2 Ubuntu and connect the Windows app to it:

1. Install Ubuntu on WSL2 (PowerShell as Administrator):
   ```powershell
   wsl --install -d Ubuntu
   ```
2. Inside Ubuntu (WSL2), install the `.deb` release:
   ```bash
   sudo apt update
   sudo apt install -y bubblewrap git
   sudo apt install ./ArimaOps-Desk-2.4.0-amd64.deb
   ```
3. Start the local server inside WSL2:
   ```bash
   arimaops --serve-http 8765 ~/your-repo
   ```
4. In the Windows **ArimaOps** app, enter `http://127.0.0.1:8765` and click **Connect**. WSL2 automatically forwards `127.0.0.1:8765` to Windows.

## 3. Build the Windows app from source

Install Rust (`rustup`), Microsoft C++ Build Tools, and WebView2 Runtime, then:

```powershell
cd apps\desktop
cargo install tauri-cli --version "^2" --locked
cargo tauri build
```

Installers appear under `apps\desktop\src-tauri\target\release\bundle\`.
