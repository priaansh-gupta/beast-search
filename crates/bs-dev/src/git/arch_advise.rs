//! Pure-Rust multi-factor system design advisor (`bs git --arch --advise`).
//!
//! Zero Python, zero external diagram binaries, zero third-party repository names.
//! Evaluates workload requirements across storage, API style, caching, async queues,
//! transactions, CAP/PACELC posture, failure modes, back-of-the-envelope capacity
//! math, and produces a 1-page ADR with a Mermaid `flowchart LR` diagram.

use serde::{Deserialize, Serialize};

/// Input profile for the system design advisor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArchAdvisorRequest {
    /// Short system or feature description (e.g. "multi-tenant billing ledger").
    pub system: String,
    /// Estimated daily active users.
    pub dau: u64,
    /// Read-to-write ratio (e.g. `10.0` means 10 reads per write).
    pub read_write_ratio: f64,
    /// Average payload size in bytes.
    pub avg_payload_bytes: u64,
    /// Strong consistency required (e.g. payments, inventory)?
    pub strong_consistency: bool,
    /// Multi-region active-active deployment required?
    pub multi_region: bool,
    /// Real-time streaming or event-driven workloads?
    pub realtime: bool,
}

impl Default for ArchAdvisorRequest {
    fn default() -> Self {
        Self {
            system: "web application".to_string(),
            dau: 50_000,
            read_write_ratio: 10.0,
            avg_payload_bytes: 2_048,
            strong_consistency: false,
            multi_region: false,
            realtime: false,
        }
    }
}

/// Back-of-the-envelope capacity calculations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CapacityEstimate {
    pub avg_qps: f64,
    pub peak_qps: f64,
    pub write_qps: f64,
    pub read_qps: f64,
    pub storage_per_year_gb: f64,
    pub daily_egress_gb: f64,
    pub recommended_cache_gb: f64,
}

/// Single architectural decision with trade-off rationale.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchDecision {
    pub area: String,
    pub recommendation: String,
    pub rationale: String,
    pub tradeoff: String,
}

/// Failure mode and concrete mitigation strategy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FailureMode {
    pub scenario: String,
    pub impact: String,
    pub mitigation: String,
}

/// Complete 1-page ADR + Mermaid architecture output.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArchAdvisorReport {
    pub system: String,
    pub cap_pacelc: String,
    pub capacity: CapacityEstimate,
    pub decisions: Vec<ArchDecision>,
    pub failure_modes: Vec<FailureMode>,
    pub mermaid_lr: String,
    pub adr_markdown: String,
}

