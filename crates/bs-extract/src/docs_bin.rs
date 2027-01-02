//! Zero-LLM, pure safe Rust binary document text and Markdown extractor.
//!
//! Supports:
//! - PDF (`.pdf`) text-based extraction (`Tj`, `TJ`, `'`, `"`) with `/FlateDecode`
//!   zlib decompression and `TextBased` vs `Scanned` classification.
//! - OOXML containers: `.docx` (`word/document.xml`), `.pptx` (`ppt/slides/slide*.xml`),
//!   `.xlsx` (`xl/sharedStrings.xml` + `xl/worksheets/sheet*.xml`).
//! - OpenDocument containers: `.odt`, `.ods` (`content.xml`).
//! - EPUB containers: `.epub` (`*.xhtml`, `*.html`, `*.htm`).
//! - Generic ZIP archives: `.zip` readable text entries.
//!
//! All decompression and parsing paths enforce strict size and entry-count bounds
//! against zip bombs and malformed inputs.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// Default maximum compressed input size accepted (32 MiB).
pub const DEFAULT_MAX_COMPRESSED_BYTES: usize = 32 * 1024 * 1024;
/// Default maximum number of ZIP entries inspected.
pub const DEFAULT_MAX_ZIP_ENTRIES: usize = 2_048;
/// Default maximum decompressed bytes allowed per ZIP entry or PDF stream (8 MiB).
pub const DEFAULT_MAX_ENTRY_BYTES: usize = 8 * 1024 * 1024;
/// Default maximum total decompressed bytes allowed across an entire document (32 MiB).
pub const DEFAULT_MAX_TOTAL_BYTES: usize = 32 * 1024 * 1024;
/// Default maximum extracted text/markdown output bytes (4 MiB).
pub const DEFAULT_MAX_OUTPUT_BYTES: usize = 4 * 1024 * 1024;

/// Supported binary document formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DocKind {
    Pdf,
    Docx,
    Pptx,
    Xlsx,
    Odt,
    Ods,
    Epub,
    Zip,
    Unknown,
}

impl DocKind {
    /// Returns `true` if this document kind has a built-in extractor.
    #[must_use]
    pub const fn is_supported(self) -> bool {
        !matches!(self, Self::Unknown)
    }
}

/// Classification of a PDF document based on extractable text vs image content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PdfClassification {
    /// PDF contains extractable text operators.
    TextBased,
    /// PDF appears to be scanned/image-only (minimal or no extractable text).
    Scanned,
}

/// Resource bounds enforced during extraction to prevent zip/decompression bombs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtractLimits {
    /// Maximum compressed input bytes.
    pub max_compressed_bytes: usize,
    /// Maximum ZIP central-directory entries inspected.
    pub max_entries: usize,
    /// Maximum decompressed bytes for a single ZIP entry or PDF stream.
    pub max_entry_bytes: usize,
    /// Maximum total decompressed bytes across all entries/streams.
    pub max_total_bytes: usize,
    /// Maximum output text bytes retained.
    pub max_output_bytes: usize,
}

impl Default for ExtractLimits {
    fn default() -> Self {
        Self {
            max_compressed_bytes: DEFAULT_MAX_COMPRESSED_BYTES,
            max_entries: DEFAULT_MAX_ZIP_ENTRIES,
            max_entry_bytes: DEFAULT_MAX_ENTRY_BYTES,
            max_total_bytes: DEFAULT_MAX_TOTAL_BYTES,
            max_output_bytes: DEFAULT_MAX_OUTPUT_BYTES,
        }
    }
}

/// Result of extracting text and Markdown from a binary document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedDoc {
    /// Detected or requested document format.
    pub kind: DocKind,
    /// Plain extracted text.
    pub text: String,
    /// Lightly structured Markdown representation.
    pub markdown: String,
    /// Number of pages, slides, sheets, or archive entries extracted.
    pub pages_or_sheets: usize,
    /// `true` if a PDF appears to be scanned/image-only.
    pub is_scanned: bool,
    /// `true` if output or decompression hit a configured limit.
    pub truncated: bool,
}

/// Detect the [`DocKind`] from magic bytes and file extension.
#[must_use]
pub fn detect_doc_kind(path: &Path, bytes: &[u8]) -> DocKind {
    if is_pdf_magic(bytes) {
        return DocKind::Pdf;
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);

    if is_zip_magic(bytes) {
        if let Some(kind) = ext.as_deref().and_then(kind_from_zip_ext) {
            return kind;
        }
        if let Some(kind) = sniff_zip_kind(bytes) {
            return kind;
        }
        return DocKind::Zip;
    }

    match ext.as_deref() {
        Some("pdf") if bytes.windows(5).any(|w| w == b"%PDF-") => DocKind::Pdf,
        _ => DocKind::Unknown,
    }
}

/// Classify a PDF as [`PdfClassification::TextBased`] or [`PdfClassification::Scanned`].
#[must_use]
pub fn classify_pdf(bytes: &[u8]) -> PdfClassification {
    match extract_pdf(bytes, ExtractLimits::default()) {
        Ok(doc) if !doc.is_scanned => PdfClassification::TextBased,
        _ => PdfClassification::Scanned,
    }
}

/// Map an OCR-needed page count signal onto [`PdfClassification`].
///
/// Any document reporting one or more pages requiring OCR is classified as
/// [`PdfClassification::Scanned`]. Never triggers hosted OCR uploads.
#[must_use]
pub const fn classify_from_needs_ocr(pages_len: usize, page_count: usize) -> PdfClassification {
    if page_count > 0 || pages_len > 0 {
        PdfClassification::Scanned
    } else {
        PdfClassification::TextBased
    }
}

/// Extract text and Markdown from a binary document using default bomb limits.
pub fn extract_binary_doc(bytes: &[u8], kind: DocKind) -> Result<ExtractedDoc, String> {
    extract_binary_doc_with_limits(bytes, kind, ExtractLimits::default())
}

/// Extract text and Markdown from a binary document with explicit resource limits.
pub fn extract_binary_doc_with_limits(
    bytes: &[u8],
    kind: DocKind,
    limits: ExtractLimits,
) -> Result<ExtractedDoc, String> {
    if bytes.len() > limits.max_compressed_bytes {
        return Err(format!(
            "compressed input exceeds limit ({} > {} bytes)",
            bytes.len(),
            limits.max_compressed_bytes
        ));
    }

    match kind {
        DocKind::Pdf => extract_pdf(bytes, limits),
        DocKind::Docx => extract_docx(bytes, limits),
        DocKind::Pptx => extract_pptx(bytes, limits),
        DocKind::Xlsx => extract_xlsx(bytes, limits),
        DocKind::Odt => extract_odf(bytes, DocKind::Odt, limits),
        DocKind::Ods => extract_odf(bytes, DocKind::Ods, limits),
        DocKind::Epub => extract_epub(bytes, limits),
        DocKind::Zip => extract_zip_text(bytes, limits),
        DocKind::Unknown => Err("unsupported binary document format".to_string()),
    }
}

fn is_pdf_magic(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(1024)];
    head.windows(5).any(|w| w == b"%PDF-")
}

fn is_zip_magic(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04")
        || bytes.starts_with(b"PK\x05\x06")
        || bytes.starts_with(b"PK\x07\x08")
}

fn kind_from_zip_ext(ext: &str) -> Option<DocKind> {
    match ext {
        "docx" => Some(DocKind::Docx),
        "pptx" => Some(DocKind::Pptx),
        "xlsx" => Some(DocKind::Xlsx),
        "odt" => Some(DocKind::Odt),
        "ods" => Some(DocKind::Ods),
        "epub" => Some(DocKind::Epub),
        "zip" => Some(DocKind::Zip),
        _ => None,
    }
}

fn sniff_zip_kind(bytes: &[u8]) -> Option<DocKind> {
    let entries = parse_zip_directory(bytes, 512).ok()?;
    let mut has_content_xml = false;
    let mut has_mimetype = None;

    for e in &entries {
        if e.name == "word/document.xml" {
            return Some(DocKind::Docx);
        }
        if e.name.starts_with("ppt/slides/") {
            return Some(DocKind::Pptx);
        }
        if e.name == "xl/workbook.xml" || e.name.starts_with("xl/worksheets/") {
            return Some(DocKind::Xlsx);
        }
        if e.name == "META-INF/container.xml" {
            return Some(DocKind::Epub);
        }
        if e.name == "content.xml" {
            has_content_xml = true;
        }
        if e.name == "mimetype" {
            has_mimetype = Some(e);
        }
    }

    if let Some(mt) = has_mimetype
        && let Ok(data) = read_zip_entry(bytes, mt, 256)
    {
        let s = String::from_utf8_lossy(&data);
        if s.contains("opendocument.text") {
            return Some(DocKind::Odt);
        }
        if s.contains("opendocument.spreadsheet") {
            return Some(DocKind::Ods);
        }
        if s.contains("epub+zip") {
            return Some(DocKind::Epub);
        }
    }

    if has_content_xml {
        return Some(DocKind::Odt);
    }

    None
}

// ---------------------------------------------------------------------------
// PDF extraction & classification (`pdf_oxide` primary + pure-Rust fallback)
// ---------------------------------------------------------------------------

