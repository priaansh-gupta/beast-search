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
        code: "OG_IMAGE_SVG",
        severity: Severity::Warning,
        category: RuleCategory::Seo,
        message: "OpenGraph og:image points to an SVG; use raster .png/.jpg/.webp for X, Discord, Slack, and Reddit unfurls",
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
    RuleDef {
        code: "GITHUB_REPO_RAW_DOCS_HINT",
        severity: Severity::Notice,
        category: RuleCategory::Geo,
        message: "GitHub repo shell detected: THIN_CONTENT and HTML_SIZE_LARGE suppressed; audit raw README.md, llms.txt, and server.json directly",
    },
];

fn is_github_repo_root_url(raw: &str) -> bool {
    let Ok(parsed) = url::Url::parse(raw) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    if !host.eq_ignore_ascii_case("github.com") && !host.eq_ignore_ascii_case("www.github.com") {
        return false;
    }
    let segments: Vec<&str> = parsed
        .path_segments()
        .map(|s| s.filter(|seg| !seg.is_empty()).collect())
        .unwrap_or_default();
    if segments.len() != 2 {
        return false;
    }
    let owner = segments[0].to_ascii_lowercase();
    !matches!(
        owner.as_str(),
        "features"
            | "settings"
            | "notifications"
            | "marketplace"
            | "explore"
            | "topics"
            | "collections"
            | "orgs"
            | "sponsors"
            | "about"
            | "pricing"
            | "security"
            | "enterprise"
            | "login"
            | "join"
            | "signup"
            | "search"
            | "pulls"
            | "issues"
    )
}

