#![forbid(unsafe_code)]

use bs_core::compact::{
    FenceMarker, min_backtick_fence_width, sanitize_fence_info, strip_markdown_to_text,
    truncate_fence_safe,
};

#[test]
fn nested_four_backtick_fence_ignores_inner_three_backticks() {
    let md = "Intro\n\n````markdown\n```rust\nfn main() {}\n```\nstill inside outer fence\n````\n\nOutro\n";
    let mut state: Option<FenceMarker> = None;
    let lines: Vec<&str> = md.lines().collect();

    assert!(!FenceMarker::step(&mut state, lines[0])); // Intro
    assert!(state.is_none());
    assert!(FenceMarker::step(&mut state, lines[2])); // ````markdown
    assert_eq!(state, Some(FenceMarker { ch: b'`', len: 4 }));
    assert!(!FenceMarker::step(&mut state, lines[3])); // ```rust (inner)
    assert_eq!(state, Some(FenceMarker { ch: b'`', len: 4 }));
    assert!(!FenceMarker::step(&mut state, lines[5])); // ``` (inner close ignored)
    assert_eq!(state, Some(FenceMarker { ch: b'`', len: 4 }));
    assert!(FenceMarker::step(&mut state, lines[7])); // ```` (outer close)
    assert!(state.is_none());

    let trunc = truncate_fence_safe(md, 48);
    assert!(trunc.chars().count() <= 48);
    assert!(trunc.ends_with("\n````"), "got: {trunc:?}");
}

#[test]
fn tilde_fence_matches_length_and_ignores_shorter_or_backtick_lines() {
    let md = "~~~~sh\n~~~\n```\necho ok\n~~~~~\n";
    let mut state: Option<FenceMarker> = None;
    let lines: Vec<&str> = md.lines().collect();

    assert!(FenceMarker::step(&mut state, lines[0]));
    assert_eq!(state, Some(FenceMarker { ch: b'~', len: 4 }));
    assert!(!FenceMarker::step(&mut state, lines[1])); // 3 tildes < 4
    assert!(!FenceMarker::step(&mut state, lines[2])); // backticks != tildes
    assert!(FenceMarker::step(&mut state, lines[4])); // 5 tildes >= 4 closes
    assert!(state.is_none());

    let truncated = truncate_fence_safe(md, 18);
    assert!(truncated.chars().count() <= 18);
    assert!(truncated.ends_with("\n~~~~"), "got: {truncated:?}");
}

#[test]
fn inline_backtick_info_string_is_not_an_opening_fence() {
    assert_eq!(FenceMarker::parse_open("```inline``` code"), None);
    assert_eq!(
        FenceMarker::parse_open("~~~not`inline"),
        Some(FenceMarker { ch: b'~', len: 3 })
    );
}

#[test]
fn strip_markdown_preserves_nested_fence_contents_and_drops_delimiters() {
    let md = "# Title\n\n````md\n```rust\nlet a = 1;\n```\n````\n\n~~~\n# NotHeading\n~~~";
    let text = strip_markdown_to_text(md, false);
    assert!(text.contains("Title"), "got: {text:?}");
    assert!(text.contains("```rust"), "got: {text:?}");
    assert!(text.contains("let a = 1;"), "got: {text:?}");
    assert!(text.contains("# NotHeading"), "got: {text:?}");
    assert!(!text.contains("````"), "got: {text:?}");
    assert!(!text.contains("~~~"), "got: {text:?}");
}

#[test]
fn sanitize_info_and_min_width_edges() {
    assert_eq!(sanitize_fence_info("  c++17!@ meta=1"), "c++17");
    assert_eq!(sanitize_fence_info("objective-c#"), "objective-c#");
    assert_eq!(sanitize_fence_info("a.b_c-d+e#1"), "a.b_c-d+e#1");
    assert_eq!(sanitize_fence_info(&"x".repeat(64)).len(), 32);
    assert_eq!(sanitize_fence_info("   "), "");
    assert_eq!(min_backtick_fence_width("no backticks"), 3);
    assert_eq!(min_backtick_fence_width("`single` and ``double``"), 3);
    assert_eq!(min_backtick_fence_width("```\nblock\n```"), 4);
    assert_eq!(min_backtick_fence_width("````\n4 ticks\n````"), 5);
}
