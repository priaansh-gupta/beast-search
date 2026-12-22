//! Pure-safe-Rust image palette extraction (`bs colors --from-image`).
//!
//! Includes a dependency-free PNG decoder (with RFC 1951 DEFLATE inflate and all
//! five scanline filters), median-cut quantization with k-means refinement, and
//! output in HEX, RGB, OKLCH, WCAG 2.1, APCA Lc, and Tailwind v4 `@theme` CSS vars.
//! JPEG and WebP inputs are detected by magic bytes and return a clear fallback error
//! note because no offline JPEG/WebP codec crate is linked in `bs-dev`.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{
    Rgb, apca_contrast, emit_css_theme_vars, oklab_to_oklch, relative_luminance, rgb_to_hex,
    rgb_to_oklab,
};

/// Maximum decompressed PNG image buffer size (32 MiB) to guard against zip bombs.
const MAX_DECODED_BYTES: usize = 32 * 1024 * 1024;
/// Maximum file size read from disk (16 MiB).
const MAX_IMAGE_FILE_BYTES: u64 = 16 * 1024 * 1024;

/// A single dominant color swatch extracted from an image.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtractedSwatch {
    pub role: String,
    pub hex: String,
    pub rgb: Rgb,
    pub oklch_css: String,
    pub proportion: f64,
    pub contrast_on_white: f64,
    pub contrast_on_black: f64,
    pub apca_on_white: f64,
    pub apca_on_black: f64,
}

/// Complete palette extraction output for an image.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtractedPalette {
    pub format: String,
    pub width: u32,
    pub height: u32,
    pub swatches: Vec<ExtractedSwatch>,
    pub tailwind_theme: String,
}

/// Errors produced by pure-Rust image palette extraction.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ImageExtractError {
    #[error("failed to read image '{path}': {message}")]
    Io { path: String, message: String },
    #[error("{0}")]
    UnsupportedFormat(String),
    #[error("invalid PNG image: {0}")]
    InvalidPng(String),
    #[error("image contains no opaque pixels")]
    EmptyImage,
}

/// Extracts a color palette from an image file on disk.
pub fn extract_palette_from_file(
    path: &Path,
    max_colors: usize,
) -> Result<ExtractedPalette, ImageExtractError> {
    let meta = std::fs::metadata(path).map_err(|e| ImageExtractError::Io {
        path: path.display().to_string(),
        message: e.to_string(),
    })?;
    if meta.len() > MAX_IMAGE_FILE_BYTES {
        return Err(ImageExtractError::InvalidPng(format!(
            "image exceeds {} byte limit",
            MAX_IMAGE_FILE_BYTES
        )));
    }
    let bytes = std::fs::read(path).map_err(|e| ImageExtractError::Io {
        path: path.display().to_string(),
        message: e.to_string(),
    })?;
    extract_palette_from_bytes(&bytes, max_colors)
}

/// Extracts a color palette from raw image bytes (PNG supported natively).
pub fn extract_palette_from_bytes(
    bytes: &[u8],
    max_colors: usize,
) -> Result<ExtractedPalette, ImageExtractError> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        let (width, height, pixels) = decode_png_rgb(bytes)?;
        let swatches = quantize_swatches(&pixels, max_colors);
        let theme_tokens: Vec<(&str, Rgb)> =
            swatches.iter().map(|s| (s.role.as_str(), s.rgb)).collect();
        let tailwind_theme = emit_css_theme_vars("extracted", &theme_tokens);
        return Ok(ExtractedPalette {
            format: "png".to_string(),
            width,
            height,
            swatches,
            tailwind_theme,
        });
    }

    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Err(ImageExtractError::UnsupportedFormat(
            "JPEG detected: offline JPEG decoder crate is not linked in bs-dev. Convert to PNG and re-run --from-image.".to_string(),
        ));
    }

    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Err(ImageExtractError::UnsupportedFormat(
            "WebP detected: offline WebP decoder crate is not linked in bs-dev. Convert to PNG and re-run --from-image.".to_string(),
        ));
    }

    Err(ImageExtractError::UnsupportedFormat(
        "unrecognized image format (expected PNG bytes; JPEG/WebP require offline PNG conversion)"
            .to_string(),
    ))
}

