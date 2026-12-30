# Instalación de Beast Search MCP (`bs install` / `bs install-mcp`)

`bs install` (alias `bs install-mcp`) detecta automáticamente hasta 12 IDEs y CLIs de IA compatibles, respalda los archivos de configuración existentes como `.bak` y registra el binario nativo `bs` de forma atómica sin sobrescribir otros servidores MCP. Ejecútalo sin flags en una terminal para el asistente interactivo de 3 pasos, o pasa `--client`, `--mode`, `--tools`, `--dry-run` o `-y` para configuraciones automatizadas.

## Parte 1 — Resumen de producto

Conectar manualmente un servidor MCP en cada asistente de código implica buscar un archivo JSON o TOML distinto para cada editor, recordar si la clave raíz es `mcpServers`, `servers`, `context_servers` o `mcp`, y evitar problemas sutiles de wrappers `.cmd` o `.bat` en Windows. Una coma mal colocada puede romper toda la configuración MCP de tu editor.

`bs install` (alias `bs install-mcp`) detecta automáticamente hasta 12 IDEs y CLIs de IA, respalda cada archivo existente como `.bak` y registra el binario nativo `bs` (`26.647 MiB`, `54.16 ms` de inicio en caliente) de forma atómica, dejando intactos todos los demás servidores MCP. Puedes ejecutarlo con el asistente interactivo, previsualizar cambios con `--dry-run` o automatizarlo limpiamente con `-y `bs_run`` para un consumo mínimo de ventana de contexto (`1,022` chars RPC, `-96.3%` frente a `full`).

## Parte 2 — Referencia técnica

### Diagrama de arquitectura

```mermaid
flowchart LR
    A["bs install (CLI)"] --> B["resolve_native_binary_path"]
    B --> C{"¿TTY interactivo y sin flags?"}
    C -- Sí --> D["Asistente de 3 pasos (modo -> herramientas -> clientes)"]
    C -- No --> E["detect_clients o --client"]
    D --> F["respaldo (*.bak)"]
    E --> F
    F --> G{"Formato del cliente"}
    G -- "Antigravity" --> H["Directorio plugin (sin dir agents/)"]
    G -- "Codex" --> I["TOML [mcp_servers.beast-search]"]
    G -- "VS Code / Zed / OpenCode" --> J["JSON (servers / context_servers / mcp)"]
<!-- sanitize:comparison-start -->
    G -- "Claude / Cursor / Gemini / Windsurf / Cline" --> K["JSON (mcpServers)"]
<!-- sanitize:comparison-end -->
    H --> L["atomic_write_utf8"]
    I --> L
    J --> L
    K --> L
```

### Sintaxis exacta de CLI y flags

```text
bs install [OPTIONS]
bs install-mcp [OPTIONS]
```

| Flag | Predeterminado | Descripción |
| --- | --- | --- |
| `--client <CLIENT>` | autodetección | Apunta a un cliente: `antigravity`, `claude`, `claude-code`, `claude-desktop`, `cursor`, `codex`, `gemini`, `vscode`, `windsurf`, `cline`, `zed`, `opencode`. |
| `--dry-run` | `false` | Muestra los cambios previstos sin escribir ningún archivo. |
| `-y`, `--yes` | `false` | Omite los mensajes interactivos y configura todos los clientes detectados. |
| `--mode <MODE>` | `lean` | Modo de herramientas MCP a registrar: `lean`, `discover`, `full` o `custom`. |
| `--tools <LIST>` | ninguno | Lista separada por comas de herramientas MCP habilitadas (implica `bs_run` (1-tool MCP, `53` actions)). |

Ejemplos comunes:

```bash
# Interactive 3-step wizard (TTY only)
bs install

# Preview auto-detected clients without modifying files
bs install --dry-run

# Non-interactive install for all detected clients in discover mode
bs install -y `bs_run`

# Configure Cursor with a custom subset of tools
bs install-mcp --client cursor --tools search,fetch,docs,pkg,research

# Install Antigravity plugin bundle
bs install --client antigravity `bs_run`
```

### Clientes compatibles y rutas de configuración

