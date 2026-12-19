#!/usr/bin/env python3
"""Generate a minimal, transparent-background assets/bs-features.svg in the Rusty Theme.

Reads feature pills from assets/bs-features.json so adding or removing features
keeps the left/right wings and bottom row balanced automatically:
- Pure transparent canvas (no outer background card, grid, header, or bottom ribbon).
- Every side capsule tucks cleanly behind the central circular Beast Search logo.
- Bottom capsules sit cleanly below the circle with zero diagonal arrow/stem lines.
- Embeds a high-resolution (640x640 LANCZOS) PNG of assets/bs-logo.png so the
  center logo stays razor sharp on retina displays and GitHub's SVG sanitizer.
"""

from __future__ import annotations

import base64
import html
import io
import json
import math
from pathlib import Path

ASSETS_DIR = Path(__file__).resolve().parent
MANIFEST_PATH = ASSETS_DIR / "bs-features.json"
LOGO_PNG_PATH = ASSETS_DIR / "bs-logo.png"
OUTPUT_PATH = ASSETS_DIR / "bs-features.svg"

# Official Beast Search Rusty Theme — rich dark surfaces with warm metallic rims
# so every pill reads crisply on both GitHub Dark and GitHub Light backgrounds.
ACCENTS = {
    "rust": {
        "fill": "#221515",
        "stroke": "#c74d33",
        "icon_bg": "#321c19",
        "icon": "#e47b60",
        "text": "#f6ece8",
    },
    "gold": {
        "fill": "#221b14",
        "stroke": "#c7964d",
        "icon_bg": "#332618",
        "icon": "#e5ba73",
        "text": "#f7f0e4",
    },
    "teal": {
        "fill": "#161f20",
        "stroke": "#839794",
        "icon_bg": "#202e2f",
        "icon": "#a8c1bd",
        "text": "#ebf2f1",
    },
}