/// Extracts dominant swatches directly from a slice of RGB pixels.
pub fn extract_palette_from_rgb(
    pixels: &[Rgb],
    max_colors: usize,
) -> Result<Vec<ExtractedSwatch>, ImageExtractError> {
    if pixels.is_empty() {
        return Err(ImageExtractError::EmptyImage);
    }
    Ok(quantize_swatches(pixels, max_colors))
}

fn quantize_swatches(pixels: &[Rgb], max_colors: usize) -> Vec<ExtractedSwatch> {
    let k = max_colors.clamp(1, 16);
    if pixels.is_empty() {
        return Vec::new();
    }

    // Subsample large images to keep quantization fast and deterministic.
    let stride = (pixels.len() / 8_192).max(1);
    let sample: Vec<Rgb> = pixels.iter().step_by(stride).copied().collect();

    // 1. Median-cut initialization.
    let mut boxes: Vec<Vec<Rgb>> = vec![sample.clone()];
    while boxes.len() < k {
        let split_idx = boxes
            .iter()
            .enumerate()
            .filter(|(_, b)| b.len() > 1)
            .max_by_key(|(_, b)| channel_range(b).0)
            .map(|(i, _)| i);
        let Some(idx) = split_idx else {
            break;
        };
        let mut bucket = boxes.swap_remove(idx);
        let (_, channel) = channel_range(&bucket);
        bucket.sort_unstable_by_key(|p| match channel {
            0 => p.r,
            1 => p.g,
            _ => p.b,
        });
        let mid = bucket.len() / 2;
        let right = bucket.split_off(mid);
        boxes.push(bucket);
        boxes.push(right);
    }

    let mut centroids: Vec<[f64; 3]> = boxes.iter().map(|b| mean_rgb(b)).collect();

    // 2. Short k-means refinement pass (6 iterations).
    let mut counts = vec![0usize; centroids.len()];
    for _ in 0..6 {
        let mut sums = vec![[0.0f64; 3]; centroids.len()];
        counts.fill(0);
        for p in &sample {
            let mut best = 0usize;
            let mut best_dist = f64::MAX;
            for (i, c) in centroids.iter().enumerate() {
                let dr = f64::from(p.r) - c[0];
                let dg = f64::from(p.g) - c[1];
                let db = f64::from(p.b) - c[2];
                let dist = dr * dr + dg * dg + db * db;
                if dist < best_dist {
                    best_dist = dist;
                    best = i;
                }
            }
            sums[best][0] += f64::from(p.r);
            sums[best][1] += f64::from(p.g);
            sums[best][2] += f64::from(p.b);
            counts[best] += 1;
        }
        for (i, c) in centroids.iter_mut().enumerate() {
            if counts[i] > 0 {
                let n = counts[i] as f64;
                c[0] = sums[i][0] / n;
                c[1] = sums[i][1] / n;
                c[2] = sums[i][2] / n;
            }
        }
    }

    let total = sample.len().max(1) as f64;
    let mut ranked: Vec<(usize, Rgb)> = centroids
        .into_iter()
        .zip(counts)
        .filter(|(c, count)| *count > 0 || c[0] >= 0.0)
        .map(|(c, count)| {
            (
                count,
                Rgb::new(
                    c[0].round().clamp(0.0, 255.0) as u8,
                    c[1].round().clamp(0.0, 255.0) as u8,
                    c[2].round().clamp(0.0, 255.0) as u8,
                ),
            )
        })
        .collect();
    ranked.sort_by_key(|a| std::cmp::Reverse(a.0));
    ranked.truncate(k);

    let white = Rgb::new(255, 255, 255);
    let black = Rgb::new(0, 0, 0);
    let lum_w = relative_luminance(white);
    let lum_b = relative_luminance(black);

    ranked
        .into_iter()
        .enumerate()
        .map(|(idx, (count, rgb))| {
            let lch = oklab_to_oklch(rgb_to_oklab(rgb));
            let lum = relative_luminance(rgb);
            let cw = ((lum_w.max(lum) + 0.05) / (lum_w.min(lum) + 0.05) * 100.0).round() / 100.0;
            let cb = ((lum.max(lum_b) + 0.05) / (lum.min(lum_b) + 0.05) * 100.0).round() / 100.0;
            let apca_w = (apca_contrast(rgb, white) * 10.0).round() / 10.0;
            let apca_b = (apca_contrast(rgb, black) * 10.0).round() / 10.0;
            let role = match idx {
                0 => "primary".to_string(),
                1 => "secondary".to_string(),
                2 => "accent".to_string(),
                n => format!("swatch-{n}"),
            };
            ExtractedSwatch {
                role,
                hex: rgb_to_hex(rgb),
                rgb,
                oklch_css: format!("oklch({:.2}% {:.4} {:.2})", lch.l * 100.0, lch.c, lch.h),
                proportion: ((count as f64 / total) * 1000.0).round() / 1000.0,
                contrast_on_white: cw,
                contrast_on_black: cb,
                apca_on_white: apca_w,
                apca_on_black: apca_b,
            }
        })
        .collect()
}

