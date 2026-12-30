//! CSS3, text, regex, and adaptive element selector API.

use std::sync::Arc;

use bs_core::error::{BeastError, Result};
use regex::RegexBuilder;
use selectors::matching::SelectorCaches;

use crate::adaptive::{ElementSignature, similarity_score};
use crate::css_engine::CompiledSelector;
use crate::element::{ancestor_depth, attrs_alike, first_direct_text};
use crate::parser::{Document, collapse_inline};

pub use crate::element::Element;
pub(crate) use crate::element::select_node_ids;

#[cfg(feature = "adaptive")]
use crate::adaptive::RedbAdaptiveStore;

/// Options controlling [`Selector::find_by_text`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSearchOptions {
    /// Stop after the first matching element.
    pub first_match: bool,
    /// Match substring instead of exact full text.
    pub partial: bool,
    /// Enable case-sensitive matching.
    pub case_sensitive: bool,
    /// Collapse whitespace runs and trim before comparing.
    pub clean_match: bool,
}

impl Default for TextSearchOptions {
    fn default() -> Self {
        Self {
            first_match: false,
            partial: false,
            case_sensitive: false,
            clean_match: true,
        }
    }
}

/// Options controlling [`Selector::find_by_regex`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegexSearchOptions {
    /// Stop after the first matching element.
    pub first_match: bool,
    /// Enable case-sensitive regex matching.
    pub case_sensitive: bool,
    /// Collapse whitespace runs and trim before matching.
    pub clean_match: bool,
}

impl Default for RegexSearchOptions {
    fn default() -> Self {
        Self {
            first_match: false,
            case_sensitive: false,
            clean_match: true,
        }
    }
}

/// HTML selector supporting CSS3 queries, text/regex search,
/// structural similarity, and optional `redb`-backed adaptive relocation.
#[derive(Debug, Clone)]
pub struct Selector {
    doc: Arc<Document>,
    #[cfg(feature = "adaptive")]
    store: Option<Arc<RedbAdaptiveStore>>,
}

impl Selector {
    /// Parses an HTML string and creates a [`Selector`] rooted at the document.
    ///
    /// # Examples
    ///
    /// ```
    /// use bs_extract::selector::Selector;
    ///
    /// let sel = Selector::parse(r#"<div class="item">Alpha</div>"#, "https://example.com/");
    /// let items = sel.css(".item").unwrap();
    /// assert_eq!(items.len(), 1);
    /// assert_eq!(items[0].text(), "Alpha");
    /// ```
    #[must_use]
    pub fn parse(html: &str, url: &str) -> Self {
        Self::from_document(Document::parse_str(html, url))
    }

    /// Decodes raw HTML bytes and creates a [`Selector`].
    #[must_use]
    pub fn parse_bytes(body: &[u8], url: &str, charset: Option<&str>) -> Self {
        Self::from_document(Document::parse(body, url, charset))
    }

    /// Wraps an already-parsed [`Document`].
    #[must_use]
    pub fn from_document(doc: Document) -> Self {
        Self {
            doc: Arc::new(doc),
            #[cfg(feature = "adaptive")]
            store: None,
        }
    }

    /// Attaches a [`RedbAdaptiveStore`] for persistent adaptive relocation.
    #[cfg(feature = "adaptive")]
    #[must_use]
    pub fn with_adaptive_store(mut self, store: Arc<RedbAdaptiveStore>) -> Self {
        self.store = Some(store);
        self
    }

    /// Returns a reference to the underlying [`Document`].
    #[must_use]
    pub fn document(&self) -> &Document {
        &self.doc
    }