ICONS = {
    "search": '<circle cx="11" cy="11" r="6.2"/><path d="M15.8 15.8l4.4 4.4"/>',
    "shield": '<path d="M12 3l7 3v5c0 4.5-3 8.2-7 10-4-1.8-7-5.5-7-10V6l7-3z"/><path d="M9 12l2 2 4-4"/>',
    "scissors": '<circle cx="6.5" cy="7.5" r="2.4"/><circle cx="6.5" cy="16.5" r="2.4"/><path d="M8.6 9L20 18M8.6 15L20 6"/>',
    "spider": '<circle cx="12" cy="12" r="3.4"/><path d="M12 5v3.4M12 15.6V19M5 9l4 2M19 9l-4 2M4 13h4.5M15.5 13H20M6 17l3.5-2.5M18 17l-3.5-2.5"/>',
    "map": '<path d="M3 6l6-2.5L15 6l6-2.5V18l-6 2.5L9 18l-6 2.5V6z"/><path d="M9 3.5V18M15 6v14.5"/>',
    "layers": '<path d="M12 3.5L3.5 8l8.5 4.5L20.5 8 12 3.5z"/><path d="M3.5 12.5L12 17l8.5-4.5"/><path d="M3.5 16.5L12 21l8.5-4.5"/>',
    "folder": '<path d="M3.5 7.5a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2v-10z"/>',
    "news": '<rect x="4" y="4.5" width="16" height="15" rx="2"/><path d="M8 9h8M8 13h5M8 16h3"/>',
    "message": '<path d="M4 6.5a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-7l-4.5 3v-3H6a2 2 0 0 1-2-2v-8z"/>',
    "video": '<rect x="3.5" y="5.5" width="17" height="13" rx="2.5"/><path d="M10 9.5l5 2.5-5 2.5v-5z"/>',
    "radar": '<circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="4"/><path d="M12 12l5.2-5.2"/>',
    "git": '<circle cx="7" cy="6.5" r="2"/><circle cx="7" cy="17.5" r="2"/><circle cx="17" cy="12" r="2"/><path d="M7 8.5v7M9 6.5h3a3 3 0 0 1 3 3V10"/>',
    "palette": '<path d="M12 3.5a8.5 8.5 0 1 0 0 17c1.2 0 2-.8 2-1.8 0-.5-.2-.9-.5-1.3-.3-.4-.5-.8-.5-1.2 0-1 .8-1.7 1.8-1.7h2.2a3.5 3.5 0 0 0 3.5-3.5c0-4.1-3.8-7.5-8.5-7.5z"/><circle cx="8" cy="11" r="1"/><circle cx="10.5" cy="7.5" r="1"/><circle cx="14.5" cy="7.8" r="1"/>',
    "gauge": '<path d="M5 17a8 8 0 1 1 14 0"/><path d="M12 13l4-4"/><circle cx="12" cy="13.5" r="1.2"/>',
    "users": '<circle cx="9.5" cy="8.5" r="2.8"/><path d="M4.5 18.5c0-2.6 2.2-4.5 5-4.5s5 1.9 5 4.5"/><circle cx="16.5" cy="9.5" r="2"/><path d="M16.5 14c1.9 0 3.5 1.3 3.5 3.2"/>',
    "target": '<circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="4.5"/><circle cx="12" cy="12" r="1.2"/>',
    "book": '<path d="M4.5 6.5A2 2 0 0 1 6.5 4.5H12v15H6.5a2 2 0 0 0-2 2v-15z"/><path d="M19.5 6.5a2 2 0 0 0-2-2H12v15h5.5a2 2 0 0 1 2 2v-15z"/>',
    "pin": '<path d="M12 21s-6-5.2-6-10a6 6 0 1 1 12 0c0 4.8-6 10-6 10z"/><circle cx="12" cy="11" r="2.2"/>',
    "briefcase": '<rect x="3.5" y="7" width="17" height="12" rx="2"/><path d="M9 7V5.5A1.5 1.5 0 0 1 10.5 4h3A1.5 1.5 0 0 1 15 5.5V7M3.5 12h17"/>',
    "at": '<circle cx="12" cy="12" r="3.5"/><path d="M15.5 12v1.2a2.3 2.3 0 0 0 4.6 0V12a8.1 8.1 0 1 0-3.2 6.5"/>',
    "xlogo": '<path d="M4.5 4.5l5.9 7.8L4.5 19.5h2.2l4.8-5.7 4.2 5.7h4l-6.2-8.2 5.6-6.8h-2.2l-4.5 5.4-4-5.4H4.5z" fill="currentColor" stroke="none"/>',
    "image": '<rect x="3.5" y="5" width="17" height="14" rx="2.5"/><circle cx="8.8" cy="9.6" r="1.6"/><path d="M4.5 17l4.6-4.6 3.5 3.4 2.7-2.6 4.2 3.8"/>',
    "camera": '<rect x="4" y="4" width="16" height="16" rx="4.5"/><circle cx="12" cy="12" r="3.6"/><circle cx="17" cy="7" r="0.9" fill="currentColor" stroke="none"/>',
    "compass": '<circle cx="12" cy="12" r="8"/><path d="M15.5 8.5l-2 5-5 2 2-5 5-2z"/>',
    "database": '<ellipse cx="12" cy="6" rx="7" ry="2.8"/><path d="M5 6v6c0 1.55 3.13 2.8 7 2.8s7-1.25 7-2.8V6M5 12v6c0 1.55 3.13 2.8 7 2.8s7-1.25 7-2.8v-6"/>',
    "package": '<path d="M12 3.5l7.5 4.2v8.6L12 20.5l-7.5-4.2V7.7L12 3.5z"/><path d="M4.5 7.7L12 12l7.5-4.3M12 12v8.5"/>',
    "eye": '<path d="M2.8 12s3.4-6 9.2-6 9.2 6 9.2 6-3.4 6-9.2 6-9.2-6-9.2-6z"/><circle cx="12" cy="12" r="2.6"/>',
    "layout": '<rect x="3.5" y="4" width="17" height="16" rx="2"/><path d="M3.5 9.5h17M9.5 9.5V20"/>',
    "type": '<path d="M5 7V5h14v2M12 5v14M9 19h6"/>',
    "droplet": '<path d="M12 3.5c3.5 4.2 6 7.4 6 10.5a6 6 0 1 1-12 0c0-3.1 2.5-6.3 6-10.5z"/>',
    "library": '<path d="M5 19V5.5M9.5 19V5.5M14 19l1-13M19 19l-2-12.5M3.5 19h17"/>',
    "plug": '<path d="M9 3.5v4M15 3.5v4M6.5 7.5h11v3.5a5.5 5.5 0 0 1-11 0V7.5zM12 16.5V21"/>',
    "gift": '<rect x="4" y="9" width="16" height="4" rx="1"/><path d="M5.5 13v6.5a1 1 0 0 0 1 1h11a1 1 0 0 0 1-1V13M12 9v11.5M12 9H9a2.5 2.5 0 1 1 2.5-2.5L12 9zm0 0h3a2.5 2.5 0 1 0-2.5-2.5L12 9z"/>',
}