fn channel_range(pixels: &[Rgb]) -> (u8, u8) {
    let (mut min_r, mut max_r) = (255u8, 0u8);
    let (mut min_g, mut max_g) = (255u8, 0u8);
    let (mut min_b, mut max_b) = (255u8, 0u8);
    for p in pixels {
        min_r = min_r.min(p.r);
        max_r = max_r.max(p.r);
        min_g = min_g.min(p.g);
        max_g = max_g.max(p.g);
        min_b = min_b.min(p.b);
        max_b = max_b.max(p.b);
    }
    let rr = max_r - min_r;
    let rg = max_g - min_g;
    let rb = max_b - min_b;
    if rr >= rg && rr >= rb {
        (rr, 0)
    } else if rg >= rb {
        (rg, 1)
    } else {
        (rb, 2)
    }
}

fn mean_rgb(pixels: &[Rgb]) -> [f64; 3] {
    if pixels.is_empty() {
        return [0.0, 0.0, 0.0];
    }
    let mut r = 0u64;
    let mut g = 0u64;
    let mut b = 0u64;
    for p in pixels {
        r += u64::from(p.r);
        g += u64::from(p.g);
        b += u64::from(p.b);
    }
    let n = pixels.len() as f64;
    [r as f64 / n, g as f64 / n, b as f64 / n]
}

// ---------------------------------------------------------------------------
// Pure-safe-Rust PNG decoder (8-bit color types 0/2/3/4/6 + zlib/DEFLATE)
// ---------------------------------------------------------------------------

