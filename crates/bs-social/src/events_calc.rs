#![forbid(unsafe_code)]
//! Pure, deterministic event planning calculators (`events_calc`).
//!
//! Provides:
//! - Guest-to-capacity venue layout sizer (`Banquet`, `Theater`, `Classroom`,
//!   `Cocktail`, `UShape`) with safety egress buffers and table counts.
//! - Exact integer-cent event budget split calculator (`Wedding`, `Corporate`,
//!   `Community`) with contingency reserve and largest-remainder rounding so the
//!   sum of all parts **always** equals `total_budget_cents`.
//! - Request for Proposal (RFP) Markdown template generator for venues and vendors.

use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::types::{SocialError, SocialResult};

/// Conversion factor from square feet to square meters.
pub const SQFT_TO_SQM: f64 = 0.092_903_04;

/// Default safety egress buffer percentage added to base seating area.
pub const DEFAULT_EGRESS_BUFFER_PCT: u8 = 15;

/// Default event budget contingency reserve percentage.
pub const DEFAULT_CONTINGENCY_PCT: u8 = 10;

/// Supported venue seating/layout configurations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VenueLayoutStyle {
    /// Round tables with seated dining (typically 8–10 guests per table).
    Banquet,
    /// Rows of chairs facing a stage/front.
    Theater,
    /// Rows of narrow tables with chairs facing forward for note-taking.
    Classroom,
    /// Standing reception with high-top cocktail tables.
    Cocktail,
    /// Tables arranged in a U facing a presenter or screen.
    UShape,
}

impl VenueLayoutStyle {
    /// Canonical snake_case identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Banquet => "banquet",
            Self::Theater => "theater",
            Self::Classroom => "classroom",
            Self::Cocktail => "cocktail",
            Self::UShape => "u_shape",
        }
    }

    /// Standard planning allowance in square feet per guest before egress buffer.
    #[must_use]
    pub const fn sqft_per_guest(self) -> u32 {
        match self {
            Self::Banquet => 12,
            Self::Theater => 7,
            Self::Classroom => 18,
            Self::Cocktail => 9,
            Self::UShape => 25,
        }
    }

    /// Default guests per table for table-based layouts (`0` for theater).
    #[must_use]
    pub const fn default_guests_per_table(self) -> u32 {
        match self {
            Self::Banquet => 8,
            Self::Theater => 0,
            Self::Classroom => 3,
            Self::Cocktail => 6,
            Self::UShape => 2,
        }
    }

    /// Human-readable table description.
    #[must_use]
    pub const fn table_type(self) -> &'static str {
        match self {
            Self::Banquet => "60-inch round banquet tables",
            Self::Theater => "none (row seating)",
            Self::Classroom => "6-ft rectangular classroom tables",
            Self::Cocktail => "high-top cocktail tables",
            Self::UShape => "6-ft rectangular U-shape tables",
        }
    }
}

impl FromStr for VenueLayoutStyle {
    type Err = SocialError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "banquet" | "rounds" | "dining" => Ok(Self::Banquet),
            "theater" | "theatre" | "auditorium" => Ok(Self::Theater),
            "classroom" | "training" => Ok(Self::Classroom),
            "cocktail" | "reception" | "standing" => Ok(Self::Cocktail),
            "u_shape" | "ushape" | "u-shape" => Ok(Self::UShape),
            other => Err(SocialError::InvalidInput(format!(
                "unknown venue layout style '{other}' (expected banquet|theater|classroom|cocktail|u_shape)"
            ))),
        }
    }
}

/// Input parameters for [`calculate_venue_layout`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VenueLayoutRequest {
    /// Expected number of guests/attendees (must be `>= 1`).
    pub guest_count: u32,
    /// Layout style.
    pub style: VenueLayoutStyle,
    /// Safety egress buffer percentage (defaults to `15`, clamped to `0..=50`).
    #[serde(default)]
    pub egress_buffer_pct: Option<u8>,
    /// Whether to reserve additional front-of-room stage/AV space.
    #[serde(default)]
    pub include_stage: bool,
    /// Optional override for guests per table.
    #[serde(default)]
    pub guests_per_table: Option<u32>,
}

