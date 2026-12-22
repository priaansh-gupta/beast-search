# Beast Search `research`: Investigación Profunda Multiángulo sin LLM

`bs research` ejecuta investigación recursiva desde múltiples ángulos combinando búsqueda web y APIs de artículos académicos, ordena las fuentes con Reciprocal Rank Fusion (RRF) con diversidad de dominios, comprime el contexto con BM25 y genera citas en línea `[1]..[N]` sin llamar a ninguna API de LLM.

## Parte 1 — Resumen de producto

Los productos de investigación profunda suelen encerrarte en suscripciones mensuales o consumir enormes presupuestos de tokens de LLM solo para recopilar y deduplicar fuentes. La mayoría de las veces ya cuentas con un asistente capaz o con tu propio criterio; lo que realmente necesitas es un paquete de evidencia ordenado y listo para citar, extraído de dominios diversos.

`bs research` es una CLI de investigación profunda de código abierto con citas y cero claves API. Expande tu pregunta en múltiples ángulos de búsqueda, opcionalmente consulta índices académicos gratuitos (arXiv, Europe PMC y OpenAlex), fusiona resultados con Reciprocal Rank Fusion (RRF), limita cuántas páginas puede aportar un solo dominio y comprime los pasajes con BM25 para ajustarse a tu presupuesto de tokens. Cada extracto incluye una cita en línea `[1]..[N]`.

Ingenieros, analistas, estudiantes y agentes de IA usan `bs research` cuando quieren resúmenes reproducibles y verificables de forma local en un solo binario de Rust, separando la recopilación de fuentes de la síntesis sin ataduras a suscripciones cerradas.

## Parte 2 — Referencia técnica

### Diagrama de arquitectura

```mermaid
flowchart LR
    Q["Consulta de investigación (profundidad 1..=3)"] --> ROUTER["Expansión sin LLM y filtro intención/ventana"]
    ROUTER --> WEB["Metabúsqueda (bs-search)"]
    ROUTER --> ACAD["Expansión académica (arXiv, Europe PMC, OpenAlex)"]
    WEB --> RRF["RRF con diversidad de dominios (--per-domain)"]
    ACAD --> RRF
    RRF --> BM25["Compresión de pasajes BM25 (--budget-tokens)"]
    BM25 --> OUT["Paquete de evidencia con citas [1]..[N]"]
```

### Sintaxis de CLI y flags

```bash
bs research <QUERY> [--depth <1..=3>] [--per-domain <N>] \
  [--no-academic] [--json] [--budget-tokens <N>]
```

| Flag | Predeterminado | Descripción |
| --- | --- | --- |
| `<QUERY>` | requerido | Pregunta o tema de investigación. |
| `--depth <N>` | `1` | Profundidad de expansión recursiva (`1..=3`). |
| `--per-domain <N>` | `2` | Máximo de fuentes citadas conservadas por dominio. |
| `--no-academic` | `false` | Desactiva la consulta a fuentes académicas (arXiv, Europe PMC, OpenAlex). |
| `--budget-tokens <N>` | `8000` | Flag global de compactación que controla el presupuesto de tokens de compresión. |
| `--json` | `false` | Emite JSON estructurado en lugar de Markdown formateado. |

### Herramienta MCP y ejemplo JSON

`research` está disponible en los modos MCP `full`, `discover` y `custom`.

```json
{
  "name": "research",
  "arguments": {
    "query": "WebAssembly component model WASI 0.2 adoption",
    "depth": 2,
    "budget_tokens": 6000,
    "per_domain": 2,
    "academic": true,
    "window": "1y"
  }
}
```

Filtros adicionales de fecha y fuente en MCP: `window` (`24h`, `7d`, `30d`, `1y`), `from` (`YYYY-MM-DD`), `to` (`YYYY-MM-DD`), `ago` (`7d`, `2w`, `3m`), `span` (`2024..2025`) y `sources`.

Salida de ejemplo (abreviada):

```markdown
## Evidence Pack: WebAssembly component model WASI 0.2 adoption

WASI 0.2 stabilized the component model interfaces for CLI and HTTP workloads [1].
Tooling across Rust and Go now targets preview2 components directly [2].

### Sources
[1] WASI 0.2 Release Notes — https://wasi.dev/
[2] Component Model Book — https://component-model.bytecodealliance.org/
```

### Interruptores de `config.toml`

```toml
[features.research]
enabled = true  # Enable bs research
papers = true   # Enable bs papers
dataset = true  # Enable bs dataset
books = true    # Enable bs books
```

### Caché, límites de tasa y errores autorreparables

- La profundidad de recursión está estrictamente limitada a `1..=3` para evitar expansiones descontroladas.
- `--per-domain` (predeterminado `2`) impide que una sola granja SEO o wiki monopolice la bibliografía.
- `--budget-tokens` (predeterminado `8000`) acota el tamaño comprimido de salida antes de entrar en la ventana de contexto de un LLM.

Ejemplo de envoltorio de error autorreparable (`--json`):

```json
{
  "error": "empty query",
  "why": "research requires a non-empty question or topic.",
  "suggestion": "Provide a research topic after `bs research`.",
  "example": "bs research \"QUIC congestion control\" --depth 2 --per-domain 2"
}
```

### Límites honestos sin claves

`bs research` utiliza cero LLM y cero APIs de búsqueda de pago. Produce extractos ordenados y citados en lugar de un ensayo redactado por un modelo generativo. Combina su salida con tu asistente local o modelo de IA para sintetizar conclusiones finales, y verifica los datos críticos directamente contra las URLs primarias enlazadas `[1]..[N]`.

### Preguntas frecuentes

**¿`bs research` requiere una clave de OpenAI o Anthropic?**
No. Realiza localmente la expansión de consultas sin LLM, el ranking RRF y la compresión BM25.

**¿Qué fuentes académicas consulta por defecto?**
arXiv, Europe PMC y OpenAlex. Pasa `--no-academic` (o `"academic": false` en MCP) para desactivar la consulta académica.

**¿Cómo limito cuántos resultados provienen del mismo sitio web?**
Usa `--per-domain 2` (o `1` para máxima diversidad de dominios).

Volver al [Índice de Documentación](README.md).
