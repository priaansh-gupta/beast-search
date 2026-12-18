#![forbid(unsafe_code)]
//! Developer ecosystem, design-system extraction, and SEO/GEO/AEO auditing for Beast Search.

pub mod audit;
pub mod dataset;
pub mod design;
pub mod docs;
pub mod git;
pub mod pkg;
pub mod service;

pub use audit::{
    AeoReport, AimdPacer, AuditIssue, AuditReport, AuditRequest, BotAccessStatus,
    GeoEndpointStatus, GeoEndpointsReport, RULE_CATALOG, RobotsAudit, RobotsRules, RuleCategory,
    RuleDef, SchemaOrgReport, Severity,
};
pub use dataset::{
    DataGovRateState, DatasetEntry, DatasetSearchRequest, DatasetSearchResult, DatasetSource,
    search_datasets,
};
pub use design::{
    ColorTokens, ConfidenceTier, DesignRequest, DesignSpec, MotionDna, SpacingScaleType,
    SpacingSpec, TypographySpec, TypographyStyle,
};
pub use docs::{
    DocChunk, DocEcosystem, DocFormat, DocSource, DocsRequest, DocsResult, LlmsEntry, LlmsIndex,
    lookup_docs,
};
pub use git::{
    AwesomeEntry, AwesomeResult, DiagramEdge, DiagramNode, EcosystemKind, EcosystemPackage,
    EcosystemSearchRequest, EcosystemSearchResult, IngestLimits, IngestedFile, ModuleDoc,
    RepoDiagram, RepoDiagramRequest, RepoDigest, RepoIngestRequest, RepoWiki, RepoWikiRequest,
};
pub use pkg::{
    ManifestDep, ManifestScanResult, PkgAdvisory, PkgEcosystem, PkgInfo, check_advisories,
    lookup_package, scan_manifest,
};
pub use service::DevService;
