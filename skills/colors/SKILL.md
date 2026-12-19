---
name: colors
description: "Pure-Rust color conversion, WCAG contrast, OKLab diff/mix, harmony, shades, and palettes."
license: "MIT OR Apache-2.0"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/colors` (`bs colors`)

Pure-Rust color engineering toolkit supporting HEX/RGB/HSL/OKLCH conversion, WCAG 2.1 contrast ratios (AA/AAA), perceptual OKLab difference and mixing, color harmonies, 11-step Tailwind-style OKLCH shade scales (`50`–`950`), and 16+ curated palettes.

## When to Use

- Converting colors accurately between HEX, RGB, HSL, and OKLCH
- Verifying WCAG 2.1 AA/AAA contrast for normal and large text
- Generating accessible shade ramps, complementary/triadic harmonies, or blended tokens

## CLI Usage

```bash
# Convert between HEX, RGB, HSL, and OKLCH
bs colors convert "#c74d33" --json

# Check WCAG 2.1 contrast ratio and AA/AAA pass/fail
bs colors contrast "#111827" "#f9fafb" --json

# Perceptual difference, mix, harmony, shade scale, and curated palettes
bs colors diff "#c74d33" "#c7964d" --json
bs colors mix "#c74d33" "#839794" --ratio 0.5 --json
bs colors harmony "#c74d33" --scheme triadic --json
bs colors lightness "#c74d33" --json
bs colors palette --json
```

## MCP Usage

- **Full / custom mode:** `colors` (when registered) — convert, contrast, diff, harmony, mix, lightness, and palette operations.

## Notes

- Zero API keys, zero network calls, 100% deterministic offline math.
- Pair with `/design`, `/fonts`, and `/ui` when building design systems.