#[optimize(speed)]
fn extract_pdf(bytes: &[u8], limits: ExtractLimits) -> Result<ExtractedDoc, String> {
    if !is_pdf_magic(bytes) {
        return Err("missing PDF magic header".to_string());
    }

    let has_images = contains_subslice(bytes, b"/Subtype /Image")
        || contains_subslice(bytes, b"/Subtype/Image")
        || contains_subslice(bytes, b"/DCTDecode")
        || contains_subslice(bytes, b"/JPXDecode")
        || contains_subslice(bytes, b"/CCITTFaxDecode");

    // Primary path: real pure-Rust `pdf_oxide` extraction (`icc-qcms`, no C FFI).
    // Pre-check stream counts and `/FlateDecode` sizes against `ExtractLimits`
    // before allocating `bytes.to_vec()` or invoking `pdf_oxide`'s internal inflater.
    if pdf_streams_within_limits(bytes, limits)
        && let Ok(pdf_doc) = pdf_oxide::PdfDocument::from_bytes(bytes.to_vec())
    {
        if pdf_doc.is_encrypted() {
            let pages = pdf_doc.page_count().unwrap_or(1).max(1);
            return Ok(ExtractedDoc {
                kind: DocKind::Pdf,
                text: String::new(),
                markdown: String::new(),
                pages_or_sheets: pages,
                is_scanned: true,
                truncated: false,
            });
        }
        if let Ok(pages) = pdf_doc.page_count()
            && pages > 0
        {
            let opts = pdf_oxide::converters::ConversionOptions::default();
            let mut truncated = false;
            let mut raw_text = String::new();
            let mut raw_md = String::new();
            let mut pages_with_text = 0usize;

            for page_idx in 0..pages.min(limits.max_entries) {
                match pdf_doc.extract_text(page_idx) {
                    Ok(page_text) => {
                        if page_text.chars().any(|c| c.is_alphanumeric()) {
                            pages_with_text += 1;
                        }
                        if !page_text.trim().is_empty() {
                            append_limited(
                                &mut raw_text,
                                page_text.trim(),
                                limits.max_output_bytes,
                                &mut truncated,
                            );
                            if !truncated {
                                raw_text.push('\n');
                            }
                        }
                    }
                    Err(_) => continue,
                }
                if truncated {
                    break;
                }
            }
            if pages > limits.max_entries {
                truncated = true;
            }

            if !truncated
                && let Ok(md_all) = pdf_doc.to_markdown_all(&opts)
                && !md_all.trim().is_empty()
            {
                let mut md_trunc = false;
                append_limited(
                    &mut raw_md,
                    md_all.trim(),
                    limits.max_output_bytes,
                    &mut md_trunc,
                );
                truncated |= md_trunc;
            }

            let cleaned = normalize_whitespace(&raw_text);
            let alnum_count = cleaned.chars().filter(|c| c.is_alphanumeric()).count();
            if alnum_count > 0 || !has_images {
                // Honor scanned-vs-text signal: image-heavy PDFs with minimal text
                // or zero pages containing alphanumeric operators are `Scanned`.
                let is_scanned = pages_with_text == 0
                    || alnum_count == 0
                    || (has_images && alnum_count < pages.saturating_mul(20));
                let markdown = if raw_md.is_empty() {
                    cleaned.clone()
                } else {
                    raw_md
                };
                if alnum_count > 0 || has_images {
                    return Ok(ExtractedDoc {
                        kind: DocKind::Pdf,
                        text: cleaned,
                        markdown,
                        pages_or_sheets: pages,
                        is_scanned,
                        truncated,
                    });
                }
            }
        }
    }

    // Safe fallback for malformed, xref-less, or minimal synthetic PDFs.
    extract_pdf_stream_fallback(bytes, limits, has_images)
}

#[optimize(speed)]
fn pdf_streams_within_limits(bytes: &[u8], limits: ExtractLimits) -> bool {
    let mut total_decompressed = 0usize;
    let mut streams_seen = 0usize;
    let mut pos = 0usize;

    while let Some(rel) = find_subslice(&bytes[pos..], b"stream") {
        let kw_pos = pos + rel;
        let dict_start = kw_pos.saturating_sub(512);
        let dict_slice = &bytes[dict_start..kw_pos];

        let prev_ok = kw_pos == 0 || is_pdf_delim_or_ws(bytes[kw_pos - 1]);
        let after_kw = kw_pos + 6;
        let data_start = if after_kw + 1 < bytes.len()
            && bytes[after_kw] == b'\r'
            && bytes[after_kw + 1] == b'\n'
        {
            after_kw + 2
        } else if after_kw < bytes.len() && (bytes[after_kw] == b'\n' || bytes[after_kw] == b'\r') {
            after_kw + 1
        } else {
            pos = after_kw;
            continue;
        };

        if !prev_ok {
            pos = after_kw;
            continue;
        }

        let Some(end_rel) = find_subslice(&bytes[data_start..], b"endstream") else {
            break;
        };
        let mut data_end = data_start + end_rel;
        while data_end > data_start && matches!(bytes[data_end - 1], b'\n' | b'\r') {
            data_end -= 1;
        }
        let raw_stream = &bytes[data_start..data_end];
        pos = data_start + end_rel + 9;
        streams_seen += 1;
        if streams_seen > limits.max_entries {
            return false;
        }

        let is_image_stream = contains_subslice(dict_slice, b"/DCTDecode")
            || contains_subslice(dict_slice, b"/JPXDecode")
            || contains_subslice(dict_slice, b"/CCITTFaxDecode")
            || contains_subslice(dict_slice, b"/Subtype /Image")
            || contains_subslice(dict_slice, b"/Subtype/Image");
        if is_image_stream {
            continue;
        }

        let remaining_total = limits.max_total_bytes.saturating_sub(total_decompressed);
        if remaining_total == 0 {
            return false;
        }
        let stream_cap = limits.max_entry_bytes.min(remaining_total);

        if contains_subslice(dict_slice, b"/FlateDecode") {
            match zlib_decompress(raw_stream, stream_cap) {
                Ok(buf) => total_decompressed = total_decompressed.saturating_add(buf.len()),
                Err(err) if err.contains("exceeds limit") => return false,
                Err(_) => match deflate_decompress(raw_stream, stream_cap) {
                    Ok(buf) => total_decompressed = total_decompressed.saturating_add(buf.len()),
                    Err(err) if err.contains("exceeds limit") => return false,
                    Err(_) => {}
                },
            }
        } else {
            if raw_stream.len() > stream_cap {
                return false;
            }
            total_decompressed = total_decompressed.saturating_add(raw_stream.len());
        }
    }

    true
}

#[optimize(speed)]
fn extract_pdf_stream_fallback(
    bytes: &[u8],
    limits: ExtractLimits,
    has_images: bool,
) -> Result<ExtractedDoc, String> {
    let pages = count_pdf_pages(bytes).max(1);

    let mut total_decompressed = 0usize;
    let mut streams_seen = 0usize;
    let mut text = String::new();
    let mut truncated = false;
    let mut pos = 0usize;

    while let Some(rel) = find_subslice(&bytes[pos..], b"stream") {
        if streams_seen >= limits.max_entries {
            truncated = true;
            break;
        }
        let kw_pos = pos + rel;
        let dict_start = kw_pos.saturating_sub(512);
        let dict_slice = &bytes[dict_start..kw_pos];

        // Ensure "stream" is a standalone keyword, not e.g. "endstream".
        let prev_ok = kw_pos == 0 || is_pdf_delim_or_ws(bytes[kw_pos - 1]);
        let after_kw = kw_pos + 6;
        let data_start = if after_kw + 1 < bytes.len()
            && bytes[after_kw] == b'\r'
            && bytes[after_kw + 1] == b'\n'
        {
            after_kw + 2
        } else if after_kw < bytes.len() && (bytes[after_kw] == b'\n' || bytes[after_kw] == b'\r') {
            after_kw + 1
        } else {
            pos = after_kw;
            continue;
        };

        if !prev_ok {
            pos = after_kw;
            continue;
        }

        let Some(end_rel) = find_subslice(&bytes[data_start..], b"endstream") else {
            break;
        };
        let mut data_end = data_start + end_rel;
        while data_end > data_start && matches!(bytes[data_end - 1], b'\n' | b'\r') {
            data_end -= 1;
        }
        let raw_stream = &bytes[data_start..data_end];
        pos = data_start + end_rel + 9;
        streams_seen += 1;

        let is_flate = contains_subslice(dict_slice, b"/FlateDecode");
        let is_image_stream = contains_subslice(dict_slice, b"/DCTDecode")
            || contains_subslice(dict_slice, b"/JPXDecode")
            || contains_subslice(dict_slice, b"/CCITTFaxDecode")
            || contains_subslice(dict_slice, b"/Subtype /Image")
            || contains_subslice(dict_slice, b"/Subtype/Image");
        if is_image_stream {
            continue;
        }

        let remaining_total = limits.max_total_bytes.saturating_sub(total_decompressed);
        if remaining_total == 0 {
            truncated = true;
            break;
        }
        let stream_cap = limits.max_entry_bytes.min(remaining_total);

        let decoded: Vec<u8> = if is_flate {
            match zlib_decompress(raw_stream, stream_cap) {
                Ok(buf) => buf,
                Err(_) => match deflate_decompress(raw_stream, stream_cap) {
                    Ok(buf) => buf,
                    Err(_) => continue,
                },
            }
        } else {
            if raw_stream.len() > stream_cap {
                truncated = true;
                raw_stream[..stream_cap].to_vec()
            } else {
                raw_stream.to_vec()
            }
        };

        total_decompressed = total_decompressed.saturating_add(decoded.len());
        let chunk = extract_pdf_text_operators(&decoded);
        if !chunk.trim().is_empty() {
            append_limited(&mut text, &chunk, limits.max_output_bytes, &mut truncated);
            if !text.ends_with('\n') && !truncated {
                text.push('\n');
            }
            if truncated {
                break;
            }
        }
    }

    let cleaned = normalize_whitespace(&text);
    let alnum_count = cleaned.chars().filter(|c| c.is_alphanumeric()).count();
    let is_scanned = alnum_count == 0 || (has_images && alnum_count < pages.saturating_mul(20));

    let markdown = if cleaned.is_empty() {
        String::new()
    } else {
        cleaned.clone()
    };

    Ok(ExtractedDoc {
        kind: DocKind::Pdf,
        text: cleaned,
        markdown,
        pages_or_sheets: pages,
        is_scanned,
        truncated,
    })
}

