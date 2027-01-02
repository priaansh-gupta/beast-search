//! v0.5.5 comprehensive matrix & property-based tests for `bs-extract`.
//!
//! Zero network calls, deterministic, fast.

use std::collections::BTreeMap;

use bs_core::traits::{ExtractOptions, Extractor};
use bs_extract::BeastExtractor;
use bs_extract::docs_bin::{
    DocKind, ExtractLimits, PdfClassification, classify_pdf, extract_binary_doc,
    extract_binary_doc_with_limits,
};
use bs_extract::parser::Document;
use bs_extract::presets::{ExtractionPreset, extract_preset};
use bs_extract::tables::{
    ExtractedTable, TableSourceKind, extract_tables, table_to_csv, table_to_markdown,
};
use proptest::prelude::*;
use serde_json::json;

// ---------------------------------------------------------------------------
// Helpers for synthetic ZIP/XLSX/PDF construction
// ---------------------------------------------------------------------------

fn build_stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut buf = Vec::new();
    let mut central = Vec::new();

    for (name, data) in entries {
        let offset = buf.len() as u32;
        let name_bytes = name.as_bytes();
        let size = data.len() as u32;

        buf.extend_from_slice(b"PK\x03\x04");
        buf.extend_from_slice(&20u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes()); // stored
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&size.to_le_bytes());
        buf.extend_from_slice(&size.to_le_bytes());
        buf.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(name_bytes);
        buf.extend_from_slice(data);

        central.extend_from_slice(b"PK\x01\x02");
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }

    let cd_offset = buf.len() as u32;
    let cd_size = central.len() as u32;
    buf.extend_from_slice(&central);

    buf.extend_from_slice(b"PK\x05\x06");
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    buf.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    buf.extend_from_slice(&cd_size.to_le_bytes());
    buf.extend_from_slice(&cd_offset.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf
}

fn build_valid_pdf(text: &str) -> Vec<u8> {
    let content = format!("BT\n/F1 12 Tf\n72 720 Td\n({text}) Tj\nET\n");
    let mut pdf = Vec::from(b"%PDF-1.4\n".as_slice());
    let mut offsets = Vec::new();
    let objects = [
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_string(),
        "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_string(),
        "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>\nendobj\n".to_string(),
        "4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n".to_string(),
        format!(
            "5 0 obj\n<< /Length {} >>\nstream\n{content}endstream\nendobj\n",
            content.len()
        ),
    ];
    for obj in &objects {
        offsets.push(pdf.len());
        pdf.extend_from_slice(obj.as_bytes());
    }
    let xref_offset = pdf.len();
    pdf.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for off in offsets {
        pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    pdf
}

fn extract_md(html: &str) -> String {
    let ext = BeastExtractor::new();
    let mut scratch = String::new();
    ext.extract_into(
        html.as_bytes(),
        &ExtractOptions::markdown("https://example.com/"),
        &mut scratch,
    )
    .unwrap()
    .text
}

fn make_single_cell_table(header: &str, val: &str) -> ExtractedTable {
    ExtractedTable {
        kind: TableSourceKind::HtmlTable,
        headers: vec![header.to_string()],
        rows: vec![BTreeMap::from([(header.to_string(), val.to_string())])],
        warnings: Vec::new(),
    }
}

// ---------------------------------------------------------------------------
// 1. markdown: UTF-8/emoji/multibyte strip_important, nested HTML, headings, links
// ---------------------------------------------------------------------------

macro_rules! md_style_tests {
    ($($name:ident => ($style:expr, $expect_visible:expr)),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let html = format!(
                    r#"<html><body><main><p style="{}">SecretPayload</p><p>AlwaysVisible</p></main></body></html>"#,
                    $style
                );
                let out = extract_md(&html);
                assert!(out.contains("AlwaysVisible"), "missing AlwaysVisible in {out:?}");
                assert_eq!(
                    out.contains("SecretPayload"),
                    $expect_visible,
                    "style={:?} out={:?}",
                    $style,
                    out
                );
            }
        )+
    };
}