/// Generates a deterministic multi-factor system design ADR and Mermaid diagram.
#[must_use]
pub fn advise_architecture(req: &ArchAdvisorRequest) -> ArchAdvisorReport {
    let dau = req.dau.max(100);
    let rw = req.read_write_ratio.clamp(0.1, 1_000.0);
    let payload = req.avg_payload_bytes.max(128) as f64;
    let lower = req.system.to_ascii_lowercase();

    // Assume ~20 requests per DAU per day on average.
    let daily_reqs = (dau as f64) * 20.0;
    let avg_qps = daily_reqs / 86_400.0;
    let peak_qps = avg_qps * 4.0;
    let write_qps = avg_qps / (1.0 + rw);
    let read_qps = avg_qps - write_qps;

    let daily_write_bytes = write_qps * 86_400.0 * payload;
    let storage_per_year_gb = (daily_write_bytes * 365.0) / 1_073_741_824.0;
    let daily_egress_gb = (daily_reqs * payload) / 1_073_741_824.0;
    // Pareto 20% hot-set cache sizing with 0.5 GB minimum floor.
    let recommended_cache_gb = ((daily_egress_gb * 0.20) * 100.0).round() / 100.0;

    let capacity = CapacityEstimate {
        avg_qps: round2(avg_qps),
        peak_qps: round2(peak_qps),
        write_qps: round2(write_qps),
        read_qps: round2(read_qps),
        storage_per_year_gb: round2(storage_per_year_gb),
        daily_egress_gb: round2(daily_egress_gb),
        recommended_cache_gb: recommended_cache_gb.max(0.25),
    };

    let ledger_like = req.strong_consistency
        || lower.contains("billing")
        || lower.contains("payment")
        || lower.contains("ledger")
        || lower.contains("bank");
    let search_heavy =
        lower.contains("search") || lower.contains("catalog") || lower.contains("index");

    let cap_pacelc = if ledger_like {
        "CP / PC-EC (prioritize consistency over availability during partitions and normal latency)"
    } else if req.multi_region {
        "AP / PA-EL (prioritize availability and low regional latency with eventual convergence)"
    } else {
        "Balanced PC-EL (strongly consistent primary writes, eventually consistent cached reads)"
    }
    .to_string();

    let storage = if ledger_like {
        ArchDecision {
            area: "Storage".into(),
            recommendation: "PostgreSQL (ACID relational + append-only ledger table)".into(),
            rationale: "Strict serializable/repeatable-read guarantees with durable WAL.".into(),
            tradeoff:
                "Single-writer ceiling requires read replicas or partitioning past ~5k write QPS."
                    .into(),
        }
    } else if search_heavy {
        ArchDecision {
            area: "Storage".into(),
            recommendation: "PostgreSQL (source of truth) + inverted/BM25 search index".into(),
            rationale: "Decouples durable writes from full-text & faceted query latency.".into(),
            tradeoff: "Index sync lag (seconds) must be handled via outbox events.".into(),
        }
    } else if storage_per_year_gb > 2_000.0 {
        ArchDecision {
            area: "Storage".into(),
            recommendation: "Partitioned PostgreSQL + object storage for cold blobs".into(),
            rationale:
                "Keeps hot relational indexes compact while offloading large payloads cheaply."
                    .into(),
            tradeoff: "Two-tier retrieval adds lifecycle and cleanup jobs.".into(),
        }
    } else {
        ArchDecision {
            area: "Storage".into(),
            recommendation: "PostgreSQL with indexed JSONB for semi-structured attributes".into(),
            rationale:
                "Single operational datastore covers relational integrity and evolving schemas."
                    .into(),
            tradeoff: "Heavy analytics queries should move to a replica or columnar export.".into(),
        }
    };

    let api = if req.realtime {
        ArchDecision {
            area: "API".into(),
            recommendation: "REST/JSON for commands + SSE/WebSockets for live streams".into(),
            rationale: "Clean idempotent writes paired with push-based state updates.".into(),
            tradeoff: "Stateful socket gateways need sticky heartbeats and backpressure caps."
                .into(),
        }
    } else {
        ArchDecision {
            area: "API".into(),
            recommendation: "REST/JSON (OpenAPI 3.1) with cursor pagination and Idempotency-Key"
                .into(),
            rationale: "Cache-friendly, debuggable, and safe against client retries.".into(),
            tradeoff:
                "Over-fetching on complex dashboards may warrant dedicated summary endpoints."
                    .into(),
        }
    };

    let caching = ArchDecision {
        area: "Caching".into(),
        recommendation: if peak_qps > 100.0 || rw >= 5.0 {
            format!(
                "Redis look-aside cache (~{:.2} GB hot set) + CDN for public GETs",
                capacity.recommended_cache_gb
            )
        } else {
            "HTTP ETag/Cache-Control + in-process bounded LRU cache".to_string()
        },
        rationale: "Absorbs read spikes and lowers p95 DB load.".into(),
        tradeoff: "Cache invalidation bugs can serve stale views; keep TTLs explicit.".into(),
    };

    let queues = ArchDecision {
        area: "Queues & Async".into(),
        recommendation: if req.realtime || write_qps > 50.0 || ledger_like {
            "Transactional outbox table + durable worker queue (dead-letter + exponential backoff)"
                .into()
        } else {
            "Lightweight job queue backed by database or Redis".into()
        },
        rationale: "Isolates slow side effects (webhooks, emails, indexing) from request latency."
            .into(),
        tradeoff: "Handlers must be idempotent for at-least-once delivery.".into(),
    };

    let transactions = ArchDecision {
        area: "Transactions".into(),
        recommendation: if ledger_like {
            "Single-DB ACID transactions + idempotency keys + compensating entries".into()
        } else {
            "Local transactions + saga/outbox pattern across service boundaries".into()
        },
        rationale: "Avoids fragile distributed two-phase commit locks.".into(),
        tradeoff: "Cross-service workflows expose brief eventual-consistency windows.".into(),
    };

    let decisions = vec![storage, api, caching, queues, transactions];

    let failure_modes = vec![
        FailureMode {
            scenario: "Cache stampede on hot key expiration".into(),
            impact: "Sudden DB CPU spike and cascading timeouts.".into(),
            mitigation: "Use singleflight/request coalescing, jittered TTLs, and stale-while-revalidate.".into(),
        },
        FailureMode {
            scenario: "Duplicate client retries on network timeout".into(),
            impact: "Double charges or duplicated records.".into(),
            mitigation: "Enforce unique Idempotency-Key constraints inside the write transaction.".into(),
        },
        FailureMode {
            scenario: "Downstream queue/webhook consumer stall".into(),
            impact: "Growing backlog and delayed notifications.".into(),
            mitigation: "Bounded retries with exponential backoff, dead-letter queue, and queue-depth alerts.".into(),
        },
    ];

    let mermaid_lr = [
        "flowchart LR",
        "    Client[\"Clients\"] --> Edge[\"CDN / API Gateway\"]",
        "    Edge --> App[\"Stateless App Service\"]",
        "    App --> Cache[\"Cache (Redis / LRU)\"]",
        "    App --> DB[\"Primary DB (PostgreSQL)\"]",
        "    DB --> Outbox[\"Outbox / Queue\"]",
        "    Outbox --> Workers[\"Async Workers\"]",
    ]
    .join("\n");

    let mut adr = format!(
        "# ADR: {} Architecture\n\n## Context\n- Target DAU: {dau}\n- Read:Write ratio: {rw:.1}:1\n- Average payload: {} B\n- Strong consistency: {}\n- Multi-region: {}\n- Realtime: {}\n\n## CAP / PACELC Posture\n{cap_pacelc}\n\n## Back-of-the-Envelope Capacity\n- Avg QPS: {:.2} (Read: {:.2}, Write: {:.2})\n- Peak QPS (4x): {:.2}\n- Storage growth: {:.2} GB/year\n- Daily egress: {:.2} GB/day\n- Hot cache sizing: {:.2} GB\n\n## Key Decisions\n",
        req.system,
        req.avg_payload_bytes,
        req.strong_consistency,
        req.multi_region,
        req.realtime,
        capacity.avg_qps,
        capacity.read_qps,
        capacity.write_qps,
        capacity.peak_qps,
        capacity.storage_per_year_gb,
        capacity.daily_egress_gb,
        capacity.recommended_cache_gb
    );
    for d in &decisions {
        adr.push_str(&format!(
            "### {}\n- **Choice**: {}\n- **Why**: {}\n- **Trade-off**: {}\n\n",
            d.area, d.recommendation, d.rationale, d.tradeoff
        ));
    }
    adr.push_str("## Failure Modes & Mitigations\n");
    for fm in &failure_modes {
        adr.push_str(&format!(
            "- **{}**: {} -> *Mitigation*: {}\n",
            fm.scenario, fm.impact, fm.mitigation
        ));
    }
    adr.push_str(&format!("\n## Diagram\n```mermaid\n{mermaid_lr}\n```\n"));

    ArchAdvisorReport {
        system: req.system.clone(),
        cap_pacelc,
        capacity,
        decisions,
        failure_modes,
        mermaid_lr,
        adr_markdown: adr,
    }
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advises_ledger_system_with_capacity_math_and_mermaid() {
        let req = ArchAdvisorRequest {
            system: "multi-tenant billing ledger".into(),
            dau: 100_000,
            read_write_ratio: 4.0,
            avg_payload_bytes: 1_024,
            strong_consistency: true,
            multi_region: false,
            realtime: false,
        };
        let report = advise_architecture(&req);
        assert!(report.cap_pacelc.starts_with("CP"));
        assert!(report.capacity.avg_qps > 10.0);
        assert!(report.capacity.peak_qps > report.capacity.avg_qps);
        assert_eq!(report.decisions.len(), 5);
        assert!(report.mermaid_lr.starts_with("flowchart LR"));
        assert!(
            report
                .adr_markdown
                .contains("## Back-of-the-Envelope Capacity")
        );
    }
}