fn count_pdf_pages(bytes: &[u8]) -> usize {
    let mut count = 0usize;
    let mut pos = 0usize;
    while let Some(rel) = find_subslice(&bytes[pos..], b"/Type") {
        let mut idx = pos + rel + 5;
        while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        if bytes[idx..].starts_with(b"/Page") {
            let after = idx + 5;
            if after >= bytes.len() || bytes[after] != b's' {
                count += 1;
            }
        }
        pos = idx;
    }
    count
}

fn extract_pdf_text_operators(stream: &[u8]) -> String {
    let mut out = String::new();
    let mut in_text_block = false;
    let mut i = 0usize;
    let mut pending_strings: Vec<String> = Vec::new();
    let mut in_array = false;

    while i < stream.len() {
        let b = stream[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'%' {
            while i < stream.len() && stream[i] != b'\n' && stream[i] != b'\r' {
                i += 1;
            }
            continue;
        }

        if b == b'(' {
            let (s, next) = read_pdf_literal_string(stream, i + 1);
            pending_strings.push(s);
            i = next;
            continue;
        }

        if b == b'<' && i + 1 < stream.len() && stream[i + 1] != b'<' {
            let (s, next) = read_pdf_hex_string(stream, i + 1);
            pending_strings.push(s);
            i = next;
            continue;
        }

        if b == b'[' {
            in_array = true;
            pending_strings.clear();
            i += 1;
            continue;
        }

        if b == b']' {
            in_array = false;
            i += 1;
            continue;
        }

        // Read token.
        if b.is_ascii_alphabetic() || b == b'\'' || b == b'"' {
            let start = i;
            i += 1;
            while i < stream.len()
                && !stream[i].is_ascii_whitespace()
                && !is_pdf_delim_or_ws(stream[i])
            {
                i += 1;
            }
            let tok = &stream[start..i];
            match tok {
                b"BT" => {
                    in_text_block = true;
                    pending_strings.clear();
                }
                b"ET" => {
                    if in_text_block && !out.ends_with('\n') && !out.is_empty() {
                        out.push('\n');
                    }
                    in_text_block = false;
                    pending_strings.clear();
                }
                b"Tj" | b"'" | b"\"" if in_text_block => {
                    if let Some(last) = pending_strings.pop()
                        && !last.is_empty()
                    {
                        out.push_str(&last);
                        out.push(' ');
                    }
                    if matches!(tok, b"'" | b"\"") {
                        out.push('\n');
                    }
                    pending_strings.clear();
                }
                b"TJ" if in_text_block => {
                    for s in pending_strings.drain(..) {
                        out.push_str(&s);
                    }
                    out.push(' ');
                }
                b"Td" | b"TD" | b"T*" if in_text_block => {
                    if !out.ends_with('\n') && !out.is_empty() {
                        out.push('\n');
                    }
                    pending_strings.clear();
                }
                _ => {
                    if !in_array {
                        pending_strings.clear();
                    }
                }
            }
            continue;
        }

        i += 1;
    }

    out
}

fn read_pdf_literal_string(stream: &[u8], start: usize) -> (String, usize) {
    let mut out = String::new();
    let mut depth = 1usize;
    let mut i = start;

    while i < stream.len() && depth > 0 {
        let b = stream[i];
        if b == b'\\' && i + 1 < stream.len() {
            i += 1;
            match stream[i] {
                b'n' => out.push('\n'),
                b'r' => out.push('\r'),
                b't' => out.push('\t'),
                b'b' => out.push('\x08'),
                b'f' => out.push('\x0c'),
                b'(' => out.push('('),
                b')' => out.push(')'),
                b'\\' => out.push('\\'),
                b'\r' => {
                    if i + 1 < stream.len() && stream[i + 1] == b'\n' {
                        i += 1;
                    }
                }
                b'\n' => {}
                c if (b'0'..=b'7').contains(&c) => {
                    let mut val = (c - b'0') as u32;
                    let mut digits = 1;
                    while digits < 3
                        && i + 1 < stream.len()
                        && (b'0'..=b'7').contains(&stream[i + 1])
                    {
                        i += 1;
                        val = val * 8 + (stream[i] - b'0') as u32;
                        digits += 1;
                    }
                    if let Some(ch) = char::from_u32(val & 0xFF) {
                        out.push(ch);
                    }
                }
                other => out.push(other as char),
            }
            i += 1;
            continue;
        }

        if b == b'(' {
            depth += 1;
            out.push('(');
        } else if b == b')' {
            depth -= 1;
            if depth > 0 {
                out.push(')');
            }
        } else if (0x20..=0x7E).contains(&b) || b >= 0x80 || matches!(b, b'\t' | b'\n' | b'\r') {
            out.push(b as char);
        }
        i += 1;
    }

    (out, i)
}

fn read_pdf_hex_string(stream: &[u8], start: usize) -> (String, usize) {
    let mut hex = Vec::new();
    let mut i = start;
    while i < stream.len() && stream[i] != b'>' {
        if let Some(val) = hex_digit(stream[i]) {
            hex.push(val);
        }
        i += 1;
    }
    if i < stream.len() && stream[i] == b'>' {
        i += 1;
    }
    if hex.len() % 2 == 1 {
        hex.push(0);
    }

    let mut raw = Vec::with_capacity(hex.len() / 2);
    for pair in hex.as_chunks::<2>().0 {
        raw.push((pair[0] << 4) | pair[1]);
    }

    // Handle UTF-16BE BOM inside PDF hex strings.
    let s = if raw.starts_with(&[0xFE, 0xFF]) {
        let u16s: Vec<u16> = raw[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&u16s)
    } else {
        raw.into_iter()
            .filter(|&b| b >= 0x20 || matches!(b, b'\t' | b'\n' | b'\r'))
            .map(|b| b as char)
            .collect()
    };

    (s, i)
}

fn hex_digit(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn is_pdf_delim_or_ws(b: u8) -> bool {
    b.is_ascii_whitespace()
        || matches!(
            b,
            b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%'
        )
}

// ---------------------------------------------------------------------------
// ZIP-based document extractors (DOCX, PPTX, XLSX, ODT, ODS, EPUB, ZIP)
// ---------------------------------------------------------------------------

fn extract_docx(bytes: &[u8], limits: ExtractLimits) -> Result<ExtractedDoc, String> {
    let entries = parse_zip_directory(bytes, limits.max_entries)?;
    let doc_entry = entries
        .iter()
        .find(|e| e.name == "word/document.xml")
        .ok_or_else(|| "missing word/document.xml in DOCX".to_string())?;

    let xml = read_zip_entry(bytes, doc_entry, limits.max_entry_bytes)?;
    let raw_text = extract_xml_text(&xml);
    let mut text = String::new();
    let mut truncated = false;
    append_limited(
        &mut text,
        &normalize_whitespace(&raw_text),
        limits.max_output_bytes,
        &mut truncated,
    );

    Ok(ExtractedDoc {
        kind: DocKind::Docx,
        markdown: text.clone(),
        text,
        pages_or_sheets: 1,
        is_scanned: false,
        truncated,
    })
}

fn extract_pptx(bytes: &[u8], limits: ExtractLimits) -> Result<ExtractedDoc, String> {
    let entries = parse_zip_directory(bytes, limits.max_entries)?;
    let mut slides: Vec<(usize, &ZipEntry)> = entries
        .iter()
        .filter_map(|e| {
            let rest = e.name.strip_prefix("ppt/slides/slide")?;
            let num_str = rest.strip_suffix(".xml")?;
            let num = num_str.parse::<usize>().ok()?;
            Some((num, e))
        })
        .collect();
    slides.sort_by_key(|(n, _)| *n);

    if slides.is_empty() {
        return Err("no ppt/slides/slide*.xml entries found in PPTX".to_string());
    }

    let mut total_bytes = 0usize;
    let mut text = String::new();
    let mut markdown = String::new();
    let mut truncated = false;
    let slide_count = slides.len();

    for (num, entry) in slides {
        let cap = limits
            .max_entry_bytes
            .min(limits.max_total_bytes.saturating_sub(total_bytes));
        if cap == 0 {
            truncated = true;
            break;
        }
        let xml = read_zip_entry(bytes, entry, cap)?;
        total_bytes = total_bytes.saturating_add(xml.len());
        let slide_text = normalize_whitespace(&extract_xml_text(&xml));
        if !slide_text.is_empty() {
            let heading = format!("## Slide {num}\n");
            append_limited(
                &mut markdown,
                &heading,
                limits.max_output_bytes,
                &mut truncated,
            );
            append_limited(
                &mut markdown,
                &slide_text,
                limits.max_output_bytes,
                &mut truncated,
            );
            append_limited(
                &mut markdown,
                "\n\n",
                limits.max_output_bytes,
                &mut truncated,
            );

            append_limited(
                &mut text,
                &slide_text,
                limits.max_output_bytes,
                &mut truncated,
            );
            append_limited(&mut text, "\n", limits.max_output_bytes, &mut truncated);
            if truncated {
                break;
            }
        }
    }

    Ok(ExtractedDoc {
        kind: DocKind::Pptx,
        text: text.trim().to_string(),
        markdown: markdown.trim().to_string(),
        pages_or_sheets: slide_count,
        is_scanned: false,
        truncated,
    })
}

fn extract_xlsx(bytes: &[u8], limits: ExtractLimits) -> Result<ExtractedDoc, String> {
    let entries = parse_zip_directory(bytes, limits.max_entries)?;
    let mut total_bytes = 0usize;
    let mut shared_strings = Vec::new();

    if let Some(ss_entry) = entries.iter().find(|e| e.name == "xl/sharedStrings.xml") {
        let cap = limits
            .max_entry_bytes
            .min(limits.max_total_bytes.saturating_sub(total_bytes));
        let xml = read_zip_entry(bytes, ss_entry, cap)?;
        total_bytes = total_bytes.saturating_add(xml.len());
        shared_strings = parse_xlsx_shared_strings(&xml);
    }

    let mut sheets: Vec<(usize, &ZipEntry)> = entries
        .iter()
        .filter_map(|e| {
            let rest = e.name.strip_prefix("xl/worksheets/sheet")?;
            let num_str = rest.strip_suffix(".xml")?;
            let num = num_str.parse::<usize>().ok()?;
            Some((num, e))
        })
        .collect();
    sheets.sort_by_key(|(n, _)| *n);

    if sheets.is_empty() {
        return Err("no xl/worksheets/sheet*.xml entries found in XLSX".to_string());
    }

    let sheet_count = sheets.len();
    let mut text = String::new();
    let mut markdown = String::new();
    let mut truncated = false;

    for (num, entry) in sheets {
        let cap = limits
            .max_entry_bytes
            .min(limits.max_total_bytes.saturating_sub(total_bytes));
        if cap == 0 {
            truncated = true;
            break;
        }
        let xml = read_zip_entry(bytes, entry, cap)?;
        total_bytes = total_bytes.saturating_add(xml.len());
        let remaining_output = limits
            .max_output_bytes
            .saturating_sub(text.len().max(markdown.len()));
        if remaining_output == 0 {
            truncated = true;
            break;
        }
        let rows = parse_xlsx_sheet_rows(&xml, &shared_strings, remaining_output, &mut truncated);
        if !rows.is_empty() {
            let heading = format!("## Sheet {num}\n");
            append_limited(
                &mut markdown,
                &heading,
                limits.max_output_bytes,
                &mut truncated,
            );
            for row in rows {
                let line = row.join("\t");
                append_limited(&mut text, &line, limits.max_output_bytes, &mut truncated);
                append_limited(&mut text, "\n", limits.max_output_bytes, &mut truncated);
                append_limited(
                    &mut markdown,
                    &line,
                    limits.max_output_bytes,
                    &mut truncated,
                );
                append_limited(&mut markdown, "\n", limits.max_output_bytes, &mut truncated);
                if truncated {
                    break;
                }
            }
            append_limited(&mut markdown, "\n", limits.max_output_bytes, &mut truncated);
        }
        if truncated {
            break;
        }
    }

    Ok(ExtractedDoc {
        kind: DocKind::Xlsx,
        text: text.trim().to_string(),
        markdown: markdown.trim().to_string(),
        pages_or_sheets: sheet_count,
        is_scanned: false,
        truncated,
    })
}

fn parse_xlsx_shared_strings(xml: &[u8]) -> Vec<String> {
    let s = String::from_utf8_lossy(xml);
    let mut strings = Vec::new();
    let mut pos = 0usize;
    while let Some(rel) = s[pos..].find("<si") {
        let start = pos + rel;
        let Some(open_end) = s[start..].find('>') else {
            break;
        };
        let inner_start = start + open_end + 1;
        let Some(close_rel) = s[inner_start..].find("</si>") else {
            break;
        };
        let inner = &s[inner_start..inner_start + close_rel];
        strings.push(extract_xml_text(inner.as_bytes()).trim().to_string());
        pos = inner_start + close_rel + 5;
    }
    strings
}

fn parse_xlsx_sheet_rows(
    xml: &[u8],
    shared_strings: &[String],
    max_output_bytes: usize,
    truncated: &mut bool,
) -> Vec<Vec<String>> {
    let s = String::from_utf8_lossy(xml);
    let mut rows = Vec::new();
    let mut pos = 0usize;
    let mut used_bytes = 0usize;

    while let Some(row_rel) = s[pos..].find("<row") {
        if used_bytes >= max_output_bytes {
            *truncated = true;
            break;
        }
        let row_start = pos + row_rel;
        let Some(row_open_end) = s[row_start..].find('>') else {
            break;
        };
        let inner_start = row_start + row_open_end + 1;
        let Some(row_close_rel) = s[inner_start..].find("</row>") else {
            break;
        };
        let row_xml = &s[inner_start..inner_start + row_close_rel];
        let mut cells = Vec::new();

        let mut cpos = 0usize;
        while let Some(c_rel) = row_xml[cpos..].find("<c") {
            if used_bytes >= max_output_bytes {
                *truncated = true;
                break;
            }
            let c_start = cpos + c_rel;
            let after_c = row_xml.as_bytes().get(c_start + 2).copied();
            if !matches!(after_c, Some(b' ' | b'>' | b'/' | b'\t' | b'\r' | b'\n')) {
                cpos = c_start + 2;
                continue;
            }
            let Some(c_open_end) = row_xml[c_start..].find('>') else {
                break;
            };
            let open_tag = &row_xml[c_start..c_start + c_open_end + 1];
            if open_tag.ends_with("/>") {
                cpos = c_start + c_open_end + 1;
                continue;
            }
            let c_inner_start = c_start + c_open_end + 1;
            let Some(c_close_rel) = row_xml[c_inner_start..].find("</c>") else {
                break;
            };
            let c_inner = &row_xml[c_inner_start..c_inner_start + c_close_rel];
            let is_shared = open_tag.contains("t=\"s\"") || open_tag.contains("t='s'");
            let is_inline =
                open_tag.contains("t=\"inlineStr\"") || open_tag.contains("t='inlineStr'");

            let val_cow: std::borrow::Cow<'_, str> = if is_shared {
                if let Some(v) = extract_tag_inner(c_inner, "v") {
                    let trimmed = v.trim();
                    if let Some(shared) = trimmed
                        .parse::<usize>()
                        .ok()
                        .and_then(|idx| shared_strings.get(idx))
                    {
                        std::borrow::Cow::Borrowed(shared.as_str())
                    } else {
                        std::borrow::Cow::Borrowed(trimmed)
                    }
                } else {
                    std::borrow::Cow::Borrowed("")
                }
            } else if is_inline {
                std::borrow::Cow::Owned(extract_xml_text(c_inner.as_bytes()).trim().to_string())
            } else if let Some(v) = extract_tag_inner(c_inner, "v") {
                std::borrow::Cow::Owned(decode_xml_entities(v.trim()))
            } else {
                std::borrow::Cow::Owned(extract_xml_text(c_inner.as_bytes()).trim().to_string())
            };

            if !val_cow.is_empty() {
                let remaining = max_output_bytes.saturating_sub(used_bytes);
                if val_cow.len() <= remaining {
                    used_bytes = used_bytes.saturating_add(val_cow.len() + 1);
                    cells.push(val_cow.into_owned());
                } else {
                    let end = val_cow.floor_char_boundary(remaining);
                    if end > 0 {
                        cells.push(val_cow[..end].to_string());
                    }
                    used_bytes = max_output_bytes;
                    *truncated = true;
                    break;
                }
            }
            cpos = c_inner_start + c_close_rel + 4;
        }

        if !cells.is_empty() {
            rows.push(cells);
            used_bytes = used_bytes.saturating_add(1);
        }
        if *truncated {
            break;
        }
        pos = inner_start + row_close_rel + 6;
    }

    rows
}

fn extract_tag_inner<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let start = xml.find(&open)?;
    let open_end = xml[start..].find('>')?;
    let inner_start = start + open_end + 1;
    let close_rel = xml[inner_start..].find(&close)?;
    Some(&xml[inner_start..inner_start + close_rel])
}