fn decode_png_rgb(data: &[u8]) -> Result<(u32, u32, Vec<Rgb>), ImageExtractError> {
    if data.len() < 8 || &data[..8] != b"\x89PNG\r\n\x1a\n" {
        return Err(ImageExtractError::InvalidPng(
            "missing PNG signature".into(),
        ));
    }

    let mut pos = 8usize;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut color_type = 0u8;
    let mut palette: Vec<Rgb> = Vec::new();
    let mut idat = Vec::new();
    let mut saw_ihdr = false;

    while pos + 8 <= data.len() {
        let len =
            u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
        let kind = &data[pos + 4..pos + 8];
        pos += 8;
        if pos.saturating_add(len).saturating_add(4) > data.len() {
            return Err(ImageExtractError::InvalidPng("truncated chunk".into()));
        }
        let payload = &data[pos..pos + len];
        pos += len + 4; // skip CRC

        match kind {
            b"IHDR" => {
                if payload.len() < 13 {
                    return Err(ImageExtractError::InvalidPng("short IHDR".into()));
                }
                width = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
                height = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]);
                let bit_depth = payload[8];
                color_type = payload[9];
                let interlace = payload[12];
                if width == 0 || height == 0 {
                    return Err(ImageExtractError::InvalidPng("zero dimensions".into()));
                }
                if bit_depth != 8 {
                    return Err(ImageExtractError::InvalidPng(format!(
                        "unsupported bit depth {bit_depth} (only 8-bit PNG supported)"
                    )));
                }
                if interlace != 0 {
                    return Err(ImageExtractError::InvalidPng(
                        "interlaced (Adam7) PNG is not supported".into(),
                    ));
                }
                saw_ihdr = true;
            }
            b"PLTE" => {
                for chunk in payload.as_chunks::<3>().0 {
                    palette.push(Rgb::new(chunk[0], chunk[1], chunk[2]));
                }
            }
            b"IDAT" => idat.extend_from_slice(payload),
            b"IEND" => break,
            _ => {}
        }
    }

    if !saw_ihdr {
        return Err(ImageExtractError::InvalidPng("missing IHDR chunk".into()));
    }

    let bpp: usize = match color_type {
        0 | 3 => 1, // Gray, Indexed
        4 => 2,     // Gray + Alpha
        2 => 3,     // RGB
        6 => 4,     // RGBA
        other => {
            return Err(ImageExtractError::InvalidPng(format!(
                "unsupported color type {other}"
            )));
        }
    };

    let row_bytes = (width as usize)
        .checked_mul(bpp)
        .ok_or_else(|| ImageExtractError::InvalidPng("dimension overflow".into()))?;
    let expected = (row_bytes + 1)
        .checked_mul(height as usize)
        .ok_or_else(|| ImageExtractError::InvalidPng("image size overflow".into()))?;
    if expected > MAX_DECODED_BYTES {
        return Err(ImageExtractError::InvalidPng(
            "decoded PNG exceeds 32 MiB limit".into(),
        ));
    }

    let raw = inflate_zlib(&idat, expected)?;
    if raw.len() < expected {
        return Err(ImageExtractError::InvalidPng(
            "decompressed scanline buffer too short".into(),
        ));
    }

    let mut prev_row = vec![0u8; row_bytes];
    let mut cur_row = vec![0u8; row_bytes];
    let mut pixels = Vec::with_capacity((width as usize) * (height as usize));

    for y in 0..height as usize {
        let row_start = y * (row_bytes + 1);
        let filter = raw[row_start];
        let src = &raw[row_start + 1..row_start + 1 + row_bytes];
        unfilter_row(filter, src, &prev_row, &mut cur_row, bpp)?;

        match color_type {
            0 => {
                for &g in &cur_row {
                    pixels.push(Rgb::new(g, g, g));
                }
            }
            2 => {
                for c in cur_row.as_chunks::<3>().0 {
                    pixels.push(Rgb::new(c[0], c[1], c[2]));
                }
            }
            3 => {
                for &idx in &cur_row {
                    if let Some(&rgb) = palette.get(idx as usize) {
                        pixels.push(rgb);
                    }
                }
            }
            4 => {
                for c in cur_row.as_chunks::<2>().0 {
                    if c[1] > 16 {
                        pixels.push(Rgb::new(c[0], c[0], c[0]));
                    }
                }
            }
            6 => {
                for c in cur_row.as_chunks::<4>().0 {
                    if c[3] > 16 {
                        pixels.push(Rgb::new(c[0], c[1], c[2]));
                    }
                }
            }
            _ => unreachable!(),
        }

        prev_row.copy_from_slice(&cur_row);
    }

    if pixels.is_empty() {
        return Err(ImageExtractError::EmptyImage);
    }
    Ok((width, height, pixels))
}

fn unfilter_row(
    filter: u8,
    src: &[u8],
    prev: &[u8],
    out: &mut [u8],
    bpp: usize,
) -> Result<(), ImageExtractError> {
    match filter {
        0 => out.copy_from_slice(src),
        1 => {
            for i in 0..src.len() {
                let left = if i >= bpp { out[i - bpp] } else { 0 };
                out[i] = src[i].wrapping_add(left);
            }
        }
        2 => {
            for i in 0..src.len() {
                out[i] = src[i].wrapping_add(prev[i]);
            }
        }
        3 => {
            for i in 0..src.len() {
                let left = if i >= bpp { u16::from(out[i - bpp]) } else { 0 };
                let up = u16::from(prev[i]);
                out[i] = src[i].wrapping_add(((left + up) / 2) as u8);
            }
        }
        4 => {
            for i in 0..src.len() {
                let a = if i >= bpp { out[i - bpp] } else { 0 };
                let b = prev[i];
                let c = if i >= bpp { prev[i - bpp] } else { 0 };
                out[i] = src[i].wrapping_add(paeth(a, b, c));
            }
        }
        other => {
            return Err(ImageExtractError::InvalidPng(format!(
                "unknown scanline filter {other}"
            )));
        }
    }
    Ok(())
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let ai = i32::from(a);
    let bi = i32::from(b);
    let ci = i32::from(c);
    let p = ai + bi - ci;
    let pa = (p - ai).abs();
    let pb = (p - bi).abs();
    let pc = (p - ci).abs();
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

// ---------------------------------------------------------------------------
// Minimal pure-safe-Rust zlib / RFC 1951 DEFLATE decompressor
// ---------------------------------------------------------------------------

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

    fn refill(&mut self) {
        while self.bit_count <= 56 && self.byte_pos < self.data.len() {
            self.bit_buf |= u64::from(self.data[self.byte_pos]) << self.bit_count;
            self.byte_pos += 1;
            self.bit_count += 8;
        }
    }

    fn read_bits(&mut self, n: u32) -> Result<u32, ImageExtractError> {
        self.refill();
        if self.bit_count < n {
            return Err(ImageExtractError::InvalidPng(
                "unexpected EOF in deflate stream".into(),
            ));
        }
        let val = (self.bit_buf & ((1u64 << n) - 1)) as u32;
        self.bit_buf >>= n;
        self.bit_count -= n;
        Ok(val)
    }

    fn align_byte(&mut self) {
        let drop = self.bit_count % 8;
        self.bit_buf >>= drop;
        self.bit_count -= drop;
    }

    fn read_byte_aligned(&mut self) -> Result<u8, ImageExtractError> {
        if self.bit_count >= 8 {
            let b = (self.bit_buf & 0xFF) as u8;
            self.bit_buf >>= 8;
            self.bit_count -= 8;
            Ok(b)
        } else if self.byte_pos < self.data.len() {
            let b = self.data[self.byte_pos];
            self.byte_pos += 1;
            Ok(b)
        } else {
            Err(ImageExtractError::InvalidPng(
                "unexpected EOF in stored block".into(),
            ))
        }
    }
}