/// Deterministic venue layout sizing output.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VenueLayoutResult {
    /// Guest count sized for.
    pub guest_count: u32,
    /// Layout style applied.
    pub style: VenueLayoutStyle,
    /// Base seating/standing floor area in square feet.
    pub base_area_sqft: u32,
    /// Safety egress buffer percentage applied.
    pub egress_buffer_pct: u8,
    /// Extra area reserved for aisles, exits, and ADA egress in square feet.
    pub egress_area_sqft: u32,
    /// Extra stage/AV area in square feet (`0` when `include_stage` is `false`).
    pub stage_area_sqft: u32,
    /// Total recommended floor area in square feet.
    pub total_area_sqft: u32,
    /// Total recommended floor area in square meters (rounded to 2 decimal places).
    pub total_area_sqm: f64,
    /// Recommended table count (`0` for theater).
    pub table_count: u32,
    /// Table type description.
    pub table_type: String,
    /// Suggested minimum room width in feet (roughly 2:3 aspect ratio).
    pub recommended_min_width_ft: u32,
    /// Suggested minimum room length in feet.
    pub recommended_min_length_ft: u32,
    /// Practical planning notes.
    pub notes: Vec<String>,
}

/// Calculates venue floor area (sq ft / sq m), table counts, and safety egress buffer.
pub fn calculate_venue_layout(req: &VenueLayoutRequest) -> SocialResult<VenueLayoutResult> {
    if req.guest_count == 0 {
        return Err(SocialError::InvalidInput(
            "guest_count must be at least 1".to_string(),
        ));
    }
    let egress_buffer_pct = req
        .egress_buffer_pct
        .unwrap_or(DEFAULT_EGRESS_BUFFER_PCT)
        .min(50);

    let base_area_sqft = req.guest_count.saturating_mul(req.style.sqft_per_guest());
    let egress_area_sqft = (u64::from(base_area_sqft) * u64::from(egress_buffer_pct)).div_ceil(100);
    let egress_area_sqft = egress_area_sqft as u32;

    let stage_area_sqft = if req.include_stage {
        if req.guest_count <= 100 {
            160
        } else if req.guest_count <= 300 {
            280
        } else {
            400
        }
    } else {
        0
    };

    let total_area_sqft = base_area_sqft
        .saturating_add(egress_area_sqft)
        .saturating_add(stage_area_sqft);
    let total_area_sqm = ((f64::from(total_area_sqft) * SQFT_TO_SQM) * 100.0).round() / 100.0;

    let gpt = req
        .guests_per_table
        .unwrap_or_else(|| req.style.default_guests_per_table());
    let table_count = if gpt == 0 {
        0
    } else {
        req.guest_count.div_ceil(gpt)
    };

    // Approximate 2:3 room proportions for comfortable sightlines.
    let area_f = f64::from(total_area_sqft);
    let min_width_ft = (area_f * (2.0 / 3.0)).sqrt().ceil() as u32;
    let min_length_ft = (area_f / f64::from(min_width_ft.max(1))).ceil() as u32;

    let mut notes = vec![
        format!(
            "Includes {egress_buffer_pct}% safety egress buffer ({egress_area_sqft} sq ft) for aisles, exits, and ADA access."
        ),
        "Verify final maximum occupancy with local fire marshal code before signing.".to_string(),
    ];
    if req.style == VenueLayoutStyle::UShape && req.guest_count > 40 {
        notes.push(
            "U-shape layouts above ~40 guests reduce sightlines; consider classroom or banquet."
                .to_string(),
        );
    }

    Ok(VenueLayoutResult {
        guest_count: req.guest_count,
        style: req.style,
        base_area_sqft,
        egress_buffer_pct,
        egress_area_sqft,
        stage_area_sqft,
        total_area_sqft,
        total_area_sqm,
        table_count,
        table_type: req.style.table_type().to_string(),
        recommended_min_width_ft: min_width_ft,
        recommended_min_length_ft: min_length_ft,
        notes,
    })
}

/// Supported event types for default budget split templates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventType {
    /// Wedding reception / ceremony budget profile.
    Wedding,
    /// Corporate conference / offsite / summit budget profile.
    Corporate,
    /// Community meetup / hackathon / neighborhood event budget profile.
    Community,
}