md_style_tests! {
    md_style_emoji_color_regression => ("color: a🦀🦀🦀", true),
    md_style_emoji_only_color => ("color: 🦀", true),
    md_style_emoji_before_important => ("color: 🦀!important", true),
    md_style_cjk_before_important => ("color: 日本語!important", true),
    md_style_cyrillic_value => ("color: красный", true),
    md_style_short_1_byte => ("color: a", true),
    md_style_short_9_bytes => ("color: abcdefghi", true),
    md_style_exact_10_bytes => ("color: !important", true),
    md_style_display_none => ("display: none", false),
    md_style_display_none_important => ("display:none!important", false),
    md_style_display_none_spaced_upper => ("DISPLAY: none !IMPORTANT", false),
    md_style_visibility_hidden_important => ("visibility: hidden !important", false),
    md_style_opacity_zero_important => ("opacity: 0 !important", false),
    md_style_opacity_zero_dot_zero => ("opacity: 0.0!important", false),
    md_style_font_size_zero_px => ("font-size: 0px !important", false),
    md_style_font_size_zero_rem => ("font-size: 0rem!important", false),
    md_style_color_transparent_important => ("color: transparent !important", false),
    md_style_color_rgba_zero => ("color: rgba(10, 20, 30, 0) !important", false),
    md_style_color_rgba_nonzero => ("color: rgba(10, 20, 30, 0.5) !important", true),
    md_style_multi_decl_hidden_last => ("color: 🦀🦀; display: none!important", false),
    md_style_multi_decl_visible => ("background: 日本語; color: 🦀🦀🦀!important", true),
}

macro_rules! md_heading_tests {
    ($($name:ident => ($tag:expr, $prefix:expr)),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let html = format!("<html><body><main><{0}>HeadingText</{0}></main></body></html>", $tag);
                let out = extract_md(&html);
                assert!(out.contains(&format!("{} HeadingText", $prefix)), "out={out:?}");
            }
        )+
    };
}

md_heading_tests! {
    md_h1 => ("h1", "#"),
    md_h2 => ("h2", "##"),
    md_h3 => ("h3", "###"),
    md_h4 => ("h4", "####"),
    md_h5 => ("h5", "#####"),
    md_h6 => ("h6", "######"),
}

#[test]
fn md_nested_html_and_inline_formatting() {
    let html = r#"<html><body><main><section><article><div><p>Hello <b>bold</b> and <i>italic</i></p></div></article></section></main></body></html>"#;
    let out = extract_md(html);
    assert!(out.contains("Hello") && out.contains("bold") && out.contains("italic"));
}

#[test]
fn md_deeply_nested_divs_do_not_overflow() {
    let depth = 80;
    let mut html = String::from("<html><body><main>");
    for _ in 0..depth {
        html.push_str("<div>");
    }
    html.push_str("DeepLeaf");
    for _ in 0..depth {
        html.push_str("</div>");
    }
    html.push_str("</main></body></html>");
    let out = extract_md(&html);
    assert!(out.contains("DeepLeaf"));
}

#[test]
fn md_relative_link_resolved_and_no_links_flag() {
    let html =
        r#"<html><body><main><p>Read <a href="/docs/guide">Guide</a></p></main></body></html>"#;
    let out_links = extract_md(html);
    assert!(
        out_links.contains("[Guide](https://example.com/docs/guide)"),
        "out={out_links:?}"
    );

    let ext = BeastExtractor::new();
    let mut scratch = String::new();
    let mut opts = ExtractOptions::markdown("https://example.com/");
    opts.no_links = true;
    let out_no_links = ext
        .extract_into(html.as_bytes(), &opts, &mut scratch)
        .unwrap()
        .text;
    assert!(out_no_links.contains("Guide"));
    assert!(!out_no_links.contains("https://example.com/docs/guide"));
}

#[test]
fn md_multibyte_link_label_preserved() {
    let html = r#"<html><body><main><a href="/jp">日本語 🦀</a></main></body></html>"#;
    let out = extract_md(html);
    assert!(out.contains("日本語 🦀"), "out={out:?}");
    assert!(out.contains("https://example.com/jp"), "out={out:?}");
}

#[test]
fn md_drops_hidden_and_aria_hidden_and_inert() {
    let html = r#"<html><body><main>
        <p hidden>HiddenAttr</p>
        <p inert>InertAttr</p>
        <p aria-hidden="true">AriaHidden</p>
        <p aria-hidden="false">AriaVisible</p>
    </main></body></html>"#;
    let out = extract_md(html);
    assert!(!out.contains("HiddenAttr"));
    assert!(!out.contains("InertAttr"));
    assert!(!out.contains("AriaHidden"));
    assert!(out.contains("AriaVisible"));
}