struct HuffTable {
    max_bits: u8,
    // Canonical lookup grouped by code length: (count_per_len, symbols_sorted)
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl HuffTable {
    fn from_lengths(lengths: &[u8]) -> Result<Self, ImageExtractError> {
        let mut counts = [0u16; 16];
        let mut max_bits = 0u8;
        for &l in lengths {
            if l > 15 {
                return Err(ImageExtractError::InvalidPng(
                    "invalid Huffman code length".into(),
                ));
            }
            if l > 0 {
                counts[l as usize] += 1;
                max_bits = max_bits.max(l);
            }
        }
        let mut offsets = [0usize; 16];
        let mut sum = 0usize;
        for len in 1..=15 {
            offsets[len] = sum;
            sum += counts[len] as usize;
        }
        let mut symbols = vec![0u16; sum];
        for (sym, &l) in lengths.iter().enumerate() {
            if l > 0 {
                let idx = offsets[l as usize];
                symbols[idx] = sym as u16;
                offsets[l as usize] += 1;
            }
        }
        Ok(Self {
            max_bits,
            counts,
            symbols,
        })
    }

    fn decode(&self, reader: &mut BitReader<'_>) -> Result<u16, ImageExtractError> {
        let mut code = 0i32;
        let mut first = 0i32;
        let mut index = 0usize;
        for len in 1..=self.max_bits as usize {
            let bit = reader.read_bits(1)? as i32;
            code |= bit;
            let count = i32::from(self.counts[len]);
            if code - count < first {
                return Ok(self.symbols[index + (code - first) as usize]);
            }
            index += count as usize;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Err(ImageExtractError::InvalidPng(
            "invalid Huffman symbol".into(),
        ))
    }
}

fn inflate_zlib(data: &[u8], max_out: usize) -> Result<Vec<u8>, ImageExtractError> {
    if data.len() < 6 {
        return Err(ImageExtractError::InvalidPng(
            "zlib stream too short".into(),
        ));
    }
    let cmf = data[0];
    let flg = data[1];
    if (cmf & 0x0F) != 8 || ((u16::from(cmf) << 8) + u16::from(flg)) % 31 != 0 {
        return Err(ImageExtractError::InvalidPng("invalid zlib header".into()));
    }
    let mut start = 2usize;
    if (flg & 0x20) != 0 {
        start += 4; // FDICT
    }
    let end = data.len() - 4; // strip Adler-32 trailer
    if start > end {
        return Err(ImageExtractError::InvalidPng(
            "truncated zlib FDICT header".into(),
        ));
    }
    let deflate = &data[start..end];
    inflate_deflate(deflate, max_out)
}

fn inflate_deflate(data: &[u8], max_out: usize) -> Result<Vec<u8>, ImageExtractError> {
    const LEN_BASE: [u16; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const LEN_EXTRA: [u32; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    const DIST_BASE: [u16; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    const DIST_EXTRA: [u32; 30] = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];
    const CODE_LEN_ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];

    let mut reader = BitReader::new(data);
    let mut out = Vec::with_capacity(max_out.min(64 * 1024));

    loop {
        let bfinal = reader.read_bits(1)?;
        let btype = reader.read_bits(2)?;

        match btype {
            0 => {
                // Stored (uncompressed) block.
                reader.align_byte();
                let lo = reader.read_byte_aligned()?;
                let hi = reader.read_byte_aligned()?;
                let nlo = reader.read_byte_aligned()?;
                let nhi = reader.read_byte_aligned()?;
                let len = u16::from_le_bytes([lo, hi]);
                let nlen = u16::from_le_bytes([nlo, nhi]);
                if len != !nlen {
                    return Err(ImageExtractError::InvalidPng(
                        "invalid stored block length".into(),
                    ));
                }
                if out.len().saturating_add(usize::from(len)) > max_out {
                    return Err(ImageExtractError::InvalidPng(
                        "decompressed output exceeds limit".into(),
                    ));
                }
                for _ in 0..len {
                    out.push(reader.read_byte_aligned()?);
                }
            }
            1 | 2 => {
                let (lit_table, dist_table) = if btype == 1 {
                    let mut lit = vec![0u8; 288];
                    for (i, v) in lit.iter_mut().enumerate() {
                        *v = if i <= 143 {
                            8
                        } else if i <= 255 {
                            9
                        } else if i <= 279 {
                            7
                        } else {
                            8
                        };
                    }
                    let dist = vec![5u8; 32];
                    (
                        HuffTable::from_lengths(&lit)?,
                        HuffTable::from_lengths(&dist)?,
                    )
                } else {
                    let hlit = reader.read_bits(5)? as usize + 257;
                    let hdist = reader.read_bits(5)? as usize + 1;
                    let hclen = reader.read_bits(4)? as usize + 4;
                    let mut cl_lens = [0u8; 19];
                    for i in 0..hclen {
                        cl_lens[CODE_LEN_ORDER[i]] = reader.read_bits(3)? as u8;
                    }
                    let cl_table = HuffTable::from_lengths(&cl_lens)?;
                    let total = hlit + hdist;
                    let mut lens = vec![0u8; total];
                    let mut idx = 0usize;
                    while idx < total {
                        let sym = cl_table.decode(&mut reader)?;
                        match sym {
                            0..=15 => {
                                lens[idx] = sym as u8;
                                idx += 1;
                            }
                            16 => {
                                if idx == 0 {
                                    return Err(ImageExtractError::InvalidPng(
                                        "repeat before symbol".into(),
                                    ));
                                }
                                let rep = reader.read_bits(2)? as usize + 3;
                                let prev = lens[idx - 1];
                                for _ in 0..rep {
                                    if idx < total {
                                        lens[idx] = prev;
                                        idx += 1;
                                    }
                                }
                            }
                            17 => {
                                let rep = reader.read_bits(3)? as usize + 3;
                                idx = (idx + rep).min(total);
                            }
                            18 => {
                                let rep = reader.read_bits(7)? as usize + 11;
                                idx = (idx + rep).min(total);
                            }
                            _ => {
                                return Err(ImageExtractError::InvalidPng(
                                    "bad code-length symbol".into(),
                                ));
                            }
                        }
                    }
                    (
                        HuffTable::from_lengths(&lens[..hlit])?,
                        HuffTable::from_lengths(&lens[hlit..])?,
                    )
                };

                loop {
                    let sym = lit_table.decode(&mut reader)?;
                    if sym < 256 {
                        if out.len() >= max_out {
                            return Err(ImageExtractError::InvalidPng(
                                "decompressed output exceeds limit".into(),
                            ));
                        }
                        out.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else {
                        let lidx = (sym - 257) as usize;
                        if lidx >= LEN_BASE.len() {
                            return Err(ImageExtractError::InvalidPng(
                                "invalid length symbol".into(),
                            ));
                        }
                        let length = usize::from(LEN_BASE[lidx])
                            + reader.read_bits(LEN_EXTRA[lidx])? as usize;
                        let dsym = dist_table.decode(&mut reader)? as usize;
                        if dsym >= DIST_BASE.len() {
                            return Err(ImageExtractError::InvalidPng(
                                "invalid distance symbol".into(),
                            ));
                        }
                        let dist = usize::from(DIST_BASE[dsym])
                            + reader.read_bits(DIST_EXTRA[dsym])? as usize;
                        if dist == 0 || dist > out.len() {
                            return Err(ImageExtractError::InvalidPng(
                                "invalid back-reference distance".into(),
                            ));
                        }
                        if out.len().saturating_add(length) > max_out {
                            return Err(ImageExtractError::InvalidPng(
                                "decompressed output exceeds limit".into(),
                            ));
                        }
                        for _ in 0..length {
                            let b = out[out.len() - dist];
                            out.push(b);
                        }
                    }
                }
            }
            _ => {
                return Err(ImageExtractError::InvalidPng(
                    "invalid deflate block type".into(),
                ));
            }
        }

        if bfinal != 0 {
            break;
        }
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in bytes {
            crc ^= u32::from(b);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        !crc
    }

    fn adler32(bytes: &[u8]) -> u32 {
        let (mut a, mut b) = (1u32, 0u32);
        for &x in bytes {
            a = (a + u32::from(x)) % 65_521;
            b = (b + a) % 65_521;
        }
        (b << 16) | a
    }

    fn png_chunk(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(12 + payload.len());
        out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(payload);
        let mut crc_buf = Vec::with_capacity(4 + payload.len());
        crc_buf.extend_from_slice(kind);
        crc_buf.extend_from_slice(payload);
        out.extend_from_slice(&crc32(&crc_buf).to_be_bytes());
        out
    }

    fn build_uncompressed_png(width: u32, height: u32, pixels: &[Rgb]) -> Vec<u8> {
        let mut png = Vec::from(b"\x89PNG\r\n\x1a\n".as_slice());
        let mut ihdr = Vec::with_capacity(13);
        ihdr.extend_from_slice(&width.to_be_bytes());
        ihdr.extend_from_slice(&height.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // 8-bit RGB
        png.extend_from_slice(&png_chunk(b"IHDR", &ihdr));

        let mut raw = Vec::new();
        for y in 0..height as usize {
            raw.push(0); // filter = None
            for x in 0..width as usize {
                let p = pixels[y * width as usize + x];
                raw.extend_from_slice(&[p.r, p.g, p.b]);
            }
        }
        let len = raw.len() as u16;
        let mut zlib = vec![0x78, 0x01, 0x01]; // zlib header + stored final block
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(&raw);
        zlib.extend_from_slice(&adler32(&raw).to_be_bytes());
        png.extend_from_slice(&png_chunk(b"IDAT", &zlib));
        png.extend_from_slice(&png_chunk(b"IEND", &[]));
        png
    }

    #[test]
    fn extracts_dominant_palette_from_png_and_emits_tailwind() {
        let blue = Rgb::new(37, 99, 235);
        let orange = Rgb::new(249, 115, 22);
        let mut pixels = vec![blue; 12];
        pixels.extend(std::iter::repeat_n(orange, 4));
        let png = build_uncompressed_png(4, 4, &pixels);

        let extracted = extract_palette_from_bytes(&png, 2).unwrap();
        assert_eq!(extracted.format, "png");
        assert_eq!(extracted.width, 4);
        assert_eq!(extracted.height, 4);
        assert_eq!(extracted.swatches.len(), 2);
        assert_eq!(extracted.swatches[0].hex, "#2563eb");
        assert!(extracted.swatches[0].oklch_css.starts_with("oklch("));
        assert!(extracted.tailwind_theme.contains("@theme {"));
        assert!(
            extracted
                .tailwind_theme
                .contains("--color-extracted-primary")
        );
    }

    #[test]
    fn rejects_truncated_zlib_fdict_without_panicking() {
        // CMF=0x78, FLG=0x3f -> valid checksum ((0x78<<8)+0x3f)%31 == 0, FDICT bit (0x20) set.
        // Length 8 previously panicked on &data[6..4].
        let short_fdict = [0x78u8, 0x3f, 0, 0, 0, 0, 0, 0];
        let err = inflate_zlib(&short_fdict, 1024).unwrap_err();
        assert!(err.to_string().contains("FDICT"));
    }

    #[test]
    fn gracefully_reports_jpeg_and_webp_offline_fallback() {
        let jpg_err = extract_palette_from_bytes(&[0xFF, 0xD8, 0xFF, 0xE0], 5).unwrap_err();
        assert!(jpg_err.to_string().contains("JPEG"));
        let webp_err = extract_palette_from_bytes(b"RIFF\x00\x00\x00\x00WEBP", 5).unwrap_err();
        assert!(webp_err.to_string().contains("WebP"));
    }
}