fn is_og_image_svg(sel: &Selector) -> bool {
    all_attrs(sel, "meta[property='og:image']", "content")
        .into_iter()
        .any(|val| {
            let clean = val
                .trim()
                .to_ascii_lowercase()
                .split(['?', '#'])
                .next()
                .unwrap_or("")
                .to_string();
            clean.ends_with(".svg") || clean.ends_with(".svgz")
        })
}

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
    eval_rules_inner(url, html, headers, sel, robots, geo, aeo, None)
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn eval_rules_inner(
    url: &str,
    html: &str,
    headers: &[(String, String)],
    sel: &Selector,
    robots: &RobotsAudit,
    geo: &GeoEndpointsReport,
    aeo: &AeoReport,
    mut evaluated: Option<&mut Vec<&'static str>>,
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
    let is_github_repo = is_github_repo_root_url(url);

    let mut check = |code: &'static str, cond: bool| {
        if let Some(ref mut seen) = evaluated {
            seen.push(code);
        }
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
    let has_meta_refresh = sel.css("meta[http-equiv]").is_ok_and(|els| {
        els.into_iter().any(|el| {
            el.attr("http-equiv")
                .is_some_and(|v| v.trim().eq_ignore_ascii_case("refresh"))
        })
    });
    check("META_REFRESH_REDIRECT", has_meta_refresh);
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
    check("HEADING_HIERARCHY_SKIP", has_heading_skip(sel));
    check("THIN_CONTENT", !is_github_repo && word_count < 100);
    check("GITHUB_REPO_RAW_DOCS_HINT", is_github_repo);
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
    check("DEPRECATED_FONT_TAG", count_sel(sel, "font") > 0);
    check("DEPRECATED_CENTER_TAG", count_sel(sel, "center") > 0);
    check("IFRAME_PRESENT", count_sel(sel, "iframe") > 0);
    check("INLINE_STYLE_EXCESSIVE", count_sel(sel, "[style]") > 20);
    let paragraphs = all_texts(sel, "p");
    let has_empty_p = paragraphs.iter().any(|p| p.trim().is_empty());
    let has_summary_p = paragraphs.iter().any(|p| {
        let wc = p.split_whitespace().count();
        (15..=80).contains(&wc)
    });
    let has_long_p = paragraphs
        .iter()
        .any(|p| p.split_whitespace().count() > 150);
    check("EMPTY_PARAGRAPH_TAG", has_empty_p);
    check("MISSING_LIST_STRUCTURE", count_sel(sel, "ul, ol") == 0);
    check(
        "MISSING_TABLE_HEADERS",
        count_sel(sel, "table") > 0 && count_sel(sel, "table th") == 0,
    );

    check("CANONICAL_MISSING", canonicals.is_empty());
    check(
        "CANONICAL_RELATIVE",
        canonicals.first().is_some_and(|c| !c.starts_with("http")),
    );
    check("CANONICAL_MULTIPLE", canonicals.len() > 1);
    let links_rel = sel.css("link[rel]").unwrap_or_default();
    let has_hreflang = links_rel.iter().any(|el| {
        el.attr("rel").is_some_and(|r| {
            r.split_ascii_whitespace()
                .any(|t| t.eq_ignore_ascii_case("alternate"))
        }) && el.attr("hreflang").is_some_and(|h| !h.trim().is_empty())
    });
    let has_rss_feed = links_rel.iter().any(|el| {
        el.attr("rel").is_some_and(|r| {
            r.split_ascii_whitespace()
                .any(|t| t.eq_ignore_ascii_case("alternate"))
        }) && el.attr("type").is_some_and(|t| {
            let lower = t.trim().to_ascii_lowercase();
            lower.contains("application/rss+xml") || lower.contains("application/atom+xml")
        })
    });
    let stylesheet_count = links_rel
        .iter()
        .filter(|el| {
            el.attr("rel").is_some_and(|r| {
                r.split_ascii_whitespace()
                    .any(|t| t.eq_ignore_ascii_case("stylesheet"))
            })
        })
        .count();
    let has_preconnect = links_rel.iter().any(|el| {
        el.attr("rel").is_some_and(|r| {
            r.split_ascii_whitespace()
                .any(|t| t.eq_ignore_ascii_case("preconnect"))
        })
    });
    check("HREFLANG_MISSING", !has_hreflang);
    check("FAVICON_MISSING", count_sel(sel, "link[rel~='icon']") == 0);
    check("RSS_FEED_MISSING", !has_rss_feed);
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
    check("OG_IMAGE_SVG", is_og_image_svg(sel));
    check(
        "OG_URL_MISSING",
        count_sel(sel, "meta[property='og:url']") == 0,
    );
    check(
        "OG_TYPE_MISSING",
        count_sel(sel, "meta[property='og:type']") == 0,
    );
    check(
        "TWITTER_CARD_MISSING",
        count_sel(sel, "meta[name='twitter:card']") == 0,
    );
    check(
        "TWITTER_TITLE_MISSING",
        count_sel(sel, "meta[name='twitter:title']") == 0,
    );

    let anchor_stats = inspect_anchors(url, is_https, sel);
    check("INTERNAL_LINKS_NONE", !anchor_stats.has_internal_link);
    check("ANCHOR_TEXT_EMPTY", anchor_stats.has_empty_anchor);
    check("ANCHOR_GENERIC_TEXT", anchor_stats.has_generic_anchor);
    check("EXTERNAL_LINK_NO_REL", anchor_stats.has_external_no_rel);
    check("BROKEN_HASH_LINK", anchor_stats.has_broken_hash);
    check("JAVASCRIPT_HREF_LINK", anchor_stats.has_js_href);
    check("HTTP_LINK_ON_HTTPS", anchor_stats.has_http_link);
    check("EXCESSIVE_LINKS", anchor_stats.total_links > 200);

    let img_stats = inspect_images(is_https, sel);
    check("IMG_ALT_MISSING", img_stats.has_alt_missing);
    check("IMG_ALT_EMPTY", img_stats.has_alt_empty);
    check("IMG_DIMENSIONS_MISSING", img_stats.has_dimensions_missing);
    check("IMG_LAZY_MISSING", img_stats.has_lazy_missing);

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

    check("GEO_NO_SUMMARY_PARAGRAPH", !has_summary_p);
    check(
        "GEO_NO_CODE_OR_DATA_BLOCKS",
        count_sel(sel, "pre, code, table") == 0,
    );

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
    check("AEO_NO_DEFINITION_LIST", count_sel(sel, "dl") == 0);
    check("AEO_NO_TIME_ELEMENT", count_sel(sel, "time") == 0);
    check(
        "AEO_NO_BLOCKQUOTE_CITATION",
        count_sel(sel, "blockquote, cite") == 0,
    );
    check(
        "AEO_NO_ABBR_DEFINITIONS",
        count_sel(sel, "abbr[title]") == 0,
    );
    check("AEO_LONG_PARAGRAPHS", has_long_p);
    check(
        "AEO_MISSING_BREADCRUMB_SCHEMA",
        !aeo.schema_org.types.iter().any(|t| t == "BreadcrumbList"),
    );
    check(
        "AEO_MISSING_ORGANIZATION_SCHEMA",
        !aeo.schema_org
            .types
            .iter()
            .any(|t| matches!(t.as_str(), "Organization" | "Person")),
    );
    check(
        "AEO_MISSING_ARTICLE_SCHEMA",
        !aeo.schema_org.types.iter().any(|t| {
            matches!(
                t.as_str(),
                "Article" | "BlogPosting" | "TechArticle" | "NewsArticle"
            )
        }),
    );
    check(
        "AEO_NO_SUMMARY_DETAILS",
        count_sel(sel, "details") == 0 || count_sel(sel, "summary") == 0,
    );
    let has_numeric_data = body_text.bytes().any(|b| b.is_ascii_digit())
        || sel.css("p, li, td, th").is_ok_and(|els| {
            els.iter()
                .any(|e| e.text().bytes().any(|b| b.is_ascii_digit()))
        });
    check("AEO_NO_NUMERIC_DATA", !has_numeric_data);
    let has_speakable = sel
        .css("script[type='application/ld+json']")
        .is_ok_and(|els| {
            els.into_iter()
                .any(|el| el.text().contains("\"speakable\""))
        });
    check("AEO_MISSING_SPEAKABLE", !has_speakable);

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
    check(
        "X_FRAME_OPTIONS_MISSING",
        !has_header(headers, "x-frame-options"),
    );
    check(
        "REFERRER_POLICY_MISSING",
        !has_header(headers, "referrer-policy"),
    );
    let has_mixed_script = is_https
        && sel.css("script[src]").is_ok_and(|els| {
            els.into_iter().any(|el| {
                el.attr("src")
                    .is_some_and(|s| s.trim().to_ascii_lowercase().starts_with("http://"))
            })
        });
    check("MIXED_CONTENT_SCRIPT", has_mixed_script);
    check("MIXED_CONTENT_IMAGE", img_stats.has_mixed_content);
    check(
        "HTML_SIZE_LARGE",
        !is_github_repo && html.len() > 250 * 1024,
    );
    check("EXCESSIVE_SCRIPT_TAGS", count_sel(sel, "script") > 20);
    let has_render_blocking_script = sel.css("head script[src]").is_ok_and(|els| {
        els.into_iter().any(|el| {
            el.attr("async").is_none()
                && el.attr("defer").is_none()
                && !el
                    .attr("type")
                    .is_some_and(|t| t.trim().eq_ignore_ascii_case("module"))
        })
    });
    check("RENDER_BLOCKING_SCRIPT", has_render_blocking_script);
    check("EXCESSIVE_STYLESHEETS", stylesheet_count > 10);
    check("PRECONNECT_MISSING", !has_preconnect);
    check(
        "COMPRESSION_HEADER_MISSING",
        !has_header(headers, "content-encoding"),
    );
    check(
        "CACHE_CONTROL_MISSING",
        !has_header(headers, "cache-control"),
    );

    check("SKIP_LINK_MISSING", !anchor_stats.has_skip_link);
    let has_empty_button = sel.css("button").is_ok_and(|els| {
        els.into_iter().any(|el| {
            el.text().trim().is_empty()
                && el.attr("aria-label").is_none_or(|v| v.trim().is_empty())
                && el
                    .attr("aria-labelledby")
                    .is_none_or(|v| v.trim().is_empty())
        })
    });
    check("BUTTON_EMPTY_LABEL", has_empty_button);
    let has_unlabeled_input = sel.css("input").is_ok_and(|els| {
        els.into_iter().any(|el| {
            let input_type = el
                .attr("type")
                .unwrap_or("text")
                .trim()
                .to_ascii_lowercase();
            if matches!(
                input_type.as_str(),
                "hidden" | "submit" | "button" | "reset" | "image"
            ) {
                return false;
            }
            el.attr("aria-label").is_none_or(|v| v.trim().is_empty())
                && el.attr("id").is_none_or(|v| v.trim().is_empty())
        })
    });
    check("FORM_INPUT_NO_LABEL", has_unlabeled_input);
    check(
        "ARIA_ROLE_MAIN_MISSING",
        count_sel(sel, "main") == 0 && count_sel(sel, "[role='main']") == 0,
    );
    let has_positive_tabindex = sel.css("[tabindex]").is_ok_and(|els| {
        els.into_iter().any(|el| {
            el.attr("tabindex")
                .and_then(|v| v.trim().parse::<i32>().ok())
                .is_some_and(|n| n > 0)
        })
    });
    check("TABINDEX_POSITIVE", has_positive_tabindex);

    triggered
}