#[test]
fn md_preserves_code_fence_and_lang() {
    let html = r#"<html><body><main><pre><code class="language-rust">fn main() {}</code></pre></main></body></html>"#;
    let out = extract_md(html);
    assert!(out.contains("```rust"), "out={out:?}");
    assert!(out.contains("fn main() {}"), "out={out:?}");
}

// ---------------------------------------------------------------------------
// 2. tables: multi-row thead, colspan, rowspan, CSV formula neutralization
// ---------------------------------------------------------------------------

macro_rules! csv_neutralize_tests {
    ($($name:ident => ($val:expr, $expected_line2:expr)),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let tbl = make_single_cell_table("Col", $val);
                let csv = table_to_csv(&tbl);
                let lines: Vec<&str> = csv.lines().collect();
                assert_eq!(lines[0], "Col");
                assert_eq!(lines[1], $expected_line2, "val={:?} csv={:?}", $val, csv);
            }
        )+
    };
}

csv_neutralize_tests! {
    csv_eq_formula => ("=SUM(A1:A2)", "'=SUM(A1:A2)"),
    csv_plus_formula => ("+1+2", "'+1+2"),
    csv_minus_formula => ("-100", "'-100"),
    csv_at_formula => ("@cmd", "'@cmd"),
    csv_tab_prefix => ("\tfoo", "'\tfoo"),
    csv_cr_prefix => ("\rfoo", "\"'\rfoo\""),
    csv_leading_space_eq => ("  =1+1", "'  =1+1"),
    csv_leading_space_plus => (" +cmd", "' +cmd"),
    csv_leading_space_minus => ("   -5", "'   -5"),
    csv_leading_space_at => (" @SUM(1)", "' @SUM(1)"),
    csv_leading_tab_eq => ("\t =1+1", "'\t =1+1"),
    csv_safe_plain => ("hello", "hello"),
    csv_safe_number => ("42.5", "42.5"),
    csv_quotes_comma => ("a,b", "\"a,b\""),
    csv_quotes_double_quote => ("a\"b", "\"a\"\"b\""),
    csv_formula_with_comma => ("=CMD('a',1)", "\"'=CMD('a',1)\""),
}

#[test]
fn table_multirow_thead_with_rowspan_and_colspan() {
    let html = r#"<table>
        <thead>
          <tr><th rowspan="2">Region</th><th colspan="2">Revenue</th></tr>
          <tr><th>Q1</th><th>Q2</th></tr>
        </thead>
        <tbody>
          <tr><td>NA</td><td>10</td><td>20</td></tr>
          <tr><td>EU</td><td>30</td><td>40</td></tr>
        </tbody>
    </table>"#;
    let tables = extract_tables(html, None);
    assert_eq!(tables.len(), 1);
    assert_eq!(
        tables[0].headers,
        vec!["Region", "Revenue Q1", "Revenue Q2"]
    );
    assert_eq!(tables[0].rows.len(), 2);
    assert_eq!(
        tables[0].rows[0].get("Revenue Q2").map(String::as_str),
        Some("20")
    );
}

#[test]
fn table_bare_th_rows_without_thead() {
    let html = r#"<table>
        <tr><th rowspan="2">Name</th><th colspan="2">Score</th></tr>
        <tr><th>Min</th><th>Max</th></tr>
        <tr><td>Alpha</td><td>1</td><td>9</td></tr>
    </table>"#;
    let tables = extract_tables(html, None);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].headers, vec!["Name", "Score Min", "Score Max"]);
    assert_eq!(
        tables[0].rows[0].get("Score Max").map(String::as_str),
        Some("9")
    );
}

#[test]
fn table_tbody_rowspan_expands_downward() {
    let html = r#"<table>
        <thead><tr><th>Group</th><th>Item</th></tr></thead>
        <tbody>
          <tr><td rowspan="3">Fruit</td><td>Apple</td></tr>
          <tr><td>Pear</td></tr>
          <tr><td>Plum</td></tr>
        </tbody>
    </table>"#;
    let tables = extract_tables(html, None);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows.len(), 3);
    assert_eq!(
        tables[0].rows[0].get("Group").map(String::as_str),
        Some("Fruit")
    );
    assert_eq!(
        tables[0].rows[1].get("Group").map(String::as_str),
        Some("Fruit")
    );
    assert_eq!(
        tables[0].rows[2].get("Group").map(String::as_str),
        Some("Fruit")
    );
}