    /// Selects all elements matching a CSS3 selector in document order.
    #[optimize(speed)]
    pub fn css(&self, query: &str) -> Result<Vec<Element<'_>>> {
        let compiled = CompiledSelector::parse(query)?;
        let mut caches = SelectorCaches::default();
        let mut out = Vec::new();
        for node in self.doc.tree.nodes() {
            if compiled.matches(node, &mut caches) {
                out.push(Element { node });
            }
        }
        Ok(out)
    }

    /// Selects elements matching `query` and collects their direct text strings.
    ///
    /// Optimized for high-throughput extraction on deep DOM trees.
    pub fn css_texts<'a>(&'a self, query: &str) -> Result<Vec<&'a str>> {
        let compiled = CompiledSelector::parse(query)?;
        let mut caches = SelectorCaches::default();
        let mut out = Vec::new();
        for node in self.doc.tree.nodes() {
            if compiled.matches(node, &mut caches) {
                out.push(first_direct_text(node));
            }
        }
        Ok(out)
    }

    /// Selects elements matching `query`, with optional adaptive `redb` save and relocation fallback.
    #[cfg(feature = "adaptive")]
    pub fn css_adaptive(
        &self,
        query: &str,
        identifier: Option<&str>,
        auto_save: bool,
        min_percentage: f64,
    ) -> Result<Vec<Element<'_>>> {
        let matches = self.css(query)?;
        let key = identifier.unwrap_or(query);
        if !matches.is_empty() {
            if auto_save
                && let Some(store) = self.store.as_ref()
                && let Some(sig) = matches[0].signature()
            {
                store.save(&self.doc.base_url, key, &sig)?;
            }
            return Ok(matches);
        }

        let Some(store) = self.store.as_ref() else {
            return Ok(Vec::new());
        };
        let Some(saved) = store.retrieve(&self.doc.base_url, key)? else {
            return Ok(Vec::new());
        };
        let relocated = self.relocate(&saved, min_percentage);
        if auto_save
            && let Some(first) = relocated.first()
            && let Some(sig) = first.signature()
        {
            store.save(&self.doc.base_url, key, &sig)?;
        }
        Ok(relocated)
    }

    /// Finds elements whose direct text matches `query` according to `opts`.
    #[must_use]
    pub fn find_by_text(&self, query: &str, opts: TextSearchOptions) -> Vec<Element<'_>> {
        let needle = if opts.case_sensitive {
            query.to_owned()
        } else {
            query.to_lowercase()
        };
        let mut out = Vec::new();
        for node in self.doc.tree.nodes() {
            if !node.value().is_element() {
                continue;
            }
            let raw = Element { node }.text();
            if raw.trim().is_empty() {
                continue;
            }
            let cleaned = if opts.clean_match {
                collapse_inline(&raw).trim().to_owned()
            } else {
                raw
            };
            let hay = if opts.case_sensitive {
                cleaned
            } else {
                cleaned.to_lowercase()
            };
            let matched = if opts.partial {
                hay.contains(&needle)
            } else {
                hay == needle
            };
            if matched {
                out.push(Element { node });
                if opts.first_match {
                    break;
                }
            }
        }
        out
    }

    /// Finds elements whose direct text matches `pattern` according to `opts`.
    pub fn find_by_regex(
        &self,
        pattern: &str,
        opts: RegexSearchOptions,
    ) -> Result<Vec<Element<'_>>> {
        let re = RegexBuilder::new(pattern)
            .case_insensitive(!opts.case_sensitive)
            .size_limit(1 << 20)
            .dfa_size_limit(1 << 20)
            .build()
            .map_err(|e| BeastError::ExtractionFailed(format!("invalid regex '{pattern}': {e}")))?;
        let mut out = Vec::new();
        for node in self.doc.tree.nodes() {
            if !node.value().is_element() {
                continue;
            }
            let raw = Element { node }.text();
            if raw.trim().is_empty() {
                continue;
            }
            let hay = if opts.clean_match {
                collapse_inline(&raw).trim().to_owned()
            } else {
                raw
            };
            if re.is_match(&hay) {
                out.push(Element { node });
                if opts.first_match {
                    break;
                }
            }
        }
        Ok(out)
    }

    /// Relocates the highest-scoring element(s) matching `sig` above `min_percentage`.
    #[must_use]
    pub fn relocate(&self, sig: &ElementSignature, min_percentage: f64) -> Vec<Element<'_>> {
        let mut best_score = f64::NEG_INFINITY;
        let mut best: Vec<Element<'_>> = Vec::new();

        for node in self.doc.tree.nodes() {
            let Some(cand_sig) = ElementSignature::from_node(node) else {
                continue;
            };
            let score = similarity_score(sig, &cand_sig);
            if score > best_score {
                best_score = score;
                best.clear();
                best.push(Element { node });
            } else if (score - best_score).abs() < f64::EPSILON {
                best.push(Element { node });
            }
        }

        if best_score >= min_percentage {
            best
        } else {
            Vec::new()
        }
    }

    /// Finds elements at the same tree depth, tag, parent tag, and grandparent tag as `target`
    /// whose attributes meet `similarity_threshold` (`0.0..=1.0`).
    #[must_use]
    pub fn find_similar(
        &self,
        target: Element<'_>,
        similarity_threshold: f64,
        ignore_attrs: &[&str],
    ) -> Vec<Element<'_>> {
        let target_depth = ancestor_depth(target.node);
        let target_sig = target.signature();
        let target_tag = target.tag();
        let target_parent = target.parent().map(|p| p.tag().to_owned());
        let target_grandparent = target
            .parent()
            .and_then(|p| p.parent())
            .map(|g| g.tag().to_owned());

        let Some(t_sig) = target_sig else {
            return Vec::new();
        };

        let mut out = Vec::new();
        for node in self.doc.tree.nodes() {
            if node.id() == target.node.id() {
                continue;
            }
            let Some(el) = node.value().as_element() else {
                continue;
            };
            if el.tag() != target_tag || ancestor_depth(node) != target_depth {
                continue;
            }
            let cand = Element { node };
            if cand.parent().map(|p| p.tag().to_owned()) != target_parent {
                continue;
            }
            if cand
                .parent()
                .and_then(|p| p.parent())
                .map(|g| g.tag().to_owned())
                != target_grandparent
            {
                continue;
            }
            if attrs_alike(&t_sig, node, ignore_attrs, similarity_threshold) {
                out.push(cand);
            }
        }
        out
    }
}