def load_high_res_logo_data_uri(target_px: int = 640) -> str:
    """Embed a crisp high-resolution PNG of assets/bs-logo.png (no blurry banner thumbnail)."""
    if not LOGO_PNG_PATH.exists():
        return ""
    try:
        from PIL import Image

        with Image.open(LOGO_PNG_PATH) as im:
            im = im.convert("RGBA")
            if im.width > target_px or im.height > target_px:
                im = im.resize((target_px, target_px), Image.Resampling.LANCZOS)
            # Quantize to 256 colors (preserving RGBA alpha) to stay sharp at ~5.8x smaller size.
            im = im.quantize(
                colors=256,
                method=Image.Quantize.FASTOCTREE,
                dither=Image.Dither.NONE,
            )
            buf = io.BytesIO()
            im.save(buf, format="PNG", optimize=True)
            encoded = base64.b64encode(buf.getvalue()).decode("ascii")
            return f"data:image/png;base64,{encoded}"
    except Exception:
        encoded = base64.b64encode(LOGO_PNG_PATH.read_bytes()).decode("ascii")
        return f"data:image/png;base64,{encoded}"


def partition_features(
    features: list[dict], bottom_pref: int
) -> tuple[list[dict], list[dict], list[dict]]:
    total = len(features)
    if bottom_pref <= 0 or total <= 4:
        left_n = math.ceil(total / 2)
        return features[:left_n], features[left_n:], []

    bottom_n = min(bottom_pref, max(2, total % 2 + 4 if total >= 12 else 2))
    rem = total - bottom_n
    if rem % 2 == 1 and bottom_n > 1:
        bottom_n -= 1
        rem += 1
    elif rem % 2 == 1:
        bottom_n += 1
        rem -= 1

    left_n = math.ceil(rem / 2)
    right_n = rem - left_n
    return features[:left_n], features[left_n : left_n + right_n], features[left_n + right_n :]


def render_icon(icon_name: str, cx: float, cy: float, color: str, scale: float = 0.72) -> str:
    body = ICONS.get(icon_name, ICONS["search"])
    offset = 12.0 * scale
    return (
        f'<g transform="translate({cx - offset:.1f},{cy - offset:.1f}) scale({scale:.4f})" '
        f'fill="none" stroke="{color}" stroke-width="2.1" '
        f'stroke-linecap="round" stroke-linejoin="round">{body}</g>'
    )


