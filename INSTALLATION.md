# Installing Beast Search (`bs`)

**Beast Search (`bs`)** ships as a standalone, zero-dependency static binary (`12.00 MiB` PGO release) with zero runtime requirements. Choose whichever installation method fits your workflow.

---

## 1. Install via `npx`, `cargo install`, or Prebuilt `v0.1.2` Binaries

```bash
# Run immediately via npm (zero Rust toolchain required)
npx -y @priaansh-gupta/beast-search --help

# Install from crates.io (Rust 1.98+)
cargo install bs-cli
```

Static archives and SHA-256 checksum files are also published on the [GitHub Releases page](https://github.com/priaansh-gupta/beast-search/releases/tag/v0.1.2).

| Platform | Architecture | Target Triple | Archive |
| :--- | :--- | :--- | :--- |
| **Linux** | `x86_64` (static `musl`) | `x86_64-unknown-linux-musl` | [`bs-x86_64-unknown-linux-musl.tar.gz`](https://github.com/priaansh-gupta/beast-search/releases/download/v0.1.2/bs-x86_64-unknown-linux-musl.tar.gz) |
| **Linux** | `arm64` (static `musl`) | `aarch64-unknown-linux-musl` | [`bs-aarch64-unknown-linux-musl.tar.gz`](https://github.com/priaansh-gupta/beast-search/releases/download/v0.1.2/bs-aarch64-unknown-linux-musl.tar.gz) |
| **macOS** | Apple Silicon (`arm64`) | `aarch64-apple-darwin` | [`bs-aarch64-apple-darwin.tar.gz`](https://github.com/priaansh-gupta/beast-search/releases/download/v0.1.2/bs-aarch64-apple-darwin.tar.gz) |
| **macOS** | Intel (`x86_64`) | `x86_64-apple-darwin` | [`bs-x86_64-apple-darwin.tar.gz`](https://github.com/priaansh-gupta/beast-search/releases/download/v0.1.2/bs-x86_64-apple-darwin.tar.gz) |
| **Windows** | `x86_64` | `x86_64-pc-windows-msvc` | [`bs-x86_64-pc-windows-msvc.zip`](https://github.com/priaansh-gupta/beast-search/releases/download/v0.1.2/bs-x86_64-pc-windows-msvc.zip) |

### Linux / macOS Download & SHA-256 Verification

```bash
# Example: Linux x86_64 (swap target triple for arm64 / darwin)
TARGET="x86_64-unknown-linux-musl"
BASE_URL="https://github.com/priaansh-gupta/beast-search/releases/download/v0.1.2"

curl -fsSLO "${BASE_URL}/bs-${TARGET}.tar.gz"
curl -fsSLO "${BASE_URL}/bs-${TARGET}.tar.gz.sha256"

# Verify SHA-256 checksum (use `shasum -a 256 -c` on macOS)
sha256sum -c "bs-${TARGET}.tar.gz.sha256"

tar -xzf "bs-${TARGET}.tar.gz"
chmod +x bs
sudo mv bs /usr/local/bin/bs
bs --version
```

### Windows (PowerShell) Download & SHA-256 Verification

```powershell
$BaseUrl = "https://github.com/priaansh-gupta/beast-search/releases/download/v0.1.2"
Invoke-WebRequest -Uri "$BaseUrl/bs-x86_64-pc-windows-msvc.zip" -OutFile "bs-x86_64-pc-windows-msvc.zip"
Invoke-WebRequest -Uri "$BaseUrl/bs-x86_64-pc-windows-msvc.zip.sha256" -OutFile "bs-x86_64-pc-windows-msvc.zip.sha256"

$expected = ((Get-Content "bs-x86_64-pc-windows-msvc.zip.sha256").Trim() -split '\s+')[0].ToLowerInvariant()
$actual = (Get-FileHash "bs-x86_64-pc-windows-msvc.zip" -Algorithm SHA256).Hash.ToLowerInvariant()
if ($expected -ne $actual) { throw "SHA-256 mismatch! expected=$expected actual=$actual" }

Expand-Archive -Path "bs-x86_64-pc-windows-msvc.zip" -DestinationPath "$env:LOCALAPPDATA\beast-search" -Force
& "$env:LOCALAPPDATA\beast-search\bs.exe" --version
```

Add `$env:LOCALAPPDATA\beast-search` to your user `PATH` so `bs` is available globally.

---

## 2. Building from Source (`cargo build --release -p bs-cli`)

Requires **Rust 1.98+** (Edition `2024`) and native build tools for BoringSSL (`wreq`) and QuickJS-NG (`rquickjs`).

### OS Build Dependencies

- **Ubuntu / Debian:**
  ```bash
  sudo apt-get update
  sudo apt-get install -y --no-install-recommends \
    build-essential cmake clang libclang-dev nasm perl pkg-config
  ```
- **macOS (Homebrew):**
  ```bash
  brew install cmake nasm
  ```
- **Windows (Chocolatey + MSVC Build Tools):**
  ```powershell
  choco install -y nasm strawberryperl llvm
  $env:LIBCLANG_PATH = "C:\Program Files\LLVM\bin"
  $env:PATH = "C:\Strawberry\perl\bin;C:\Program Files\NASM;C:\Program Files\LLVM\bin;$env:PATH"
  ```

### Compile

```bash
git clone https://github.com/priaansh-gupta/beast-search.git
cd beast-search
cargo build --release -p bs-cli

# Output binary:
#   Unix:    target/release/bs
#   Windows: target\release\bs.exe
```

---

## 3. `npx` Wrapper (Zero Rust Toolchain)

The [`@priaansh-gupta/beast-search`](npm/package.json) wrapper requires **Node.js >= 18.0.0**. On first run, it downloads and caches the matching `v0.1.2` release binary under `~/.cache/beast-search/v0.1.2/`.

```bash
# Run CLI directly
npx --package @priaansh-gupta/beast-search bs --help

# Or launch the MCP server over stdio
npx -y --package @priaansh-gupta/beast-search bs mcp
```

Set `BS_BINARY_PATH=/path/to/bs` to point the wrapper at a locally compiled binary instead of downloading.

---

## 4. Docker (`FROM scratch` Minimal Container)

The repository [`Dockerfile`](Dockerfile) builds a `FROM scratch` image with `/bs` and system CA certificates (`ghcr.io/priaansh-gupta/beast-search:latest`).

```bash
docker build -t beast-search .

# Run as a locked-down stdio MCP server
docker run --rm -i --read-only --cap-drop ALL --memory 64m beast-search mcp

# Run as an authenticated Streamable HTTP MCP server on localhost:8080
docker run --rm -p 127.0.0.1:8080:8080 --read-only --cap-drop ALL --memory 64m \
  -e BEAST_MCP_AUTH_TOKEN="replace-with-strong-token" \
  beast-search mcp --http --host 0.0.0.0 --port 8080
```

---

## 5. MCP Client Setup (`bs install-mcp`, Manual Configs, & `--http`)

### One-Command Automatic Registration

```bash
# Auto-detect Claude Code, Claude Desktop, Cursor, Codex, Gemini/Antigravity, and VS Code
bs install-mcp

# Preview exact file edits without modifying configs
bs install-mcp --dry-run

# Target a specific client or expose all 4 tools (--mode full)
bs install-mcp --client claude-desktop --mode full
```

Supported `--client` values: `claude`, `claude-desktop`, `cursor`, `codex`, `gemini`, `vscode`.  
Supported `--mode` values:
- `lean` (default): `search` and `fetch` (`930`-character schema).
- `full`: `search`, `fetch`, `extract`, and `fetch_batch`.

### Manual Client Configurations

**Claude Desktop (`%APPDATA%\Claude\claude_desktop_config.json` on Windows, `~/Library/Application Support/Claude/claude_desktop_config.json` on macOS, `~/.config/Claude/claude_desktop_config.json` on Linux), Claude Code (`~/.claude.json`), Cursor (`~/.cursor/mcp.json`), Gemini CLI / Antigravity (`~/.gemini/antigravity/mcp_config.json` or `~/.gemini/settings.json`):**

```json
{
  "mcpServers": {
    "beast-search": {
      "command": "bs",
      "args": ["mcp"]
    }
  }
}
```

**VS Code (`%APPDATA%\Code\User\mcp.json` on Windows, `~/.config/Code/User/mcp.json` on Linux/macOS):**

```json
{
  "servers": {
    "beast-search": {
      "command": "bs",
      "args": ["mcp"]
    }
  }
}
```

**OpenAI Codex CLI (`~/.codex/config.toml`):**

```toml
[mcp_servers.beast-search]
command = "bs"
args = ["mcp"]
```

Pass `"--mode", "full"` in `args` to expose all 4 tools.

### Streamable HTTP Transport (`bs mcp --http`)

```bash
bs mcp --http \
  --host 127.0.0.1 \
  --port 8080 \
  --auth-token "$BEAST_MCP_AUTH_TOKEN"
```

| Flag | Default | Purpose |
| :--- | :--- | :--- |
| `--http` | `false` | Serve Streamable HTTP at `/mcp` instead of `stdio` |
| `--host <HOST>` | `127.0.0.1` | Bind address |
| `--port <PORT>` | `8080` | Bind port |
| `--auth-token <TOKEN>` | `BEAST_MCP_AUTH_TOKEN` | Bearer token required in `Authorization: Bearer ...` |
| `--allowed-host <HOST>` | *(repeatable)* | Allowed `Host` header values for DNS-rebinding protection |
| `--no-auth` | `false` | Allow unauthenticated `--http` on non-loopback interfaces |
| `--mode <lean\|full>` | `lean` | Tool exposure profile (`2` tools vs `4` tools) |
| `--extended-params` | `false` | Expose `format` and `css_selector` on `fetch` in `lean` mode |
| `--no-fallbacks` | `false` | Disable link-preview fallback user agents when blocked |
| `--cdp-url <WS_URL>` | *(none)* | Optional external Chromium WebSocket CDP endpoint (`ws://...`) |
