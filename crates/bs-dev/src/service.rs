//! Clean `DevService` facade for `bs-cli` and `bs-mcp`.

use std::sync::Arc;

use bs_core::{BeastError, Result, traits::Fetcher};

use crate::{
    audit::{AuditReport, AuditRequest, audit_site},
    design::{DesignRequest, DesignSpec, extract_design},
    git::{
        AwesomeResult, EcosystemSearchRequest, EcosystemSearchResult, RepoDiagram,
        RepoDiagramRequest, RepoDigest, RepoIngestRequest, RepoWiki, RepoWikiRequest,
        build_mermaid_diagram, build_repo_wiki, ingest::ingest_repo, search_awesome,
        search_ecosystem,
    },
};

/// Unified developer-ecosystem service facade (`bs git`, `bs design`, `bs audit` / `bs seo`).
#[derive(Clone)]
pub struct DevService {
    fetcher: Arc<dyn Fetcher>,
}

impl std::fmt::Debug for DevService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DevService").finish_non_exhaustive()
    }
}

impl DevService {
    /// Creates a new [`DevService`] backed by the provided [`Fetcher`].
    #[must_use]
    pub fn new(fetcher: Arc<dyn Fetcher>) -> Self {
        Self { fetcher }
    }

    /// Ingests a repository (remote GitHub zipball or local directory) into a [`RepoDigest`].
    pub async fn ingest_repo(&self, req: &RepoIngestRequest) -> Result<RepoDigest> {
        ingest_repo(self.fetcher.as_ref(), req).await
    }

    /// Generates a Mermaid architecture diagram (`--diagram`) for a repository.
    pub async fn diagram_repo(&self, req: &RepoDiagramRequest) -> Result<RepoDiagram> {
        let mut ingest_req = RepoIngestRequest::new(&req.target);
        ingest_req.branch = req.branch.clone();
        ingest_req.subpath = req.subpath.clone();
        let digest = self.ingest_repo(&ingest_req).await?;
        tokio::task::spawn_blocking(move || build_mermaid_diagram(&digest))
            .await
            .map_err(|e| BeastError::ExtractionFailed(format!("diagram task panicked: {e}")))
    }

    /// Generates a repository module wiki and `llms.txt` (`--wiki`).
    pub async fn wiki_repo(&self, req: &RepoWikiRequest) -> Result<RepoWiki> {
        let mut ingest_req = RepoIngestRequest::new(&req.target);
        ingest_req.branch = req.branch.clone();
        ingest_req.subpath = req.subpath.clone();
        let digest = self.ingest_repo(&ingest_req).await?;
        tokio::task::spawn_blocking(move || {
            let diagram = build_mermaid_diagram(&digest);
            build_repo_wiki(&digest, &diagram)
        })
        .await
        .map_err(|e| BeastError::ExtractionFailed(format!("wiki task panicked: {e}")))
    }

    /// Searches GitHub, crates.io, npm, or PyPI (`req.allow_fallbacks = false`).
    pub async fn search_ecosystem(
        &self,
        req: &EcosystemSearchRequest,
    ) -> Result<EcosystemSearchResult> {
        search_ecosystem(self.fetcher.as_ref(), req).await
    }

    /// Searches curated `awesome-*` repositories.
    pub async fn search_awesome(
        &self,
        query: &str,
        category: Option<&str>,
    ) -> Result<AwesomeResult> {
        search_awesome(self.fetcher.as_ref(), query, category).await
    }

    /// Runs the two-tier `DESIGN.md` fusion extractor (`bs design <url>`).
    pub async fn extract_design(&self, req: &DesignRequest) -> Result<DesignSpec> {
        extract_design(self.fetcher.as_ref(), req).await
    }

    /// Runs the unified SEO + GEO + AEO visibility audit (`bs audit <url>` / `bs seo`).
    pub async fn audit_site(&self, req: &AuditRequest) -> Result<AuditReport> {
        audit_site(self.fetcher.as_ref(), req).await
    }
}