impl EventType {
    /// Canonical snake_case identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Wedding => "wedding",
            Self::Corporate => "corporate",
            Self::Community => "community",
        }
    }

    /// Default category weights (summing to 100 relative shares).
    #[must_use]
    pub fn default_weights(self) -> Vec<(&'static str, u32)> {
        match self {
            Self::Wedding => vec![
                ("Venue & Rentals", 25),
                ("Catering & Bar", 35),
                ("Photography & Video", 12),
                ("Floral & Decor", 10),
                ("Music & Entertainment", 8),
                ("Attire & Misc", 10),
            ],
            Self::Corporate => vec![
                ("Venue & Space", 25),
                ("Food & Beverage", 28),
                ("AV & Production", 20),
                ("Speakers & Content", 12),
                ("Marketing & Signage", 8),
                ("Staffing & Logistics", 7),
            ],
            Self::Community => vec![
                ("Venue & Permits", 22),
                ("Food & Refreshments", 32),
                ("AV & Equipment", 15),
                ("Promotion & Print", 11),
                ("Swag & Prizes", 10),
                ("Insurance & Accessibility", 10),
            ],
        }
    }
}

impl FromStr for EventType {
    type Err = SocialError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "wedding" => Ok(Self::Wedding),
            "corporate" | "conference" | "summit" | "offsite" => Ok(Self::Corporate),
            "community" | "meetup" | "hackathon" | "nonprofit" => Ok(Self::Community),
            other => Err(SocialError::InvalidInput(format!(
                "unknown event type '{other}' (expected wedding|corporate|community)"
            ))),
        }
    }
}

/// One itemized line in a [`BudgetSplitResult`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BudgetLineItem {
    /// Budget category label.
    pub category: String,
    /// Effective percentage of the **total** budget (rounded to 2 decimal places).
    pub effective_pct: f64,
    /// Exact integer-cent allocation.
    pub amount_cents: u64,
    /// Optional per-guest integer-cent cost when `guest_count` is supplied.
    pub per_guest_cents: Option<u64>,
}

/// Input parameters for [`calculate_event_budget`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetSplitRequest {
    /// Event category preset.
    pub event_type: EventType,
    /// Total budget in integer minor units (e.g. cents).
    pub total_budget_cents: u64,
    /// Optional guest count for per-guest cost reporting.
    #[serde(default)]
    pub guest_count: Option<u32>,
    /// Contingency reserve percentage (defaults to `10`, clamped to `0..=40`).
    #[serde(default)]
    pub contingency_pct: Option<u8>,
    /// ISO-4217 currency code label (defaults to `"USD"`).
    #[serde(default = "default_currency")]
    pub currency: String,
    /// Optional custom `(category, weight)` overrides.
    #[serde(default)]
    pub custom_weights: Option<Vec<(String, u32)>>,
}

fn default_currency() -> String {
    "USD".to_string()
}

/// Exact integer-cent event budget split result.
///
/// Invariant:
/// `contingency_cents + line_items.iter().map(|i| i.amount_cents).sum::<u64>() == total_budget_cents`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BudgetSplitResult {
    /// Event type used.
    pub event_type: EventType,
    /// Currency code.
    pub currency: String,
    /// Original total budget in cents.
    pub total_budget_cents: u64,
    /// Contingency percentage reserved.
    pub contingency_pct: u8,
    /// Contingency reserve amount in cents.
    pub contingency_cents: u64,
    /// Total allocated across itemized categories (`total_budget_cents - contingency_cents`).
    pub allocated_subtotal_cents: u64,
    /// Itemized budget categories summing exactly to `allocated_subtotal_cents`.
    pub line_items: Vec<BudgetLineItem>,
    /// Optional guest count copied from request.
    pub guest_count: Option<u32>,
}

