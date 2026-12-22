//! Native Rust WebCrypto, encoding, and URL primitives exposed to QuickJS.
//!
//! All cryptographic digests use the pure-Rust `sha2` crate (`SHA-256`,
//! `SHA-384`, and `SHA-512`), random bytes come from `rand::rngs::OsRng`, and
//! URL resolution uses the WHATWG-compliant `url` crate.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use rand::RngCore as _;
use rand::rngs::OsRng;
use rquickjs::{ArrayBuffer, Ctx, Error, Exception, Function, Object, Result, TypedArray, Value};
use serde::Serialize;
use sha2::{Digest as _, Sha256, Sha384, Sha512};
use url::Url;

/// Maximum bytes allowed per `crypto.getRandomValues` call per WebCrypto spec.
const MAX_RANDOM_BYTES: usize = 65_536;

/// Maximum buffer size accepted by `subtle.digest` and `TextDecoder.decode`
/// to prevent oversized host-side copies.
const MAX_BUFFER_BYTES: usize = 1024 * 1024;

#[derive(Serialize)]
struct ParsedUrlParts {
    href: String,
    origin: String,
    protocol: String,
    username: String,
    password: String,
    host: String,
    hostname: String,
    port: String,
    pathname: String,
    search: String,
    hash: String,
}

/// Computes a cryptographic digest over `data` using native Rust `sha2`.
///
/// Supported algorithms (case-insensitive): `"SHA-256"`, `"SHA-384"`, and
/// `"SHA-512"`. Returns `None` for unsupported algorithm names.
///
/// ```
/// use bs_challenge::crypto::digest_bytes;
///
/// let hash = digest_bytes("SHA-256", b"abc").expect("SHA-256 supported");
/// assert_eq!(hash.len(), 32);
/// assert_eq!(hash[0], 0xba);
/// ```
#[must_use]
pub fn digest_bytes(algorithm: &str, data: &[u8]) -> Option<Vec<u8>> {
    match algorithm.trim().to_ascii_uppercase().as_str() {
        "SHA-256" => Some(Sha256::digest(data).to_vec()),
        "SHA-384" => Some(Sha384::digest(data).to_vec()),
        "SHA-512" => Some(Sha512::digest(data).to_vec()),
        _ => None,
    }
}

fn host_digest<'js>(
    ctx: Ctx<'js>,
    alg: String,
    bytes_obj: Object<'js>,
) -> Result<ArrayBuffer<'js>> {
    let bytes = read_byte_array(&ctx, &bytes_obj)?;
    let digest = digest_bytes(&alg, &bytes).ok_or_else(|| {
        Exception::throw_message(
            &ctx,
            &format!("NotSupportedError: unsupported digest algorithm {alg}"),
        )
    })?;
    ArrayBuffer::new(ctx, digest)
}

fn host_digest_ascii<'js>(
    ctx: Ctx<'js>,
    alg: String,
    ascii: rquickjs::String<'js>,
) -> Result<ArrayBuffer<'js>> {
    let text = ascii.to_string()?;
    let digest = digest_bytes(&alg, text.as_bytes()).ok_or_else(|| {
        Exception::throw_message(
            &ctx,
            &format!("NotSupportedError: unsupported digest algorithm {alg}"),
        )
    })?;
    ArrayBuffer::new(ctx, digest)
}

fn host_utf8_encode<'js>(ctx: Ctx<'js>, text: String) -> Result<TypedArray<'js, u8>> {
    TypedArray::<u8>::new(ctx, text.into_bytes())
}

/// Registers native crypto, base64, UTF-8, and URL helper functions on `ctx`.
pub(crate) fn register_crypto(ctx: &Ctx<'_>) -> Result<()> {
    let globals = ctx.globals();

    globals.set("__beast_digest", Function::new(ctx.clone(), host_digest)?)?;
    globals.set(
        "__beast_digest_ascii",
        Function::new(ctx.clone(), host_digest_ascii)?,
    )?;

    globals.set(
        "__beast_get_random_values",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'_>, target: Object<'_>, elem_bytes: usize, signed: bool| {
                fill_random_values(&ctx, &target, elem_bytes, signed)
            },
        )?,
    )?;

    globals.set(
        "__beast_atob",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, encoded: String| {
            decode_base64_latin1(&encoded).map_err(|msg| {
                Exception::throw_message(&ctx, &format!("InvalidCharacterError: {msg}"))
            })
        })?,
    )?;

    globals.set(
        "__beast_btoa",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, raw: String| {
            encode_latin1_base64(&raw).map_err(|msg| {
                Exception::throw_message(&ctx, &format!("InvalidCharacterError: {msg}"))
            })
        })?,
    )?;

    globals.set(
        "__beast_utf8_encode",
        Function::new(ctx.clone(), host_utf8_encode)?,
    )?;

    globals.set(
        "__beast_utf8_decode",
        Function::new(ctx.clone(), |ctx: Ctx<'_>, bytes_obj: Object<'_>| {
            let bytes = read_byte_array(&ctx, &bytes_obj)?;
            Ok::<String, Error>(String::from_utf8_lossy(&bytes).into_owned())
        })?,
    )?;

    globals.set(
        "__beast_url_parse",
        Function::new(
            ctx.clone(),
            |_ctx: Ctx<'_>, input: String, base: Option<String>| {
                Ok::<Option<String>, Error>(parse_url_parts(&input, base.as_deref()))
            },
        )?,
    )?;

    Ok(())
}