def render_wing_pill(
    cx: float,
    outer_x: float,
    y: float,
    h: float,
    logo_r: float,
    hub_cy: float,
    item: dict,
    side: str,
) -> str:
    """Render a Rusty-themed capsule tucked directly behind the central circular logo."""
    accent = ACCENTS.get(item.get("accent", "rust"), ACCENTS["rust"])
    r = h / 2.0
    cy_pill = y + r
    raw_label = item["label"]
    label = html.escape(raw_label)
    icon_name = item.get("icon", "search")
    est_text_w = len(raw_label) * 7.8 + 10.0

    # Exact horizontal distance from circle center to the curved rim at this pill's y coordinate.
    dy = cy_pill - hub_cy
    rim_dx = math.sqrt(max(0.0, logo_r * logo_r - dy * dy))

    if side == "left":
        x = outer_x
        w = (cx - 18.0) - outer_x
        ic_x = x + r + 1.0
        tx = ic_x + r + 8.0
        dot_x = tx + est_text_w + 14.0
        line_x2 = cx - rim_dx + 6.0
        anchor = "start"
        draw_conn = dot_x < (cx - rim_dx) - 8.0
    else:
        x = cx + 18.0
        w = outer_x - x
        ic_x = outer_x - r - 1.0
        tx = ic_x - r - 8.0
        dot_x = tx - est_text_w - 14.0
        line_x2 = cx + rim_dx - 6.0
        anchor = "end"
        draw_conn = dot_x > (cx + rim_dx) + 8.0

    connector = ""
    if draw_conn:
        connector = (
            f'<line x1="{dot_x:.1f}" y1="{cy_pill:.1f}" x2="{line_x2:.1f}" y2="{cy_pill:.1f}" '
            f'stroke="{accent["stroke"]}" stroke-width="1.3" stroke-opacity="0.62"/>'
            f'<circle cx="{dot_x:.1f}" cy="{cy_pill:.1f}" r="2.8" '
            f'fill="{accent["fill"]}" stroke="{accent["stroke"]}" stroke-width="1.35"/>'
        )

    ic_r = max(11.5, r - 6.0)
    ic_scale = 0.68 if h <= 40.0 else 0.80
    return f"""
    <g filter="url(#pill-shadow)">
      <rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" rx="{r:.1f}"
            fill="{accent['fill']}" stroke="{accent['stroke']}" stroke-width="1.45"/>
      <circle cx="{ic_x:.1f}" cy="{cy_pill:.1f}" r="{ic_r:.1f}"
              fill="{accent['icon_bg']}" stroke="{accent['stroke']}" stroke-width="1.1" stroke-opacity="0.72"/>
      {render_icon(icon_name, ic_x, cy_pill, accent['icon'], ic_scale)}
      {connector}
      <text x="{tx:.1f}" y="{cy_pill + 4.5:.1f}" fill="{accent['text']}" text-anchor="{anchor}"
            font-family="ui-sans-serif, -apple-system, Segoe UI, Helvetica, Arial, sans-serif"
            font-size="13" font-weight="650">{label}</text>
    </g>"""


def render_bottom_pill(
    x: float,
    y: float,
    w: float,
    h: float,
    item: dict,
) -> str:
    accent = ACCENTS.get(item.get("accent", "rust"), ACCENTS["rust"])
    r = h / 2.0
    cy_pill = y + r
    label = html.escape(item["label"])
    icon_name = item.get("icon", "search")
    ic_x = x + r + 1.0
    tx = ic_x + 25.0

    return f"""
    <g filter="url(#pill-shadow)">
      <rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" rx="{r:.1f}"
            fill="{accent['fill']}" stroke="{accent['stroke']}" stroke-width="1.5"/>
      <circle cx="{ic_x:.1f}" cy="{cy_pill:.1f}" r="{r - 7.5:.1f}"
              fill="{accent['icon_bg']}" stroke="{accent['stroke']}" stroke-width="1.15" stroke-opacity="0.72"/>
      {render_icon(icon_name, ic_x, cy_pill, accent['icon'])}
      <text x="{tx:.1f}" y="{cy_pill + 4.6:.1f}" fill="{accent['text']}" text-anchor="start"
            font-family="ui-sans-serif, -apple-system, Segoe UI, Helvetica, Arial, sans-serif"
            font-size="13" font-weight="650">{label}</text>
    </g>"""


