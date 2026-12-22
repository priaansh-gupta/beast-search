# Búsqueda de Identidad (`bs hunter` / `bs osint`)

**Búsqueda de Identidad** (`bs hunter`, alias `bs osint`) comprueba la disponibilidad de nombres de usuario en **480 reglas de perfiles**, ejecuta consultas de dominio **IANA RDAP**, descubre subdominios pasivos mediante transparencia de certificados (`crt.sh`), identifica pilas tecnológicas con **60 huellas tecnológicas** sin navegador y consulta el feed sin claves **TweetFeed Threat-Intel IOC**.

Volver al [Índice de Documentación](README.md) · [Búsqueda de Skills](../../../docs/skill-search.md) · [Empleos](../../../docs/jobs.md) · [APIs](../../../docs/apis.md)

## Parte 1 — Resumen de producto

Verificar si un usuario de marca está ocupado, confirmar quién registró un dominio sospechoso o comprobar si un indicador aparece en feeds recientes de amenazas suele obligar a alternar entre cinco herramientas web distintas. Muchos de esos sitios esconden los resultados tras límites de tasa, CAPTCHAs o suscripciones mensuales de seguridad.

Identity Lookup reúne esas comprobaciones de reconocimiento pasivo en una única CLI de Rust OSINT de un solo binario. Los analistas de seguridad la usan para clasificar dominios de phishing y comprobar indicadores de compromiso (IOCs). Los fundadores la usan para verificar disponibilidad de nombres antes de anunciar un producto. Los desarrolladores la usan para inspeccionar en segundos la pila tecnológica de un sitio público o la fecha de expiración de un dominio mediante RDAP.

Reemplaza formularios web WHOIS dispersos, verificadores de usuarios aislados y portales básicos de inteligencia de amenazas de pago — sin lanzar un navegador, instalar paquetes de Python ni gestionar claves API.

**Quién usa Identity Lookup:**
- **Analistas de seguridad y equipos SOC** que clasifican URLs, IPs, dominios y hashes sospechosos con el modo IOC.
- **Fundadores y equipos de marca** que comprueban disponibilidad de nombres de usuario en cientos de plataformas públicas.
- **Desarrolladores e ingenieros** que inspeccionan cabeceras HTTP públicas, pilas tecnológicas, subdominios en certificados y vencimientos RDAP.

## Parte 2 — Referencia técnica

### Arquitectura (`v0.2.0`)

```mermaid
flowchart LR
    In["Objetivo: usuario, dominio, URL, IP o hash"] --> R["Enrutador Identity Lookup<br/>(bs hunter / bs osint / MCP: osint)"]
    R -->|"--handle"| H["480 reglas de usuarios<br/>(firmas declarativas de sitios)"]
    R -->|"--rdap"| RD["Consulta IANA RDAP"]
    R -->|"--subdomains"| CT["Transparencia de certificados crt.sh"]
    R -->|"--tech"| TF["60 huellas tecnológicas<br/>(cabeceras HTTP y HTML, sin navegador)"]
    R -->|"--ioc / --check-*"| IO["Modo IOC<br/>(feed TweetFeed Threat-Intel)"]
    H --> Norm["Combinación segura SSRF y --limit"]
    RD --> Norm
    CT --> Norm
    TF --> Norm
    IO --> Norm
    Norm --> Out["Texto plano o --json"]
```

### Sintaxis de CLI y flags

```text
bs hunter [target] [OPTIONS]
bs osint [target] [OPTIONS]
```

