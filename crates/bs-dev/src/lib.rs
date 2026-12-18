#![forbid(unsafe_code)]
//! Developer ecosystem, design-system extraction, and SEO/GEO/AEO auditing for Beast Search.

pub mod audit;
pub mod design;
pub mod git;
pub mod service;

pub use audit::{
    AeoReport, AimdPacer, AuditIssue, AuditReport, AuditRequest, BotAccessStatus,
    GeoEndpointStatus, GeoEndpointsReport, RULE_CATALOG, RobotsAudit, RobotsRules, RuleCategory,
    RuleDef, SchemaOrgReport, Severity,
};
pub use design::{
    ColorTokens, ConfidenceTier, DesignRequest, DesignSpec, MotionDna, SpacingScaleType,
    SpacingSpec, TypographySpec, TypographyStyle,
};
pub use git::{
    AwesomeEntry, AwesomeResult, DiagramEdge, DiagramNode, EcosystemKind, EcosystemPackage,
    EcosystemSearchRequest, EcosystemSearchResult, IngestLimits, IngestedFile, ModuleDoc,
    RepoDiagram, RepoDiagramRequest, RepoDigest, RepoIngestRequest, RepoWiki, RepoWikiRequest,
};
pub use service::DevService;