fn extract_odf(bytes: &[u8], kind: DocKind, limits: ExtractLimits) -> Result<ExtractedDoc, String> {
    let entries = parse_zip_directory(bytes, limits.max_entries)?;
    let entry = entries
        .iter()
        .find(|e| e.name == "content.xml")
        .ok_or_else(|| "missing content.xml in ODF archive".to_string())?;

    let xml = read_zip_entry(bytes, entry, limits.max_entry_bytes)?;
    let raw_text = normalize_whitespace(&extract_xml_text(&xml));
    let mut text = String::new();
    let mut truncated = false;
    append_limited(
        &mut text,
        &raw_text,
        limits.max_output_bytes,
        &mut truncated,
    );

    Ok(ExtractedDoc {
        kind,
        markdown: text.clone(),
        text,
        pages_or_sheets: 1,
        is_scanned: false,
        truncated,
    })
}

fn extract_epub(bytes: &[u8], limits: ExtractLimits) -> Result<ExtractedDoc, String> {
    let entries = parse_zip_directory(bytes, limits.max_entries)?;
    let mut chapters: Vec<&ZipEntry> = entries
        .iter()
        .filter(|e| {
            let lower = e.name.to_ascii_lowercase();
            lower.ends_with(".xhtml") || lower.ends_with(".html") || lower.ends_with(".htm")
        })
        .collect();
    chapters.sort_by(|a, b| a.name.cmp(&b.name));

    if chapters.is_empty() {
        return Err("no XHTML/HTML chapter entries found in EPUB".to_string());
    }

    let chapter_count = chapters.len();
    let mut total_bytes = 0usize;
    let mut text = String::new();
    let mut truncated = false;

    for entry in chapters {
        let cap = limits
            .max_entry_bytes
            .min(limits.max_total_bytes.saturating_sub(total_bytes));
        if cap == 0 {
            truncated = true;
            break;
        }
        let html = read_zip_entry(bytes, entry, cap)?;
        total_bytes = total_bytes.saturating_add(html.len());
        let chunk = normalize_whitespace(&extract_xml_text(&html));
        if !chunk.is_empty() {
            append_limited(&mut text, &chunk, limits.max_output_bytes, &mut truncated);
            append_limited(&mut text, "\n\n", limits.max_output_bytes, &mut truncated);
            if truncated {
                break;
            }
        }
    }

    let cleaned = text.trim().to_string();
    Ok(ExtractedDoc {
        kind: DocKind::Epub,
        markdown: cleaned.clone(),
        text: cleaned,
        pages_or_sheets: chapter_count,
        is_scanned: false,
        truncated,
    })
}