| Flag | Predeterminado | Propósito |
| :--- | :--- | :--- |
| `[target]` | opcional para `--ioc` / `--check-*` | Nombre de usuario, dominio o URL. |
| `--handle` | `false` | Verifica el nombre de usuario en **480 reglas de perfiles**. |
| `--rdap` | `false` | Ejecuta consulta de registro de dominio IANA RDAP. |
| `--subdomains` | `false` | Enumera subdominios pasivos mediante transparencia de certificados `crt.sh`. |
| `--tech` | `false` | Ejecuta **60 huellas tecnológicas** sobre `target` (sin navegador headless). |
| `--ioc` | `false` | Consulta el feed sin claves TweetFeed Threat-Intel IOC. |
| `--ioc-window <win>` | `today` | Ventana para `--ioc`: `today`, `week`, `month` o `year`. |
| `--ioc-type <type>` | todos | Filtra IOCs por `url`, `domain`, `ip`, `sha256` o `md5`. |
| `--check-url <url>` | ninguno | Comprueba una URL o dominio contra el feed IOC. |
| `--check-ip <ip>` | ninguno | Comprueba una dirección IP contra el feed IOC. |
| `--check-hash <hash>` | ninguno | Comprueba un hash MD5, SHA-1, SHA-256 o SHA-512 contra el feed IOC. |
| `--limit <n>` | ninguno | Máximo de sitios a sondear para `--handle` o filas para `--ioc`. |
| `--json` | `false` | Emite salida JSON estructurada. |

### Ejemplos

```bash
bs hunter octocat --handle --limit 50 --json
bs hunter example.com --rdap
bs hunter example.com --subdomains --json
bs hunter https://example.com --tech
bs hunter --ioc --ioc-window week --ioc-type domain --limit 20
bs hunter --check-ip 203.0.113.10 --json
```

### Herramienta MCP

Nombre de la herramienta: `osint` (alias `hunter`), disponible en los modos `full` (41 herramientas), `custom` y `discover` (2 herramientas).

**Solicitud:**

```json
{
  "name": "osint",
  "arguments": {
    "action": "rdap",
    "target": "example.com"
  }
}
```

**Respuesta de ejemplo (abreviada):**

```json
{
  "domain": "example.com",
  "status": ["clientDeleteProhibited", "clientTransferProhibited"],
  "events": {
    "registration": "1995-08-14T04:00:00Z",
    "expiration": "2027-08-13T04:00:00Z"
  }
}
```

Para comprobar un indicador por MCP, pasa `"action": "check_ip"`, `"check_url"` o `"check_hash"` con `"target"` establecido en el valor del indicador.

### Interruptores de `config.toml` (personalización)

```toml
[features.hunter]
enabled = true
handles = true
rdap = true
subdomains = true
tech = true
ioc = true
```

```bash
bs config set features.hunter.subdomains false
```

### Límites de tasa, seguridad y `ErrorEnvelope` autorreparable

- **Límites de tasa:** los registros públicos `crt.sh` de transparencia de certificados pueden responder lentamente bajo carga global. Usa `--limit` en `--handle` para comprobaciones rápidas y ser respetuoso con los hosts objetivo.
- **Protección SSRF:** las consultas HTTP salientes aplican validación de URL y revalidación de redirecciones para rechazar objetivos de red local/privada.
- **`ErrorEnvelope` autorreparable:** cuando se omite un objetivo requerido para un modo de usuario o dominio, `bs` emite un envoltorio accionable con `hint` y `retry_example`:

```json
{
  "error": "config",
  "message": "Missing target for hunter lookup",
  "hint": "Provide a handle/domain target or use --ioc / --check-url / --check-ip / --check-hash."
}
```

- **Notas BYOK y autenticación:** cero claves API, cookies ni perfiles personales de navegador requeridos.

### Límites honestos sin claves

- Solo se consultan endpoints pasivos, públicos y sin claves (URLs de perfiles públicos, IANA RDAP, `crt.sh`, cabeceras HTTP/HTML objetivo y TweetFeed).
- Sin escaneo activo de puertos, relleno de credenciales, fuerza bruta ni desanonimización de WHOIS privado.
- Las coincidencias IOC de TweetFeed reflejan indicadores reportados por la comunidad; la ausencia de coincidencias no garantiza que un artefacto sea benigno.

### Preguntas frecuentes

**¿Es `bs hunter` el mismo comando que `bs osint`?**
Sí. `osint` es un alias visible de `hunter`, y ambos aceptan exactamente los mismos flags.

**¿`--tech` lanza un navegador headless?**
No. Aplica 60 huellas tecnológicas a las cabeceras del servidor, scripts y marcadores HTML mediante solicitudes HTTP estándar.

**¿Qué formatos de hash acepta `--check-hash`?**
MD5, SHA-1, SHA-256 y SHA-512.
