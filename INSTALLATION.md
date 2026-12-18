# Installing Beast Search (`bs`)

**Beast Search (`bs`)** ships as a single standalone Rust binary with zero API keys and zero Python, Node, Deno, or Docker runtime requirements. Pick the install method that fits your setup.

---

## 1. Install via `npx`, `cargo install`, or Prebuilt `v0.1.5` Binaries

```bash
# Run immediately via npm (Node.js >= 18, no Rust toolchain required)
npx -y @priaansh-gupta/beast-search --help

# Install from crates.io (Rust 1.98+)
cargo install bs-cli
```

Static archives and SHA-256 checksums are published on the [GitHub Releases page](https://github.com/priaansh-gupta/beast-search/releases).

| Platform | Architecture | Target Triple | Archive |
| :--- | :--- | :--- | :--- |
| **Linux** | `x86_64` (static `musl`) | `x86_64-unknown-linux-musl` | `bs-x86_64-unknown-linux-musl.tar.gz` |
| **Linux** | `arm64` (static `musl`) | `aarch64-unknown-linux-musl` | `bs-aarch64-unknown-linux-musl.tar.gz` |
| **macOS** | Apple Silicon (`arm64`) | `aarch64-apple-darwin` | `bs-aarch64-apple-darwin.tar.gz` |
| **macOS** | Intel (`x86_64`) | `x86_64-apple-darwin` | `bs-x86_64-apple-darwin.tar.gz` |
| **Windows** | `x86_64` | `x86_64-pc-windows-msvc` | `bs-x86_64-pc-windows-msvc.zip` |

### Linux / macOS Download & SHA-256 Verification

```bash
VERSION="v0.1.5"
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
$Version = "v0.1.5"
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

To update an existing installation later, run:

```bash
bs update
```

(`bs upgrade` is an alias.)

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
```

The binary outputs to `target/release/bs` (Unix) or `target\release\bs.exe` (Windows).

---

## 3. `npx` Wrapper (Zero Rust Toolchain)

The `@priaansh-gupta/beast-search` wrapper requires **Node.js >= 18.0.0**. On first run, it downloads and caches the matching release binary under `~/.cache/beast-search/<version>/`.

```bash
npx --package @priaansh-gupta/beast-search bs --help
npx -y --package @priaansh-gupta/beast-search bs mcp
```

Set `BS_BINARY_PATH=/path/to/bs` to run a locally compiled binary instead of downloading.

---

## 4. Docker (`FROM scratch` Minimal Container)

```bash
docker build -t beast-search .

# Locked-down stdio MCP server
docker run --rm -i --read-only --cap-drop ALL --memory 64m beast-search mcp

# Authenticated Streamable HTTP MCP server on localhost:8080
docker run --rm -p 127.0.0.1:8080:8080 --read-only --cap-drop ALL --memory 64m \
  -e BEAST_MCP_AUTH_TOKEN="replace-with-strong-token" \
  beast-search mcp --http --host 0.0.0.0 --port 8080
```

---

## 5. MCP Client Setup (`bs install-mcp`, `bs config`, & `--http`)

### Interactive Multi-Select Wizard

```bash
# Choose mode (lean/full/custom), pick exact tools, and multi-select IDEs
bs install-mcp

# Update your persistent config.toml any time after install
bs config

# Preview changes without modifying client configs
bs install-mcp --dry-run

# Non-interactive flags for scripts and CI
bs install-mcp --client claude-desktop --mode full
bs install-mcp --client cursor --mode custom --tools search,fetch,news,git
```

Supported `--client` values: `claude`, `claude-code`, `claude-desktop`, `cursor`, `codex`, `gemini`, `vscode`, `windsurf`, `cline`, `zed`, `opencode`.

Supported `--mode` values:
- `lean` (default): `search` (with compact `scope`) and `fetch` in **989 characters**.
- `full`: all 24 tools including `extract`, `fetch_batch`, `map`, `search_batch`, `batch`, social, dev, audit, and `local` (only when `allow_local_roots` is configured).
- `custom`: exact tool allowlist saved via `bs config` or passed with `--tools`.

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
| `--mode <lean\|full\|custom>` | `lean` | Tool exposure profile |
| `--tools <LIST>` | *(none)* | Comma-separated tool allowlist when `--mode custom` |
| `--allow-local-root <DIR>` | *(repeatable)* | Grant `bs local` MCP access to specific directories |
| `--extended-params` | `false` | Expose `format` and `css_selector` on `fetch` in `lean` mode |
| `--no-fallbacks` | `false` | Disable link-preview fallback user agents when blocked |
| `--cdp-url <WS_URL>` | *(none)* | Optional external Chromium WebSocket CDP endpoint (`ws://...`) |