fn extract_zip_text(bytes: &[u8], limits: ExtractLimits) -> Result<ExtractedDoc, String> {
    let entries = parse_zip_directory(bytes, limits.max_entries)?;
    let mut total_bytes = 0usize;
    let mut extracted_count = 0usize;
    let mut text = String::new();
    let mut markdown = String::new();
    let mut truncated = false;

    for entry in &entries {
        if entry.name.ends_with('/') {
            continue;
        }
        let cap = limits
            .max_entry_bytes
            .min(limits.max_total_bytes.saturating_sub(total_bytes));
        if cap == 0 {
            truncated = true;
            break;
        }
        let Ok(data) = read_zip_entry(bytes, entry, cap) else {
            continue;
        };
        total_bytes = total_bytes.saturating_add(data.len());
        if data.contains(&0) {
            continue;
        }
        let content = String::from_utf8_lossy(&data);
        let cleaned = content.trim();
        if cleaned.is_empty() {
            continue;
        }
        extracted_count += 1;
        let heading = format!("## {}\n", entry.name);
        append_limited(
            &mut markdown,
            &heading,
            limits.max_output_bytes,
            &mut truncated,
        );
        append_limited(
            &mut markdown,
            cleaned,
            limits.max_output_bytes,
            &mut truncated,
        );
        append_limited(
            &mut markdown,
            "\n\n",
            limits.max_output_bytes,
            &mut truncated,
        );

        append_limited(&mut text, cleaned, limits.max_output_bytes, &mut truncated);
        append_limited(&mut text, "\n", limits.max_output_bytes, &mut truncated);
        if truncated {
            break;
        }
    }

    Ok(ExtractedDoc {
        kind: DocKind::Zip,
        text: text.trim().to_string(),
        markdown: markdown.trim().to_string(),
        pages_or_sheets: extracted_count,
        is_scanned: false,
        truncated,
    })
}

// ---------------------------------------------------------------------------
// Pure-Rust minimal ZIP reader (central directory + local header)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct ZipEntry {
    name: String,
    compression_method: u16,
    compressed_size: u64,
    local_header_offset: u64,
    encrypted: bool,
}

fn parse_zip_directory(bytes: &[u8], max_entries: usize) -> Result<Vec<ZipEntry>, String> {
    if bytes.len() < 22 {
        return Err("ZIP archive too small".to_string());
    }

    // Locate End of Central Directory signature (PK\x05\x06).
    let search_start = bytes.len().saturating_sub(22 + 65_535);
    let mut eocd_pos = None;
    for i in (search_start..=bytes.len() - 22).rev() {
        if &bytes[i..i + 4] == b"PK\x05\x06" {
            eocd_pos = Some(i);
            break;
        }
    }
    let eocd = eocd_pos.ok_or_else(|| "missing ZIP end-of-central-directory record".to_string())?;

    let entry_count = u16::from_le_bytes([bytes[eocd + 10], bytes[eocd + 11]]) as usize;
    if entry_count > max_entries {
        return Err(format!(
            "ZIP entry count exceeds limit ({entry_count} > {max_entries})"
        ));
    }

    let cd_offset = read_u32_le(bytes, eocd + 16)? as usize;
    let mut pos = cd_offset;
    let mut entries = Vec::with_capacity(entry_count.min(256));

    for _ in 0..entry_count {
        if pos + 46 > bytes.len() {
            return Err("truncated ZIP central directory header".to_string());
        }
        if &bytes[pos..pos + 4] != b"PK\x01\x02" {
            return Err("invalid ZIP central directory signature".to_string());
        }

        let flags = read_u16_le(bytes, pos + 8)?;
        let compression_method = read_u16_le(bytes, pos + 10)?;
        let compressed_size = read_u32_le(bytes, pos + 20)? as u64;
        let name_len = read_u16_le(bytes, pos + 28)? as usize;
        let extra_len = read_u16_le(bytes, pos + 30)? as usize;
        let comment_len = read_u16_le(bytes, pos + 32)? as usize;
        let local_header_offset = read_u32_le(bytes, pos + 42)? as u64;

        let name_start = pos + 46;
        let name_end = name_start + name_len;
        if name_end > bytes.len() {
            return Err("truncated ZIP entry filename".to_string());
        }
        let name = String::from_utf8_lossy(&bytes[name_start..name_end]).into_owned();
        let next_pos = name_end
            .checked_add(extra_len)
            .and_then(|v| v.checked_add(comment_len))
            .ok_or_else(|| "ZIP central directory offset overflow".to_string())?;
        if next_pos > bytes.len() {
            return Err("truncated ZIP central directory entry".to_string());
        }

        // Skip unsafe traversal paths cleanly (including Windows drive letters and UNC paths).
        if is_safe_zip_entry_path(&name) {
            entries.push(ZipEntry {
                name,
                compression_method,
                compressed_size,
                local_header_offset,
                encrypted: (flags & 1) != 0,
            });
        }
        pos = next_pos;
    }

    Ok(entries)
}