/// Resource bounds enforced when evaluating sandboxed `jaq` JSON queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JqLimits {
    /// Maximum UTF-8 JSON input size in bytes (default: 2 MiB).
    pub max_input_bytes: usize,
    /// Maximum filter expression length in bytes (default: 4 KiB).
    pub max_filter_bytes: usize,
    /// Maximum AST nesting depth allowed during allowlist verification (default: 24).
    pub max_ast_depth: usize,
    /// Maximum number of emitted output values retained (default: 1,000).
    pub max_output_items: usize,
    /// Maximum cumulative serialized JSON output size in bytes (default: 1 MiB).
    pub max_output_bytes: usize,
}

impl Default for JqLimits {
    fn default() -> Self {
        Self {
            max_input_bytes: 2 * 1024 * 1024,
            max_filter_bytes: 4_096,
            max_ast_depth: 24,
            max_output_items: 1_000,
            max_output_bytes: 1024 * 1024,
        }
    }
}

/// Safe pure jq definitions allowlisted from `jaq_core`, `jaq_std`, and `jaq_json`.
/// Explicitly bans `while`, `until`, `repeat`, `recurse`, `combinations`, `range`,
/// `walk`, `flatten`, `paths`, `stderr`, `debug`, `halt`, `halt_error`, and `error`.
const ALLOWED_JQ_DEFS: &[&str] = &[
    "empty",
    "true",
    "false",
    "not",
    "select",
    "tostring",
    "getpath",
    "setpath",
    "delpaths",
    "map",
    "map_values",
    "del",
    "first",
    "last",
    "nth",
    "join",
    "to_entries",
    "from_entries",
    "with_entries",
    "isempty",
    "all",
    "any",
    "null",
    "isboolean",
    "isnumber",
    "isstring",
    "isarray",
    "isobject",
    "nan",
    "infinite",
    "isnan",
    "isinfinite",
    "isnormal",
    "abs",
    "type",
    "values",
    "nulls",
    "booleans",
    "numbers",
    "strings",
    "arrays",
    "objects",
    "iterables",
    "scalars",
    "normals",
    "add",
    "min_by",
    "max_by",
    "min",
    "max",
    "unique_by",
    "unique",
    "keys",
    "in",
    "inside",
    "index",
    "rindex",
    "@json",
];

/// Safe pure native jq filters allowlisted from `jaq_core`, `jaq_std::base_funs`,
/// and `jaq_json`. Strictly excludes `env`, `now`, `halt`, `debug_empty`,
/// `stderr_empty`, `range`, `error_empty`, `path`, and `path_value`.
const ALLOWED_JQ_FUNS: &[&str] = &[
    "keys_unsorted",
    "key_values",
    "first",
    "last",
    "limit",
    "skip",
    "floor",
    "round",
    "ceil",
    "utf8bytelength",
    "explode",
    "implode",
    "ascii_downcase",
    "ascii_upcase",
    "reverse",
    "sort",
    "sort_by",
    "group_by",
    "min_by_or_empty",
    "max_by_or_empty",
    "startswith",
    "endswith",
    "ltrimstr",
    "rtrimstr",
    "trim",
    "ltrim",
    "rtrim",
    "fromjson",
    "tojson",
    "length",
    "contains",
    "has",
    "indices",
    "bsearch",
];

