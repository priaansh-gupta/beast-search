# Installing Beast Search (`bs`)

**Beast Search (`bs`)** `v0.5.0` ships as a single standalone pure safe-Rust binary (`14` crates, `#![forbid(unsafe_code)]`, Rust `1.101.0` / MSRV `1.101`, `trim-paths = "object"`) with **zero mandatory API keys** and zero Python, Node.js, Deno, Docker, or Chromium runtime requirements. Pick the install method that fits your setup.

---

## 1. Install via `npx`, `cargo install`, or Prebuilt `v0.5.0` Binaries

```bash
# Run immediately via npx (Node.js >= 18, no Rust toolchain required)
npx @priaansh-gupta/beast-search

# Or install globally via npm and configure your IDEs
npm install -g @priaansh-gupta/beast-search
bs install

# Or install the prebuilt binary quickly via cargo-binstall (no BoringSSL compile)
cargo binstall bs-cli
bs install

# Or compile from crates.io (Rust 1.101.0+ / MSRV 1.101)
cargo install bs-cli
bs install

# Or run / install via Python (zero Rust/Node required)
uvx --from beast-search-cli bs --version
pip install beast-search-cli
```

Static release archives and SHA-256 checksums are published on the [GitHub Releases page](https://github.com/priaansh-gupta/beast-search/releases).

| Platform | Architecture | Target Triple | Archive |
| :--- | :--- | :--- | :--- |
| **Linux** | `x86_64` (static `musl`) | `x86_64-unknown-linux-musl` | `bs-x86_64-unknown-linux-musl.tar.gz` |
| **Linux** | `arm64` (static `musl`) | `aarch64-unknown-linux-musl` | `bs-aarch64-unknown-linux-musl.tar.gz` |
| **macOS** | Apple Silicon (`arm64`) | `aarch64-apple-darwin` | `bs-aarch64-apple-darwin.tar.gz` |
| **macOS** | Intel (`x86_64`) | `x86_64-apple-darwin` | `bs-x86_64-apple-darwin.tar.gz` |
| **Windows** | `x86_64` | `x86_64-pc-windows-msvc` | `bs-x86_64-pc-windows-msvc.zip` |

### Linux / macOS Download & SHA-256 Verification

```bash
VERSION="v0.5.0"
TARGET="x86_64-unknown-linux-musl"
BASE_URL="https://github.com/priaansh-gupta/beast-search/releases/download/${VERSION}"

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
$Version = "v0.5.0"
$BaseUrl = "https://github.com/priaansh-gupta/beast-search/releases/download/$Version"
Invoke-WebRequest -Uri "$BaseUrl/bs-x86_64-pc-windows-msvc.zip" -OutFile "bs-x86_64-pc-windows-msvc.zip"
Invoke-WebRequest -Uri "$BaseUrl/bs-x86_64-pc-windows-msvc.zip.sha256" -OutFile "bs-x86_64-pc-windows-msvc.zip.sha256"

$expected = ((Get-Content "bs-x86_64-pc-windows-msvc.zip.sha256").Trim() -split '\s+')[0].ToLowerInvariant()
$actual = (Get-FileHash "bs-x86_64-pc-windows-msvc.zip" -Algorithm SHA256).Hash.ToLowerInvariant()
if ($expected -ne $actual) { throw "SHA-256 mismatch! expected=$expected actual=$actual" }

Expand-Archive -Path "bs-x86_64-pc-windows-msvc.zip" -DestinationPath "$env:LOCALAPPDATA\beast-search" -Force
& "$env:LOCALAPPDATA\beast-search\bs.exe" --version
```

Add `$env:LOCALAPPDATA\beast-search` to your user `PATH` so `bs` works from any terminal.

To update an existing installation later (SHA-256 verified atomic swap):

```bash
bs update --check
bs update
```

(`bs upgrade` is an alias.)

---

## 2. Building from Source (`cargo build --release -p bs-cli`)

Requires **Rust `1.101.0`+** (`MSRV 1.101`, Edition `2024`) and native build tools for BoringSSL (`wreq`) and QuickJS-NG (`rquickjs`).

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
```

The binary outputs to `target/release/bs` (Unix) or `target\release\bs.exe` (Windows) with `trim-paths = "object"`.

---

## 3. `npx` Wrapper (Zero Rust Toolchain)

The `@priaansh-gupta/beast-search` wrapper requires **Node.js >= 18.0.0**. On first run, it downloads and caches the matching release binary under `~/.cache/beast-search/<version>/`.

```bash
npx --package @priaansh-gupta/beast-search bs --help
npx -y --package @priaansh-gupta/beast-search bs mcp
```

Set `BS_BINARY_PATH=/path/to/bs` to run a locally compiled binary instead of downloading.

---

## 4. Docker (`FROM scratch` Minimal Multi-Arch Container)

Published images support both **`linux/amd64`** and **`linux/arm64`** (`ghcr.io/priaansh-gupta/beast-search:latest`).

```bash
# Run published minimal container (read-only rootfs, no Linux capabilities)
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp

# Or build locally
docker build -t beast-search .

# Authenticated Streamable HTTP MCP server on localhost:8080
docker run --rm -p 127.0.0.1:8080:8080 --read-only --cap-drop ALL --memory 64m \
  -e BEAST_MCP_AUTH_TOKEN="replace-with-strong-token" \
  beast-search mcp --http --host 0.0.0.0 --port 8080
```

## 4b. SDK Packages & Package Manager Templates

| Ecosystem | Install / Reference | Notes |
| :--- | :--- | :--- |
| **Rust SDK** | `bs-sdk = "0.5.0"` | Native crate embedding (`crates/bs-sdk/`) |
| **Python SDK** | `pip install beast-search` | Zero-dep typed wrapper (`sdk/python/`) |
| **Python CLI** | `pip install beast-search-cli` / `uvx --from beast-search-cli bs` | SHA-256 verified binary launcher (`packaging/pypi-cli/`) |
| **TypeScript SDK** | `npm install @priaansh-gupta/beast-search-sdk` | Zero-dep ESM SDK (`sdk/ts/`) |
| **Go SDK** | `go get github.com/priaansh-gupta/beast-search/sdk/go@v0.5.0` | Indexed on `pkg.go.dev` once `sdk/go/v0.5.0` tag is pushed |
| **Homebrew (macOS/Linux)** | `brew install priaansh-gupta/search/beast-search` | Official tap: [`priaansh-gupta/homebrew-search`](https://github.com/priaansh-gupta/homebrew-search) |
| **Scoop (Windows)** | `scoop bucket add search https://github.com/priaansh-gupta/search-scoop` then `scoop install beast-search` | Official bucket: [`priaansh-gupta/search-scoop`](https://github.com/priaansh-gupta/search-scoop) |
| **winget / AUR** | `packaging/{winget,aur}/` | Release templates updated post-tag |

---

## 5. Interactive Setup, Plugins & MCP Configuration

### Dynamic IDE Installer & Surgical Uninstaller

```bash
# Interactive multi-select TUI (shows installed clients; press `s` to show all)
bs install

# Preview changes without modifying client configs
bs install --dry-run

# Non-interactive client install for scripts and CI
bs install --client antigravity
bs install --client cursor

# Update persistent config.toml any time
bs config

# Verify runtime status and local cache health
bs status --json

# Cleanly remove Beast Search without touching sibling MCP servers
bs uninstall --dry-run
bs uninstall
```

*(Aliases: `bs install-mcp`, `bs uninstall-mcp`.)*

<!-- sanitize:comparison-start -->
Supported `--client` values: `antigravity`, `claude`, `claude-code`, `claude-desktop`, `cursor`, `codex`, `gemini`, `vscode`, `windsurf`, `cline`, `zed`, `opencode`.

### Native Plugin Bundles

| Client | Install |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` (`plugin.json` + `mcp_config.json`) |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` then `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` (`mcpb/manifest.json` with masked `user_config`) |
| **OpenAI Codex CLI** | `bs install --client codex` (`.codex-plugin/plugin.json`) |
| **Cursor** | `bs install --client cursor` (`.cursor-plugin/plugin.json` with optional `variables`) |
<!-- sanitize:comparison-end -->

### 1-Tool MCP Server (`bs_run`)

`v0.5.0` exposes a **single read-only MCP tool**:

- **`bs_run`** (`readOnlyHint: true`, `destructiveHint: false`, `idempotentHint: true`), routes all **53** canonical read-only actions (`52` leaf `batch` actions, `markets` #53). Zero user-facing MCP server `--mode` or `--tools` flags; zero `bs_config`.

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
| `--allow-local-root <DIR>` | *(repeatable)* | Grant `bs local` and local-path MCP actions access to specific directories (default: fail-closed `[]`) |
| `--no-fallbacks` | `false` | Disable link-preview fallback user agents when blocked |
| `--cdp-url <WS_URL>` | *(none)* | Optional external Chromium WebSocket CDP endpoint (`ws://...`) |

---

## 6. SDKs & On-Device Runtime (`local_runtime`)

All 4 SDKs wrap the same local `bs` capabilities:

- **Rust:** Add `bs-sdk = "0.5.0"` to `Cargo.toml` (see [`docs/sdk.md`](docs/sdk.md)).
- **Python:** Install from [`sdk/python/`](sdk/python/) (`pip install ./sdk/python`).
- **TypeScript:** Install from [`sdk/ts/`](sdk/ts/) (`@priaansh-gupta/beast-search-sdk`).
- **Go:** Import from [`sdk/go/`](sdk/go/).

### On-Device Runtime Assets (`BS_OFFLINE=1` Safe)

On install/update, `bs` can fetch the **custom-packed local runtime** (`static-embed`, `~29 MiB` cached on disk / `~3.7 MiB` packed, integrity-verified SHA-256) for instant CPU semantic indexing with zero cloud calls. Set `--offline`, `--no-fetch-runtime`, `CI=1`, or `BS_OFFLINE=1` to skip downloads cleanly. Structured extraction (`compact-extract`) uses fast pure-Rust deterministic parsers (`JSON-LD`, hydration blobs, HTML tables, DOM density, PDF/markup extractors) with zero neural extraction download. Remote asset URLs and SHA-256 digests are pinned in [`SECURITY.md`](SECURITY.md).

Verify your installation end-to-end anytime with:

```bash
bs status --json
bs bench --smoke
```