fn is_safe_zip_entry_path(name: &str) -> bool {
    if name.is_empty()
        || name.contains('\0')
        || name.contains("..")
        || name.starts_with('/')
        || name.starts_with('\\')
    {
        return false;
    }
    let bytes = name.as_bytes();
    !(bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
}

fn read_zip_entry(
    bytes: &[u8],
    entry: &ZipEntry,
    max_output_bytes: usize,
) -> Result<Vec<u8>, String> {
    if entry.encrypted {
        return Err(format!("encrypted ZIP entry skipped: {}", entry.name));
    }
    let lh = usize::try_from(entry.local_header_offset)
        .map_err(|_| "ZIP local header offset overflow".to_string())?;
    if lh + 30 > bytes.len() {
        return Err("truncated ZIP local file header".to_string());
    }
    if &bytes[lh..lh + 4] != b"PK\x03\x04" {
        return Err("invalid ZIP local file header signature".to_string());
    }
    let name_len = read_u16_le(bytes, lh + 26)? as usize;
    let extra_len = read_u16_le(bytes, lh + 28)? as usize;
    let data_start = lh
        .checked_add(30)
        .and_then(|v| v.checked_add(name_len))
        .and_then(|v| v.checked_add(extra_len))
        .ok_or_else(|| "ZIP data offset overflow".to_string())?;
    let comp_len = usize::try_from(entry.compressed_size)
        .map_err(|_| "ZIP compressed size overflow".to_string())?;
    let data_end = data_start
        .checked_add(comp_len)
        .ok_or_else(|| "ZIP data end overflow".to_string())?;
    if data_end > bytes.len() {
        return Err("truncated ZIP entry payload".to_string());
    }

    let payload = &bytes[data_start..data_end];
    match entry.compression_method {
        0 => {
            if payload.len() > max_output_bytes {
                return Err(format!(
                    "decompressed entry exceeds limit ({} > {max_output_bytes} bytes)",
                    payload.len()
                ));
            }
            Ok(payload.to_vec())
        }
        8 => deflate_decompress(payload, max_output_bytes),
        other => Err(format!("unsupported ZIP compression method: {other}")),
    }
}

fn read_u16_le(bytes: &[u8], off: usize) -> Result<u16, String> {
    let slice = bytes
        .get(off..off + 2)
        .ok_or_else(|| "unexpected EOF reading u16".to_string())?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(bytes: &[u8], off: usize) -> Result<u32, String> {
    let slice = bytes
        .get(off..off + 4)
        .ok_or_else(|| "unexpected EOF reading u32".to_string())?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

// ---------------------------------------------------------------------------
// XML / XHTML state-machine text extractor & entity decoder
// ---------------------------------------------------------------------------

fn extract_xml_text(xml: &[u8]) -> String {
    let input = String::from_utf8_lossy(xml);
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len() / 3);
    let mut i = 0usize;
    let mut skip_depth_tag: Option<&'static [u8]> = None;

    while i < bytes.len() {
        if bytes[i] == b'<' {
            // Comments: <!-- ... -->
            if bytes[i..].starts_with(b"<!--") {
                if let Some(end) = find_subslice(&bytes[i + 4..], b"-->") {
                    i += 4 + end + 3;
                } else {
                    break;
                }
                continue;
            }
            // CDATA: <![CDATA[ ... ]]>
            if bytes[i..].starts_with(b"<![CDATA[") {
                let start = i + 9;
                if let Some(end) = find_subslice(&bytes[start..], b"]]>") {
                    if skip_depth_tag.is_none() {
                        out.push_str(&input[start..start + end]);
                    }
                    i = start + end + 3;
                } else {
                    break;
                }
                continue;
            }
            // Processing instructions: <? ... ?>
            if bytes[i..].starts_with(b"<?") {
                if let Some(end) = find_subslice(&bytes[i + 2..], b"?>") {
                    i += 2 + end + 2;
                } else {
                    break;
                }
                continue;
            }
            // Normal tag.
            let Some(gt_rel) = find_subslice(&bytes[i + 1..], b">") else {
                break;
            };
            let tag_raw = &bytes[i + 1..i + 1 + gt_rel];
            let is_closing = tag_raw.starts_with(b"/");
            let name_bytes = if is_closing { &tag_raw[1..] } else { tag_raw };
            let name_end = name_bytes
                .iter()
                .position(|b| b.is_ascii_whitespace() || *b == b'/')
                .unwrap_or(name_bytes.len());
            let tag_name = name_bytes[..name_end].to_ascii_lowercase();

            if let Some(skip_tag) = skip_depth_tag {
                if is_closing && tag_name.as_slice() == skip_tag {
                    skip_depth_tag = None;
                }
            } else if !is_closing && (tag_name == b"script" || tag_name == b"style") {
                skip_depth_tag = if tag_name == b"script" {
                    Some(b"script")
                } else {
                    Some(b"style")
                };
            } else if is_block_tag(&tag_name) {
                if !out.is_empty() && !out.ends_with('\n') {
                    out.push('\n');
                }
            } else if is_cell_tag(&tag_name) && !out.is_empty() && !out.ends_with(['\n', '\t', ' '])
            {
                out.push('\t');
            }

            i += 1 + gt_rel + 1;
            continue;
        }

        // Collect text until next '<'.
        let start = i;
        while i < bytes.len() && bytes[i] != b'<' {
            i += 1;
        }
        if skip_depth_tag.is_none() {
            let chunk = &input[start..i];
            if chunk.contains('&') {
                out.push_str(&decode_xml_entities(chunk));
            } else {
                out.push_str(chunk);
            }
        }
    }

    out
}

fn is_block_tag(tag: &[u8]) -> bool {
    matches!(
        tag,
        b"p" | b"br"
            | b"div"
            | b"li"
            | b"tr"
            | b"h1"
            | b"h2"
            | b"h3"
            | b"h4"
            | b"h5"
            | b"h6"
            | b"w:p"
            | b"w:br"
            | b"a:p"
            | b"a:br"
            | b"text:p"
            | b"text:h"
            | b"table:table-row"
            | b"row"
            | b"si"
    )
}

fn is_cell_tag(tag: &[u8]) -> bool {
    matches!(tag, b"td" | b"th" | b"c" | b"w:tab" | b"table:table-cell")
}

fn decode_xml_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';') {
            let ent = &after[..semi];
            let decoded = match ent {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                    u32::from_str_radix(&ent[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                }
                _ if ent.starts_with('#') => ent[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after;
    }
    out.push_str(rest);
    out
}

// ---------------------------------------------------------------------------
// Pure-Rust RFC 1950 (zlib) & RFC 1951 (DEFLATE) bounded decompressor
// ---------------------------------------------------------------------------

fn zlib_decompress(input: &[u8], max_output: usize) -> Result<Vec<u8>, String> {
    if input.len() < 6 {
        return Err("zlib stream too short".to_string());
    }
    let cmf = input[0];
    let flg = input[1];
    if (cmf & 0x0F) != 8 {
        return Err("unsupported zlib compression method".to_string());
    }
    if ((u16::from(cmf) * 256) + u16::from(flg)) % 31 != 0 {
        return Err("invalid zlib header checksum".to_string());
    }
    let header_len = if (flg & 0x20) != 0 { 6 } else { 2 };
    if input.len() <= header_len {
        return Err("truncated zlib payload".to_string());
    }
    deflate_decompress(&input[header_len..], max_output)
}

struct BitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    bit_buf: u64,
    bit_count: u32,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            bit_buf: 0,
            bit_count: 0,
        }
    }

    fn ensure(&mut self, bits: u32) -> Result<(), String> {
        while self.bit_count < bits && self.byte_pos < self.data.len() {
            self.bit_buf |= u64::from(self.data[self.byte_pos]) << self.bit_count;
            self.byte_pos += 1;
            self.bit_count += 8;
        }
        if self.bit_count < bits {
            return Err("unexpected EOF in deflate stream".to_string());
        }
        Ok(())
    }

    fn read_bits(&mut self, bits: u32) -> Result<u32, String> {
        if bits == 0 {
            return Ok(0);
        }
        self.ensure(bits)?;
        let mask = (1u64 << bits) - 1;
        let val = (self.bit_buf & mask) as u32;
        self.bit_buf >>= bits;
        self.bit_count -= bits;
        Ok(val)
    }

    fn align_to_byte(&mut self) {
        let drop = self.bit_count % 8;
        self.bit_buf >>= drop;
        self.bit_count -= drop;
    }

    fn read_bytes(&mut self, len: usize) -> Result<Vec<u8>, String> {
        let mut out = Vec::with_capacity(len.min(65_536));
        let mut remaining = len;
        while remaining > 0 && self.bit_count >= 8 {
            out.push((self.bit_buf & 0xFF) as u8);
            self.bit_buf >>= 8;
            self.bit_count -= 8;
            remaining -= 1;
        }
        if self.byte_pos + remaining > self.data.len() {
            return Err("unexpected EOF reading stored deflate block".to_string());
        }
        out.extend_from_slice(&self.data[self.byte_pos..self.byte_pos + remaining]);
        self.byte_pos += remaining;
        Ok(out)
    }
}

struct HuffmanTable {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl HuffmanTable {
    fn from_lengths(lengths: &[u8]) -> Result<Self, String> {
        let mut counts = [0u16; 16];
        for &len in lengths {
            if len > 15 {
                return Err("Huffman code length exceeds 15 bits".to_string());
            }
            if len > 0 {
                counts[len as usize] += 1;
            }
        }
        let mut offsets = [0usize; 16];
        let mut total = 0usize;
        for bits in 1..=15 {
            offsets[bits] = total;
            total += counts[bits] as usize;
        }
        let mut symbols = vec![0u16; total];
        for (sym, &len) in lengths.iter().enumerate() {
            if len > 0 {
                let idx = offsets[len as usize];
                symbols[idx] = sym as u16;
                offsets[len as usize] += 1;
            }
        }
        Ok(Self { counts, symbols })
    }