#[test]
fn table_tbody_colspan_fills_slots() {
    let html = r#"<table>
        <thead><tr><th>A</th><th>B</th><th>C</th></tr></thead>
        <tbody>
          <tr><td colspan="2">Merged</td><td>End</td></tr>
        </tbody>
    </table>"#;
    let tables = extract_tables(html, None);
    assert_eq!(tables.len(), 1);
    assert_eq!(
        tables[0].rows[0].get("A").map(String::as_str),
        Some("Merged")
    );
    assert_eq!(tables[0].rows[0].get("B").map(String::as_str), Some(""));
    assert_eq!(tables[0].rows[0].get("C").map(String::as_str), Some("End"));
}

#[test]
fn table_invalid_span_attributes_default_to_one() {
    let html = r#"<table>
        <thead><tr><th colspan="abc">A</th><th rowspan="0">B</th></tr></thead>
        <tbody><tr><td>1</td><td>2</td></tr></tbody>
    </table>"#;
    let tables = extract_tables(html, None);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].headers, vec!["A", "B"]);
}

#[test]
fn table_to_markdown_escapes_pipes_and_newlines() {
    let tbl = ExtractedTable {
        kind: TableSourceKind::HtmlTable,
        headers: vec!["A|B".to_string(), "C".to_string()],
        rows: vec![BTreeMap::from([
            ("A|B".to_string(), "x|y\nz".to_string()),
            ("C".to_string(), "ok".to_string()),
        ])],
        warnings: Vec::new(),
    };
    let md = table_to_markdown(&tbl);
    assert!(md.contains("| A\\|B | C |"), "md={md:?}");
    assert!(md.contains("| x\\|y z | ok |"), "md={md:?}");
}

#[test]
fn table_to_markdown_empty_headers_returns_empty() {
    let tbl = ExtractedTable {
        kind: TableSourceKind::HtmlTable,
        headers: Vec::new(),
        rows: Vec::new(),
        warnings: Vec::new(),
    };
    assert_eq!(table_to_markdown(&tbl), "");
}

// ---------------------------------------------------------------------------
// 3. docs_bin: PDF limits / bomb pre-check & XLSX limits
// ---------------------------------------------------------------------------

#[test]
fn docs_pdf_missing_magic_errors() {
    let err = extract_binary_doc(b"not a pdf", DocKind::Pdf).unwrap_err();
    assert!(err.contains("missing PDF magic"));
}

#[test]
fn docs_pdf_compressed_size_limit_errors() {
    let pdf = build_valid_pdf("Hello");
    let limits = ExtractLimits {
        max_compressed_bytes: 16,
        ..ExtractLimits::default()
    };
    let err = extract_binary_doc_with_limits(&pdf, DocKind::Pdf, limits).unwrap_err();
    assert!(err.contains("compressed input exceeds limit"));
}

#[test]
fn docs_pdf_valid_extracts_and_classifies_text_based() {
    let pdf = build_valid_pdf("Quarterly Revenue Report 2026");
    assert_eq!(classify_pdf(&pdf), PdfClassification::TextBased);
    let doc = extract_binary_doc(&pdf, DocKind::Pdf).unwrap();
    assert!(!doc.is_scanned);
    assert_eq!(doc.pages_or_sheets, 1);
    assert!(doc.text.contains("Quarterly Revenue Report 2026"));
}

#[test]
fn docs_pdf_scanned_image_only_classified_scanned() {
    let pdf = b"%PDF-1.4\n1 0 obj << /Type /Page >> endobj\n2 0 obj << /Subtype /Image /Filter /DCTDecode >> stream\n\xff\xd8\xff\xe0\nendstream\nendobj\n";
    assert_eq!(classify_pdf(pdf), PdfClassification::Scanned);
    let doc = extract_binary_doc(pdf, DocKind::Pdf).unwrap();
    assert!(doc.is_scanned);
}