fn read_byte_array(ctx: &Ctx<'_>, obj: &Object<'_>) -> Result<Vec<u8>> {
    let len: u32 = obj.get("length")?;
    if (len as usize) > MAX_BUFFER_BYTES {
        return Err(Exception::throw_message(
            ctx,
            "RangeError: buffer length exceeds sandbox cap",
        ));
    }
    // Cap initial reservation so hostile array-like objects cannot force large upfront host allocs.
    let mut out = Vec::with_capacity((len as usize).min(4096));
    for idx in 0..len {
        let byte: u8 = obj.get(idx)?;
        out.push(byte);
    }
    Ok(out)
}

fn fill_random_values(
    ctx: &Ctx<'_>,
    target: &Object<'_>,
    elem_bytes: usize,
    signed: bool,
) -> Result<()> {
    let len: usize = target.get("length")?;
    let total_bytes = len.saturating_mul(elem_bytes);
    if total_bytes > MAX_RANDOM_BYTES {
        return Err(Exception::throw_message(
            ctx,
            "QuotaExceededError: requested random buffer exceeds 65536 bytes",
        ));
    }
    let mut buf = vec![0u8; total_bytes];
    OsRng.fill_bytes(&mut buf);

    match (elem_bytes, signed) {
        (1, false) => {
            for (idx, &b) in buf.iter().enumerate() {
                target.set(idx as u32, b)?;
            }
        }
        (1, true) => {
            for (idx, &b) in buf.iter().enumerate() {
                target.set(idx as u32, b as i8)?;
            }
        }
        (2, false) => {
            for (idx, chunk) in buf.as_chunks::<2>().0.iter().enumerate() {
                let val = u16::from_le_bytes([chunk[0], chunk[1]]);
                target.set(idx as u32, val)?;
            }
        }
        (2, true) => {
            for (idx, chunk) in buf.as_chunks::<2>().0.iter().enumerate() {
                let val = i16::from_le_bytes([chunk[0], chunk[1]]);
                target.set(idx as u32, val)?;
            }
        }
        (4, false) => {
            for (idx, chunk) in buf.as_chunks::<4>().0.iter().enumerate() {
                let val = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                target.set(idx as u32, val)?;
            }
        }
        (4, true) => {
            for (idx, chunk) in buf.as_chunks::<4>().0.iter().enumerate() {
                let val = i32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                target.set(idx as u32, val)?;
            }
        }
        _ => {
            return Err(Exception::throw_message(
                ctx,
                "TypeMismatchError: unsupported TypedArray element width",
            ));
        }
    }
    Ok(())
}

/// Decodes a Base64 string into a Latin-1 byte string matching Web `atob`.
pub(crate) fn decode_base64_latin1(encoded: &str) -> std::result::Result<String, String> {
    let cleaned: String = encoded
        .chars()
        .filter(|c| !matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c'))
        .collect();
    let padded = match cleaned.len() % 4 {
        0 => cleaned,
        2 => format!("{cleaned}=="),
        3 => format!("{cleaned}="),
        _ => return Err("invalid base64 length".to_string()),
    };
    let bytes = BASE64_STANDARD
        .decode(padded.as_bytes())
        .map_err(|err| err.to_string())?;
    Ok(bytes.into_iter().map(char::from).collect())
}

/// Encodes a Latin-1 string into Base64 matching Web `btoa`.
pub(crate) fn encode_latin1_base64(raw: &str) -> std::result::Result<String, String> {
    let mut bytes = Vec::with_capacity(raw.len());
    for ch in raw.chars() {
        let code = u32::from(ch);
        if code > 0xFF {
            return Err("string contains characters outside Latin-1 range".to_string());
        }
        bytes.push(code as u8);
    }
    Ok(BASE64_STANDARD.encode(bytes))
}

/// Parses `input` (optionally relative to `base`) using WHATWG `url::Url`.
pub(crate) fn parse_url_parts(input: &str, base: Option<&str>) -> Option<String> {
    let parsed = match base {
        Some(base_str) => Url::parse(base_str).ok()?.join(input).ok()?,
        None => Url::parse(input).ok()?,
    };
    let host = parsed.host_str().unwrap_or_default();
    let port = parsed.port().map(|p| p.to_string()).unwrap_or_default();
    let host_with_port = if port.is_empty() {
        host.to_string()
    } else {
        format!("{host}:{port}")
    };
    let origin = parsed.origin().ascii_serialization();
    let pathname = parsed.path().to_string();
    let search = parsed
        .query()
        .filter(|q| !q.is_empty())
        .map(|q| format!("?{q}"))
        .unwrap_or_default();
    let hash = parsed
        .fragment()
        .filter(|f| !f.is_empty())
        .map(|f| format!("#{f}"))
        .unwrap_or_default();

    let parts = ParsedUrlParts {
        href: parsed.to_string(),
        origin,
        protocol: format!("{}:", parsed.scheme()),
        username: parsed.username().to_string(),
        password: parsed.password().unwrap_or_default().to_string(),
        host: host_with_port,
        hostname: host.to_string(),
        port,
        pathname,
        search,
        hash,
    };
    serde_json::to_string(&parts).ok()
}

/// Convenience check exposed for [`Value`] debugging if needed.
#[allow(dead_code)]
fn _is_void(v: &Value<'_>) -> bool {
    v.type_of().is_void()
}