    fn decode(&self, reader: &mut BitReader<'_>) -> Result<u16, String> {
        let mut code = 0i32;
        let mut first = 0i32;
        let mut index = 0usize;
        for len in 1..=15 {
            code |= reader.read_bits(1)? as i32;
            let count = self.counts[len] as i32;
            if code - count < first {
                return Ok(self.symbols[index + (code - first) as usize]);
            }
            index += count as usize;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Err("invalid Huffman code in deflate stream".to_string())
    }
}

const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
const CODE_LEN_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

fn deflate_decompress(input: &[u8], max_output: usize) -> Result<Vec<u8>, String> {
    let mut reader = BitReader::new(input);
    let mut out = Vec::new();

    loop {
        let bfinal = reader.read_bits(1)?;
        let btype = reader.read_bits(2)?;

        match btype {
            0 => {
                reader.align_to_byte();
                let header = reader.read_bytes(4)?;
                let len = u16::from_le_bytes([header[0], header[1]]) as usize;
                let nlen = u16::from_le_bytes([header[2], header[3]]);
                if (len as u16) != !nlen {
                    return Err("invalid stored deflate block length check".to_string());
                }
                if out.len().saturating_add(len) > max_output {
                    return Err(format!(
                        "decompressed size exceeds limit ({max_output} bytes)"
                    ));
                }
                let block = reader.read_bytes(len)?;
                out.extend_from_slice(&block);
            }
            1 | 2 => {
                let (lit_table, dist_table) = if btype == 1 {
                    let mut lit_lens = [0u8; 288];
                    lit_lens[..=143].fill(8);
                    lit_lens[144..=255].fill(9);
                    lit_lens[256..=279].fill(7);
                    lit_lens[280..=287].fill(8);
                    let dist_lens = [5u8; 32];
                    (
                        HuffmanTable::from_lengths(&lit_lens)?,
                        HuffmanTable::from_lengths(&dist_lens)?,
                    )
                } else {
                    decode_dynamic_tables(&mut reader)?
                };

                loop {
                    let sym = lit_table.decode(&mut reader)?;
                    if sym < 256 {
                        if out.len() >= max_output {
                            return Err(format!(
                                "decompressed size exceeds limit ({max_output} bytes)"
                            ));
                        }
                        out.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else {
                        let len_idx = (sym - 257) as usize;
                        if len_idx >= LENGTH_BASE.len() {
                            return Err("invalid deflate length symbol".to_string());
                        }
                        let copy_len = LENGTH_BASE[len_idx] as usize
                            + reader.read_bits(u32::from(LENGTH_EXTRA[len_idx]))? as usize;
                        let dist_sym = dist_table.decode(&mut reader)? as usize;
                        if dist_sym >= DIST_BASE.len() {
                            return Err("invalid deflate distance symbol".to_string());
                        }
                        let dist = DIST_BASE[dist_sym] as usize
                            + reader.read_bits(u32::from(DIST_EXTRA[dist_sym]))? as usize;
                        if dist == 0 || dist > out.len() {
                            return Err("invalid deflate back-reference distance".to_string());
                        }
                        if out.len().saturating_add(copy_len) > max_output {
                            return Err(format!(
                                "decompressed size exceeds limit ({max_output} bytes)"
                            ));
                        }
                        for _ in 0..copy_len {
                            let b = out[out.len() - dist];
                            out.push(b);
                        }
                    }
                }
            }
            _ => return Err("reserved deflate block type".to_string()),
        }

        if bfinal == 1 {
            break;
        }
    }

    Ok(out)
}

fn decode_dynamic_tables(
    reader: &mut BitReader<'_>,
) -> Result<(HuffmanTable, HuffmanTable), String> {
    let hlit = reader.read_bits(5)? as usize + 257;
    let hdist = reader.read_bits(5)? as usize + 1;
    let hclen = reader.read_bits(4)? as usize + 4;
    if hlit > 286 || hdist > 30 {
        return Err("invalid dynamic Huffman table sizes".to_string());
    }

    let mut code_lens = [0u8; 19];
    for &idx in &CODE_LEN_ORDER[..hclen] {
        code_lens[idx] = reader.read_bits(3)? as u8;
    }
    let code_table = HuffmanTable::from_lengths(&code_lens)?;

    let total = hlit + hdist;
    let mut lengths = Vec::with_capacity(total);
    while lengths.len() < total {
        let sym = code_table.decode(reader)?;
        match sym {
            0..=15 => lengths.push(sym as u8),
            16 => {
                let prev = *lengths
                    .last()
                    .ok_or_else(|| "repeat code with no previous length".to_string())?;
                let repeat = reader.read_bits(2)? as usize + 3;
                if lengths.len() + repeat > total {
                    return Err("Huffman length repeat overflow".to_string());
                }
                lengths.resize(lengths.len() + repeat, prev);
            }
            17 => {
                let repeat = reader.read_bits(3)? as usize + 3;
                if lengths.len() + repeat > total {
                    return Err("Huffman zero-repeat overflow".to_string());
                }
                lengths.resize(lengths.len() + repeat, 0);
            }
            18 => {
                let repeat = reader.read_bits(7)? as usize + 11;
                if lengths.len() + repeat > total {
                    return Err("Huffman long zero-repeat overflow".to_string());
                }
                lengths.resize(lengths.len() + repeat, 0);
            }
            _ => return Err("invalid Huffman code-length symbol".to_string()),
        }
    }

    let lit_table = HuffmanTable::from_lengths(&lengths[..hlit])?;
    let dist_table = HuffmanTable::from_lengths(&lengths[hlit..])?;
    Ok((lit_table, dist_table))
}

// ---------------------------------------------------------------------------
// Utility helpers
// ---------------------------------------------------------------------------

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    find_subslice(haystack, needle).is_some()
}

fn normalize_whitespace(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for line in s.lines() {
        let mut line_out = String::new();
        for part in line.split_whitespace() {
            if !line_out.is_empty() {
                line_out.push(' ');
            }
            line_out.push_str(part);
        }
        if !line_out.is_empty() {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&line_out);
        }
    }
    out
}

fn append_limited(dst: &mut String, src: &str, max_bytes: usize, truncated: &mut bool) {
    if dst.len() >= max_bytes {
        *truncated = true;
        return;
    }
    let remaining = max_bytes - dst.len();
    if src.len() <= remaining {
        dst.push_str(src);
    } else {
        let mut end = remaining;
        while end > 0 && !src.is_char_boundary(end) {
            end -= 1;
        }
        dst.push_str(&src[..end]);
        *truncated = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a minimal valid ZIP archive containing uncompressed (method=0) entries.
    fn build_stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = Vec::new();
        let mut central = Vec::new();

        for (name, data) in entries {
            let offset = buf.len() as u32;
            let name_bytes = name.as_bytes();
            let size = data.len() as u32;

            // Local file header
            buf.extend_from_slice(b"PK\x03\x04");
            buf.extend_from_slice(&20u16.to_le_bytes());
            buf.extend_from_slice(&0u16.to_le_bytes());
            buf.extend_from_slice(&0u16.to_le_bytes()); // store
            buf.extend_from_slice(&0u16.to_le_bytes());
            buf.extend_from_slice(&0u16.to_le_bytes());
            buf.extend_from_slice(&0u32.to_le_bytes()); // crc
            buf.extend_from_slice(&size.to_le_bytes());
            buf.extend_from_slice(&size.to_le_bytes());
            buf.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            buf.extend_from_slice(&0u16.to_le_bytes());
            buf.extend_from_slice(name_bytes);
            buf.extend_from_slice(data);

            // Central directory header
            central.extend_from_slice(b"PK\x01\x02");
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes()); // store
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

        // End of central directory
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

    /// Build a minimal valid ZIP archive containing a single deflate-compressed (stored block) entry.
    fn build_deflate_stored_zip(name: &str, data: &[u8]) -> Vec<u8> {
        let mut deflated = Vec::new();
        // BFINAL=1, BTYPE=00 -> byte 0x01
        deflated.push(0x01);
        let len = data.len() as u16;
        deflated.extend_from_slice(&len.to_le_bytes());
        deflated.extend_from_slice(&(!len).to_le_bytes());
        deflated.extend_from_slice(data);

        let mut buf = Vec::new();
        let name_bytes = name.as_bytes();
        let comp_size = deflated.len() as u32;
        let uncomp_size = data.len() as u32;

        buf.extend_from_slice(b"PK\x03\x04");
        buf.extend_from_slice(&20u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&8u16.to_le_bytes()); // deflate
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&comp_size.to_le_bytes());
        buf.extend_from_slice(&uncomp_size.to_le_bytes());
        buf.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(name_bytes);
        buf.extend_from_slice(&deflated);

        let cd_offset = buf.len() as u32;
        let mut central = Vec::new();
        central.extend_from_slice(b"PK\x01\x02");
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&8u16.to_le_bytes()); // deflate
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&comp_size.to_le_bytes());
        central.extend_from_slice(&uncomp_size.to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(name_bytes);

        let cd_size = central.len() as u32;
        buf.extend_from_slice(&central);

        buf.extend_from_slice(b"PK\x05\x06");
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes());
        buf.extend_from_slice(&cd_size.to_le_bytes());
        buf.extend_from_slice(&cd_offset.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf
    }

    #[test]
    fn detects_magic_and_extensions() {
        assert_eq!(
            detect_doc_kind(Path::new("report.bin"), b"%PDF-1.7\n"),
            DocKind::Pdf
        );
        let docx = build_stored_zip(&[("word/document.xml", b"<w:p>Hello</w:p>")]);
        assert_eq!(
            detect_doc_kind(Path::new("unknown.bin"), &docx),
            DocKind::Docx
        );
        assert_eq!(
            detect_doc_kind(Path::new("deck.pptx"), &docx),
            DocKind::Pptx
        );
        assert_eq!(
            detect_doc_kind(Path::new("notes.txt"), b"plain text"),
            DocKind::Unknown
        );
    }

