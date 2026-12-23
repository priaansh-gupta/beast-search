# Fonts & Colors — Color Math, Palette Extract & WCAG/APCA (`bs colors`)

`bs colors` is a deterministic offline **`png color palette extractor wcag apca cli`** for color-space conversion (HEX, RGB, HSL, OKLCH), WCAG/APCA contrast checks (`--combos`), pure-safe-Rust PNG palette extraction (`--from-image` with a `32 MiB` inflate guard), `shadcn/ui` CSS theme output (`--shadcn`), Delta-E, harmony, mixing, and OKLCH shade ramps.

Back to [Docs Index](README.md) · [Fonts](fonts.md) · [Design Tokens](design.md) · [UI Libraries](ui.md)

## Part 1 — Marketing Overview

Checking whether text is readable against a background, building an evenly spaced shade ramp, pulling a dominant palette out of a brand image, or preparing light and dark theme variables should not require opening a slow web calculator or trusting guesswork.

Beast Search brings accurate color engineering straight into your workflow—offline and instant. Convert brand colors into modern perceptual color spaces, check industry-standard accessibility contrast pairings, extract clean palettes directly from brand images, and emit ready-to-use light and dark theme styles.

Who it's for:

- **UI designers** verifying text readability and building balanced palettes without ad-supported web tools.
- **Frontend developers** generating consistent light and dark theme variables directly from brand colors.
- **Accessibility reviewers** checking contrast pairs quickly and deterministically offline.

---

## Part 2 — Technical Reference

### Architecture

```mermaid
flowchart LR
    CLI["CLI: bs colors / MCP: colors"] --> Route{"Action / Flag"}
    Route -->|"convert / diff / harmony / mix / lightness"| Math["Pure-Rust sRGB / OKLab / OKLCH Color Math"]
    Route -->|"contrast / --combos"| Acc["WCAG 2.1 AA/AAA + APCA Contrast Engine"]
    Route -->|"--from-image <path>"| PNG["Safe-Rust PNG Decoder (32 MiB inflate guard, median-cut + k-means)"]
    Route -->|"--shadcn"| Shad["shadcn/ui CSS Variables (:root + .dark)"]
    Route -->|"palette"| Pal["Embedded Curated Palettes"]
    Math --> Out["HEX/RGB/OKLCH/Tailwind v4 (Text or --json)"]
    Acc --> Out
    PNG --> Out
    Shad --> Out
    Pal --> Out
```

### CLI Syntax & Flags

```text
bs colors <action> [a] [b] [OPTIONS]
```

| Action / Flag | Arguments | Purpose |
| :--- | :--- | :--- |
| `convert` | `<a>` | Convert a color to HEX, RGB, HSL, and OKLCH. |
| `contrast` | `<a> <b>` | Compute WCAG contrast ratio plus AA/AAA normal and large pass flags. |
| `diff` | `<a> <b>` | Compute OKLab Delta-E and CIE76 Delta-E difference. |
| `harmony` | `<a>` + `--scheme` | Generate `complementary`, `analogous`, `triadic`, `split-complementary`, `tetradic`, or `monochromatic` colors. |
| `mix` | `<a> <b>` + `--ratio` | Mix two colors with ratio `0.0..=1.0` (default `0.5`). |
| `lightness` (`scale`, `shades`) | `<a>` | Generate an OKLCH lightness shade ramp. |
| `palette` (`palettes`) | `[a]` | Show a palette by ID/name, or list/filter palettes. |
| `--from-image <path>` | PNG path | Pure-safe-Rust PNG palette extraction (8-bit color types 0/2/3/4/6, median-cut + k-means, HEX/RGB/OKLCH/WCAG/APCA/Tailwind v4 `@theme`) with a **`32 MiB` inflate guard** and truncated `FDICT` bounds check. |
| `--combos` | optional colors | Generate accessible WCAG 2.1 + APCA palette pairings. |
| `--shadcn` | optional base | Emit ready-to-use `shadcn/ui` CSS theme variables (`:root` + `.dark`). |
| `--scheme <name>` | `complementary` | Harmony scheme for `harmony`. |
| `--ratio <float>` | `0.5` | Mix ratio `0.0..=1.0` for `mix`. |
| `--json` | `false` | Emit structured JSON output. |

### Examples

```bash
bs colors contrast "#111827" "#f9fafb" --json
bs colors --from-image ./hero.png --json
bs colors --combos "#0f172a" "#f8fafc"
bs colors --shadcn "#3b82f6"
```

### MCP Tool

Tool name: `colors` (available in `full`, `custom`, and `discover` modes; part of the **39-tool** `full` catalog). Runs offline (`openWorldHint: false`).

**Request:**

```json
{
  "name": "colors",
  "arguments": {
    "action": "contrast",
    "a": "#111827",
    "b": "#f9fafb"
  }
}
```

**Sample Response (abbreviated):**

```json
{
  "ratio": 17.0,
  "aa_normal": true,
  "aa_large": true,
  "aaa_normal": true,
  "aaa_large": true
}
```

### `config.toml` Toggles

```toml
[features.design]
enabled = true
colors = true
```

### Caching, Rate Limits, Safety & Self-Healing Errors

- All color math and PNG decoding execute locally in pure safe Rust with zero network calls and zero rate limits.
- **Image Safety Guard:** `--from-image` enforces a **`32 MiB` inflate guard** and truncated `FDICT` bounds check to prevent decompression bombs. JPEG/WebP inputs return a clear conversion note rather than pulling in heavy unsafe codecs.
- Unknown actions return a structured `ErrorEnvelope`:

```json
{
  "error": "config",
  "message": "unknown colors action 'blend' (expected convert, contrast, diff, harmony, mix, lightness, palette)",
  "retry_example": "bs colors mix \"#111827\" \"#3b82f6\" --ratio 0.5",
  "hint": "Use one of: convert, contrast, diff, harmony, mix, lightness, palette."
}
```

### Zero-Key Boundaries

- Completely offline and zero-key.
- Computes sRGB/OKLab/OKLCH color math deterministically and inspects local 8-bit PNG images without external APIs.

### FAQs

**Does `--from-image` support JPEG or WebP directly?**
No. It uses a pure-safe-Rust 8-bit PNG decoder with a `32 MiB` inflate guard; JPEG/WebP inputs return a conversion note.

**Which contrast standards are reported?**
WCAG 2.1 AA/AAA (`aa_normal`, `aa_large`, `aaa_normal`, `aaa_large`) and APCA pairings via `--combos`.

[Docs Index](README.md)