/// Validates a jq filter against the enforceable AST allowlist before compilation.
///
/// Rejects:
/// - `import`/`include`/`module` directives (not valid in a standalone `term`)
/// - `..` (`Term::Recurse`)
/// - `def` local functions (`Term::Def`) — bans all user-defined recursion
/// - `label`/`break` non-local jumps
/// - `while`, `until`, `repeat`, `recurse`, `combinations`, `range`, `walk`,
///   `flatten`, `env`, `now`, `debug`, `stderr`, `halt`, `input`, `inputs`, and
///   any non-allowlisted call target
/// - Filters exceeding `limits.max_filter_bytes` or `limits.max_ast_depth`
pub fn validate_jq_filter(filter: &str, limits: &JqLimits) -> Result<()> {
    let trimmed = filter.trim();
    if trimmed.is_empty() {
        return Err(BeastError::ExtractionFailed(
            "empty jq filter expression".to_string(),
        ));
    }
    if trimmed.len() > limits.max_filter_bytes {
        return Err(BeastError::ExtractionFailed(format!(
            "jq filter exceeds byte limit ({} > {})",
            trimmed.len(),
            limits.max_filter_bytes
        )));
    }
    let ast = jaq_core::load::parse(trimmed, |p| p.term()).ok_or_else(|| {
        BeastError::ExtractionFailed(
            "invalid jq syntax (imports/modules/statements are disallowed)".to_string(),
        )
    })?;
    validate_jq_term(&ast, 0, limits.max_ast_depth)
}

fn validate_jq_term(
    term: &jaq_core::load::parse::Term<&str>,
    depth: usize,
    max_depth: usize,
) -> Result<()> {
    use jaq_core::load::lex::StrPart;
    use jaq_core::load::parse::{BinaryOp, Term};
    use jaq_core::path::Part;

    if depth > max_depth {
        return Err(BeastError::ExtractionFailed(format!(
            "jq AST exceeds max depth ({max_depth})"
        )));
    }

    let next = depth + 1;
    match term {
        Term::Id | Term::Num(_) | Term::Var(_) => Ok(()),
        Term::Recurse => Err(BeastError::ExtractionFailed(
            "jq recursive descent ('..') is disallowed".to_string(),
        )),
        Term::Def(_, _) => Err(BeastError::ExtractionFailed(
            "jq local function definitions ('def') and recursion are disallowed".to_string(),
        )),
        Term::Label(_, _) | Term::Break(_) => Err(BeastError::ExtractionFailed(
            "jq label/break control flow is disallowed".to_string(),
        )),
        Term::Call(name, args) => {
            if !ALLOWED_JQ_DEFS.contains(name) && !ALLOWED_JQ_FUNS.contains(name) {
                return Err(BeastError::ExtractionFailed(format!(
                    "jq function '{name}' is not in the safe allowlist"
                )));
            }
            for arg in args {
                validate_jq_term(arg, next, max_depth)?;
            }
            Ok(())
        }
        Term::Str(fmt, parts) => {
            if let Some(f) = fmt
                && *f != "@json"
            {
                return Err(BeastError::ExtractionFailed(format!(
                    "jq format '{f}' is not in the safe allowlist"
                )));
            }
            for part in parts {
                if let StrPart::Term(inner) = part {
                    validate_jq_term(inner, next, max_depth)?;
                }
            }
            Ok(())
        }
        Term::Arr(inner) => inner
            .as_deref()
            .map_or(Ok(()), |t| validate_jq_term(t, next, max_depth)),
        Term::Obj(entries) => {
            for (k, v) in entries {
                validate_jq_term(k, next, max_depth)?;
                if let Some(val) = v {
                    validate_jq_term(val, next, max_depth)?;
                }
            }
            Ok(())
        }
        Term::Neg(inner) => validate_jq_term(inner, next, max_depth),
        Term::BinOp(lhs, op, rhs) => {
            validate_jq_term(lhs, next, max_depth)?;
            if let BinaryOp::Pipe(Some(pat)) = op {
                validate_jq_pattern(pat, next, max_depth)?;
            }
            validate_jq_term(rhs, next, max_depth)
        }
        Term::Fold(kind, init, pat, args) => {
            if !matches!(*kind, "reduce" | "foreach") {
                return Err(BeastError::ExtractionFailed(format!(
                    "jq fold '{kind}' is disallowed"
                )));
            }
            validate_jq_term(init, next, max_depth)?;
            validate_jq_pattern(pat, next, max_depth)?;
            for arg in args {
                validate_jq_term(arg, next, max_depth)?;
            }
            Ok(())
        }
        Term::TryCatch(body, handler) => {
            validate_jq_term(body, next, max_depth)?;
            handler
                .as_deref()
                .map_or(Ok(()), |h| validate_jq_term(h, next, max_depth))
        }
        Term::IfThenElse(branches, otherwise) => {
            for (cond, body) in branches {
                validate_jq_term(cond, next, max_depth)?;
                validate_jq_term(body, next, max_depth)?;
            }
            otherwise
                .as_deref()
                .map_or(Ok(()), |e| validate_jq_term(e, next, max_depth))
        }
        Term::Path(base, path) => {
            validate_jq_term(base, next, max_depth)?;
            for (part, _opt) in &path.0 {
                match part {
                    Part::Index(idx) => validate_jq_term(idx, next, max_depth)?,
                    Part::Range(start, end) => {
                        if let Some(s) = start {
                            validate_jq_term(s, next, max_depth)?;
                        }
                        if let Some(e) = end {
                            validate_jq_term(e, next, max_depth)?;
                        }
                    }
                }
            }
            Ok(())
        }
    }
}