#[derive(Default)]
struct AnchorStats {
    total_links: usize,
    has_internal_link: bool,
    has_empty_anchor: bool,
    has_generic_anchor: bool,
    has_external_no_rel: bool,
    has_broken_hash: bool,
    has_js_href: bool,
    has_http_link: bool,
    has_skip_link: bool,
}

fn inspect_anchors(url: &str, is_https: bool, sel: &Selector) -> AnchorStats {
    let mut stats = AnchorStats::default();
    let Ok(anchors) = sel.css("a") else {
        return stats;
    };
    let base_url = url::Url::parse(url).ok();
    let base_host = base_url.as_ref().and_then(url::Url::host_str);

    for a in anchors {
        stats.total_links += 1;
        let text = a.text().trim().to_ascii_lowercase();
        let aria_label = a.attr("aria-label").unwrap_or("").trim();
        let href_opt = a.attr("href").map(str::trim);

        if href_opt.is_some() && text.is_empty() && aria_label.is_empty() {
            stats.has_empty_anchor = true;
        }
        if matches!(
            text.as_str(),
            "click here" | "read more" | "learn more" | "here" | "more" | "link"
        ) {
            stats.has_generic_anchor = true;
        }

        let Some(href) = href_opt else {
            continue;
        };
        if href == "#" {
            stats.has_broken_hash = true;
        }
        let lower_href = href.to_ascii_lowercase();
        if lower_href.starts_with("javascript:") {
            stats.has_js_href = true;
            continue;
        }
        if is_https && lower_href.starts_with("http://") {
            stats.has_http_link = true;
        }
        if href.starts_with('#')
            && href.len() > 1
            && (text.contains("skip") || aria_label.to_ascii_lowercase().contains("skip"))
        {
            stats.has_skip_link = true;
        }

        if let Some(base) = &base_url
            && let Ok(resolved) = base.join(href)
            && matches!(resolved.scheme(), "http" | "https")
        {
            if resolved.host_str() == base_host {
                if !href.starts_with('#') {
                    stats.has_internal_link = true;
                }
            } else if a
                .attr("target")
                .is_some_and(|t| t.trim().eq_ignore_ascii_case("_blank"))
            {
                let has_noopener = a.attr("rel").is_some_and(|r| {
                    r.split_ascii_whitespace().any(|tok| {
                        tok.eq_ignore_ascii_case("noopener")
                            || tok.eq_ignore_ascii_case("noreferrer")
                    })
                });
                if !has_noopener {
                    stats.has_external_no_rel = true;
                }
            }
        }
    }
    stats
}

