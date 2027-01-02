//! `DESIGN.md` synthesis with YAML frontmatter, interleaved YAML blocks,
//! and W3C Design Tokens Community Group (DTCG) `{path.to.token}` references.

use super::{ConfidenceTier, DesignSpec, SpacingScaleType};

/// Synthesizes a `DESIGN.md` specification document from a [`DesignSpec`].
#[must_use]
pub fn synthesize_design_md(spec: &DesignSpec) -> String {
    let confidence_str = match spec.confidence {
        ConfidenceTier::High => "high",
        ConfidenceTier::Medium => "medium",
        ConfidenceTier::Low => "low",
    };
    let scale_str = match spec.spacing.scale_type {
        SpacingScaleType::Linear => "linear",
        SpacingScaleType::Modular => "modular",
        SpacingScaleType::Custom => "custom",
    };

    let mut out = String::new();
    out.push_str("---\n");
    out.push_str(&format!("url: \"{}\"\n", spec.url));
    out.push_str(&format!("confidence: {confidence_str}\n"));
    out.push_str(&format!("confidence_score: {:.2}\n", spec.confidence_score));
    out.push_str(&format!("cdp_used: {}\n", spec.cdp_used));
    out.push_str("format: dtcg-1.0\n");
    out.push_str("---\n\n");

    out.push_str("# Design System Specification\n\n");
    out.push_str("## Color Tokens\n\n```yaml\ncolor:\n");
    for (role, hex) in &spec.colors.semantic {
        out.push_str(&format!(
            "  {role}:\n    $value: \"{hex}\"\n    $type: color\n"
        ));
    }
    if let Some(primary) = spec.colors.semantic.get("primary") {
        let _ = primary;
        out.push_str(
            "  action:\n    cta:\n      $value: \"{color.primary}\"\n      $type: color\n",
        );
    }
    out.push_str("```\n\n");

    out.push_str("## Typography\n\n```yaml\ntypography:\n");
    for style in &spec.typography.styles {
        out.push_str(&format!(
            "  {}:\n    fontFamily: \"{}\"\n    fontSize: \"{}\"\n    fontWeight: {}\n",
            style.context, style.family, style.size, style.weight
        ));
        if let Some(lh) = &style.line_height {
            out.push_str(&format!("    lineHeight: \"{lh}\"\n"));
        }
    }
    out.push_str("```\n\n");

    out.push_str(&format!(
        "## Spacing & Radii (`{scale_str}`)\n\n```yaml\nspacing:\n"
    ));
    for px in &spec.spacing.common_px {
        out.push_str(&format!("  s{px}: \"{px}px\"\n"));
    }
    out.push_str("borderRadius:\n");
    for (i, r) in spec.border_radius.iter().enumerate() {
        out.push_str(&format!("  r{i}: \"{r}\"\n"));
    }
    out.push_str("```\n\n");

    out.push_str("## Motion DNA\n\n```yaml\nmotion:\n");
    out.push_str(&format!(
        "  prefersReducedMotion: {}\n",
        spec.motion_dna.prefers_reduced_motion
    ));
    for (key, vals) in [
        ("transitions", &spec.motion_dna.transitions),
        ("animations", &spec.motion_dna.animations),
        ("easings", &spec.motion_dna.easings),
        ("scrollTimelines", &spec.motion_dna.scroll_timelines),
        ("viewTransitions", &spec.motion_dna.view_transitions),
        ("libraries", &spec.motion_dna.libraries),
        ("shadows", &spec.motion_dna.shadows),
    ] {
        if !vals.is_empty() {
            out.push_str(&format!("  {key}:\n"));
            for v in vals {
                let escaped = v.replace('"', "\\\"");
                out.push_str(&format!("    - \"{escaped}\"\n"));
            }
        }
    }
    out.push_str("```\n");
    out
}