fn validate_jq_pattern(
    pat: &jaq_core::load::parse::Pattern<&str>,
    depth: usize,
    max_depth: usize,
) -> Result<()> {
    use jaq_core::load::parse::Pattern;

    if depth > max_depth {
        return Err(BeastError::ExtractionFailed(format!(
            "jq pattern exceeds max depth ({max_depth})"
        )));
    }
    match pat {
        Pattern::Var(_) => Ok(()),
        Pattern::Arr(items) => {
            for item in items {
                validate_jq_pattern(item, depth + 1, max_depth)?;
            }
            Ok(())
        }
        Pattern::Obj(entries) => {
            for (k, v) in entries {
                validate_jq_term(k, depth + 1, max_depth)?;
                validate_jq_pattern(v, depth + 1, max_depth)?;
            }
            Ok(())
        }
    }
}

/// Evaluates a sandboxed `jaq` filter against UTF-8 JSON input under `limits`.
///
/// Enforces the AST allowlist (no loops, no recursion, zero I/O), input byte
/// cap, output item count cap, and cumulative output byte cap.
#[optimize(speed)]
pub fn eval_jq(
    json_input: &str,
    filter: &str,
    limits: &JqLimits,
) -> Result<Vec<serde_json::Value>> {
    use jaq_core::load::{Arena, File, Loader};
    use jaq_core::{Compiler, Ctx, Vars, data, unwrap_valr};
    use jaq_json::{Val, read};

    if json_input.len() > limits.max_input_bytes {
        return Err(BeastError::ExtractionFailed(format!(
            "jq input exceeds byte limit ({} > {})",
            json_input.len(),
            limits.max_input_bytes
        )));
    }
    validate_jq_filter(filter, limits)?;

    let input = read::parse_single(json_input.as_bytes())
        .map_err(|e| BeastError::ExtractionFailed(format!("invalid JSON input: {e}")))?;

    let defs = jaq_core::defs()
        .chain(jaq_std::defs())
        .chain(jaq_json::defs())
        .filter(|d| ALLOWED_JQ_DEFS.contains(&d.name));
    let funs = jaq_core::funs()
        .chain(jaq_std::base_funs())
        .chain(jaq_json::funs())
        .filter(|(name, _, _)| ALLOWED_JQ_FUNS.contains(name));

    let loader = Loader::new(defs);
    let arena = Arena::default();
    let modules = loader
        .load(
            &arena,
            File {
                code: filter.trim(),
                path: (),
            },
        )
        .map_err(|errs| BeastError::ExtractionFailed(format!("jq load error: {errs:?}")))?;

    let compiled = Compiler::default()
        .with_funs(funs)
        .compile(modules)
        .map_err(|errs| BeastError::ExtractionFailed(format!("jq compile error: {errs:?}")))?;

    let ctx = Ctx::<data::JustLut<Val>>::new(&compiled.lut, Vars::new([]));
    let mut results = Vec::new();
    let mut out_bytes = 0usize;

    for item in compiled.id.run((ctx, input)).map(unwrap_valr) {
        if results.len() >= limits.max_output_items {
            return Err(BeastError::ExtractionFailed(format!(
                "jq output exceeds item limit ({})",
                limits.max_output_items
            )));
        }
        let val =
            item.map_err(|e| BeastError::ExtractionFailed(format!("jq runtime error: {e}")))?;
        let rendered = val.to_string();
        out_bytes = out_bytes.saturating_add(rendered.len());
        if out_bytes > limits.max_output_bytes {
            return Err(BeastError::ExtractionFailed(format!(
                "jq output exceeds byte limit ({})",
                limits.max_output_bytes
            )));
        }
        let parsed: serde_json::Value = serde_json::from_str(&rendered)
            .map_err(|e| BeastError::ExtractionFailed(format!("jq output JSON error: {e}")))?;
        results.push(parsed);
    }

    Ok(results)
}