/// Calculates an exact integer-cent budget split with contingency reserve using
/// largest-remainder (Hamilton) rounding so zero cents are ever lost or invented.
pub fn calculate_event_budget(req: &BudgetSplitRequest) -> SocialResult<BudgetSplitResult> {
    if req.total_budget_cents == 0 {
        return Err(SocialError::InvalidInput(
            "total_budget_cents must be greater than 0".to_string(),
        ));
    }
    let contingency_pct = req
        .contingency_pct
        .unwrap_or(DEFAULT_CONTINGENCY_PCT)
        .min(40);
    let weights: Vec<(String, u32)> = match &req.custom_weights {
        Some(custom) if !custom.is_empty() => custom.clone(),
        _ => req
            .event_type
            .default_weights()
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    };
    let weight_sum: u128 = weights.iter().map(|(_, w)| u128::from(*w)).sum();
    if weight_sum == 0 {
        return Err(SocialError::InvalidInput(
            "budget category weights must sum to > 0".to_string(),
        ));
    }

    let contingency_cents =
        ((u128::from(req.total_budget_cents) * u128::from(contingency_pct)) / 100) as u64;
    let allocated_subtotal_cents = req.total_budget_cents - contingency_cents;

    // Largest-remainder (Hamilton) method in integer math.
    let mut base_allocations: Vec<u64> = Vec::with_capacity(weights.len());
    let mut remainders: Vec<(usize, u128)> = Vec::with_capacity(weights.len());
    let mut assigned_sum: u64 = 0;

    for (idx, (_, weight)) in weights.iter().enumerate() {
        let numerator = u128::from(allocated_subtotal_cents) * u128::from(*weight);
        let floor_share = (numerator / weight_sum) as u64;
        let rem = numerator % weight_sum;
        base_allocations.push(floor_share);
        remainders.push((idx, rem));
        assigned_sum += floor_share;
    }

    let mut leftover = allocated_subtotal_cents - assigned_sum;
    remainders.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    for (idx, _) in remainders {
        if leftover == 0 {
            break;
        }
        base_allocations[idx] += 1;
        leftover -= 1;
    }

    let guest_nonzero = req.guest_count.filter(|&g| g > 0);
    let line_items = weights
        .into_iter()
        .zip(base_allocations)
        .map(|((category, _), amount_cents)| {
            let effective_pct =
                ((amount_cents as f64 / req.total_budget_cents as f64) * 10000.0).round() / 100.0;
            let per_guest_cents = guest_nonzero.map(|g| amount_cents / u64::from(g));
            BudgetLineItem {
                category,
                effective_pct,
                amount_cents,
                per_guest_cents,
            }
        })
        .collect();

    let currency = if req.currency.trim().is_empty() {
        default_currency()
    } else {
        req.currency.trim().to_ascii_uppercase()
    };

    Ok(BudgetSplitResult {
        event_type: req.event_type,
        currency,
        total_budget_cents: req.total_budget_cents,
        contingency_pct,
        contingency_cents,
        allocated_subtotal_cents,
        line_items,
        guest_count: req.guest_count,
    })
}

/// Formats integer minor units as a deterministic decimal currency string (e.g. `"USD 1,250.00"`).
#[must_use]
pub fn format_cents(cents: u64, currency: &str) -> String {
    let whole = cents / 100;
    let frac = cents % 100;
    let whole_str = whole.to_string();
    let mut grouped = String::with_capacity(whole_str.len() + whole_str.len() / 3);
    for (i, ch) in whole_str.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let grouped: String = grouped.chars().rev().collect();
    format!(
        "{} {grouped}.{frac:02}",
        currency.trim().to_ascii_uppercase()
    )
}

/// Target recipient type for [`generate_rfp_markdown`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RfpKind {
    /// Request for Proposal addressed to event venues.
    Venue,
    /// Request for Proposal addressed to vendors (catering, AV, photo, etc.).
    Vendor,
}

impl RfpKind {
    /// Canonical snake_case identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Venue => "venue",
            Self::Vendor => "vendor",
        }
    }
}

/// Parameters for generating a structured Markdown RFP template.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RfpRequest {
    /// Venue or vendor RFP format.
    pub kind: RfpKind,
    /// Event name.
    pub event_name: String,
    /// Event type.
    pub event_type: EventType,
    /// Host organization name.
    pub organization: String,
    /// Target event date(s) or window.
    pub target_dates: String,
    /// City, region, or venue address.
    pub location: String,
    /// Estimated guest/attendee count.
    pub guest_count: u32,
    /// Optional target budget in cents.
    #[serde(default)]
    pub budget_cents: Option<u64>,
    /// ISO-4217 currency code.
    #[serde(default = "default_currency")]
    pub currency: String,
    /// Optional desired layout style (used for floor area sizing in venue RFPs).
    #[serde(default)]
    pub layout_style: Option<VenueLayoutStyle>,
    /// Specific technical, dietary, accessibility, or service requirements.
    #[serde(default)]
    pub requirements: Vec<String>,
    /// Proposal submission deadline.
    pub response_deadline: String,
    /// Contact channel or submission instructions.
    pub contact_channel: String,
}

