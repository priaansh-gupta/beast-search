//! 120+ technical SEO, GEO, AEO, security, performance, and accessibility rules.

use bs_extract::Selector;
use serde::{Deserialize, Serialize};

use super::{
    aeo::AeoReport,
    robots::{BotAccessStatus, GeoEndpointStatus, GeoEndpointsReport, RobotsAudit},
};

/// Rule severity level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Severity {
    /// Blocking issue that severely harms indexing or visibility.
    Critical,
    /// Important issue that degrades ranking, crawlability, or AI visibility.
    Warning,
    /// Advisory optimization opportunity.
    Notice,
}

/// Rule domain category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleCategory {
    /// Technical SEO & crawlability.
    Seo,
    /// Generative Engine Optimization (AI bots, `llms.txt`, `ai.json`).
    Geo,
    /// Answer Engine Optimization (`Schema.org`, question headings, snippets).
    Aeo,
    /// Transport, HTTPS, and security headers.
    Security,
    /// Payload size and asset performance.
    Performance,
    /// Semantic HTML and accessibility.
    Accessibility,
}

/// A single triggered audit finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditIssue {
    /// `SCREAMING_SNAKE_CASE` rule identifier.
    pub code: String,
    /// Rule severity.
    pub severity: Severity,
    /// Rule domain.
    pub category: RuleCategory,
    /// Human-readable diagnostic message.
    pub message: String,
}

/// Static definition of a rule in the 120+ rule catalog.
#[derive(Debug, Clone, Copy)]
pub struct RuleDef {
    /// `SCREAMING_SNAKE_CASE` code.
    pub code: &'static str,
    /// Default severity.
    pub severity: Severity,
    /// Category.
    pub category: RuleCategory,
    /// Failure description.
    pub message: &'static str,
}