    #[test]
    fn extracts_text_pdf_and_classifies_scanned_pdf() {
        let text_pdf = b"%PDF-1.4\n1 0 obj << /Type /Page >> endobj\n2 0 obj << /Length 42 >> stream\nBT /F1 12 Tf (Hello PDF Search) Tj [(Rust) -10 (Engine)] TJ ET\nendstream\nendobj\n";
        assert_eq!(classify_pdf(text_pdf), PdfClassification::TextBased);
        let extracted = extract_binary_doc(text_pdf, DocKind::Pdf).unwrap();
        assert!(!extracted.is_scanned);
        assert_eq!(extracted.pages_or_sheets, 1);
        assert!(extracted.text.contains("Hello PDF Search"));
        assert!(extracted.text.contains("RustEngine"));

        let scanned_pdf = b"%PDF-1.4\n1 0 obj << /Type /Page >> endobj\n2 0 obj << /Subtype /Image /Filter /DCTDecode >> stream\n\xff\xd8\xff\xe0\nendstream\nendobj\n";
        assert_eq!(classify_pdf(scanned_pdf), PdfClassification::Scanned);
        let scanned = extract_binary_doc(scanned_pdf, DocKind::Pdf).unwrap();
        assert!(scanned.is_scanned);
    }

    #[test]
    fn extracts_docx_pptx_xlsx_odt_epub_and_zip() {
        let docx = build_stored_zip(&[(
            "word/document.xml",
            br#"<w:document><w:body><w:p><w:r><w:t>Hello &amp; DOCX World</w:t></w:r></w:p></w:body></w:document>"#,
        )]);
        let d = extract_binary_doc(&docx, DocKind::Docx).unwrap();
        assert_eq!(d.text, "Hello & DOCX World");

        let pptx = build_stored_zip(&[
            (
                "ppt/slides/slide2.xml",
                br#"<a:p><a:t>Second Slide</a:t></a:p>"#,
            ),
            (
                "ppt/slides/slide1.xml",
                br#"<a:p><a:t>First Slide</a:t></a:p>"#,
            ),
        ]);
        let p = extract_binary_doc(&pptx, DocKind::Pptx).unwrap();
        assert_eq!(p.pages_or_sheets, 2);
        assert!(p.markdown.contains("## Slide 1"));
        assert!(p.markdown.find("First Slide").unwrap() < p.markdown.find("Second Slide").unwrap());

        let xlsx = build_stored_zip(&[
            (
                "xl/sharedStrings.xml",
                br#"<sst><si><t>Revenue</t></si><si><t>Quarter</t></si></sst>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                br#"<worksheet><sheetData><row><c t="s"><v>1</v></c><c t="s"><v>0</v></c><c><v>4200</v></c></row></sheetData></worksheet>"#,
            ),
        ]);
        let x = extract_binary_doc(&xlsx, DocKind::Xlsx).unwrap();
        assert_eq!(x.pages_or_sheets, 1);
        assert!(x.text.contains("Quarter\tRevenue\t4200"));

        let odt = build_stored_zip(&[(
            "content.xml",
            br#"<office:text><text:p>OpenDocument Notes</text:p></office:text>"#,
        )]);
        let o = extract_binary_doc(&odt, DocKind::Odt).unwrap();
        assert!(o.text.contains("OpenDocument Notes"));

        let epub = build_stored_zip(&[(
            "OEBPS/ch1.xhtml",
            br#"<html><body><script>bad()</script><h1>Chapter One</h1><p>EPUB body</p></body></html>"#,
        )]);
        let e = extract_binary_doc(&epub, DocKind::Epub).unwrap();
        assert!(e.text.contains("Chapter One"));
        assert!(e.text.contains("EPUB body"));
        assert!(!e.text.contains("bad()"));

        let zip = build_stored_zip(&[
            ("notes.txt", b"archived plain text"),
            ("bin.dat", &[0u8, 1, 2, 3]),
        ]);
        let z = extract_binary_doc(&zip, DocKind::Zip).unwrap();
        assert_eq!(z.pages_or_sheets, 1);
        assert!(z.text.contains("archived plain text"));
    }

    #[test]
    fn decompresses_deflate_zip_and_enforces_bomb_limits() {
        let docx = build_deflate_stored_zip(
            "word/document.xml",
            br#"<w:p><w:t>Deflated DOCX Text</w:t></w:p>"#,
        );
        let d = extract_binary_doc(&docx, DocKind::Docx).unwrap();
        assert_eq!(d.text, "Deflated DOCX Text");

        let tight = ExtractLimits {
            max_entry_bytes: 8,
            ..ExtractLimits::default()
        };
        let err = extract_binary_doc_with_limits(&docx, DocKind::Docx, tight).unwrap_err();
        assert!(err.contains("exceeds limit"));

        let many_entries = ExtractLimits {
            max_entries: 1,
            ..ExtractLimits::default()
        };
        let zip2 = build_stored_zip(&[("a.txt", b"one"), ("b.txt", b"two")]);
        let err2 = extract_binary_doc_with_limits(&zip2, DocKind::Zip, many_entries).unwrap_err();
        assert!(err2.contains("entry count exceeds limit"));
    }

    #[test]
    fn maps_needs_ocr_to_pdf_classification() {
        assert_eq!(classify_from_needs_ocr(0, 0), PdfClassification::TextBased);
        assert_eq!(classify_from_needs_ocr(1, 0), PdfClassification::Scanned);
        assert_eq!(classify_from_needs_ocr(0, 3), PdfClassification::Scanned);
        assert_eq!(classify_from_needs_ocr(2, 5), PdfClassification::Scanned);
    }

    /// Build a valid PDF with proper xref table and trailer so `pdf_oxide` parses it directly.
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

    #[test]
    fn pdf_oxide_extracts_valid_pdf_and_handles_malformed_safely() {
        let valid_pdf = build_valid_pdf("Hello Oxide PDF Engine");
        assert_eq!(classify_pdf(&valid_pdf), PdfClassification::TextBased);
        let doc = extract_binary_doc(&valid_pdf, DocKind::Pdf).expect("valid PDF must extract");
        assert_eq!(doc.kind, DocKind::Pdf);
        assert_eq!(doc.pages_or_sheets, 1);
        assert!(!doc.is_scanned);
        assert!(
            doc.text.contains("Hello Oxide PDF Engine"),
            "unexpected text: {:?}",
            doc.text
        );
        assert!(!doc.markdown.is_empty());

        // Malformed header must return an Err rather than panicking.
        let err = extract_binary_doc(b"not a pdf at all", DocKind::Pdf).unwrap_err();
        assert!(err.contains("missing PDF magic"));

        // Truncated/corrupt PDF with valid header falls back cleanly without panicking.
        let corrupt = b"%PDF-1.4\n1 0 obj << /Type /Page /Contents 99 0 R >>\nstream\n\x00\xff\n";
        let fallback =
            extract_binary_doc(corrupt, DocKind::Pdf).expect("corrupt PDF must fail safe");
        assert_eq!(fallback.kind, DocKind::Pdf);
        assert!(fallback.is_scanned);
    }

    #[test]
    fn xlsx_shared_strings_stop_collecting_at_max_output_bytes() {
        let big = "A".repeat(256);
        let ss = format!("<sst><si><t>{big}</t></si></sst>");
        let mut sheet = String::from("<worksheet><sheetData>");
        for _ in 0..50 {
            sheet.push_str(r#"<row><c t="s"><v>0</v></c></row>"#);
        }
        sheet.push_str("</sheetData></worksheet>");
        let xlsx = build_stored_zip(&[
            ("xl/sharedStrings.xml", ss.as_bytes()),
            ("xl/worksheets/sheet1.xml", sheet.as_bytes()),
        ]);
        let limits = ExtractLimits {
            max_output_bytes: 512,
            ..ExtractLimits::default()
        };
        let doc = extract_binary_doc_with_limits(&xlsx, DocKind::Xlsx, limits).unwrap();
        assert!(doc.truncated);
        assert!(doc.text.len() <= 512);
    }

    #[test]
    fn pdf_precheck_blocks_flate_stream_exceeding_limits() {
        // Stored deflate block of 100 bytes (> max_entry_bytes = 32) wrapped with /FlateDecode.
        let payload = vec![b'X'; 100];
        let mut zlib = vec![0x78, 0x9C, 0x01];
        let len = payload.len() as u16;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(&payload);
        zlib.extend_from_slice(&[0, 0, 0, 0]); // dummy adler32

        let mut pdf = b"%PDF-1.4\n1 0 obj << /Type /Page /Filter /FlateDecode >> stream\n".to_vec();
        pdf.extend_from_slice(&zlib);
        pdf.extend_from_slice(b"\nendstream\nendobj\n");

        let tight = ExtractLimits {
            max_entry_bytes: 32,
            ..ExtractLimits::default()
        };
        assert!(!pdf_streams_within_limits(&pdf, tight));
    }
}