/// Generates a deterministic, ready-to-send Markdown RFP document for venues or vendors.
pub fn generate_rfp_markdown(req: &RfpRequest) -> SocialResult<String> {
    if req.event_name.trim().is_empty() {
        return Err(SocialError::InvalidInput(
            "event_name must not be empty".to_string(),
        ));
    }
    if req.guest_count == 0 {
        return Err(SocialError::InvalidInput(
            "guest_count must be at least 1".to_string(),
        ));
    }

    let kind_label = match req.kind {
        RfpKind::Venue => "Venue",
        RfpKind::Vendor => "Vendor",
    };
    let budget_line = match req.budget_cents {
        Some(cents) => format_cents(cents, &req.currency),
        None => "Available upon request / open to itemized proposals".to_string(),
    };

    let mut md = String::new();
    md.push_str(&format!(
        "# Request for Proposal ({kind_label}): {}\n\n",
        req.event_name.trim()
    ));
    md.push_str("## 1. Event Overview\n");
    md.push_str(&format!(
        "- **Host Organization:** {}\n",
        req.organization.trim()
    ));
    md.push_str(&format!(
        "- **Event Type:** `{}`\n",
        req.event_type.as_str()
    ));
    md.push_str(&format!(
        "- **Target Dates:** {}\n",
        req.target_dates.trim()
    ));
    md.push_str(&format!("- **Location:** {}\n", req.location.trim()));
    md.push_str(&format!(
        "- **Estimated Attendance:** {}\n",
        req.guest_count
    ));
    md.push_str(&format!("- **Target Budget:** {budget_line}\n\n"));

    if req.kind == RfpKind::Venue {
        let style = req.layout_style.unwrap_or(VenueLayoutStyle::Banquet);
        let layout = calculate_venue_layout(&VenueLayoutRequest {
            guest_count: req.guest_count,
            style,
            egress_buffer_pct: Some(DEFAULT_EGRESS_BUFFER_PCT),
            include_stage: true,
            guests_per_table: None,
        })?;
        md.push_str("## 2. Space & Capacity Requirements\n");
        md.push_str(&format!("- **Preferred Layout:** `{}`\n", style.as_str()));
        md.push_str(&format!(
            "- **Estimated Total Area (incl. {}% egress + stage):** {} sq ft ({:.2} sq m)\n",
            layout.egress_buffer_pct, layout.total_area_sqft, layout.total_area_sqm
        ));
        md.push_str(&format!(
            "- **Suggested Dimensions:** {} ft × {} ft minimum\n",
            layout.recommended_min_width_ft, layout.recommended_min_length_ft
        ));
        md.push_str(&format!(
            "- **Tables Needed:** {} ({})\n\n",
            layout.table_count, layout.table_type
        ));
    } else {
        md.push_str("## 2. Scope of Services\n");
        md.push_str("- Please provide itemized deliverables, staffing counts, setup/teardown windows, and insurance/COI details.\n");
        md.push_str("- Specify cancellation, rescheduling, and force majeure terms.\n\n");
    }

    md.push_str("## 3. Key Requirements\n");
    if req.requirements.is_empty() {
        md.push_str("- ADA / step-free accessibility compliance\n");
        md.push_str("- Transparent itemized pricing with taxes and service fees separated\n");
        md.push_str("- Dedicated on-site point of contact during event hours\n");
    } else {
        for item in &req.requirements {
            md.push_str(&format!("- {}\n", item.trim()));
        }
    }
    md.push('\n');

    md.push_str("## 4. Submission Guidelines\n");
    md.push_str(&format!(
        "- **Proposal Deadline:** {}\n",
        req.response_deadline.trim()
    ));
    md.push_str(&format!(
        "- **Submission Channel:** {}\n",
        req.contact_channel.trim()
    ));
    md.push_str("- **Required Attachments:** Itemized quote, availability confirmation, sample portfolio/floor plan, and standard contract terms.\n");

    Ok(md)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn venue_layout_sizer_covers_all_styles_and_egress() {
        for style in [
            VenueLayoutStyle::Banquet,
            VenueLayoutStyle::Theater,
            VenueLayoutStyle::Classroom,
            VenueLayoutStyle::Cocktail,
            VenueLayoutStyle::UShape,
        ] {
            let res = calculate_venue_layout(&VenueLayoutRequest {
                guest_count: 100,
                style,
                egress_buffer_pct: Some(15),
                include_stage: true,
                guests_per_table: None,
            })
            .expect("layout calculation");
            assert_eq!(res.base_area_sqft, 100 * style.sqft_per_guest());
            assert_eq!(
                res.total_area_sqft,
                res.base_area_sqft + res.egress_area_sqft + res.stage_area_sqft
            );
            assert!(res.total_area_sqm > 0.0);
            if style == VenueLayoutStyle::Theater {
                assert_eq!(res.table_count, 0);
            } else {
                assert!(res.table_count > 0);
            }
        }
        assert!(
            calculate_venue_layout(&VenueLayoutRequest {
                guest_count: 0,
                style: VenueLayoutStyle::Banquet,
                egress_buffer_pct: None,
                include_stage: false,
                guests_per_table: None,
            })
            .is_err()
        );
    }

    #[test]
    fn budget_split_satisfies_exact_sum_invariant() {
        for event_type in [
            EventType::Wedding,
            EventType::Corporate,
            EventType::Community,
        ] {
            for total_cents in [1_000_000u64, 999_999, 123_457, 100, 7] {
                let res = calculate_event_budget(&BudgetSplitRequest {
                    event_type,
                    total_budget_cents: total_cents,
                    guest_count: Some(80),
                    contingency_pct: Some(10),
                    currency: "usd".to_string(),
                    custom_weights: None,
                })
                .expect("budget split");
                let items_sum: u64 = res.line_items.iter().map(|i| i.amount_cents).sum();
                assert_eq!(items_sum, res.allocated_subtotal_cents);
                assert_eq!(
                    items_sum + res.contingency_cents,
                    total_cents,
                    "sum invariant broken for {event_type:?} {total_cents}"
                );
            }
        }

        // Custom prime weights
        let custom = calculate_event_budget(&BudgetSplitRequest {
            event_type: EventType::Community,
            total_budget_cents: 10_003,
            guest_count: Some(25),
            contingency_pct: Some(7),
            currency: "EUR".to_string(),
            custom_weights: Some(vec![
                ("Space".to_string(), 3),
                ("Food".to_string(), 7),
                ("AV".to_string(), 11),
            ]),
        })
        .expect("custom budget");
        let sum: u64 = custom.line_items.iter().map(|i| i.amount_cents).sum();
        assert_eq!(sum + custom.contingency_cents, 10_003);
        assert_eq!(format_cents(1_234_567, "eur"), "EUR 12,345.67");
    }

    #[test]
    fn rfp_markdown_generates_venue_and_vendor_templates() {
        let venue_md = generate_rfp_markdown(&RfpRequest {
            kind: RfpKind::Venue,
            event_name: "Builder Summit 2027".to_string(),
            event_type: EventType::Corporate,
            organization: "Acme Labs".to_string(),
            target_dates: "2027-05-14 to 2027-05-15".to_string(),
            location: "Austin, TX".to_string(),
            guest_count: 200,
            budget_cents: Some(5_000_000),
            currency: "USD".to_string(),
            layout_style: Some(VenueLayoutStyle::Classroom),
            requirements: vec!["Dual 1Gbps fiber".to_string()],
            response_deadline: "2027-01-31".to_string(),
            contact_channel: "events portal".to_string(),
        })
        .expect("venue rfp");
        assert!(venue_md.contains("# Request for Proposal (Venue): Builder Summit 2027"));
        assert!(venue_md.contains("## 2. Space & Capacity Requirements"));
        assert!(venue_md.contains("USD 50,000.00"));
        assert!(venue_md.contains("Dual 1Gbps fiber"));

        let vendor_md = generate_rfp_markdown(&RfpRequest {
            kind: RfpKind::Vendor,
            event_name: "Autumn Gala".to_string(),
            event_type: EventType::Community,
            organization: "Civic Org".to_string(),
            target_dates: "2027-10-09".to_string(),
            location: "Chicago, IL".to_string(),
            guest_count: 150,
            budget_cents: None,
            currency: "USD".to_string(),
            layout_style: None,
            requirements: Vec::new(),
            response_deadline: "2027-06-01".to_string(),
            contact_channel: "RFP intake form".to_string(),
        })
        .expect("vendor rfp");
        assert!(vendor_md.contains("# Request for Proposal (Vendor): Autumn Gala"));
        assert!(vendor_md.contains("## 2. Scope of Services"));
    }
}