#[test]
fn docs_pdf_flate_bomb_precheck_safe_with_tight_entry_limit() {
    let payload = vec![b'Z'; 256];
    let mut zlib = vec![0x78, 0x9C, 0x01];
    let len = payload.len() as u16;
    zlib.extend_from_slice(&len.to_le_bytes());
    zlib.extend_from_slice(&(!len).to_le_bytes());
    zlib.extend_from_slice(&payload);
    zlib.extend_from_slice(&[0, 0, 0, 0]);

    let mut pdf = b"%PDF-1.4\n1 0 obj << /Type /Page /Filter /FlateDecode >> stream\n".to_vec();
    pdf.extend_from_slice(&zlib);
    pdf.extend_from_slice(b"\nendstream\nendobj\n");

    let limits = ExtractLimits {
        max_entry_bytes: 32,
        ..ExtractLimits::default()
    };
    let doc = extract_binary_doc_with_limits(&pdf, DocKind::Pdf, limits).unwrap();
    assert_eq!(doc.kind, DocKind::Pdf);
    assert!(doc.text.is_empty());
}

#[test]
fn docs_pdf_max_entries_zero_truncates() {
    let pdf = b"%PDF-1.4\n1 0 obj << /Type /Page >> endobj\n2 0 obj << /Length 20 >> stream\nBT (ShouldSkip) Tj ET\nendstream\nendobj\n";
    let limits = ExtractLimits {
        max_entries: 0,
        ..ExtractLimits::default()
    };
    let doc = extract_binary_doc_with_limits(pdf, DocKind::Pdf, limits).unwrap();
    assert!(doc.truncated);
    assert!(!doc.text.contains("ShouldSkip"));
}

#[test]
fn docs_pdf_max_output_bytes_caps_text() {
    let long = "HelloWorld ".repeat(30);
    let pdf = build_valid_pdf(&long);
    let limits = ExtractLimits {
        max_output_bytes: 64,
        ..ExtractLimits::default()
    };
    let doc = extract_binary_doc_with_limits(&pdf, DocKind::Pdf, limits).unwrap();
    assert!(doc.truncated);
    assert!(doc.text.len() <= 64);
}

#[test]
fn docs_xlsx_extracts_shared_strings_and_numbers() {
    let xlsx = build_stored_zip(&[
        (
            "xl/sharedStrings.xml",
            br#"<sst><si><t>Product</t></si><si><t>Units</t></si></sst>"#,
        ),
        (
            "xl/worksheets/sheet1.xml",
            br#"<worksheet><sheetData><row><c t="s"><v>0</v></c><c t="s"><v>1</v></c></row><row><c><v>99</v></c><c><v>42</v></c></row></sheetData></worksheet>"#,
        ),
    ]);
    let doc = extract_binary_doc(&xlsx, DocKind::Xlsx).unwrap();
    assert_eq!(doc.pages_or_sheets, 1);
    assert!(doc.text.contains("Product\tUnits"));
    assert!(doc.text.contains("99\t42"));
}