/// Evaluates a sandboxed `jaq` filter and returns the first emitted value, if any.
pub fn eval_jq_first(
    json_input: &str,
    filter: &str,
    limits: &JqLimits,
) -> Result<Option<serde_json::Value>> {
    let mut items = eval_jq(json_input, filter, limits)?;
    Ok(items.try_remove(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn find_by_regex_enforces_compile_size_limit() {
        let sel = Selector::parse("<p>hello</p>", "https://example.com/");
        // Huge repetition expansion exceeds the 1 MiB compiled regex limit.
        let huge = "a{1,1000}".repeat(20);
        let err = sel
            .find_by_regex(&huge, RegexSearchOptions::default())
            .expect_err("oversized regex must fail cleanly");
        assert!(matches!(err, BeastError::ExtractionFailed(_)));
    }

    #[test]
    fn jaq_evaluates_safe_filters_and_first() {
        let data = r#"{"items":[{"name":"alpha","price":10},{"name":"beta","price":25}]}"#;
        let out = eval_jq(
            data,
            "[.items[] | select(.price >= 15) | .name]",
            &JqLimits::default(),
        )
        .expect("safe jq filter must succeed");
        assert_eq!(out, vec![json!(["beta"])]);

        let first = eval_jq_first(data, ".items | length", &JqLimits::default())
            .expect("length filter must succeed");
        assert_eq!(first, Some(json!(2)));
    }

    #[test]
    fn jaq_rejects_banned_loops_recursion_and_io() {
        let limits = JqLimits::default();
        for banned in [
            "while(. < 10; . + 1)",
            "until(. > 5; . + 1)",
            "repeat(1)",
            "recurse(.next)",
            "..",
            "def boom: boom; boom",
            "range(0; 1000000)",
            "env",
            "now",
            "debug",
            "stderr",
            "halt",
            "walk(.)",
            "import \"foo\" as bar; .",
        ] {
            let err = validate_jq_filter(banned, &limits)
                .expect_err(&format!("expected rejection for: {banned}"));
            assert!(
                matches!(err, BeastError::ExtractionFailed(_)),
                "unexpected error for {banned}: {err:?}"
            );
        }
    }

    #[test]
    fn jaq_enforces_input_output_and_depth_caps() {
        let input_cap = JqLimits {
            max_input_bytes: 4,
            ..JqLimits::default()
        };
        assert!(eval_jq("{\"a\":1}", ".a", &input_cap).is_err());

        let item_cap = JqLimits {
            max_output_items: 2,
            ..JqLimits::default()
        };
        assert!(eval_jq("[1,2,3]", ".[]", &item_cap).is_err());

        let byte_cap = JqLimits {
            max_output_bytes: 5,
            ..JqLimits::default()
        };
        assert!(eval_jq("{\"k\":\"long value\"}", ".k", &byte_cap).is_err());

        let depth_cap = JqLimits {
            max_ast_depth: 3,
            ..JqLimits::default()
        };
        assert!(validate_jq_filter("[[[[1]]]]", &depth_cap).is_err());
    }
}