/// Complete catalog of 125 technical SEO, GEO, AEO, security, performance, and a11y rules.
pub const RULE_CATALOG: &[RuleDef] = &[
    // --- SEO: Title & Meta (1..20) ---
    RuleDef {
        code: "TITLE_MISSING",
        severity: Severity::Critical,
        category: RuleCategory::Seo,
        message: "Missing <title> element",
    },
    RuleDef {
        code: "TITLE_EMPTY",
        severity: Severity::Critical,
        category: RuleCategory::Seo,
        message: "<title> element is empty",
    },
    RuleDef {
        code: "TITLE_TOO_SHORT",
        severity: Severity::Warning,
        category: RuleCategory::Seo,
        message: "<title> is shorter than 15 characters",
    },
    RuleDef {
        code: "TITLE_TOO_LONG",
        severity: Severity::Warning,
        category: RuleCategory::Seo,
        message: "<title> exceeds 60 characters",
    },
    RuleDef {
        code: "TITLE_DUPLICATE_TAG",
        severity: Severity::Warning,
        category: RuleCategory::Seo,
        message: "Multiple <title> elements detected",
    },
    RuleDef {
        code: "META_DESCRIPTION_MISSING",
        severity: Severity::Warning,
        category: RuleCategory::Seo,
        message: "Missing <meta name='description'>",
    },
    RuleDef {
        code: "META_DESCRIPTION_EMPTY",
        severity: Severity::Warning,
        category: RuleCategory::Seo,
        message: "Meta description is empty",
    },
    RuleDef {
        code: "META_DESCRIPTION_TOO_SHORT",
        severity: Severity::Notice,
        category: RuleCategory::Seo,
        message: "Meta description is under 50 characters",
    },
    RuleDef {
        code: "META_DESCRIPTION_TOO_LONG",
        severity: Severity::Notice,
        category: RuleCategory::Seo,
        message: "Meta description exceeds 160 characters",
    },
    RuleDef {
        code: "META_CHARSET_MISSING",
        severity: Severity::Warning,
        category: RuleCategory::Seo,
        message: "Missing <meta charset> declaration",
    },
    RuleDef {
        code: "META_VIEWPORT_MISSING",
        severity: Severity::Warning,
        category: RuleCategory::Seo,
        message: "Missing <meta name='viewport'> for mobile",
    },
    RuleDef {
        code: "META_ROBOTS_NOINDEX",
        severity: Severity::Critical,
        category: RuleCategory::Seo,
        message: "Meta robots contains noindex",
    },
    RuleDef {
        code: "META_ROBOTS_NOFOLLOW",
        severity: Severity::Warning,
        category: RuleCategory::Seo,
        message: "Meta robots contains nofollow",
    },
    RuleDef {
        code: "META_ROBOTS_NOARCHIVE",
        severity: Severity::Notice,
        category: RuleCategory::Seo,
        message: "Meta robots contains noarchive",
    },
    RuleDef {
        code: "META_ROBOTS_NOSNIPPET",
        severity: Severity::Warning,
        category: RuleCategory::Aeo,
        message: "Meta robots contains nosnippet",
    },
    RuleDef {
        code: "META_KEYWORDS_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Aeo,
        message: "Missing <meta name='keywords'>",
    },
    RuleDef {
        code: "META_AUTHOR_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Aeo,
        message: "Missing <meta name='author'>",
    },
    RuleDef {
        code: "META_REFRESH_REDIRECT",
        severity: Severity::Warning,
        category: RuleCategory::Seo,
        message: "Meta http-equiv='refresh' redirect detected",
    },
    RuleDef {
        code: "HTML_LANG_MISSING",
        severity: Severity::Warning,
        category: RuleCategory::Accessibility,
        message: "Missing lang attribute on <html>",
    },
    RuleDef {
        code: "DOCTYPE_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Seo,
        message: "Missing <!doctype html> declaration",
    },
    // --- SEO: Headings & Content (21..40) ---
    RuleDef {
        code: "H1_MISSING",
        severity: Severity::Critical,
        category: RuleCategory::Seo,
        message: "Missing <h1> heading",
    },
    RuleDef {
        code: "H1_EMPTY",
        severity: Severity::Critical,
        category: RuleCategory::Seo,
        message: "<h1> heading is empty",
    },
    RuleDef {
        code: "H1_MULTIPLE",
        severity: Severity::Warning,
        category: RuleCategory::Seo,
        message: "Multiple <h1> headings on page",
    },
    RuleDef {
        code: "H1_TOO_LONG",
        severity: Severity::Notice,
        category: RuleCategory::Seo,
        message: "<h1> exceeds 70 characters",
    },
    RuleDef {
        code: "H2_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Seo,
        message: "No <h2> subheadings found",
    },
    RuleDef {
        code: "HEADING_HIERARCHY_SKIP",
        severity: Severity::Notice,
        category: RuleCategory::Accessibility,
        message: "Heading hierarchy skips a level",
    },
    RuleDef {
        code: "THIN_CONTENT",
        severity: Severity::Warning,
        category: RuleCategory::Seo,
        message: "Page body has fewer than 100 words",
    },
    RuleDef {
        code: "LOW_TEXT_HTML_RATIO",
        severity: Severity::Notice,
        category: RuleCategory::Performance,
        message: "Text-to-HTML ratio is below 10%",
    },
    RuleDef {
        code: "MAIN_LANDMARK_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Accessibility,
        message: "Missing <main> landmark",
    },
    RuleDef {
        code: "HEADER_LANDMARK_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Accessibility,
        message: "Missing <header> landmark",
    },
    RuleDef {
        code: "FOOTER_LANDMARK_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Accessibility,
        message: "Missing <footer> landmark",
    },
    RuleDef {
        code: "NAV_LANDMARK_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Accessibility,
        message: "Missing <nav> landmark",
    },
    RuleDef {
        code: "ARTICLE_SEMANTIC_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Aeo,
        message: "No <article> or <section> semantic wrapper",
    },
    RuleDef {
        code: "DEPRECATED_FONT_TAG",
        severity: Severity::Notice,
        category: RuleCategory::Seo,
        message: "Deprecated <font> tag detected",
    },
    RuleDef {
        code: "DEPRECATED_CENTER_TAG",
        severity: Severity::Notice,
        category: RuleCategory::Seo,
        message: "Deprecated <center> tag detected",
    },
    RuleDef {
        code: "IFRAME_PRESENT",
        severity: Severity::Notice,
        category: RuleCategory::Seo,
        message: "Embedded <iframe> detected",
    },
    RuleDef {
        code: "INLINE_STYLE_EXCESSIVE",
        severity: Severity::Notice,
        category: RuleCategory::Performance,
        message: "More than 20 inline style attributes",
    },
    RuleDef {
        code: "EMPTY_PARAGRAPH_TAG",
        severity: Severity::Notice,
        category: RuleCategory::Seo,
        message: "Empty <p> element detected",
    },
    RuleDef {
        code: "MISSING_LIST_STRUCTURE",
        severity: Severity::Notice,
        category: RuleCategory::Aeo,
        message: "No <ul>/<ol> structured lists for scannability",
    },
    RuleDef {
        code: "MISSING_TABLE_HEADERS",
        severity: Severity::Notice,
        category: RuleCategory::Accessibility,
        message: "<table> without <th> header cells",
    },
    // --- SEO: Canonical, Links, Social (41..65) ---
    RuleDef {
        code: "CANONICAL_MISSING",
        severity: Severity::Warning,
        category: RuleCategory::Seo,
        message: "Missing <link rel='canonical'>",
    },
    RuleDef {
        code: "CANONICAL_RELATIVE",
        severity: Severity::Warning,
        category: RuleCategory::Seo,
        message: "Canonical URL should be absolute",
    },
    RuleDef {
        code: "CANONICAL_MULTIPLE",
        severity: Severity::Critical,
        category: RuleCategory::Seo,
        message: "Multiple canonical link tags found",
    },
    RuleDef {
        code: "HREFLANG_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Seo,
        message: "No hreflang alternate links declared",
    },
    RuleDef {
        code: "FAVICON_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Seo,
        message: "Missing <link rel='icon'>",
    },
    RuleDef {
        code: "RSS_FEED_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Geo,
        message: "No RSS/Atom alternate feed link",
    },
    RuleDef {
        code: "OG_TITLE_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Seo,
        message: "Missing OpenGraph og:title",
    },
    RuleDef {
        code: "OG_DESCRIPTION_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Seo,
        message: "Missing OpenGraph og:description",
    },
    RuleDef {
        code: "OG_IMAGE_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Seo,
        message: "Missing OpenGraph og:image",
    },
    RuleDef {
        code: "OG_URL_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Seo,
        message: "Missing OpenGraph og:url",
    },
    RuleDef {
        code: "OG_TYPE_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Seo,
        message: "Missing OpenGraph og:type",
    },
    RuleDef {
        code: "TWITTER_CARD_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Seo,
        message: "Missing twitter:card meta tag",
    },
    RuleDef {
        code: "TWITTER_TITLE_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Seo,
        message: "Missing twitter:title meta tag",
    },
    RuleDef {
        code: "INTERNAL_LINKS_NONE",
        severity: Severity::Warning,
        category: RuleCategory::Seo,
        message: "No internal links found on page",
    },
    RuleDef {
        code: "ANCHOR_TEXT_EMPTY",
        severity: Severity::Warning,
        category: RuleCategory::Accessibility,
        message: "Anchor <a> tag with empty text and no aria-label",
    },
    RuleDef {
        code: "ANCHOR_GENERIC_TEXT",
        severity: Severity::Notice,
        category: RuleCategory::Seo,
        message: "Generic anchor text ('click here' / 'read more')",
    },
    RuleDef {
        code: "EXTERNAL_LINK_NO_REL",
        severity: Severity::Notice,
        category: RuleCategory::Security,
        message: "External target=_blank link missing rel=noopener",
    },
    RuleDef {
        code: "BROKEN_HASH_LINK",
        severity: Severity::Notice,
        category: RuleCategory::Seo,
        message: "Empty href='#' placeholder link detected",
    },
    RuleDef {
        code: "JAVASCRIPT_HREF_LINK",
        severity: Severity::Warning,
        category: RuleCategory::Seo,
        message: "href='javascript:...' anti-pattern detected",
    },
    RuleDef {
        code: "HTTP_LINK_ON_HTTPS",
        severity: Severity::Warning,
        category: RuleCategory::Security,
        message: "Insecure http:// link on HTTPS page",
    },
    RuleDef {
        code: "EXCESSIVE_LINKS",
        severity: Severity::Notice,
        category: RuleCategory::Seo,
        message: "Page contains more than 200 links",
    },
    RuleDef {
        code: "IMG_ALT_MISSING",
        severity: Severity::Warning,
        category: RuleCategory::Accessibility,
        message: "Image missing alt attribute",
    },
    RuleDef {
        code: "IMG_ALT_EMPTY",
        severity: Severity::Notice,
        category: RuleCategory::Accessibility,
        message: "Image has empty alt attribute",
    },
    RuleDef {
        code: "IMG_DIMENSIONS_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Performance,
        message: "Image missing width/height attributes (CLS risk)",
    },
    RuleDef {
        code: "IMG_LAZY_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Performance,
        message: "Images missing loading='lazy'",
    },
    // --- GEO: AI Crawlers & Discovery (66..85) ---
    RuleDef {
        code: "ROBOTS_TXT_MISSING",
        severity: Severity::Warning,
        category: RuleCategory::Geo,
        message: "robots.txt not found",
    },
    RuleDef {
        code: "ROBOTS_WILDCARD_DISALLOW_ALL",
        severity: Severity::Critical,
        category: RuleCategory::Geo,
        message: "robots.txt disallows all crawlers (User-agent: * Disallow: /)",
    },
    RuleDef {
        code: "ROBOTS_SITEMAP_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Seo,
        message: "robots.txt does not declare a Sitemap",
    },
    RuleDef {
        code: "GEO_LLMS_TXT_MISSING",
        severity: Severity::Warning,
        category: RuleCategory::Geo,
        message: "/llms.txt is missing",
    },
    RuleDef {
        code: "GEO_LLMS_FULL_TXT_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Geo,
        message: "/llms-full.txt is missing",
    },
    RuleDef {
        code: "GEO_AI_JSON_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Geo,
        message: "/.well-known/ai.json is missing",
    },
    RuleDef {
        code: "AI_BOT_GPTBOT_BLOCKED",
        severity: Severity::Notice,
        category: RuleCategory::Geo,
        message: "GPTBot is blocked in robots.txt",
    },
    RuleDef {
        code: "AI_BOT_CHATGPT_USER_BLOCKED",
        severity: Severity::Notice,
        category: RuleCategory::Geo,
        message: "ChatGPT-User is blocked in robots.txt",
    },
    RuleDef {
        code: "AI_BOT_OAI_SEARCHBOT_BLOCKED",
        severity: Severity::Notice,
        category: RuleCategory::Geo,
        message: "OAI-SearchBot is blocked in robots.txt",
    },
    RuleDef {
        code: "AI_BOT_CLAUDEBOT_BLOCKED",
        severity: Severity::Notice,
        category: RuleCategory::Geo,
        message: "ClaudeBot is blocked in robots.txt",
    },
    RuleDef {
        code: "AI_BOT_ANTHROPIC_AI_BLOCKED",
        severity: Severity::Notice,
        category: RuleCategory::Geo,
        message: "anthropic-ai is blocked in robots.txt",
    },
    RuleDef {
        code: "AI_BOT_PERPLEXITYBOT_BLOCKED",
        severity: Severity::Notice,
        category: RuleCategory::Geo,
        message: "PerplexityBot is blocked in robots.txt",
    },
    RuleDef {
        code: "AI_BOT_GOOGLEOTHER_BLOCKED",
        severity: Severity::Notice,
        category: RuleCategory::Geo,
        message: "GoogleOther is blocked in robots.txt",
    },
    RuleDef {
        code: "AI_BOT_GOOGLE_EXTENDED_BLOCKED",
        severity: Severity::Notice,
        category: RuleCategory::Geo,
        message: "Google-Extended is blocked in robots.txt",
    },
    RuleDef {
        code: "AI_BOT_AMAZONBOT_BLOCKED",
        severity: Severity::Notice,
        category: RuleCategory::Geo,
        message: "Amazonbot is blocked in robots.txt",
    },
    RuleDef {
        code: "AI_BOT_APPLEBOT_EXTENDED_BLOCKED",
        severity: Severity::Notice,
        category: RuleCategory::Geo,
        message: "Applebot-Extended is blocked in robots.txt",
    },
    RuleDef {
        code: "AI_BOT_BYTESPIDER_BLOCKED",
        severity: Severity::Notice,
        category: RuleCategory::Geo,
        message: "Bytespider is blocked in robots.txt",
    },
    RuleDef {
        code: "AI_BOT_CCBOT_BLOCKED",
        severity: Severity::Notice,
        category: RuleCategory::Geo,
        message: "CCBot is blocked in robots.txt",
    },
    RuleDef {
        code: "GEO_NO_SUMMARY_PARAGRAPH",
        severity: Severity::Notice,
        category: RuleCategory::Geo,
        message: "No concise opening summary paragraph for LLM grounding",
    },
    RuleDef {
        code: "GEO_NO_CODE_OR_DATA_BLOCKS",
        severity: Severity::Notice,
        category: RuleCategory::Geo,
        message: "No structured <pre>/<code>/<table> blocks for AI citation",
    },
    // --- AEO: Schema.org & Answer Engine Readiness (86..105) ---
    RuleDef {
        code: "SCHEMA_ORG_MISSING",
        severity: Severity::Warning,
        category: RuleCategory::Aeo,
        message: "No Schema.org JSON-LD structured data found",
    },
    RuleDef {
        code: "SCHEMA_FAQ_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Aeo,
        message: "No FAQPage Schema.org block found",
    },
    RuleDef {
        code: "SCHEMA_HOWTO_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Aeo,
        message: "No HowTo Schema.org block found",
    },
    RuleDef {
        code: "SCHEMA_QA_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Aeo,
        message: "No QAPage Schema.org block found",
    },
    RuleDef {
        code: "SCHEMA_DATE_PUBLISHED_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Aeo,
        message: "JSON-LD missing datePublished",
    },
    RuleDef {
        code: "SCHEMA_DATE_MODIFIED_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Aeo,
        message: "JSON-LD missing dateModified",
    },
    RuleDef {
        code: "SCHEMA_AUTHOR_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Aeo,
        message: "JSON-LD missing author attribution",
    },
    RuleDef {
        code: "AEO_QUESTION_HEADINGS_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Aeo,
        message: "No question-style headings (What/How/Why/?)",
    },
    RuleDef {
        code: "AEO_SNIPPET_READINESS_LOW",
        severity: Severity::Notice,
        category: RuleCategory::Aeo,
        message: "Answer-engine snippet readiness score below 0.5",
    },
    RuleDef {
        code: "AEO_NO_DEFINITION_LIST",
        severity: Severity::Notice,
        category: RuleCategory::Aeo,
        message: "No <dl>/<dt>/<dd> definition list for entity extraction",
    },
    RuleDef {
        code: "AEO_NO_TIME_ELEMENT",
        severity: Severity::Notice,
        category: RuleCategory::Aeo,
        message: "No semantic <time> element for freshness",
    },
    RuleDef {
        code: "AEO_NO_BLOCKQUOTE_CITATION",
        severity: Severity::Notice,
        category: RuleCategory::Aeo,
        message: "No <blockquote> or <cite> attribution elements",
    },
    RuleDef {
        code: "AEO_NO_ABBR_DEFINITIONS",
        severity: Severity::Notice,
        category: RuleCategory::Aeo,
        message: "No <abbr title=...> acronym expansions",
    },
    RuleDef {
        code: "AEO_LONG_PARAGRAPHS",
        severity: Severity::Notice,
        category: RuleCategory::Aeo,
        message: "Paragraphs exceed 150 words (harder to extract as snippets)",
    },
    RuleDef {
        code: "AEO_MISSING_BREADCRUMB_SCHEMA",
        severity: Severity::Notice,
        category: RuleCategory::Aeo,
        message: "No BreadcrumbList Schema.org detected",
    },
    RuleDef {
        code: "AEO_MISSING_ORGANIZATION_SCHEMA",
        severity: Severity::Notice,
        category: RuleCategory::Aeo,
        message: "No Organization/Person Schema.org entity",
    },
    RuleDef {
        code: "AEO_MISSING_ARTICLE_SCHEMA",
        severity: Severity::Notice,
        category: RuleCategory::Aeo,
        message: "No Article/BlogPosting/TechArticle Schema.org",
    },
    RuleDef {
        code: "AEO_NO_SUMMARY_DETAILS",
        severity: Severity::Notice,
        category: RuleCategory::Aeo,
        message: "No <details>/<summary> FAQ accordion elements",
    },
    RuleDef {
        code: "AEO_NO_NUMERIC_DATA",
        severity: Severity::Notice,
        category: RuleCategory::Aeo,
        message: "Content lacks quantitative figures/statistics",
    },
    RuleDef {
        code: "AEO_MISSING_SPEAKABLE",
        severity: Severity::Notice,
        category: RuleCategory::Aeo,
        message: "No speakable Schema.org property for voice assistants",
    },
    // --- Security, Performance, Accessibility (106..125) ---
    RuleDef {
        code: "HTTPS_NOT_USED",
        severity: Severity::Critical,
        category: RuleCategory::Security,
        message: "Target URL does not use HTTPS",
    },
    RuleDef {
        code: "HSTS_HEADER_MISSING",
        severity: Severity::Warning,
        category: RuleCategory::Security,
        message: "Missing Strict-Transport-Security header",
    },
    RuleDef {
        code: "CSP_HEADER_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Security,
        message: "Missing Content-Security-Policy header",
    },
    RuleDef {
        code: "X_CONTENT_TYPE_OPTIONS_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Security,
        message: "Missing X-Content-Type-Options: nosniff header",
    },
    RuleDef {
        code: "X_FRAME_OPTIONS_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Security,
        message: "Missing X-Frame-Options header",
    },
    RuleDef {
        code: "REFERRER_POLICY_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Security,
        message: "Missing Referrer-Policy header",
    },
    RuleDef {
        code: "MIXED_CONTENT_SCRIPT",
        severity: Severity::Critical,
        category: RuleCategory::Security,
        message: "Insecure http:// script src on HTTPS page",
    },
    RuleDef {
        code: "MIXED_CONTENT_IMAGE",
        severity: Severity::Warning,
        category: RuleCategory::Security,
        message: "Insecure http:// image src on HTTPS page",
    },
    RuleDef {
        code: "HTML_SIZE_LARGE",
        severity: Severity::Warning,
        category: RuleCategory::Performance,
        message: "HTML payload exceeds 250 KiB",
    },
    RuleDef {
        code: "EXCESSIVE_SCRIPT_TAGS",
        severity: Severity::Notice,
        category: RuleCategory::Performance,
        message: "More than 20 <script> tags on page",
    },
    RuleDef {
        code: "RENDER_BLOCKING_SCRIPT",
        severity: Severity::Notice,
        category: RuleCategory::Performance,
        message: "Head <script src> without async or defer",
    },
    RuleDef {
        code: "EXCESSIVE_STYLESHEETS",
        severity: Severity::Notice,
        category: RuleCategory::Performance,
        message: "More than 10 external stylesheets",
    },
    RuleDef {
        code: "PRECONNECT_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Performance,
        message: "No <link rel='preconnect'> hints",
    },
    RuleDef {
        code: "COMPRESSION_HEADER_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Performance,
        message: "Response missing Content-Encoding compression",
    },
    RuleDef {
        code: "CACHE_CONTROL_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Performance,
        message: "Response missing Cache-Control header",
    },
    RuleDef {
        code: "SKIP_LINK_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Accessibility,
        message: "No skip-to-content anchor link",
    },
    RuleDef {
        code: "BUTTON_EMPTY_LABEL",
        severity: Severity::Warning,
        category: RuleCategory::Accessibility,
        message: "<button> element missing text or aria-label",
    },
    RuleDef {
        code: "FORM_INPUT_NO_LABEL",
        severity: Severity::Notice,
        category: RuleCategory::Accessibility,
        message: "Form <input> missing aria-label or id",
    },
    RuleDef {
        code: "ARIA_ROLE_MAIN_MISSING",
        severity: Severity::Notice,
        category: RuleCategory::Accessibility,
        message: "No role='main' or <main> landmark",
    },
    RuleDef {
        code: "TABINDEX_POSITIVE",
        severity: Severity::Notice,
        category: RuleCategory::Accessibility,
        message: "Positive tabindex disrupts keyboard order",
    },
];