| Flag de cliente | Clave raíz / Formato | Ruta predeterminada |
| --- | --- | --- |
| `antigravity` | Directorio plugin + `mcpServers` | `~/.gemini/config/plugins/beast-search/` |
| `claude` | `mcpServers` (JSON) | `~/.claude.json` |
| `claude-code` | `mcpServers` (JSON) | `~/.claude/settings.json` |
<!-- sanitize:comparison-start -->
| `claude-desktop` | `mcpServers` (JSON) | Windows `%APPDATA%\Claude\claude_desktop_config.json`; macOS `~/Library/Application Support/Claude/claude_desktop_config.json`; Linux `~/.config/Claude/claude_desktop_config.json` |
<!-- sanitize:comparison-end -->
| `cursor` | `mcpServers` (JSON) | `~/.cursor/mcp.json` |
| `codex` | `[mcp_servers.beast-search]` (TOML) | `~/.codex/config.toml` |
| `gemini` | `mcpServers` (JSON) | `~/.gemini/settings.json` |
| `vscode` | `servers` (JSON) | `%APPDATA%\Code\User\mcp.json` / macOS `~/Library/Application Support/Code/User/mcp.json` / Linux `~/.config/Code/User/mcp.json` |
| `windsurf` | `mcpServers` (JSON) | `~/.codeium/windsurf/mcp_config.json` |
| `cline` | `mcpServers` (JSON) | `<Code User>/globalStorage/saoudrizwan.claude-dev/settings/cline_mcp_settings.json` |
| `zed` | `context_servers` (JSON) | Windows `%APPDATA%\Zed\settings.json`; macOS/Linux `~/.config/zed/settings.json` |
| `opencode` | `mcp` (JSON, `type: "local"`) | `~/.config/opencode/opencode.json` |

### Ejemplos de configuración generada

Clientes JSON estándar (`mcpServers`):

```json
{
  "mcpServers": {
    "beast-search": {
      "command": "/usr/local/bin/bs",
      "args": ["mcp", "--mode", "discover"]
    }
  }
}
```

OpenCode (`~/.config/opencode/opencode.json`):

```json
{
  "mcp": {
    "beast-search": {
      "type": "local",
      "command": ["/usr/local/bin/bs", "mcp"],
      "enabled": true
    }
  }
}
```

Codex (`~/.codex/config.toml`):

```toml
[mcp_servers.beast-search]
command = "/usr/local/bin/bs"
args = ["mcp"]
```

### Interruptores de `config.toml`

Cuando usas el asistente interactivo de 3 pasos, el modo y la lista de herramientas elegidos se guardan (mejor esfuerzo) en `config.toml`:

```toml
mcp_mode = "lean"
enabled_tools = ["search", "fetch"]
```

### Reglas de seguridad, respaldo y autorreparación

- **Escrituras atómicas con reintento:** Escribe en un archivo temporal hermano, llama a `sync_all()` y reintenta bloqueos transitorios `PermissionDenied` en Windows con espera exponencial (`10, 20, 50, 100, 200ms`).
- **Respaldos:** Siempre copia una configuración existente a `<filename>.bak` antes de reemplazarla.
- **Sin falsos positivos en la detección:** Las carpetas padre vacías o `~` nunca cuentan como clientes instalados.
- **Guía cuando no hay IDE:** Si no se detecta ningún IDE compatible, `bs install` imprime instrucciones solo para CLI y un fragmento `mcpServers` listo para copiar.
- **Análisis JSON estricto:** Los archivos JSON existentes malformados devuelven un error explícito en lugar de sobrescribirse.

### Límites honestos sin claves

- La instalación requiere cero claves API y realiza cero solicitudes de red.
- Las entradas de otros servidores MCP en tus archivos JSON o TOML permanecen intactas.
- La instalación del plugin de Antigravity copia `skills/` y `assets/bs-logo.png` cuando se ejecuta desde un checkout del repositorio; en caso contrario escribe los archivos integrados `plugin.json`, `hooks.json`, `rules/AGENTS.md` y `mcp_config.json` (sin directorio `agents/`).

### Preguntas frecuentes

**¿`bs install` sobrescribe mis otros servidores MCP?**
No. Analiza estrictamente el JSON o TOML existente, lo respalda en `<filename>.bak` y actualiza solo la entrada `beast-search`.

**¿Qué pasa si uso un wrapper `.cmd` o `.ps1` de Windows para lanzar `bs`?**
`resolve_native_binary_path` detecta extensiones de shim (`.cmd`, `.bat`, `.ps1`) y resuelve el binario nativo hermano `bs.exe` (o el binario en caché bajo `~/.cache/beast-search/v<version>/`), eliminando los prefijos literales `\\?\`.

**¿Cómo uso `bs install` en un script de CI o bootstrap de dotfiles?**
Pasa `-y` (o `--client <name>`) para omitir los mensajes interactivos; el instalador también desactiva automáticamente los prompts cuando `stdin` o `stdout` no es un TTY.

[Índice de Documentación](README.md)