def generate() -> str:
    data = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    title = html.escape(data.get("title", "Beast Search"))
    features = data["features"]
    bottom_pref = int(data.get("bottom_preferred", 4))

    left, right, bottom = partition_features(features, bottom_pref)
    side_rows = max(len(left), len(right), 1)

    width = 1520.0 if side_rows >= 15 else 1400.0
    cx = width / 2.0
    pill_h = 38.0 if side_rows >= 9 else 44.0
    row_gap = 7.0 if side_rows >= 9 else 8.0
    top_pad = 24.0
    side_block_h = side_rows * pill_h + (side_rows - 1) * row_gap
    hub_cy = top_pad + side_block_h / 2.0

    # Size the center circular badge generously so every wing pill tucks cleanly behind it.
    logo_r = max(210.0, side_block_h / 2.0 + 6.0)
    logo_size = logo_r * 2.0

    # Bottom pills sit cleanly right underneath the logo rim — zero dangling/diagonal lines.
    max_per_bottom_row = 5
    bottom_chunks = [
        bottom[i : i + max_per_bottom_row] for i in range(0, len(bottom), max_per_bottom_row)
    ]
    bottom_start_y = max(top_pad + side_block_h + 14.0, hub_cy + logo_r + 14.0)
    if bottom_chunks:
        bottom_block_h = len(bottom_chunks) * pill_h + (len(bottom_chunks) - 1) * 10.0
        height = bottom_start_y + bottom_block_h + 24.0
    else:
        height = max(top_pad + side_block_h, hub_cy + logo_r) + 26.0

    # Side wing pills radiating symmetrically behind the center circular badge.
    pills_svg: list[str] = []
    left_offset = (side_rows - len(left)) * (pill_h + row_gap) / 2.0
    for i, item in enumerate(left):
        t = 0.0 if len(left) == 1 else (i / (len(left) - 1)) * 2.0 - 1.0
        outer_x = 30.0 + (t * t) * 78.0
        y = top_pad + left_offset + i * (pill_h + row_gap)
        pills_svg.append(render_wing_pill(cx, outer_x, y, pill_h, logo_r, hub_cy, item, "left"))

    right_offset = (side_rows - len(right)) * (pill_h + row_gap) / 2.0
    for i, item in enumerate(right):
        t = 0.0 if len(right) == 1 else (i / (len(right) - 1)) * 2.0 - 1.0
        outer_x = (width - 30.0) - (t * t) * 78.0
        y = top_pad + right_offset + i * (pill_h + row_gap)
        pills_svg.append(render_wing_pill(cx, outer_x, y, pill_h, logo_r, hub_cy, item, "right"))

    # Bottom row pills — clean, balanced, uncrossed, no arrows.
    bottom_svg: list[str] = []
    for row_idx, chunk in enumerate(bottom_chunks):
        count = len(chunk)
        gap = 12.0
        bw = 204.0 if count <= 4 else 174.0
        row_total_w = count * bw + (count - 1) * gap
        start_x = cx - row_total_w / 2.0
        y = bottom_start_y + row_idx * (pill_h + 10.0)
        for j, item in enumerate(chunk):
            x = start_x + j * (bw + gap)
            bottom_svg.append(render_bottom_pill(x, y, bw, pill_h, item))

    logo_uri = load_high_res_logo_data_uri(768)
    logo_el = (
        f'<image x="{cx - logo_r:.1f}" y="{hub_cy - logo_r:.1f}" '
        f'width="{logo_size:.1f}" height="{logo_size:.1f}" '
        f'preserveAspectRatio="xMidYMid meet" href="{logo_uri}"/>'
        if logo_uri
        else f'<circle cx="{cx:.1f}" cy="{hub_cy:.1f}" r="{logo_r - 4:.1f}" fill="#140d11" stroke="#c74d33" stroke-width="5"/>'
    )

    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width:.0f} {height:.0f}" width="100%" role="img" aria-label="{title} feature ecosystem">
  <defs>
    <filter id="pill-shadow" x="-6%" y="-14%" width="112%" height="136%">
      <feDropShadow dx="0" dy="2" stdDeviation="2.5" flood-color="#0d080a" flood-opacity="0.28"/>
    </filter>
    <filter id="logo-shadow" x="-12%" y="-12%" width="124%" height="128%">
      <feDropShadow dx="0" dy="5" stdDeviation="8" flood-color="#0d080a" flood-opacity="0.45"/>
    </filter>
  </defs>

  <!-- Wing pills tucked behind the central circular logo -->
  <g>
    {''.join(pills_svg)}
  </g>

  <!-- Bottom pills aligned cleanly beneath the logo (no arrows) -->
  <g>
    {''.join(bottom_svg)}
  </g>

  <!-- High-resolution circular Beast Search logo (transparent outer canvas) -->
  <g filter="url(#logo-shadow)">
    <circle cx="{cx:.1f}" cy="{hub_cy:.1f}" r="{logo_r + 3.5:.1f}" fill="#140d11" stroke="#c7964d" stroke-width="1.5" stroke-opacity="0.55"/>
    {logo_el}
  </g>
</svg>
"""


def main() -> None:
    svg = generate()
    OUTPUT_PATH.write_text(svg, encoding="utf-8")
    print(f"Generated {OUTPUT_PATH.name} ({len(svg)} bytes)")


if __name__ == "__main__":
    main()