#[test]
fn docs_xlsx_max_output_bytes_truncates() {
    let big = "B".repeat(200);
    let ss = format!("<sst><si><t>{big}</t></si></sst>");
    let mut sheet = String::from("<worksheet><sheetData>");
    for _ in 0..40 {
        sheet.push_str(r#"<row><c t="s"><v>0</v></c></row>"#);
    }
    sheet.push_str("</sheetData></worksheet>");
    let xlsx = build_stored_zip(&[
        ("xl/sharedStrings.xml", ss.as_bytes()),
        ("xl/worksheets/sheet1.xml", sheet.as_bytes()),
    ]);
    let limits = ExtractLimits {
        max_output_bytes: 300,
        ..ExtractLimits::default()
    };
    let doc = extract_binary_doc_with_limits(&xlsx, DocKind::Xlsx, limits).unwrap();
    assert!(doc.truncated);
    assert!(doc.text.len() <= 300);
}

#[test]
fn docs_xlsx_max_entries_limit_errors() {
    let xlsx = build_stored_zip(&[
        ("xl/sharedStrings.xml", b"<sst/>"),
        (
            "xl/worksheets/sheet1.xml",
            b"<worksheet><sheetData/></worksheet>",
        ),
    ]);
    let limits = ExtractLimits {
        max_entries: 1,
        ..ExtractLimits::default()
    };
    let err = extract_binary_doc_with_limits(&xlsx, DocKind::Xlsx, limits).unwrap_err();
    assert!(err.contains("entry count exceeds limit"));
}

#[test]
fn docs_xlsx_max_entry_bytes_limit_errors() {
    let big = format!("<sst><si><t>{}</t></si></sst>", "X".repeat(200));
    let xlsx = build_stored_zip(&[
        ("xl/sharedStrings.xml", big.as_bytes()),
        (
            "xl/worksheets/sheet1.xml",
            b"<worksheet><sheetData/></worksheet>",
        ),
    ]);
    let limits = ExtractLimits {
        max_entry_bytes: 32,
        ..ExtractLimits::default()
    };
    let err = extract_binary_doc_with_limits(&xlsx, DocKind::Xlsx, limits).unwrap_err();
    assert!(err.contains("exceeds limit"));
}

#[test]
fn docs_xlsx_missing_worksheets_errors() {
    let xlsx = build_stored_zip(&[("xl/sharedStrings.xml", b"<sst/>")]);
    let err = extract_binary_doc(&xlsx, DocKind::Xlsx).unwrap_err();
    assert!(err.contains("no xl/worksheets/sheet*.xml"));
}

#[test]
fn docs_xlsx_compressed_limit_errors() {
    let xlsx = build_stored_zip(&[(
        "xl/worksheets/sheet1.xml",
        b"<worksheet><sheetData/></worksheet>",
    )]);
    let limits = ExtractLimits {
        max_compressed_bytes: 10,
        ..ExtractLimits::default()
    };
    let err = extract_binary_doc_with_limits(&xlsx, DocKind::Xlsx, limits).unwrap_err();
    assert!(err.contains("compressed input exceeds limit"));
}

#[test]
fn docs_unknown_kind_errors() {
    let err = extract_binary_doc(b"anything", DocKind::Unknown).unwrap_err();
    assert!(err.contains("unsupported"));
}

// ---------------------------------------------------------------------------
// 4. presets: extract_forms & Document::contact_links
// ---------------------------------------------------------------------------

#[test]
fn forms_label_for_and_aria_label_precedence() {
    let html = br#"<html><body>
        <label for="u">Label For U</label>
        <label for="a">Label For A</label>
        <form action="/go" method="post">
            <input id="u" name="u" type="text">
            <input id="a" name="a" type="text" aria-label="Aria Wins">
        </form>
    </body></html>"#;
    let doc = Document::parse(html, "https://acme.test/", Some("utf-8"));
    let forms = extract_preset(&doc, ExtractionPreset::Forms);
    let fields = forms[0]["fields"].as_array().unwrap();
    assert_eq!(fields[0]["label"], "Label For U");
    assert_eq!(fields[1]["label"], "Aria Wins");
}

#[test]
fn forms_enctype_and_autocomplete() {
    let html = br#"<html><body>
        <form action="/up" method="post" enctype="multipart/form-data" autocomplete="off">
            <input name="email" type="email" autocomplete="EMAIL">
        </form>
    </body></html>"#;
    let doc = Document::parse(html, "https://acme.test/", Some("utf-8"));
    let forms = extract_preset(&doc, ExtractionPreset::Forms);
    assert_eq!(forms[0]["enctype"], "multipart/form-data");
    assert_eq!(forms[0]["autocomplete"], "off");
    assert_eq!(forms[0]["fields"][0]["autocomplete"], "email");
}

#[test]
fn forms_constraints_required_min_max_pattern() {
    let html = br#"<html><body>
        <form action="/check" method="post">
            <input name="pw" type="password" required minlength="8" maxlength="64" pattern="[A-Za-z0-9]+">
            <input name="qty" type="number" min="1" max="100">
        </form>
    </body></html>"#;
    let doc = Document::parse(html, "https://acme.test/", Some("utf-8"));
    let forms = extract_preset(&doc, ExtractionPreset::Forms);
    let fields = forms[0]["fields"].as_array().unwrap();
    assert_eq!(fields[0]["required"], true);
    assert_eq!(fields[0]["minlength"], 8);
    assert_eq!(fields[0]["maxlength"], 64);
    assert_eq!(fields[0]["pattern"], "[A-Za-z0-9]+");
    assert_eq!(fields[1]["required"], false);
    assert_eq!(fields[1]["min"], "1");
    assert_eq!(fields[1]["max"], "100");
}

#[test]
fn forms_select_option_items_and_optgroup() {
    let html = br#"<html><body>
        <form action="/sel">
            <select name="plan">
                <optgroup label="Core">
                    <option value="s">Starter</option>
                    <option value="p" label="Pro Plan">Pro</option>
                    <option>FallbackText</option>
                </optgroup>
            </select>
        </form>
    </body></html>"#;
    let doc = Document::parse(html, "https://acme.test/", Some("utf-8"));
    let forms = extract_preset(&doc, ExtractionPreset::Forms);
    let sel = &forms[0]["fields"][0];
    assert_eq!(sel["options"], json!(["Starter", "Pro", "FallbackText"]));
    assert_eq!(
        sel["option_items"],
        json!([
            {"value": "s", "label": "Starter"},
            {"value": "p", "label": "Pro Plan"},
            {"value": "FallbackText", "label": "FallbackText"}
        ])
    );
}

#[test]
fn forms_submit_buttons_and_hidden_exclusion() {
    let html = br#"<html><body>
        <form action="/send" method="post">
            <input type="hidden" name="csrf" value="secret">
            <button>DefaultSubmit</button>
            <button type="submit" name="btn" value="ok">Go</button>
            <button type="button">NotSubmit</button>
            <input type="submit" name="inp" value="Send">
            <input type="image" name="img" alt="SubmitImg">
        </form>
    </body></html>"#;
    let doc = Document::parse(html, "https://acme.test/", Some("utf-8"));
    let forms = extract_preset(&doc, ExtractionPreset::Forms);
    assert!(
        !forms[0]["fields"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["name"] == "csrf")
    );
    let submits = forms[0]["submit_buttons"].as_array().unwrap();
    assert_eq!(submits.len(), 4);
    assert_eq!(submits[0]["text"], "DefaultSubmit");
    assert_eq!(submits[1]["text"], "Go");
    assert_eq!(submits[2]["text"], "Send");
    assert_eq!(submits[3]["text"], "SubmitImg");
}

#[test]
fn contact_links_mailto_tel_area_and_dedup() {
    let html = br#"<html><body>
        <a href="https://acme.test/home">Home</a>
        <a href="mailto:sales@acme.test">Sales</a>
        <a href="mailto:sales@acme.test">Sales Dup</a>
        <a href="MAILTO:press@acme.test">Press</a>
        <a href="tel:+1-555-0100">Phone</a>
        <area href="TEL:+1-555-0199" alt="Call">
        <a href="javascript:alert(1)">Bad</a>
    </body></html>"#;
    let doc = Document::parse(html, "https://acme.test/", Some("utf-8"));
    assert_eq!(doc.link_count(), 1);
    assert_eq!(
        doc.contact_links(),
        vec![
            "mailto:sales@acme.test",
            "MAILTO:press@acme.test",
            "tel:+1-555-0100",
            "TEL:+1-555-0199",
        ]
    );
}

#[test]
fn contact_links_empty_when_none_present() {
    let html = br#"<html><body><a href="https://acme.test/">Web</a></body></html>"#;
    let doc = Document::parse(html, "https://acme.test/", Some("utf-8"));
    assert!(doc.contact_links().is_empty());
    assert_eq!(doc.link_count(), 1);
}

#[test]
fn contact_links_ignores_whitespace_padded_non_contact_schemes() {
    let html = br#"<html><body>
        <a href="  mailto:hi@acme.test  ">Hi</a>
        <a href="ftp://acme.test/file">FTP</a>
    </body></html>"#;
    let doc = Document::parse(html, "https://acme.test/", Some("utf-8"));
    assert_eq!(doc.contact_links(), vec!["mailto:hi@acme.test"]);
}

// ---------------------------------------------------------------------------
// 5. Property-based tests (proptest!)
// ---------------------------------------------------------------------------

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn prop_md_arbitrary_utf8_emoji_style_never_panics(s in "[a-zA-Z0-9🦀日本語é ]{0,24}") {
        let html = format!(r#"<html><body><main><p style="color: {s}">Body</p><p style="display: {s}!important">Other</p></main></body></html>"#);
        let out = extract_md(&html);
        prop_assert!(!out.is_empty() || s.contains("none"));
    }

    #[test]
    fn prop_md_arbitrary_nested_text_preserved(depth in 1usize..12, word in "[a-z]{3,10}") {
        let mut html = String::from("<html><body><main>");
        for _ in 0..depth {
            html.push_str("<div>");
        }
        html.push_str(&word);
        for _ in 0..depth {
            html.push_str("</div>");
        }
        html.push_str("</main></body></html>");
        let out = extract_md(&html);
        prop_assert!(out.contains(&word));
    }

    #[test]
    fn prop_csv_neutralizes_formulas_with_leading_spaces(
        spaces in 0usize..6,
        prefix in prop::sample::select(vec!['=', '+', '-', '@']),
        tail in "[A-Za-z0-9]{1,8}",
    ) {
        let val = format!("{}{prefix}{tail}", " ".repeat(spaces));
        let tbl = make_single_cell_table("H", &val);
        let csv = table_to_csv(&tbl);
        let line2 = csv.lines().nth(1).unwrap();
        prop_assert!(line2.starts_with('\''), "expected leading quote for {val:?}, got {line2:?}");
    }

    #[test]
    fn prop_csv_line_count_matches_rows(rows in prop::collection::vec("[a-z]{1,6}", 0..10)) {
        let tbl = ExtractedTable {
            kind: TableSourceKind::HtmlTable,
            headers: vec!["Col".to_string()],
            rows: rows.iter().map(|v| BTreeMap::from([("Col".to_string(), v.clone())])).collect(),
            warnings: Vec::new(),
        };
        let csv = table_to_csv(&tbl);
        prop_assert_eq!(csv.lines().count(), rows.len() + 1);
    }

    #[test]
    fn prop_docs_pdf_never_panics_on_arbitrary_bytes(bytes in prop::collection::vec(any::<u8>(), 0..128)) {
        let _ = extract_binary_doc(&bytes, DocKind::Pdf);
    }

    #[test]
    fn prop_docs_xlsx_never_panics_on_arbitrary_bytes(bytes in prop::collection::vec(any::<u8>(), 0..128)) {
        let _ = extract_binary_doc(&bytes, DocKind::Xlsx);
    }

    #[test]
    fn prop_docs_compressed_limit_always_enforced(size in 1usize..64) {
        let data = vec![b'A'; size];
        let limits = ExtractLimits {
            max_compressed_bytes: size - 1,
            ..ExtractLimits::default()
        };
        prop_assert!(extract_binary_doc_with_limits(&data, DocKind::Pdf, limits).is_err());
        prop_assert!(extract_binary_doc_with_limits(&data, DocKind::Xlsx, limits).is_err());
    }

    #[test]
    fn prop_contact_links_are_unique_and_valid_scheme(
        user in "[a-z]{2,8}",
        domain in "[a-z]{2,8}\\.test",
        phone in "[0-9]{4,10}",
    ) {
        let html = format!(
            r#"<html><body>
                <a href="mailto:{user}@{domain}">E1</a>
                <a href="mailto:{user}@{domain}">E2</a>
                <a href="tel:{phone}">P1</a>
                <a href="https://{domain}/">W</a>
            </body></html>"#
        );
        let doc = Document::parse(html.as_bytes(), "https://acme.test/", Some("utf-8"));
        let contacts = doc.contact_links();
        prop_assert_eq!(contacts.len(), 2);
        prop_assert_eq!(doc.link_count(), 1);
        for c in contacts {
            prop_assert!(c.starts_with("mailto:") || c.starts_with("tel:"));
        }
    }

    #[test]
    fn prop_forms_option_items_preserve_value_and_label(
        val in "[a-z]{2,6}",
        label in "[A-Za-z]{2,8}",
    ) {
        let html = format!(
            r#"<html><body><form action="/x"><select name="s"><option value="{val}">{label}</option></select></form></body></html>"#
        );
        let doc = Document::parse(html.as_bytes(), "https://acme.test/", Some("utf-8"));
        let forms = extract_preset(&doc, ExtractionPreset::Forms);
        let items = forms[0]["fields"][0]["option_items"].as_array().unwrap();
        prop_assert_eq!(items.len(), 1);
        prop_assert_eq!(items[0]["value"].as_str(), Some(val.as_str()));
        prop_assert_eq!(items[0]["label"].as_str(), Some(label.as_str()));
    }
}