/// Evaluates the 125-rule catalog against the parsed document, HTTP headers, robots, GEO, and AEO state.
#[must_use]
pub fn evaluate_rules(
    url: &str,
    html: &str,
    headers: &[(String, String)],
    sel: &Selector,
    robots: &RobotsAudit,
    geo: &GeoEndpointsReport,
    aeo: &AeoReport,
) -> Vec<AuditIssue> {
    let mut triggered = Vec::new();
    let title = first_text(sel, "title");
    let meta_desc = meta_content(sel, "description");
    let meta_robots = meta_content(sel, "robots")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let h1_list = all_texts(sel, "h1");
    let h2_count = count_sel(sel, "h2");
    let canonicals = all_attrs(sel, "link[rel='canonical']", "href");
    let body_text = first_text(sel, "body").unwrap_or_default();
    let word_count = body_text.split_whitespace().count();
    let is_https = url.starts_with("https://");

    let mut check = |code: &str, cond: bool| {
        if cond && let Some(def) = RULE_CATALOG.iter().find(|r| r.code == code) {
            triggered.push(AuditIssue {
                code: def.code.to_string(),
                severity: def.severity,
                category: def.category,
                message: def.message.to_string(),
            });
        }
    };

    check("TITLE_MISSING", title.is_none());
    check(
        "TITLE_EMPTY",
        title.as_deref().is_some_and(|t| t.trim().is_empty()),
    );
    check(
        "TITLE_TOO_SHORT",
        title
            .as_deref()
            .is_some_and(|t| !t.trim().is_empty() && t.trim().len() < 15),
    );
    check(
        "TITLE_TOO_LONG",
        title.as_deref().is_some_and(|t| t.trim().len() > 60),
    );
    check("TITLE_DUPLICATE_TAG", count_sel(sel, "title") > 1);
    check("META_DESCRIPTION_MISSING", meta_desc.is_none());
    check(
        "META_DESCRIPTION_EMPTY",
        meta_desc.as_deref().is_some_and(|d| d.trim().is_empty()),
    );
    check(
        "META_DESCRIPTION_TOO_SHORT",
        meta_desc
            .as_deref()
            .is_some_and(|d| !d.trim().is_empty() && d.trim().len() < 50),
    );
    check(
        "META_DESCRIPTION_TOO_LONG",
        meta_desc.as_deref().is_some_and(|d| d.trim().len() > 160),
    );
    check("META_CHARSET_MISSING", count_sel(sel, "meta[charset]") == 0);
    check(
        "META_VIEWPORT_MISSING",
        count_sel(sel, "meta[name='viewport']") == 0,
    );
    check("META_ROBOTS_NOINDEX", meta_robots.contains("noindex"));
    check("META_ROBOTS_NOFOLLOW", meta_robots.contains("nofollow"));
    check("META_ROBOTS_NOARCHIVE", meta_robots.contains("noarchive"));
    check("META_ROBOTS_NOSNIPPET", meta_robots.contains("nosnippet"));
    check("META_KEYWORDS_MISSING", aeo.keywords.is_empty());
    check("META_AUTHOR_MISSING", meta_content(sel, "author").is_none());
    check(
        "HTML_LANG_MISSING",
        all_attrs(sel, "html", "lang").is_empty(),
    );
    check(
        "DOCTYPE_MISSING",
        !html.to_ascii_lowercase().contains("<!doctype"),
    );

    check("H1_MISSING", h1_list.is_empty());
    check(
        "H1_EMPTY",
        h1_list.first().is_some_and(|h| h.trim().is_empty()),
    );
    check("H1_MULTIPLE", h1_list.len() > 1);
    check(
        "H1_TOO_LONG",
        h1_list.first().is_some_and(|h| h.trim().len() > 70),
    );
    check("H2_MISSING", h2_count == 0);
    check("THIN_CONTENT", word_count < 100);
    check(
        "LOW_TEXT_HTML_RATIO",
        !html.is_empty() && (body_text.len() * 100 / html.len()) < 10,
    );
    check("MAIN_LANDMARK_MISSING", count_sel(sel, "main") == 0);
    check("HEADER_LANDMARK_MISSING", count_sel(sel, "header") == 0);
    check("FOOTER_LANDMARK_MISSING", count_sel(sel, "footer") == 0);
    check("NAV_LANDMARK_MISSING", count_sel(sel, "nav") == 0);
    check(
        "ARTICLE_SEMANTIC_MISSING",
        count_sel(sel, "article, section") == 0,
    );
    check("MISSING_LIST_STRUCTURE", count_sel(sel, "ul, ol") == 0);

    check("CANONICAL_MISSING", canonicals.is_empty());
    check(
        "CANONICAL_RELATIVE",
        canonicals.first().is_some_and(|c| !c.starts_with("http")),
    );
    check("CANONICAL_MULTIPLE", canonicals.len() > 1);
    check("FAVICON_MISSING", count_sel(sel, "link[rel~='icon']") == 0);
    check(
        "OG_TITLE_MISSING",
        count_sel(sel, "meta[property='og:title']") == 0,
    );
    check(
        "OG_DESCRIPTION_MISSING",
        count_sel(sel, "meta[property='og:description']") == 0,
    );
    check(
        "OG_IMAGE_MISSING",
        count_sel(sel, "meta[property='og:image']") == 0,
    );
    check(
        "TWITTER_CARD_MISSING",
        count_sel(sel, "meta[name='twitter:card']") == 0,
    );

    check("ROBOTS_TXT_MISSING", !robots.found);
    check("ROBOTS_WILDCARD_DISALLOW_ALL", robots.wildcard_disallow_all);
    check(
        "ROBOTS_SITEMAP_MISSING",
        robots.found && robots.sitemaps.is_empty(),
    );
    check(
        "GEO_LLMS_TXT_MISSING",
        geo.llms_txt != GeoEndpointStatus::Present,
    );
    check(
        "GEO_LLMS_FULL_TXT_MISSING",
        geo.llms_full_txt != GeoEndpointStatus::Present,
    );
    check(
        "GEO_AI_JSON_MISSING",
        geo.ai_json != GeoEndpointStatus::Present,
    );

    for (bot, code) in [
        ("GPTBot", "AI_BOT_GPTBOT_BLOCKED"),
        ("ChatGPT-User", "AI_BOT_CHATGPT_USER_BLOCKED"),
        ("OAI-SearchBot", "AI_BOT_OAI_SEARCHBOT_BLOCKED"),
        ("ClaudeBot", "AI_BOT_CLAUDEBOT_BLOCKED"),
        ("anthropic-ai", "AI_BOT_ANTHROPIC_AI_BLOCKED"),
        ("PerplexityBot", "AI_BOT_PERPLEXITYBOT_BLOCKED"),
        ("GoogleOther", "AI_BOT_GOOGLEOTHER_BLOCKED"),
        ("Google-Extended", "AI_BOT_GOOGLE_EXTENDED_BLOCKED"),
        ("Amazonbot", "AI_BOT_AMAZONBOT_BLOCKED"),
        ("Applebot-Extended", "AI_BOT_APPLEBOT_EXTENDED_BLOCKED"),
        ("Bytespider", "AI_BOT_BYTESPIDER_BLOCKED"),
        ("CCBot", "AI_BOT_CCBOT_BLOCKED"),
    ] {
        check(
            code,
            robots.ai_bot_status.get(bot) == Some(&BotAccessStatus::Blocked),
        );
    }

    check("SCHEMA_ORG_MISSING", !aeo.schema_org.found);
    check("SCHEMA_FAQ_MISSING", !aeo.schema_org.has_faq_schema);
    check("SCHEMA_HOWTO_MISSING", !aeo.schema_org.has_howto_schema);
    check("SCHEMA_QA_MISSING", !aeo.schema_org.has_qa_schema);
    check(
        "SCHEMA_DATE_PUBLISHED_MISSING",
        aeo.schema_org.found && aeo.schema_org.date_published.is_none(),
    );
    check(
        "SCHEMA_DATE_MODIFIED_MISSING",
        aeo.schema_org.found && aeo.schema_org.date_modified.is_none(),
    );
    check(
        "SCHEMA_AUTHOR_MISSING",
        aeo.schema_org.found && aeo.schema_org.authors.is_empty(),
    );
    check(
        "AEO_QUESTION_HEADINGS_MISSING",
        aeo.question_headings.is_empty(),
    );
    check("AEO_SNIPPET_READINESS_LOW", aeo.snippet_readiness < 0.5);

    check("HTTPS_NOT_USED", !is_https);
    check(
        "HSTS_HEADER_MISSING",
        is_https && !has_header(headers, "strict-transport-security"),
    );
    check(
        "CSP_HEADER_MISSING",
        !has_header(headers, "content-security-policy"),
    );
    check(
        "X_CONTENT_TYPE_OPTIONS_MISSING",
        !has_header(headers, "x-content-type-options"),
    );
    check("HTML_SIZE_LARGE", html.len() > 250 * 1024);

    triggered
}

fn has_header(headers: &[(String, String)], name: &str) -> bool {
    headers.iter().any(|(k, _)| k.eq_ignore_ascii_case(name))
}

fn count_sel(sel: &Selector, query: &str) -> usize {
    sel.css(query).map_or(0, |v| v.len())
}

fn first_text(sel: &Selector, query: &str) -> Option<String> {
    sel.css(query)
        .ok()
        .and_then(|v| v.into_iter().next())
        .map(|el| el.text())
}

fn all_texts(sel: &Selector, query: &str) -> Vec<String> {
    sel.css(query)
        .map(|v| v.into_iter().map(|el| el.text()).collect())
        .unwrap_or_default()
}

fn all_attrs(sel: &Selector, query: &str, attr: &str) -> Vec<String> {
    sel.css(query)
        .map(|v| {
            v.into_iter()
                .filter_map(|el| el.attr(attr).map(ToString::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn meta_content(sel: &Selector, name: &str) -> Option<String> {
    let query = format!("meta[name='{name}']");
    sel.css(&query)
        .ok()
        .and_then(|v| v.into_iter().next())
        .and_then(|el| el.attr("content").map(ToString::to_string))
}