#[derive(Default)]
struct ImageStats {
    has_alt_missing: bool,
    has_alt_empty: bool,
    has_dimensions_missing: bool,
    has_lazy_missing: bool,
    has_mixed_content: bool,
}

fn inspect_images(is_https: bool, sel: &Selector) -> ImageStats {
    let mut stats = ImageStats::default();
    let Ok(images) = sel.css("img") else {
        return stats;
    };
    for img in images {
        match img.attr("alt") {
            None => stats.has_alt_missing = true,
            Some(a) if a.trim().is_empty() => stats.has_alt_empty = true,
            _ => {}
        }
        if img.attr("width").is_none_or(|w| w.trim().is_empty())
            || img.attr("height").is_none_or(|h| h.trim().is_empty())
        {
            stats.has_dimensions_missing = true;
        }
        if img
            .attr("loading")
            .is_none_or(|l| !l.trim().eq_ignore_ascii_case("lazy"))
        {
            stats.has_lazy_missing = true;
        }
        if is_https
            && img
                .attr("src")
                .is_some_and(|s| s.trim().to_ascii_lowercase().starts_with("http://"))
        {
            stats.has_mixed_content = true;
        }
    }
    stats
}

fn has_heading_skip(sel: &Selector) -> bool {
    let Ok(headings) = sel.css("h1, h2, h3, h4, h5, h6") else {
        return false;
    };
    let mut prev_level: Option<u8> = None;
    for h in headings {
        let level = match h.tag() {
            "h1" => Some(1),
            "h2" => Some(2),
            "h3" => Some(3),
            "h4" => Some(4),
            "h5" => Some(5),
            "h6" => Some(6),
            _ => None,
        };
        if let (Some(prev), Some(curr)) = (prev_level, level)
            && curr > prev + 1
        {
            return true;
        }
        if level.is_some() {
            prev_level = level;
        }
    }
    false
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

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::*;
    use crate::audit::aeo::analyze_aeo;

    #[test]
    fn evaluate_rules_covers_entire_rule_catalog() {
        let html = "<!doctype html><html lang='en'><head><title>Example</title></head><body><h1>Hi</h1></body></html>";
        let sel = Selector::parse_bytes(html.as_bytes(), "https://example.com/", None);
        let robots = RobotsAudit {
            found: true,
            wildcard_disallow_all: false,
            ai_bot_status: BTreeMap::new(),
            sitemaps: Vec::new(),
        };
        let geo = GeoEndpointsReport {
            llms_txt: GeoEndpointStatus::Missing,
            llms_full_txt: GeoEndpointStatus::Missing,
            ai_json: GeoEndpointStatus::Missing,
        };
        let aeo = analyze_aeo(&sel);

        let mut evaluated = Vec::new();
        let _ = eval_rules_inner(
            "https://example.com/",
            html,
            &[],
            &sel,
            &robots,
            &geo,
            &aeo,
            Some(&mut evaluated),
        );

        let catalog_codes: BTreeSet<&str> = RULE_CATALOG.iter().map(|r| r.code).collect();
        let evaluated_codes: BTreeSet<&str> = evaluated.iter().copied().collect();

        assert_eq!(catalog_codes.len(), RULE_CATALOG.len());
        assert_eq!(
            evaluated.len(),
            evaluated_codes.len(),
            "duplicate rule evaluation detected"
        );

        let missing: Vec<&str> = catalog_codes
            .difference(&evaluated_codes)
            .copied()
            .collect();
        let extra: Vec<&str> = evaluated_codes
            .difference(&catalog_codes)
            .copied()
            .collect();
        assert!(
            missing.is_empty(),
            "unevaluated RULE_CATALOG codes: {missing:?}"
        );
        assert!(extra.is_empty(), "unknown evaluated codes: {extra:?}");
    }

    #[test]
    fn newly_wired_rules_trigger_on_bad_html_and_clear_on_good_html() {
        let bad_html = r##"<html><head>
            <meta http-equiv="refresh" content="5;url=https://other.example/">
            <script src="https://example.com/blocking.js"></script>
            <script src="http://insecure.example/script.js"></script>
        </head><body>
            <h1>Title</h1>
            <h3>Skipped</h3>
            <font color="red">Old</font>
            <center>Centered</center>
            <iframe src="https://embed.example/"></iframe>
            <p></p>
            <table><tr><td>Cell</td></tr></table>
            <a href="#"></a>
            <a href="javascript:void(0)">click here</a>
            <a href="http://insecure.example/page" target="_blank">External</a>
            <img src="http://insecure.example/img.png">
            <img src="https://example.com/empty.png" alt="">
            <button></button>
            <input type="text">
            <div tabindex="3">Bad tab order</div>
        </body></html>"##;

        let sel = Selector::parse_bytes(bad_html.as_bytes(), "https://example.com/", None);
        let robots = RobotsAudit {
            found: true,
            wildcard_disallow_all: false,
            ai_bot_status: BTreeMap::new(),
            sitemaps: Vec::new(),
        };
        let geo = GeoEndpointsReport {
            llms_txt: GeoEndpointStatus::Missing,
            llms_full_txt: GeoEndpointStatus::Missing,
            ai_json: GeoEndpointStatus::Missing,
        };
        let aeo = analyze_aeo(&sel);
        let issues = evaluate_rules(
            "https://example.com/",
            bad_html,
            &[],
            &sel,
            &robots,
            &geo,
            &aeo,
        );
        let codes: BTreeSet<&str> = issues.iter().map(|i| i.code.as_str()).collect();

        for expected in [
            "META_REFRESH_REDIRECT",
            "HEADING_HIERARCHY_SKIP",
            "DEPRECATED_FONT_TAG",
            "DEPRECATED_CENTER_TAG",
            "IFRAME_PRESENT",
            "EMPTY_PARAGRAPH_TAG",
            "MISSING_TABLE_HEADERS",
            "HREFLANG_MISSING",
            "RSS_FEED_MISSING",
            "OG_URL_MISSING",
            "OG_TYPE_MISSING",
            "TWITTER_TITLE_MISSING",
            "INTERNAL_LINKS_NONE",
            "ANCHOR_TEXT_EMPTY",
            "ANCHOR_GENERIC_TEXT",
            "EXTERNAL_LINK_NO_REL",
            "BROKEN_HASH_LINK",
            "JAVASCRIPT_HREF_LINK",
            "HTTP_LINK_ON_HTTPS",
            "IMG_ALT_MISSING",
            "IMG_ALT_EMPTY",
            "IMG_DIMENSIONS_MISSING",
            "IMG_LAZY_MISSING",
            "GEO_NO_SUMMARY_PARAGRAPH",
            "AEO_NO_DEFINITION_LIST",
            "AEO_NO_TIME_ELEMENT",
            "AEO_NO_BLOCKQUOTE_CITATION",
            "AEO_NO_ABBR_DEFINITIONS",
            "AEO_MISSING_BREADCRUMB_SCHEMA",
            "AEO_MISSING_ORGANIZATION_SCHEMA",
            "AEO_MISSING_ARTICLE_SCHEMA",
            "AEO_NO_SUMMARY_DETAILS",
            "AEO_NO_NUMERIC_DATA",
            "AEO_MISSING_SPEAKABLE",
            "X_FRAME_OPTIONS_MISSING",
            "REFERRER_POLICY_MISSING",
            "MIXED_CONTENT_SCRIPT",
            "MIXED_CONTENT_IMAGE",
            "RENDER_BLOCKING_SCRIPT",
            "PRECONNECT_MISSING",
            "COMPRESSION_HEADER_MISSING",
            "CACHE_CONTROL_MISSING",
            "SKIP_LINK_MISSING",
            "BUTTON_EMPTY_LABEL",
            "FORM_INPUT_NO_LABEL",
            "ARIA_ROLE_MAIN_MISSING",
            "TABINDEX_POSITIVE",
        ] {
            assert!(
                codes.contains(expected),
                "expected rule {expected} to trigger"
            );
        }

        let good_html = r##"<!doctype html><html lang="en"><head>
            <meta charset="utf-8">
            <meta name="viewport" content="width=device-width, initial-scale=1">
            <title>Clean Example Site Title</title>
            <meta name="description" content="A clean, well-structured example page designed to satisfy all technical SEO, GEO, AEO, security, performance, and accessibility rules.">
            <meta name="author" content="Beast Search">
            <meta property="og:title" content="Clean Example">
            <meta property="og:description" content="Clean description">
            <meta property="og:image" content="https://example.com/og.png">
            <meta property="og:url" content="https://example.com/">
            <meta property="og:type" content="article">
            <meta name="twitter:card" content="summary_large_image">
            <meta name="twitter:title" content="Clean Example">
            <link rel="canonical" href="https://example.com/">
            <link rel="icon" href="/favicon.ico">
            <link rel="alternate" hreflang="en" href="https://example.com/">
            <link rel="alternate" type="application/rss+xml" href="/feed.xml">
            <link rel="preconnect" href="https://cdn.example.com">
            <script src="https://example.com/app.js" defer></script>
            <script type="application/ld+json">{"@context":"https://schema.org","@graph":[{"@type":"Article","datePublished":"2026-01-01","dateModified":"2026-01-02","author":{"name":"Beast"},"speakable":{"cssSelector":["h1"]}},{"@type":"Organization","name":"Beast"},{"@type":"BreadcrumbList"}]}</script>
        </head><body>
            <a href="#main-content">Skip to content</a>
            <header><nav><a href="/about">About us</a></nav></header>
            <main id="main-content">
                <h1>Clean Heading</h1>
                <h2>What is Beast Search?</h2>
                <p>Beast Search provides fast, zero-key web search and auditing across 125 rules in 2026 with deterministic JSON output, clean HTML analysis, and structured metadata validation for modern sites.</p>
                <pre><code>bs audit https://example.com/</code></pre>
                <table><tr><th>Metric</th></tr><tr><td>100</td></tr></table>
                <ul><li>Item one</li></ul>
                <dl><dt>SEO</dt><dd>Search Engine Optimization</dd></dl>
                <time datetime="2026-01-01">Jan 1, 2026</time>
                <blockquote><cite>Example Docs</cite></blockquote>
                <abbr title="Answer Engine Optimization">AEO</abbr>
                <details><summary>Question?</summary><p>Answer.</p></details>
                <img src="https://example.com/hero.png" alt="Hero image" width="800" height="600" loading="lazy">
                <a href="https://external.example/" target="_blank" rel="noopener">External Docs</a>
                <button type="button">Submit</button>
                <input id="email" type="email" aria-label="Email address">
            </main>
            <footer>Footer</footer>
        </body></html>"##;

        let good_headers = vec![
            (
                "strict-transport-security".to_string(),
                "max-age=31536000".to_string(),
            ),
            (
                "content-security-policy".to_string(),
                "default-src 'self'".to_string(),
            ),
            ("x-content-type-options".to_string(), "nosniff".to_string()),
            ("x-frame-options".to_string(), "DENY".to_string()),
            (
                "referrer-policy".to_string(),
                "strict-origin-when-cross-origin".to_string(),
            ),
            ("content-encoding".to_string(), "br".to_string()),
            (
                "cache-control".to_string(),
                "public, max-age=3600".to_string(),
            ),
        ];
        let good_sel = Selector::parse_bytes(good_html.as_bytes(), "https://example.com/", None);
        let good_aeo = analyze_aeo(&good_sel);
        let good_issues = evaluate_rules(
            "https://example.com/",
            good_html,
            &good_headers,
            &good_sel,
            &robots,
            &geo,
            &good_aeo,
        );
        let good_codes: BTreeSet<&str> = good_issues.iter().map(|i| i.code.as_str()).collect();

        for should_not_fire in [
            "META_REFRESH_REDIRECT",
            "HEADING_HIERARCHY_SKIP",
            "DEPRECATED_FONT_TAG",
            "DEPRECATED_CENTER_TAG",
            "IFRAME_PRESENT",
            "EMPTY_PARAGRAPH_TAG",
            "MISSING_TABLE_HEADERS",
            "HREFLANG_MISSING",
            "RSS_FEED_MISSING",
            "OG_URL_MISSING",
            "OG_TYPE_MISSING",
            "TWITTER_TITLE_MISSING",
            "INTERNAL_LINKS_NONE",
            "ANCHOR_TEXT_EMPTY",
            "ANCHOR_GENERIC_TEXT",
            "EXTERNAL_LINK_NO_REL",
            "BROKEN_HASH_LINK",
            "JAVASCRIPT_HREF_LINK",
            "HTTP_LINK_ON_HTTPS",
            "IMG_ALT_MISSING",
            "IMG_ALT_EMPTY",
            "IMG_DIMENSIONS_MISSING",
            "IMG_LAZY_MISSING",
            "GEO_NO_SUMMARY_PARAGRAPH",
            "AEO_NO_DEFINITION_LIST",
            "AEO_NO_TIME_ELEMENT",
            "AEO_NO_BLOCKQUOTE_CITATION",
            "AEO_NO_ABBR_DEFINITIONS",
            "AEO_LONG_PARAGRAPHS",
            "AEO_MISSING_BREADCRUMB_SCHEMA",
            "AEO_MISSING_ORGANIZATION_SCHEMA",
            "AEO_MISSING_ARTICLE_SCHEMA",
            "AEO_NO_SUMMARY_DETAILS",
            "AEO_NO_NUMERIC_DATA",
            "AEO_MISSING_SPEAKABLE",
            "X_FRAME_OPTIONS_MISSING",
            "REFERRER_POLICY_MISSING",
            "MIXED_CONTENT_SCRIPT",
            "MIXED_CONTENT_IMAGE",
            "RENDER_BLOCKING_SCRIPT",
            "PRECONNECT_MISSING",
            "COMPRESSION_HEADER_MISSING",
            "CACHE_CONTROL_MISSING",
            "SKIP_LINK_MISSING",
            "BUTTON_EMPTY_LABEL",
            "FORM_INPUT_NO_LABEL",
            "ARIA_ROLE_MAIN_MISSING",
            "TABINDEX_POSITIVE",
        ] {
            assert!(
                !good_codes.contains(should_not_fire),
                "unexpected false positive for {should_not_fire}"
            );
        }
    }

    #[test]
    fn github_repo_root_suppresses_shell_warnings_and_adds_hint() {
        let big_shell = format!(
            "<!doctype html><html lang='en'><head><title>owner/repo</title></head><body><h1>Repo</h1><!-- {} --></body></html>",
            "x".repeat(260 * 1024)
        );
        let sel = Selector::parse_bytes(
            big_shell.as_bytes(),
            "https://github.com/priaansh-gupta/beast-search",
            None,
        );
        let robots = RobotsAudit {
            found: true,
            wildcard_disallow_all: false,
            ai_bot_status: BTreeMap::new(),
            sitemaps: Vec::new(),
        };
        let geo = GeoEndpointsReport {
            llms_txt: GeoEndpointStatus::Missing,
            llms_full_txt: GeoEndpointStatus::Missing,
            ai_json: GeoEndpointStatus::Missing,
        };
        let aeo = analyze_aeo(&sel);

        let gh_issues = evaluate_rules(
            "https://github.com/priaansh-gupta/beast-search",
            &big_shell,
            &[],
            &sel,
            &robots,
            &geo,
            &aeo,
        );
        let gh_codes: BTreeSet<&str> = gh_issues.iter().map(|i| i.code.as_str()).collect();
        assert!(!gh_codes.contains("THIN_CONTENT"));
        assert!(!gh_codes.contains("HTML_SIZE_LARGE"));
        assert!(gh_codes.contains("GITHUB_REPO_RAW_DOCS_HINT"));

        // Non-repo URL (and deeper GitHub subpath) still fires THIN_CONTENT and HTML_SIZE_LARGE.
        let other_issues = evaluate_rules(
            "https://example.com/",
            &big_shell,
            &[],
            &sel,
            &robots,
            &geo,
            &aeo,
        );
        let other_codes: BTreeSet<&str> = other_issues.iter().map(|i| i.code.as_str()).collect();
        assert!(other_codes.contains("THIN_CONTENT"));
        assert!(other_codes.contains("HTML_SIZE_LARGE"));
        assert!(!other_codes.contains("GITHUB_REPO_RAW_DOCS_HINT"));
        assert!(!is_github_repo_root_url(
            "https://github.com/priaansh-gupta/beast-search/blob/main/README.md"
        ));
        assert!(!is_github_repo_root_url(
            "https://github.com/features/copilot"
        ));
        assert!(is_github_repo_root_url(
            "https://github.com/priaansh-gupta/beast-search/"
        ));
    }

    #[test]
    fn og_image_svg_warns_only_for_svg_targets() {
        let robots = RobotsAudit {
            found: true,
            wildcard_disallow_all: false,
            ai_bot_status: BTreeMap::new(),
            sitemaps: Vec::new(),
        };
        let geo = GeoEndpointsReport {
            llms_txt: GeoEndpointStatus::Missing,
            llms_full_txt: GeoEndpointStatus::Missing,
            ai_json: GeoEndpointStatus::Missing,
        };

        for svg_url in [
            "https://example.com/card.svg",
            "https://example.com/card.SVG?v=2#top",
            "https://example.com/card.svgz",
        ] {
            let html = format!(
                "<!doctype html><html><head><meta property=\"og:image\" content=\"{svg_url}\"></head><body><h1>Hi</h1></body></html>"
            );
            let sel = Selector::parse_bytes(html.as_bytes(), "https://example.com/", None);
            let aeo = analyze_aeo(&sel);
            let issues = evaluate_rules(
                "https://example.com/",
                &html,
                &[],
                &sel,
                &robots,
                &geo,
                &aeo,
            );
            assert!(
                issues.iter().any(|i| i.code == "OG_IMAGE_SVG"),
                "expected OG_IMAGE_SVG for {svg_url}"
            );
        }

        for raster_url in [
            "https://example.com/card.png",
            "https://example.com/card.jpg?w=1200",
            "https://example.com/card.webp",
        ] {
            let html = format!(
                "<!doctype html><html><head><meta property=\"og:image\" content=\"{raster_url}\"></head><body><h1>Hi</h1></body></html>"
            );
            let sel = Selector::parse_bytes(html.as_bytes(), "https://example.com/", None);
            let aeo = analyze_aeo(&sel);
            let issues = evaluate_rules(
                "https://example.com/",
                &html,
                &[],
                &sel,
                &robots,
                &geo,
                &aeo,
            );
            assert!(
                !issues.iter().any(|i| i.code == "OG_IMAGE_SVG"),
                "unexpected OG_IMAGE_SVG for {raster_url}"
            );
        }
    }
}
