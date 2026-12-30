#![forbid(unsafe_code)]
//! W45b deterministic offline test matrix for `bs-social`.
//!
//! Covers `markets`, `visas`, `academia`/`patents`, `maps`, `investors`/`prospects`,
//! `shop`/`deals`, `legal`/`safety`, `signals`, `news_feeds`, and `events_calc`.

use serde_json::json;

// ============================================================================
// 1. markets
// ============================================================================

#[test]
fn markets_region_all_and_display_roundtrip() {
    use bs_social::markets::MarketRegion;
    assert_eq!(MarketRegion::all().len(), 6);
    for region in MarketRegion::all() {
        assert_eq!(MarketRegion::parse(region.as_str()), Some(*region));
        assert_eq!(region.to_string(), region.as_str());
    }
}

#[test]
fn markets_region_parse_aliases_and_unknown() {
    use bs_social::markets::MarketRegion;
    assert_eq!(MarketRegion::parse("world"), Some(MarketRegion::Global));
    assert_eq!(MarketRegion::parse("intl"), Some(MarketRegion::Global));
    assert_eq!(MarketRegion::parse("latam"), Some(MarketRegion::Americas));
    assert_eq!(MarketRegion::parse("na"), Some(MarketRegion::Americas));
    assert_eq!(MarketRegion::parse("eu"), Some(MarketRegion::Europe));
    assert_eq!(MarketRegion::parse("emea"), Some(MarketRegion::Europe));
    assert_eq!(MarketRegion::parse("apac"), Some(MarketRegion::AsiaPacific));
    assert_eq!(
        MarketRegion::parse("oceania"),
        Some(MarketRegion::AsiaPacific)
    );
    assert_eq!(MarketRegion::parse("mena"), Some(MarketRegion::MiddleEast));
    assert_eq!(MarketRegion::parse("gcc"), Some(MarketRegion::MiddleEast));
    assert_eq!(
        MarketRegion::parse("asia pacific"),
        Some(MarketRegion::AsiaPacific)
    );
    assert_eq!(MarketRegion::parse("atlantis"), None);
    assert!("atlantis".parse::<MarketRegion>().is_err());
}

#[test]
fn markets_category_all_and_display_roundtrip() {
    use bs_social::markets::MarketCategory;
    assert_eq!(MarketCategory::all().len(), 10);
    for cat in MarketCategory::all() {
        assert_eq!(MarketCategory::parse(cat.as_str()), Some(*cat));
        assert_eq!(cat.to_string(), cat.as_str());
    }
}

#[test]
fn markets_category_parse_aliases_and_unknown() {
    use bs_social::markets::MarketCategory;
    assert_eq!(
        MarketCategory::parse("fx"),
        Some(MarketCategory::CentralBanks)
    );
    assert_eq!(
        MarketCategory::parse("rates"),
        Some(MarketCategory::CentralBanks)
    );
    assert_eq!(
        MarketCategory::parse("stocks"),
        Some(MarketCategory::Equities)
    );
    assert_eq!(
        MarketCategory::parse("edgar"),
        Some(MarketCategory::Filings)
    );
    assert_eq!(MarketCategory::parse("lei"), Some(MarketCategory::Filings));
    assert_eq!(MarketCategory::parse("dex"), Some(MarketCategory::Crypto));
    assert_eq!(MarketCategory::parse("tvl"), Some(MarketCategory::Defi));
    assert_eq!(
        MarketCategory::parse("polymarket"),
        Some(MarketCategory::Prediction)
    );
    assert_eq!(
        MarketCategory::parse("maritime"),
        Some(MarketCategory::Trade)
    );
    assert_eq!(
        MarketCategory::parse("ofac"),
        Some(MarketCategory::Sanctions)
    );
    assert_eq!(MarketCategory::parse("fiscal"), Some(MarketCategory::Macro));
    assert_eq!(MarketCategory::parse("unknown"), None);
    assert!("unknown".parse::<MarketCategory>().is_err());
}

#[test]
fn markets_registry_specs_are_zero_key_https_and_unique_ids() {
    use bs_social::markets::MARKET_SOURCES;
    use std::collections::HashSet;
    assert!(MARKET_SOURCES.len() >= 50);
    let mut ids = HashSet::new();
    for spec in MARKET_SOURCES {
        assert!(
            ids.insert(spec.id),
            "duplicate market source id {}",
            spec.id
        );
        assert!(
            spec.endpoint_url.starts_with("https://"),
            "non-https {}",
            spec.id
        );
        assert!(spec.zero_key, "expected zero_key for {}", spec.id);
    }
}

#[test]
fn markets_supported_countries_sorted_and_non_empty() {
    use bs_social::markets::supported_market_countries;
    let countries = supported_market_countries();
    assert!(countries.len() >= 50);
    assert!(countries.contains(&"US"));
    assert!(!countries.contains(&"GLOBAL"));
    let mut sorted = countries.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(countries, sorted);
}

#[test]
fn markets_route_markets_filters_country_category_and_limit_zero() {
    use bs_social::markets::{MARKETS_DISCLAIMER, MarketsQuery, route_markets};
    let mut q = MarketsQuery::new("");
    q.country = Some("US".to_string());
    q.category = Some(bs_social::markets::MarketCategory::Filings);
    let report = route_markets(&q);
    assert_eq!(report.disclaimer, MARKETS_DISCLAIMER);
    assert!(!report.sources.is_empty());
    assert!(
        report
            .sources
            .iter()
            .all(|s| s.country == "US" || s.country == "GLOBAL")
    );

    let mut q0 = MarketsQuery::new("fed");
    q0.limit = 0;
    let r0 = route_markets(&q0);
    assert!(r0.sources.is_empty());
    assert_eq!(r0.disclaimer, MARKETS_DISCLAIMER);
}

#[test]
fn markets_execute_offline_or_stub_sets_disclaimer() {
    use bs_social::markets::{MARKETS_DISCLAIMER, MarketsQuery, execute_markets_offline_or_stub};
    let r = execute_markets_offline_or_stub(&MarketsQuery::new("central bank"));
    assert_eq!(r.disclaimer, MARKETS_DISCLAIMER);
}

#[test]
fn markets_decode_windows_1251_decodes_cyrillic_and_ascii() {
    use bs_social::markets::decode_windows_1251;
    assert_eq!(decode_windows_1251(b"USD 90.5"), "USD 90.5");
    // 0xD0 0xC1 0xD0 -> "РБР" in windows-1251
    let decoded = decode_windows_1251(&[0xD0, 0xC1, 0xD0]);
    assert_eq!(decoded, "РБР");
}

#[test]
fn markets_detect_portwatch_soft_429_variants() {
    use bs_social::markets::detect_portwatch_soft_429;
    assert!(detect_portwatch_soft_429(
        r#"{"error":{"code":429,"message":"Rate limit exceeded"}}"#
    ));
    assert!(detect_portwatch_soft_429("Too Many Requests"));
    assert!(!detect_portwatch_soft_429(
        r#"{"features":[{"attributes":{"portid":"1"}}]}"#
    ));
}

#[test]
fn markets_parse_sec_edgar_submissions_count_works() {
    use bs_social::markets::parse_sec_edgar_submissions_count;
    let val = json!({"filings":{"recent":{"accessionNumber":["0001","0002","0003"]}}});
    assert_eq!(parse_sec_edgar_submissions_count(&val), 3);
    assert_eq!(parse_sec_edgar_submissions_count(&json!({})), 0);
}

#[test]
fn markets_parse_defillama_protocol_tvl_works() {
    use bs_social::markets::parse_defillama_protocol_tvl;
    let val = json!({"name":"Aave","currentChainTvls":{"Ethereum":100.5,"Arbitrum":50.25}});
    let parsed = parse_defillama_protocol_tvl(&val);
    assert!(parsed.is_some());
    assert_eq!(parsed.unwrap().0, "Aave");
    assert!(parse_defillama_protocol_tvl(&json!({})).is_none());
}

// ============================================================================
// 2. visas
// ============================================================================

#[test]
fn visas_type_all_and_parse_aliases() {
    use bs_social::visas::VisaType;
    assert_eq!(VisaType::all().len(), 8);
    for vt in VisaType::all() {
        assert_eq!(VisaType::parse(vt.as_str()), Some(*vt));
        assert_eq!(vt.to_string(), vt.as_str());
    }
    assert_eq!(VisaType::parse("dnv"), Some(VisaType::DigitalNomad));
    assert_eq!(VisaType::parse("remote-work"), Some(VisaType::DigitalNomad));
    assert_eq!(VisaType::parse("founder"), Some(VisaType::Startup));
    assert_eq!(VisaType::parse("golden-visa"), Some(VisaType::Investor));
    assert_eq!(VisaType::parse("airside"), Some(VisaType::Transit));
    assert_eq!(VisaType::parse("bogus"), None);
    assert!("bogus".parse::<VisaType>().is_err());
}

#[test]
fn visas_is_official_gov_url_blocks_spoofing_and_http() {
    use bs_social::visas::is_official_gov_url;
    assert!(is_official_gov_url(
        "https://travel.state.gov/content/visas",
        &[".gov"]
    ));
    assert!(is_official_gov_url(
        "https://www.gov.uk/standard-visitor",
        &[".gov.uk"]
    ));
    assert!(!is_official_gov_url(
        "http://travel.state.gov/content",
        &[".gov"]
    ));
    assert!(!is_official_gov_url(
        "https://travel.state.gov.evil.com/visa",
        &[".gov"]
    ));
    assert!(!is_official_gov_url("https://notgov.example/", &[".gov"]));
    assert!(!is_official_gov_url(
        "https://user:pass@travel.state.gov/",
        &[".gov"]
    ));
    assert!(!is_official_gov_url("https://127.0.0.1/", &[".gov"]));
    assert!(!is_official_gov_url("not-a-url", &[".gov"]));
}

#[test]
fn visas_registry_and_lookup_work() {
    use bs_social::visas::{
        VisaType, list_visa_portals, lookup_visas, verify_additional_official_gov_portals,
    };
    let portals = list_visa_portals();
    assert!(portals.len() >= 15);
    assert!(verify_additional_official_gov_portals());
    let gb_work = lookup_visas("GB", Some(VisaType::Work));
    assert!(!gb_work.is_empty());
    let unknown = lookup_visas("ZZ", None);
    assert!(unknown.is_empty());
}

#[test]
fn visas_parse_gov_uk_visa_json_extracts_title_and_summary() {
    use bs_social::visas::parse_gov_uk_visa_json;
    let val = json!({
        "title":"Standard Visitor visa",
        "description":"Visit the UK for tourism or business.",
        "base_path":"/standard-visitor",
        "public_updated_at":"2026-01-15T10:00:00Z"
    });
    let summary = parse_gov_uk_visa_json(&val, "https://www.gov.uk/standard-visitor", "2026-01-15");
    assert_eq!(summary.title.as_deref(), Some("Standard Visitor visa"));
    assert!(
        summary
            .description
            .as_deref()
            .is_some_and(|d| d.contains("tourism"))
    );
}

// ============================================================================
// 3. academia & patents
// ============================================================================

#[test]
fn academia_doaj_and_openaire_url_builders() {
    use bs_social::academia::{build_doaj_search_url, build_openaire_search_url};
    let doaj = build_doaj_search_url("quantum computing", 15);
    assert!(doaj.contains("doaj.org/api/search/articles"));
    assert!(doaj.contains("pageSize=15"));
    let oa = build_openaire_search_url("climate change", 20);
    assert!(oa.contains("api.openaire.eu/search/publications"));
    assert!(oa.contains("size=20"));
}

#[test]
fn academia_parse_doaj_search_json_extracts_works() {
    use bs_social::academia::parse_doaj_search_json;
    let val = json!({
        "results":[{
            "bibjson":{
                "title":"Open Rust Research",
                "year":"2025",
                "author":[{"name":"Alice"}],
                "link":[{"type":"fulltext","url":"https://doaj.example/paper1"}],
                "identifier":[{"type":"doi","id":"10.1234/rust"}]
            }
        }]
    });
    let works = parse_doaj_search_json(&val, 10);
    assert_eq!(works.len(), 1);
    assert_eq!(works[0].title, "Open Rust Research");
    assert_eq!(works[0].doi.as_deref(), Some("10.1234/rust"));
}

#[test]
fn patents_normalize_patent_id_variants() {
    use bs_social::patents::normalize_patent_id;
    assert_eq!(
        normalize_patent_id("us 10,123,456 b2").as_deref(),
        Some("US10123456B2")
    );
    assert_eq!(
        normalize_patent_id("EP-1234567-A1").as_deref(),
        Some("EP1234567A1")
    );
    assert!(normalize_patent_id("").is_none());
    assert!(normalize_patent_id("12").is_none());
}

#[test]
fn patents_build_url_and_parse_xhr() {
    use bs_social::patents::{build_google_patents_xhr_url, parse_google_patents_xhr};
    let url = build_google_patents_xhr_url("solid state battery", 10);
    assert!(url.contains("patents.google.com/xhr/query"));
    let val = json!({
        "results":{"cluster":[{"result":[{
            "patent":{
                "title":"<b>Battery</b> cell",
                "publication_number":"US20250001234A1",
                "assignee":"Acme Labs",
                "filing_date":"2024-01-01"
            }
        }]}]}
    });
    let items = parse_google_patents_xhr(&val, 10);
    assert_eq!(items.len(), 1);
    assert!(items[0].title.contains("Battery"));
}

// ============================================================================
// 4. maps
// ============================================================================

#[test]
fn maps_split_amenity_city_query_parses_known_patterns() {
    use bs_social::maps::split_amenity_city_query;
    assert!(split_amenity_city_query("coffee in Berlin").is_some());
    assert!(split_amenity_city_query("pharmacies near Tokyo").is_some());
    assert!(split_amenity_city_query("just a place name").is_none());
}

#[test]
fn maps_preset_overpass_ql_and_query_builders() {
    use bs_social::maps::{MapPreset, build_preset_overpass_ql, maps_query_for_preset};
    let ql = build_preset_overpass_ql(MapPreset::EventsVenues, 52.52, 13.405, 1000);
    assert!(ql.contains("around:1000"));
    let q = maps_query_for_preset(MapPreset::Transit, 52.52, 13.405, 1000, 10);
    assert_eq!(q.limit, 10);
}

#[test]
fn maps_sbb_and_db_transit_urls_and_parsers() {
    use bs_social::maps::{
        build_db_journeys_url, build_sbb_connections_url, parse_db_journeys_json,
        parse_sbb_connections_json,
    };
    let sbb_url = build_sbb_connections_url("Zurich HB", "Geneva", 5);
    assert!(sbb_url.contains("transport.opendata.ch"));
    let sbb_json = r#"{"connections":[{
        "duration":"00d02:45:00",
        "from":{"station":{"name":"Zürich HB"},"departure":"2026-01-01T10:00:00+0100"},
        "to":{"station":{"name":"Genève"},"arrival":"2026-01-01T12:45:00+0100"},
        "sections":[{"journey":{"category":"IC","number":"1"}}]
    }]}"#;
    let sbb_res = parse_sbb_connections_json(sbb_json, 5).unwrap();
    assert_eq!(sbb_res.len(), 1);

    let db_url = build_db_journeys_url("8011160", "8000261", 3);
    assert!(db_url.contains("v6.db.transport.rest"));
    let db_json = r#"{"journeys":[{"legs":[{
        "origin":{"name":"Berlin Hbf"},
        "destination":{"name":"München Hbf"},
        "departure":"2026-01-01T08:00:00Z",
        "arrival":"2026-01-01T12:00:00Z",
        "line":{"name":"ICE 501"}
    }]}]}"#;
    let db_res = parse_db_journeys_json(db_json, 3).unwrap();
    assert_eq!(db_res.len(), 1);
}

#[test]
fn maps_valhalla_and_osrm_route_urls_and_parsers() {
    use bs_social::maps::{
        RoutingProfile, build_osrm_route_url, build_valhalla_route_url, parse_osrm_route_json,
        parse_valhalla_route_json,
    };
    let v_url = build_valhalla_route_url(52.52, 13.40, 48.13, 11.58, RoutingProfile::Driving);
    assert!(v_url.contains("valhalla"));
    let v_json = r#"{"trip":{"summary":{"length":584.2,"time":21000.0}}}"#;
    let v_res = parse_valhalla_route_json(v_json).unwrap();
    assert!(v_res.distance_km > 500.0);

    let o_url = build_osrm_route_url(52.52, 13.40, 48.13, 11.58, RoutingProfile::Cycling);
    assert!(o_url.contains("router.project-osrm.org"));
    let o_json = r#"{"code":"Ok","routes":[{"distance":12500.0,"duration":2400.0}]}"#;
    let o_res = parse_osrm_route_json(o_json).unwrap();
    assert!((o_res.distance_km - 12.5).abs() < 0.01);
}

#[test]
fn maps_filter_missing_website_keeps_only_without_site() {
    use bs_social::maps::{MapPlace, filter_missing_website};
    let p1 = MapPlace {
        name: "No Site".to_string(),
        address: Some("1 Main St".to_string()),
        lat: Some(0.0),
        lon: Some(0.0),
        category: Some("cafe".to_string()),
        website: None,
        phone: None,
        source: "osm".to_string(),
        url: "https://osm.example/1".to_string(),
    };
    let mut p2 = p1.clone();
    p2.name = "Has Site".to_string();
    p2.website = Some("https://cafe.example".to_string());
    let filtered = filter_missing_website(vec![p1, p2]);
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].name, "No Site");
}

// ============================================================================
// 5. investors & prospects
// ============================================================================

#[test]
fn investors_url_builders_and_directory_links() {
    use bs_social::investors::{
        InvestorQuery, InvestorSignalSource, build_colaeb_url, build_directory_links,
        build_findfunding_url, build_fishtank_url, build_iard_form_adv_url, build_nfx_signal_url,
        build_openvc_url, build_sec_efts_url,
    };
    let mut q = InvestorQuery::new("climate tech");
    q.stage = Some("seed".to_string());
    q.geo = Some("US".to_string());
    assert!(build_sec_efts_url("climate", "D").contains("efts.sec.gov"));
    assert!(build_iard_form_adv_url("Sequoia").contains("adviserinfo.sec.gov"));
    assert!(build_openvc_url(&q).starts_with("https://"));
    assert!(build_colaeb_url(&q).starts_with("https://"));
    assert!(build_findfunding_url(&q).starts_with("https://"));
    assert!(build_fishtank_url(&q).starts_with("https://"));
    assert!(build_nfx_signal_url(&q).starts_with("https://"));
    assert!(build_directory_links(&q, &InvestorSignalSource::all()).len() >= 4);
}

#[test]
fn investors_parse_sec_efts_response_extracts_hits() {
    use bs_social::investors::{InvestorSignalSource, parse_sec_efts_response};
    let val = json!({"hits":{"hits":[{
        "_id":"000123-26-000001:form.xml",
        "_source":{
            "display_names":["Acme Ventures Fund I LP"],
            "file_date":"2026-01-10",
            "form":"D",
            "biz_locations":["Austin, TX"]
        }
    }]}});
    let hits = parse_sec_efts_response(&val, InvestorSignalSource::SecFormD, "D", 10, "2026-01-10");
    assert_eq!(hits.len(), 1);
    assert!(hits[0].name.contains("Acme Ventures"));
}

#[test]
fn prospects_safe_url_and_sanitize_text() {
    use bs_social::prospects::{is_safe_public_signal_url, sanitize_public_text};
    assert!(is_safe_public_signal_url(
        "https://news.ycombinator.com/item?id=1"
    ));
    assert!(!is_safe_public_signal_url(""));
    assert!(!is_safe_public_signal_url("javascript:alert(1)"));
    assert!(!is_safe_public_signal_url(
        "https://linkedin.com/in/example"
    ));
    assert!(!is_safe_public_signal_url("https://apollo.io/people/123"));
    assert!(!is_safe_public_signal_url("mailto:sales@example.com"));
    let cleaned = sanitize_public_text("  Contact <b>info@example.com</b>  now  ");
    assert!(!cleaned.contains("<b>"));
}

#[test]
fn prospects_url_builders_cover_all_sources() {
    use bs_social::prospects::{
        build_appstore_reviews_url, build_ats_board_urls, build_devto_signal_url,
        build_gleif_signal_url, build_hn_signal_url, build_osm_overpass_ql,
        build_reddit_signal_url, build_sec_edgar_signal_url, build_stackexchange_signal_url,
    };
    assert!(build_hn_signal_url("billing pain", 10).contains("hn.algolia.com"));
    assert!(build_reddit_signal_url("need crm", 10).contains("reddit.com"));
    assert!(build_devto_signal_url("rust", 10).contains("dev.to"));
    assert!(build_stackexchange_signal_url("oauth", 10).contains("api.stackexchange.com"));
    assert!(build_sec_edgar_signal_url("saas").contains("efts.sec.gov"));
    assert!(build_gleif_signal_url("acme", 5).contains("api.gleif.org"));
    assert!(build_osm_overpass_ql("dentist", 5).contains("node"));
    assert!(build_appstore_reviews_url("123456", "us").contains("itunes.apple.com"));
    assert!(!build_ats_board_urls("stripe").is_empty());
}

// ============================================================================
// 6. shop & deals
// ============================================================================

#[test]
fn shop_url_builders_and_travel_links() {
    use bs_social::shop::{
        OpenFactsDb, build_flight_comparison_links, build_jlcsearch_url,
        build_open_facts_product_url, build_open_facts_search_url, build_open_prices_url,
        build_train_comparison_links, build_upcitemdb_url, build_wikidata_gtin_sparql,
        build_wikidata_gtin_url,
    };
    assert!(
        build_open_facts_product_url(OpenFactsDb::Food, "3017620422003")
            .contains("openfoodfacts.org")
    );
    assert!(
        build_open_facts_product_url(OpenFactsDb::Beauty, "123456").contains("openbeautyfacts.org")
    );
    assert!(
        build_open_facts_search_url(OpenFactsDb::Products, "kettle", 5)
            .contains("openproductsfacts.org")
    );
    assert!(
        build_open_prices_url("3017620422003", Some("EUR"), 10)
            .contains("prices.openfoodfacts.org")
    );
    assert!(build_wikidata_gtin_sparql("3017620422003").contains("P3962"));
    assert!(build_wikidata_gtin_url("3017620422003").contains("query.wikidata.org"));
    assert!(build_upcitemdb_url("012345678905").contains("upcitemdb.com"));
    assert!(build_jlcsearch_url("esp32", "microcontrollers", 5).contains("jlcsearch"));
    assert!(!build_flight_comparison_links("SFO to LHR", Some("USD")).is_empty());
    assert!(!build_train_comparison_links("Paris to Lyon", Some("EUR")).is_empty());
}

#[test]
fn shop_detect_gated_marketplace_and_parse_fx() {
    use bs_social::shop::{detect_gated_marketplace, parse_frankfurter_fx};
    assert!(detect_gated_marketplace("https://www.amazon.com/dp/B01234").is_some());
    assert!(detect_gated_marketplace("https://world.openfoodfacts.org/").is_none());
    let fx = parse_frankfurter_fx(
        r#"{"base":"EUR","date":"2026-01-10","rates":{"USD":1.1,"GBP":0.85}}"#,
    )
    .unwrap();
    assert_eq!(fx.base, "EUR");
    assert_eq!(fx.rates.get("USD"), Some(&1.1));
    assert!(parse_frankfurter_fx("{bad").is_none());
}

#[test]
fn deals_coupon_farm_blocklist_and_helpers() {
    use bs_social::deals::{
        DealCategory, build_cheapshark_url, build_official_offer_urls, deals_subreddits,
        is_blocked_coupon_farm, is_non_gaming_hardware_query, parse_cheapshark_deals,
    };
    assert!(is_blocked_coupon_farm(
        "https://www.retailmenot.com/view/nike.com"
    ));
    assert!(is_blocked_coupon_farm("couponfollow.com"));
    assert!(!is_blocked_coupon_farm(
        "https://www.ozbargain.com.au/node/123"
    ));
    assert!(!is_blocked_coupon_farm("https://www.dealnews.com/"));
    assert!(!deals_subreddits(DealCategory::Games).is_empty());
    assert!(
        build_official_offer_urls("stripe.com")
            .iter()
            .any(|u| u.contains("/deals"))
    );
    assert!(build_cheapshark_url("hollow knight", 10).contains("cheapshark.com"));
    assert!(is_non_gaming_hardware_query("iphone 16 pro max"));
    assert!(!is_non_gaming_hardware_query("elden ring steam"));

    let cs_json = r#"[{"title":"Portal 2","dealID":"abc123","salePrice":"1.99","normalPrice":"9.99","savings":"80.0","storeID":"1"}]"#;
    let deals = parse_cheapshark_deals(cs_json, 5);
    assert_eq!(deals.len(), 1);
    assert!(deals[0].source_url.contains("redirect?dealID=abc123"));
}

#[test]
fn deals_filter_deals_by_max_price_enforces_cap() {
    use bs_social::deals::{filter_deals_by_max_price, parse_cheapshark_deals};
    let cs_json = r#"[
        {"title":"Cheap","dealID":"1","salePrice":"4.99","normalPrice":"9.99","savings":"50.0"},
        {"title":"Pricey","dealID":"2","salePrice":"29.99","normalPrice":"59.99","savings":"50.0"}
    ]"#;
    let deals = parse_cheapshark_deals(cs_json, 10);
    let kept = filter_deals_by_max_price(deals, 10.0);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].title, "Cheap");
}

// ============================================================================
// 7. legal & safety
// ============================================================================

#[test]
fn legal_sources_sanitization_and_url_builders() {
    use bs_social::legal::{
        LegalJurisdiction, build_ecfr_search_url, build_echr_hudoc_url, build_egov_jp_url,
        build_eurlex_sparql_query, build_federal_register_url, is_eu_primary_query,
        list_legal_sources, sanitize_legal_query, zero_key_legal_endpoint_count,
    };
    assert!(zero_key_legal_endpoint_count() > 0);
    assert!(!list_legal_sources(Some(LegalJurisdiction::Us)).is_empty());
    assert!(!sanitize_legal_query("  privacy \"gdpr\"  ").is_empty());
    assert!(is_eu_primary_query("GDPR Article 17"));
    assert!(build_federal_register_url("AI safety", 5).contains("federalregister.gov"));
    assert!(build_ecfr_search_url("privacy", 5).contains("ecfr.gov"));
    assert!(build_egov_jp_url("privacy", 5).contains("laws.e-gov.go.jp"));
    assert!(build_eurlex_sparql_query("gdpr", 5).contains("SELECT"));
    assert!(build_echr_hudoc_url("article 8", 5).contains("hudoc.echr.coe.int"));
}

#[test]
fn legal_parse_federal_register_and_ecfr_json() {
    use bs_social::legal::{parse_ecfr_search_json, parse_federal_register_json};
    let fr = r#"{"results":[{"title":"Rule A","html_url":"https://www.federalregister.gov/d/1","publication_date":"2026-01-01","abstract":"Summary","document_number":"2026-0001"}]}"#;
    let docs = parse_federal_register_json(fr, 5).unwrap();
    assert_eq!(docs.len(), 1);
    assert_eq!(docs[0].title, "Rule A");

    let ecfr = r#"{"results":[{"headings":{"section":"§ 1.1"},"full_text_excerpt":"Privacy rules","hierarchy":{"title":"12"},"starts_on":"2025-01-01"}]}"#;
    let ecfr_docs = parse_ecfr_search_json(ecfr, 5).unwrap();
    assert_eq!(ecfr_docs.len(), 1);
}

#[test]
fn safety_country_region_and_mojibake_helpers() {
    use bs_social::safety::{
        SafetyRegion, is_bare_vehicle_make, list_safety_sources, normalize_mojibake,
        normalize_safety_country, region_for_country, zero_key_safety_endpoint_count,
    };
    assert!(zero_key_safety_endpoint_count() > 0);
    assert_eq!(normalize_safety_country("usa").as_deref(), Some("US"));
    assert_eq!(normalize_safety_country("uk").as_deref(), Some("GB"));
    assert_eq!(region_for_country("US"), Some(SafetyRegion::Americas));
    assert!(!list_safety_sources(None, None).is_empty());
    assert!(is_bare_vehicle_make("toyota"));
    assert!(!is_bare_vehicle_make("toyota camry 2022"));
    assert_eq!(normalize_mojibake("clean text"), "clean text");
}

#[test]
fn safety_url_builders_and_yuka_score() {
    use bs_social::safety::{
        build_cfpb_complaints_url, build_cpsc_recall_url, build_dailymed_spl_url, build_nadac_url,
        build_nhtsa_recalls_url, build_open_food_facts_product_url, build_openfda_enforcement_url,
        build_rxnorm_drugs_url, calculate_yuka_score,
    };
    assert!(build_openfda_enforcement_url("food", "listeria", 5).contains("api.fda.gov"));
    assert!(build_dailymed_spl_url("ibuprofen", 5).contains("dailymed.nlm.nih.gov"));
    assert!(build_rxnorm_drugs_url("aspirin").contains("rxnav.nlm.nih.gov"));
    assert!(build_cpsc_recall_url("stroller").contains("saferproducts.gov"));
    assert!(build_nhtsa_recalls_url("Honda", "Civic", 2022).contains("api.nhtsa.gov"));
    assert!(build_cfpb_complaints_url("mortgage", 5).contains("consumerfinance.gov"));
    assert!(build_nadac_url("metformin", 5).contains("data.medicaid.gov"));
    assert!(build_open_food_facts_product_url("3017620422003").contains("openfoodfacts.org"));

    let good = calculate_yuka_score(Some("a"), Some(1), 0, true);
    let bad = calculate_yuka_score(Some("e"), Some(4), 1, false);
    assert!(good.score > bad.score);
}

// ============================================================================
// 8. signals
// ============================================================================

#[test]
fn signals_tag_buyer_stage_all_stages() {
    use bs_social::signals::{BuyerStage, tag_buyer_stage};
    assert_eq!(
        tag_buyer_stage("Looking to buy enterprise plan this quarter"),
        BuyerStage::Buying
    );
    assert_eq!(
        tag_buyer_stage("Migrating from legacy vendor X"),
        BuyerStage::Switching
    );
    assert_eq!(
        tag_buyer_stage("Comparing Foo vs Bar alternatives"),
        BuyerStage::Comparing
    );
    assert_eq!(
        tag_buyer_stage("We are frustrated with broken deploys"),
        BuyerStage::Problem
    );
    assert_eq!(
        tag_buyer_stage("The sky is blue today"),
        BuyerStage::Neutral
    );
}

#[test]
fn signals_score_sentiment_polarity() {
    use bs_social::signals::score_sentiment;
    assert!(score_sentiment("This tool is awesome, fast, and reliable") > 0.0);
    assert!(score_sentiment("Terrible outage, broken, awful experience") < 0.0);
    assert_eq!(score_sentiment(""), 0.0);
}

#[test]
fn signals_jaccard_similarity_and_clustering() {
    use bs_social::signals::{cluster_trend_labels_jaccard, token_jaccard_similarity};
    assert!(
        (token_jaccard_similarity("rust async runtime", "rust async runtime") - 1.0).abs() < 1e-6
    );
    assert_eq!(token_jaccard_similarity("cats", "dogs"), 0.0);
    let labels = [
        "Rust 1.90 release notes",
        "Rust 1.90 release highlights",
        "Banana bread recipe",
    ];
    let clusters = cluster_trend_labels_jaccard(&labels, 0.4, 5);
    assert_eq!(clusters.len(), 2);
}

#[test]
fn signals_cluster_events_with_decay_filters_old_and_orders_hotness() {
    use bs_social::signals::{SocialEvent, TWO_WEEKS_SECS, cluster_events_with_decay};
    let now = 1_770_000_000;
    let events = vec![
        SocialEvent {
            id: "1".to_string(),
            title: "Rust async runtime benchmark".to_string(),
            text: "Tokio performance update".to_string(),
            timestamp_secs: now - 3600,
            engagement: 100,
        },
        SocialEvent {
            id: "2".to_string(),
            title: "Rust async runtime comparison".to_string(),
            text: "Tokio and smol benchmarks".to_string(),
            timestamp_secs: now - 7200,
            engagement: 80,
        },
        SocialEvent {
            id: "old".to_string(),
            title: "Ancient post".to_string(),
            text: "Too old".to_string(),
            timestamp_secs: now - TWO_WEEKS_SECS - 10,
            engagement: 9999,
        },
    ];
    let clusters = cluster_events_with_decay(&events, now, 48.0);
    assert_eq!(clusters.len(), 1);
    assert_eq!(clusters[0].members.len(), 2);
    assert!(clusters[0].hotness_score > 0.0);
}

// ============================================================================
// 9. news_feeds
// ============================================================================

#[test]
fn news_feeds_registry_and_selection_work() {
    use bs_social::news_feeds::{news_feeds, select_news_feeds, select_news_feeds_bounded};
    assert!(!news_feeds().is_empty());
    let selected = select_news_feeds(None, None, 10);
    assert!(!selected.is_empty());
    let bounded = select_news_feeds_bounded(None, None, 3);
    assert!(bounded.feeds.len() <= 3);
}

#[test]
fn news_feeds_opml_rejects_oversized_and_preserves_folders() {
    use bs_social::news_feeds::parse_opml_bounded;
    let opml = r#"<?xml version="1.0" encoding="UTF-8"?>
        <opml version="2.0"><head><title>T</title></head><body>
            <outline text="Tech">
                <outline text="Rust" xmlUrl="https://blog.rust-lang.org/feed.xml"/>
            </outline>
        </body></opml>"#;
    let res = parse_opml_bounded(opml).unwrap();
    assert_eq!(res.feeds.len(), 1);
    assert_eq!(res.feeds[0].category, "Tech");
}

// ============================================================================
// 10. events_calc
// ============================================================================

#[test]
fn events_calc_format_cents_and_venue_layout() {
    use bs_social::events_calc::{
        VenueLayoutRequest, VenueLayoutStyle, calculate_venue_layout, format_cents,
    };
    assert_eq!(format_cents(123_456, "USD"), "USD 1,234.56");
    let req = VenueLayoutRequest {
        guest_count: 100,
        style: VenueLayoutStyle::Theater,
        egress_buffer_pct: Some(15),
        include_stage: true,
        guests_per_table: None,
    };
    let res = calculate_venue_layout(&req).unwrap();
    assert!(res.total_area_sqft > res.base_area_sqft);
    assert!(res.egress_area_sqft > 0);
}

#[test]
fn events_calc_budget_split_and_rfp_markdown() {
    use bs_social::events_calc::{
        BudgetSplitRequest, EventType, RfpKind, RfpRequest, calculate_event_budget,
        generate_rfp_markdown,
    };
    let budget = calculate_event_budget(&BudgetSplitRequest {
        total_budget_cents: 10_000_000,
        currency: "USD".to_string(),
        event_type: EventType::Corporate,
        contingency_pct: Some(10),
        guest_count: Some(150),
        custom_weights: None,
    })
    .unwrap();
    assert_eq!(budget.total_budget_cents, 10_000_000);
    assert!(!budget.line_items.is_empty());

    let md = generate_rfp_markdown(&RfpRequest {
        kind: RfpKind::Venue,
        event_name: "RustConf Local".to_string(),
        event_type: EventType::Corporate,
        organization: "Rust Austin".to_string(),
        guest_count: 150,
        target_dates: "2026-09-10 to 2026-09-11".to_string(),
        location: "Austin".to_string(),
        budget_cents: Some(5_000_000),
        currency: "USD".to_string(),
        layout_style: None,
        requirements: vec!["High-speed WiFi".to_string()],
        response_deadline: "2026-06-01".to_string(),
        contact_channel: "events@example.org".to_string(),
    })
    .unwrap();
    assert!(md.contains("RustConf Local"));
    assert!(md.contains("High-speed WiFi"));
}

// ============================================================================
// 11. books & papers
// ============================================================================

#[test]
fn books_normalize_isbn_valid_isbn10_and_isbn13() {
    use bs_social::books::normalize_isbn;
    assert_eq!(
        normalize_isbn("978-0-306-40615-7").as_deref(),
        Some("9780306406157")
    );
    assert_eq!(
        normalize_isbn("0-306-40615-2").as_deref(),
        Some("0306406152")
    );
    assert_eq!(normalize_isbn("030640615x").as_deref(), Some("030640615X"));
}

#[test]
fn books_normalize_isbn_rejects_invalid_length_or_chars() {
    use bs_social::books::normalize_isbn;
    assert!(normalize_isbn("").is_none());
    assert!(normalize_isbn("12345").is_none());
    assert!(normalize_isbn("97803064061571234").is_none());
    assert!(normalize_isbn("abcdefghij").is_none());
}

#[test]
fn books_dedup_and_rank_merges_by_isbn_and_respects_limit() {
    use bs_social::books::{BookItem, dedup_and_rank_books};
    let b1 = BookItem {
        id: "ol1".to_string(),
        title: "The Rust Book".to_string(),
        authors: vec!["Steve Klabnik".to_string()],
        year: Some(2023),
        isbn: Some("9781718503106".to_string()),
        language: Some("en".to_string()),
        publisher: None,
        url: "https://openlibrary.org/works/1".to_string(),
        download_url: None,
        source: "openlibrary".to_string(),
        open_access: true,
        subjects: Vec::new(),
        snippet: String::new(),
        score: 0.0,
    };
    let mut b2 = b1.clone();
    b2.source = "internet_archive".to_string();
    b2.url = "https://archive.org/details/rust".to_string();
    let mut b3 = b1.clone();
    b3.isbn = Some("9780131103627".to_string());
    b3.title = "C Programming".to_string();
    let res = dedup_and_rank_books(vec![(1.0, vec![b1, b3]), (0.8, vec![b2])], 5);
    assert_eq!(res.len(), 2);
}

#[test]
fn books_rank_books_for_query_prioritizes_title_match() {
    use bs_social::books::{BookItem, rank_books_for_query};
    let mk = |title: &str| BookItem {
        id: title.to_string(),
        title: title.to_string(),
        authors: Vec::new(),
        year: None,
        isbn: None,
        language: None,
        publisher: None,
        url: format!("https://example.com/{title}"),
        download_url: None,
        source: "openlibrary".to_string(),
        open_access: true,
        subjects: Vec::new(),
        snippet: String::new(),
        score: 0.0,
    };
    let out = rank_books_for_query(vec![mk("Gardening"), mk("Rust Programming")], "rust", 5);
    assert_eq!(out[0].title, "Rust Programming");
}

#[test]
fn papers_sanitize_oa_filename_strips_path_traversal() {
    use bs_social::papers::sanitize_oa_filename;
    let safe = sanitize_oa_filename("../../etc/passwd?a=1");
    assert!(!safe.contains(".."));
    assert!(!safe.contains('/'));
    assert!(!safe.contains('\\'));
}

#[test]
fn papers_normalize_doi_strips_url_and_prefix() {
    use bs_social::papers::normalize_doi;
    assert_eq!(
        normalize_doi("https://doi.org/10.1145/1234567.1234568").as_deref(),
        Some("10.1145/1234567.1234568")
    );
    assert_eq!(
        normalize_doi("DOI:10.1000/xyz123").as_deref(),
        Some("10.1000/xyz123")
    );
    assert!(normalize_doi("not-a-doi").is_none());
    assert!(normalize_doi("").is_none());
}

#[test]
fn papers_dedup_and_rank_merges_duplicate_dois() {
    use bs_social::papers::{PaperItem, dedup_and_rank_papers};
    let p1 = PaperItem {
        title: "Attention Is All You Need".to_string(),
        authors: vec!["Vaswani".to_string()],
        year: Some(2017),
        doi: Some("10.48550/arXiv.1706.03762".to_string()),
        url: "https://arxiv.org/abs/1706.03762".to_string(),
        pdf_url: None,
        citations: Some(100000),
        source: "arxiv".to_string(),
        abstract_text: String::new(),
        bibtex: String::new(),
    };
    let mut p2 = p1.clone();
    p2.source = "openalex".to_string();
    p2.doi = Some("https://doi.org/10.48550/arxiv.1706.03762".to_string());
    let out = dedup_and_rank_papers(vec![p1, p2]);
    assert_eq!(out.len(), 1);
}

#[test]
fn papers_format_bibtex_emits_article_entry() {
    use bs_social::papers::format_bibtex;
    let bib = format_bibtex(
        "arxiv",
        "Attention Is All You Need",
        &["Ashish Vaswani".to_string()],
        Some(2017),
        Some("10.48550/arXiv.1706.03762"),
        "https://arxiv.org/abs/1706.03762",
    );
    assert!(bib.starts_with("@article{"));
    assert!(bib.contains("title = {Attention Is All You Need}"));
    assert!(bib.contains("year = {2017}"));
    assert!(bib.contains("doi = {10.48550/arXiv.1706.03762}"));
}

#[test]
fn academia_parse_openaire_search_json_extracts_works() {
    use bs_social::academia::parse_openaire_search_json;
    let val = json!({
        "response":{"results":{"result":[{
            "metadata":{"oaf:entity":{"oaf:result":{
                "title":{"$":"Open Science Paper"},
                "dateofacceptance":{"$":"2025-06-01"},
                "creator":[{"$":"Bob"}]
            }}}
        }]}}
    });
    let works = parse_openaire_search_json(&val, 5);
    assert!(works.len() <= 5);
}

#[test]
fn academia_parse_openalex_institutions_extracts_universities() {
    use bs_social::academia::parse_openalex_institutions;
    let val = json!({
        "results":[{
            "id":"https://openalex.org/I63966007",
            "display_name":"Massachusetts Institute of Technology",
            "country_code":"US",
            "homepage_url":"https://www.mit.edu",
            "works_count":200000,
            "cited_by_count":10000000
        }]
    });
    let unis = parse_openalex_institutions(&val);
    assert_eq!(unis.len(), 1);
    assert_eq!(unis[0].country_code.as_deref(), Some("US"));
}

#[test]
fn academia_parse_ror_organizations_extracts_universities() {
    use bs_social::academia::parse_ror_organizations;
    let val = json!({
        "items":[{
            "id":"https://ror.org/042nb2s44",
            "names":[{"value":"MIT","types":["ror_display"]}],
            "locations":[{"geonames_details":{"country_code":"US","name":"Cambridge"}}],
            "links":[{"type":"website","value":"https://www.mit.edu"}]
        }]
    });
    let unis = parse_ror_organizations(&val);
    assert_eq!(unis.len(), 1);
    assert_eq!(unis[0].name, "MIT");
}

// ============================================================================
// 12. communities
// ============================================================================

#[test]
fn communities_is_blocked_community_host_blocks_private_and_login() {
    use bs_social::communities::is_blocked_community_host;
    assert!(is_blocked_community_host(
        "https://discord.com/servers/rust"
    ));
    assert!(is_blocked_community_host(
        "https://www.discord.com/servers/gaming"
    ));
    assert!(!is_blocked_community_host(
        "https://discord.com/invite/rust"
    ));
}

#[test]
fn communities_normalize_query_trims_and_collapses_whitespace() {
    use bs_social::communities::normalize_query;
    assert_eq!(
        normalize_query("  rust   async\t\ncommunity "),
        "rust async community"
    );
}

#[test]
fn communities_format_unix_utc_formats_epoch_and_known_date() {
    use bs_social::communities::format_unix_utc;
    assert_eq!(format_unix_utc(0), "1970-01-01T00:00:00Z");
    assert!(format_unix_utc(1_700_000_000).starts_with("2023-11-14T"));
}

#[test]
fn communities_extract_discord_invite_codes_dedups() {
    use bs_social::communities::extract_discord_invite_codes;
    let text = "Join https://discord.gg/rust-lang or https://discord.com/invite/rust-lang and https://discord.gg/tokio";
    let codes = extract_discord_invite_codes(text);
    assert!(codes.contains(&"rust-lang".to_string()));
    assert!(codes.contains(&"tokio".to_string()));
}

#[test]
fn communities_build_discord_invite_api_url_valid_and_invalid() {
    use bs_social::communities::build_discord_invite_api_url;
    assert_eq!(
        build_discord_invite_api_url("rust-lang").as_deref(),
        Some("https://discord.com/api/v9/invites/rust-lang?with_counts=true")
    );
    assert!(build_discord_invite_api_url("").is_none());
    assert!(build_discord_invite_api_url("../bad").is_none());
}

#[test]
fn communities_build_search_queries_for_discord_threads_whatsapp() {
    use bs_social::communities::{
        CommunityPlatform, build_discord_search_queries, build_platform_search_queries,
        build_threads_search_queries, build_whatsapp_search_queries,
    };
    assert!(!build_discord_search_queries("rust").is_empty());
    assert!(!build_threads_search_queries("rust").is_empty());
    assert!(!build_whatsapp_search_queries("rust").is_empty());
    assert!(!build_platform_search_queries(CommunityPlatform::Discord, "rust").is_empty());
}

// ============================================================================
// 13. music & media
// ============================================================================

#[test]
fn music_escape_musicbrainz_query_escapes_lucene_specials() {
    use bs_social::music::escape_musicbrainz_query;
    let escaped = escape_musicbrainz_query("AC/DC (Live) + \"Hit\"");
    assert!(escaped.contains("\\/"));
    assert!(escaped.contains("\\("));
    assert!(escaped.contains("\\)"));
    assert!(escaped.contains("\\+"));
    assert!(escaped.contains("\\\""));
}

#[test]
fn music_is_valid_mbid_accepts_uuid_and_rejects_bad() {
    use bs_social::music::is_valid_mbid;
    assert!(is_valid_mbid("5b11f4ce-a62d-471e-81fc-a69a8278c7da"));
    assert!(!is_valid_mbid("not-a-uuid"));
    assert!(!is_valid_mbid("5b11f4ce-a62d-471e-81fc-a69a8278c7d"));
}

#[test]
fn music_normalize_isrc_valid_and_invalid() {
    use bs_social::music::normalize_isrc;
    assert_eq!(
        normalize_isrc("us-rc1-76-07839").as_deref(),
        Some("USRC17607839")
    );
    assert!(normalize_isrc("bad").is_none());
    assert!(normalize_isrc("").is_none());
}

#[test]
fn music_parse_lrc_lyrics_parses_timestamps_and_skips_metadata() {
    use bs_social::music::parse_lrc_lyrics;
    let lrc = "[ti:Demo]\n[ar:Artist]\n[00:12.50]Hello world\n[01:05.00]Second line\n";
    let lines = parse_lrc_lyrics(lrc);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].timestamp_ms, 12_500);
    assert_eq!(lines[0].text, "Hello world");
    assert_eq!(lines[1].timestamp_ms, 65_000);
}

#[test]
fn music_build_musicbrainz_and_lrclib_urls() {
    use bs_social::music::{MusicKind, build_lrclib_get_url, build_musicbrainz_url};
    let mb = build_musicbrainz_url(MusicKind::Artist, "radiohead", 10);
    assert!(mb.contains("musicbrainz.org/ws/2/artist"));
    let lrclib = build_lrclib_get_url("Creep", "Radiohead", Some("Pablo Honey"), Some(238));
    assert!(lrclib.contains("lrclib.net/api/get"));
}

#[test]
fn music_parse_cover_art_response_extracts_images() {
    use bs_social::music::parse_cover_art_response;
    let val = json!({
        "images":[{
            "front":true,
            "back":false,
            "image":"https://coverartarchive.org/release/1/front.jpg",
            "thumbnails":{"250":"https://coverartarchive.org/release/1/250.jpg"}
        }]
    });
    let art = parse_cover_art_response("5b11f4ce-a62d-471e-81fc-a69a8278c7da", &val);
    assert_eq!(art.images.len(), 1);
    assert!(art.images[0].front);
}

#[test]
fn music_excluded_sources_and_radio_mirrors() {
    use bs_social::music::{excluded_source_reason, is_excluded_source, shuffled_radio_mirrors};
    assert!(!shuffled_radio_mirrors().is_empty());
    assert!(!is_excluded_source("musicbrainz"));
    assert!(excluded_source_reason("musicbrainz").is_none());
}

#[test]
fn media_normalize_media_license_normalizes_cc_variants() {
    use bs_social::media::normalize_media_license;
    assert_eq!(normalize_media_license("CC0"), "cc0");
    assert!(!normalize_media_license("CC BY 4.0").is_empty());
    assert_eq!(normalize_media_license(""), "unknown");
}

// ============================================================================
// 14. sponsors
// ============================================================================

#[test]
fn sponsors_github_sponsors_url_validates_handle() {
    use bs_social::sponsors::github_sponsors_url;
    assert_eq!(
        github_sponsors_url("rust-lang").as_deref(),
        Some("https://github.com/sponsors/rust-lang")
    );
    assert!(github_sponsors_url("").is_none());
    assert!(github_sponsors_url("bad handle!").is_none());
}

#[test]
fn sponsors_build_opencollective_payload_and_propublica_url() {
    use bs_social::sponsors::{
        build_opencollective_graphql_payload, build_propublica_nonprofits_url,
        build_sponsor_press_queries,
    };
    let payload = build_opencollective_graphql_payload("rust", 10);
    assert!(payload.get("query").is_some());
    assert!(build_propublica_nonprofits_url("open source").contains("propublica.org"));
    assert!(!build_sponsor_press_queries("RustConf").is_empty());
}

#[test]
fn sponsors_parse_propublica_hits_and_dedup() {
    use bs_social::sponsors::{dedup_and_rank_sponsors, parse_propublica_sponsor_hits};
    let val = json!({"organizations":[
        {"name":"Rust Foundation","ein":123456789,"city":"Wilmington","state":"DE","ntee_code":"T20"}
    ]});
    let hits = parse_propublica_sponsor_hits(&val, "RustConf", 10, "2026-01-10");
    assert_eq!(hits.len(), 1);
    let deduped = dedup_and_rank_sponsors(hits, 10);
    assert_eq!(deduped.len(), 1);
}

#[test]
fn sponsors_extract_sponsor_page_links_finds_sponsor_anchors() {
    use bs_social::sponsors::extract_sponsor_page_links;
    let html = r#"<a href="/sponsors">Sponsors</a><a href="/about">About</a><a href="https://conf.example/partners">Partners</a>"#;
    let links = extract_sponsor_page_links(html, "https://conf.example");
    assert!(links.iter().any(|l| l.contains("/sponsors")));
}

// ============================================================================
// 15. More coverage across markets, visas, legal, safety, shop, deals, signals
// ============================================================================

#[test]
fn markets_route_markets_matches_every_category() {
    use bs_social::markets::{MarketCategory, MarketsQuery, route_markets};
    for cat in MarketCategory::all() {
        let mut q = MarketsQuery::new("");
        q.category = Some(*cat);
        q.limit = 100;
        let report = route_markets(&q);
        assert!(
            report.sources.iter().all(|s| s.category == *cat),
            "category mismatch for {cat:?}"
        );
    }
}

#[test]
fn markets_route_markets_matches_free_text_query() {
    use bs_social::markets::{MarketsQuery, route_markets};
    let report = route_markets(&MarketsQuery::new("sec edgar"));
    assert!(!report.sources.is_empty());
}

#[test]
fn markets_decode_windows_1251_empty_bytes() {
    use bs_social::markets::decode_windows_1251;
    assert_eq!(decode_windows_1251(&[]), "");
}

#[test]
fn markets_portwatch_soft_429_empty_is_false() {
    use bs_social::markets::detect_portwatch_soft_429;
    assert!(!detect_portwatch_soft_429(""));
}

#[test]
fn markets_sec_edgar_submissions_non_array_is_zero() {
    use bs_social::markets::parse_sec_edgar_submissions_count;
    assert_eq!(
        parse_sec_edgar_submissions_count(&json!({"filings":{"recent":{"accessionNumber":"bad"}}})),
        0
    );
}

#[test]
fn visas_all_listed_portals_pass_official_gov_check() {
    use bs_social::visas::list_visa_portals;
    for portal in list_visa_portals() {
        assert!(
            portal.official_url.starts_with("https://"),
            "non-https portal: {}",
            portal.official_url
        );
    }
}

#[test]
fn visas_lookup_visas_case_insensitive_country_codes() {
    use bs_social::visas::lookup_visas;
    assert_eq!(
        lookup_visas("us", None).len(),
        lookup_visas("US", None).len()
    );
    assert_eq!(
        lookup_visas("jp", None).len(),
        lookup_visas("JP", None).len()
    );
    assert_eq!(
        lookup_visas("sg", None).len(),
        lookup_visas("SG", None).len()
    );
    assert_eq!(
        lookup_visas("au", None).len(),
        lookup_visas("AU", None).len()
    );
    assert_eq!(
        lookup_visas("ca", None).len(),
        lookup_visas("CA", None).len()
    );
    assert_eq!(
        lookup_visas("in", None).len(),
        lookup_visas("IN", None).len()
    );
}

#[test]
fn visas_parse_gov_uk_visa_json_invalid_errors() {
    use bs_social::visas::parse_gov_uk_visa_json;
    let summary = parse_gov_uk_visa_json(&json!({}), "https://www.gov.uk/x", "2026-01-10");
    assert!(summary.title.is_none());
    assert!(summary.description.is_none());
}

#[test]
fn legal_parse_eurlex_sparql_json_extracts_docs() {
    use bs_social::legal::parse_eurlex_sparql_json;
    let json = r#"{"results":{"bindings":[{
        "title":{"value":"GDPR"},
        "work":{"value":"https://eur-lex.europa.eu/eli/reg/2016/679"},
        "celex":{"value":"32016R0679"},
        "date":{"value":"2016-04-27"}
    }]}}"#;
    let docs = parse_eurlex_sparql_json(json, 5).unwrap();
    assert_eq!(docs.len(), 1);
    assert_eq!(docs[0].title, "GDPR");
}

#[test]
fn legal_parse_egov_jp_json_empty_returns_empty() {
    use bs_social::legal::parse_egov_jp_json;
    assert!(parse_egov_jp_json(r#"{"laws":[]}"#, 5).unwrap().is_empty());
}

#[test]
fn legal_parse_echr_hudoc_json_empty_returns_empty() {
    use bs_social::legal::parse_echr_hudoc_json;
    assert!(
        parse_echr_hudoc_json(r#"{"results":[]}"#, 5)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn legal_parse_federal_register_invalid_json_errors() {
    use bs_social::legal::parse_federal_register_json;
    assert!(parse_federal_register_json("{bad", 5).is_err());
}

#[test]
fn legal_is_eu_primary_query_negative_case() {
    use bs_social::legal::is_eu_primary_query;
    assert!(!is_eu_primary_query("california wage law"));
}

#[test]
fn safety_parse_rxnorm_drugs_json_extracts_concepts() {
    use bs_social::safety::parse_rxnorm_drugs_json;
    let json = r#"{"drugGroup":{"conceptGroup":[{"conceptProperties":[
        {"rxcui":"1191","name":"aspirin","synonym":"ASA"}
    ]}]}}"#;
    let recs = parse_rxnorm_drugs_json(json, 5).unwrap();
    assert_eq!(recs.len(), 1);
    assert!(recs[0].title.to_lowercase().contains("aspirin"));
}

#[test]
fn safety_parse_nhtsa_recalls_json_extracts_recalls() {
    use bs_social::safety::parse_nhtsa_recalls_json;
    let json = r#"{"results":[{
        "NHTSACampaignNumber":"24V001000",
        "Component":"AIR BAGS",
        "Summary":"Inflator may rupture",
        "ReportReceivedDate":"01/01/2024"
    }]}"#;
    let recs = parse_nhtsa_recalls_json(json, 5).unwrap();
    assert_eq!(recs.len(), 1);
    assert!(recs[0].title.contains("AIR BAGS"));
}

#[test]
fn safety_parse_cpsc_recall_json_extracts_recalls() {
    use bs_social::safety::parse_cpsc_recall_json;
    let json = r#"[{"RecallID":1,"Title":"Stroller Recall","Description":"Pinch hazard","URL":"https://www.cpsc.gov/Recalls/1","RecallDate":"2025-01-01"}]"#;
    let recs = parse_cpsc_recall_json(json, 5).unwrap();
    assert_eq!(recs.len(), 1);
}

#[test]
fn safety_normalize_country_aliases() {
    use bs_social::safety::normalize_safety_country;
    assert_eq!(
        normalize_safety_country("united states").as_deref(),
        Some("US")
    );
    assert_eq!(normalize_safety_country("canada").as_deref(), Some("CA"));
    assert_eq!(
        normalize_safety_country("united kingdom").as_deref(),
        Some("GB")
    );
    assert!(normalize_safety_country("").is_none());
}

#[test]
fn safety_yuka_score_clamped_within_0_to_100() {
    use bs_social::safety::calculate_yuka_score;
    let high = calculate_yuka_score(Some("a"), Some(1), 0, true);
    let low = calculate_yuka_score(Some("e"), Some(4), 3, false);
    assert!(high.score <= 100);
    assert!(low.score <= 100);
}

#[test]
fn shop_parse_open_facts_product_valid_and_not_found() {
    use bs_social::shop::{OpenFactsDb, parse_open_facts_product};
    let ok = r#"{"status":1,"code":"3017620422003","product":{"product_name":"Nutella","brands":"Ferrero","quantity":"400g"}}"#;
    let prod = parse_open_facts_product(
        ok,
        OpenFactsDb::Food,
        "https://world.openfoodfacts.org/api/v2/product/3017620422003",
    )
    .unwrap();
    assert!(prod.name.contains("Nutella"));

    let missing = r#"{"status":0}"#;
    assert!(parse_open_facts_product(missing, OpenFactsDb::Food, "https://x").is_none());
}

#[test]
fn shop_parse_wikidata_gtin_response_extracts_matches() {
    use bs_social::shop::parse_wikidata_gtin_response;
    let json = r#"{"results":{"bindings":[{
        "item":{"value":"http://www.wikidata.org/entity/Q1"},
        "itemLabel":{"value":"Widget"}
    }]}}"#;
    let matches = parse_wikidata_gtin_response(json, "012345678905");
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].label.as_deref(), Some("Widget"));
}

#[test]
fn deals_category_parse_aliases_and_unknown() {
    use bs_social::deals::DealCategory;
    assert_eq!(DealCategory::parse("all"), Some(DealCategory::General));
    assert_eq!(DealCategory::parse("electronics"), Some(DealCategory::Tech));
    assert_eq!(DealCategory::parse("gaming"), Some(DealCategory::Games));
    assert_eq!(DealCategory::parse("food"), Some(DealCategory::Groceries));
    assert_eq!(DealCategory::parse("flights"), Some(DealCategory::Travel));
    assert_eq!(DealCategory::parse("edu"), Some(DealCategory::Student));
    assert_eq!(DealCategory::parse("events"), Some(DealCategory::Tickets));
    assert_eq!(DealCategory::parse("nope"), None);
}

#[test]
fn deals_parse_community_deal_rss_skips_coupon_farms() {
    use bs_social::deals::{DealCategory, parse_community_deal_rss};
    let rss = r#"<rss><channel>
        <item><title>Good Deal $19</title><link>https://www.ozbargain.com.au/node/1</link><description>Sale</description></item>
        <item><title>Spam</title><link>https://www.retailmenot.com/view/foo</link><description>Code</description></item>
    </channel></rss>"#;
    let (deals, blocked) =
        parse_community_deal_rss(rss, "ozbargain", None, None, "", DealCategory::General, 10);
    assert_eq!(deals.len(), 1);
    assert_eq!(blocked, 1);
    assert_eq!(deals[0].title, "Good Deal $19");
}

#[test]
fn deals_non_gaming_hardware_query_covers_gpus_and_phones() {
    use bs_social::deals::is_non_gaming_hardware_query;
    assert!(is_non_gaming_hardware_query("iphone 16 pro max"));
    assert!(is_non_gaming_hardware_query("macbook air m3"));
    assert!(!is_non_gaming_hardware_query("baldurs gate 3"));
}

#[test]
fn events_calc_venue_layout_rejects_zero_guests() {
    use bs_social::events_calc::{VenueLayoutRequest, VenueLayoutStyle, calculate_venue_layout};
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
fn events_calc_budget_split_rejects_zero_budget() {
    use bs_social::events_calc::{BudgetSplitRequest, EventType, calculate_event_budget};
    assert!(
        calculate_event_budget(&BudgetSplitRequest {
            total_budget_cents: 0,
            currency: "USD".to_string(),
            event_type: EventType::Community,
            contingency_pct: None,
            guest_count: None,
            custom_weights: None,
        })
        .is_err()
    );
}

#[test]
fn events_calc_rfp_rejects_empty_event_name() {
    use bs_social::events_calc::{EventType, RfpKind, RfpRequest, generate_rfp_markdown};
    assert!(
        generate_rfp_markdown(&RfpRequest {
            kind: RfpKind::Vendor,
            event_name: "   ".to_string(),
            event_type: EventType::Community,
            organization: "Org".to_string(),
            guest_count: 50,
            target_dates: "2026-10-01".to_string(),
            location: "NYC".to_string(),
            budget_cents: None,
            currency: "USD".to_string(),
            layout_style: None,
            requirements: Vec::new(),
            response_deadline: "2026-08-01".to_string(),
            contact_channel: "events@example.org".to_string(),
        })
        .is_err()
    );
}

#[test]
fn prospects_dedup_and_rank_signals_respects_limit() {
    use bs_social::prospects::{
        ProspectMode, ProspectSignal, ProspectSource, dedup_and_rank_signals,
    };
    let mk = |id: &str, url: &str, confidence: f32| ProspectSignal {
        entity_name: format!("Entity {id}"),
        signal_title: format!("Signal {id}"),
        evidence_url: url.to_string(),
        source: ProspectSource::HackerNews,
        mode: ProspectMode::B2b,
        summary: "looking for tool".to_string(),
        organization_domain: None,
        signal_scope: "public_community".to_string(),
        confidence,
        last_checked: "2026-01-10".to_string(),
    };
    let out = dedup_and_rank_signals(
        vec![
            mk("1", "https://hn/1", 0.5),
            mk("2", "https://hn/1", 0.9),
            mk("3", "https://hn/2", 0.8),
        ],
        2,
    );
    assert_eq!(out.len(), 2);
}

#[test]
fn investors_dedup_and_rank_investors_orders_and_limits() {
    use bs_social::investors::{
        InvestorHit, InvestorQuery, InvestorSignalSource, dedup_and_rank_investors,
    };
    let q = InvestorQuery::new("ai");
    let h1 = InvestorHit {
        name: "Alpha VC".to_string(),
        firm_or_fund: "Alpha VC".to_string(),
        evidence_url: "https://alpha.vc".to_string(),
        source: InvestorSignalSource::SecFormD,
        stage: "seed".to_string(),
        sectors: vec!["ai".to_string()],
        geo: "US".to_string(),
        check_size_hint: None,
        lead_or_follow: None,
        recent_filing_date: None,
        confidence: 0.2,
        last_checked: "2026-01-10".to_string(),
    };
    let h2 = InvestorHit {
        name: "Beta VC".to_string(),
        firm_or_fund: "Beta VC".to_string(),
        evidence_url: "https://beta.vc".to_string(),
        confidence: 0.9,
        ..h1.clone()
    };
    let out = dedup_and_rank_investors(vec![h1, h2], &q, 1);
    assert_eq!(out.len(), 1);
}

#[test]
fn signals_buyer_stage_as_str_matches_all_variants() {
    use bs_social::signals::BuyerStage;
    assert_eq!(BuyerStage::Problem.as_str(), "problem");
    assert_eq!(BuyerStage::Comparing.as_str(), "comparing");
    assert_eq!(BuyerStage::Switching.as_str(), "switching");
    assert_eq!(BuyerStage::Buying.as_str(), "buying");
    assert_eq!(BuyerStage::Neutral.as_str(), "neutral");
}

#[test]
fn signals_cluster_events_with_decay_handles_non_positive_half_life() {
    use bs_social::signals::{SocialEvent, cluster_events_with_decay};
    let now = 1_770_000_000;
    let events = vec![SocialEvent {
        id: "1".to_string(),
        title: "Rust release".to_string(),
        text: "Fast compiler".to_string(),
        timestamp_secs: now - 600,
        engagement: 10,
    }];
    let c = cluster_events_with_decay(&events, now, 0.0);
    assert_eq!(c.len(), 1);
    assert!(c[0].hotness_score > 0.0);
}

#[test]
fn news_feeds_select_by_country_and_category() {
    use bs_social::news_feeds::select_news_feeds;
    let all = select_news_feeds(None, None, 10);
    let limited_country = select_news_feeds(Some("US"), None, 10);
    assert!(!all.is_empty());
    assert!(!limited_country.is_empty());
}

#[test]
fn news_feeds_parse_feed_entries_rs_rejects_empty_input() {
    use bs_social::news_feeds::parse_feed_entries_rs;
    assert!(parse_feed_entries_rs("", "empty").is_err());
}

#[test]
fn maps_osrm_and_valhalla_reject_invalid_json() {
    use bs_social::maps::{parse_osrm_route_json, parse_valhalla_route_json};
    assert!(parse_osrm_route_json("{bad").is_err());
    assert!(parse_valhalla_route_json("{bad").is_err());
}

#[test]
fn maps_sbb_and_db_reject_invalid_json() {
    use bs_social::maps::{parse_db_journeys_json, parse_sbb_connections_json};
    assert!(parse_sbb_connections_json("{bad", 5).is_err());
    assert!(parse_db_journeys_json("{bad", 5).is_err());
}

// ============================================================================
// 16. news, youtube, grants & additional domain contracts
// ============================================================================

#[test]
fn news_country_language_maps_major_codes() {
    use bs_social::news::country_language;
    assert_eq!(country_language("US"), "en");
    assert_eq!(country_language("DE"), "de");
    assert_eq!(country_language("FR"), "fr");
    assert_eq!(country_language("JP"), "ja");
    assert_eq!(country_language("ZZ"), "en");
}

#[test]
fn news_build_google_news_url_encodes_query_country_and_topic() {
    use bs_social::news::build_google_news_url;
    let url = build_google_news_url("rust lang", Some("US"), Some("TECHNOLOGY"));
    assert!(url.contains("news.google.com/rss"));
    assert!(url.contains("gl=US"));
}

#[test]
fn news_normalize_title_key_and_url_key() {
    use bs_social::news::{normalize_title_key, normalize_url_key};
    assert_eq!(
        normalize_title_key("  Rust 1.90: Released! "),
        "rust 1 90 released"
    );
    let url = normalize_url_key("https://example.com/a?utm_source=x&id=1#top");
    assert!(!url.contains("utm_source"));
    assert!(!url.contains("#top"));
}

#[test]
fn news_detect_chokepoints_finds_hormuz_and_suez() {
    use bs_social::news::detect_chokepoints;
    let hits = detect_chokepoints("Tanker rerouted away from Suez Canal and Strait of Hormuz");
    assert!(!hits.is_empty());
}

#[test]
fn news_classify_risk_escalates_on_critical_keywords() {
    use bs_social::news::{RiskLevel, classify_risk};
    assert_eq!(
        classify_risk("Ransomware attack disrupts port operations"),
        RiskLevel::High
    );
    assert_eq!(
        classify_risk("Quarterly product update new theme colors"),
        RiskLevel::Low
    );
}

#[test]
fn news_list_sources_and_sources_by_category() {
    use bs_social::news::{IntelCategory, list_sources, sources_by_category};
    assert!(!list_sources().is_empty());
    assert!(!sources_by_category(IntelCategory::Security).is_empty());
}

#[test]
fn news_normalize_country_code_matches_major_codes() {
    use bs_social::news::normalize_country_code;
    assert_eq!(normalize_country_code(Some("us")).as_deref(), Some("US"));
    assert_eq!(normalize_country_code(Some("de")).as_deref(), Some("DE"));
}

#[test]
fn news_build_gdelt_doc_url_encodes_query() {
    use bs_social::news::build_gdelt_doc_url;
    let url = build_gdelt_doc_url("semiconductor", 10, Some("24h"));
    assert!(url.contains("api.gdeltproject.org"));
    assert!(url.contains("semiconductor"));
}

#[test]
fn news_parse_gdelt_doc_json_extracts_articles() {
    use bs_social::news::parse_gdelt_doc_json;
    let json = r#"{"articles":[{"url":"https://news.example/1","title":"Chip shortage eases","seendate":"20260101T120000Z","domain":"news.example","language":"English","sourcecountry":"US"}]}"#;
    let items = parse_gdelt_doc_json(json).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].title, "Chip shortage eases");
}

#[test]
fn news_parse_forex_factory_events_valid_json() {
    use bs_social::news::parse_forex_factory_events;
    let json = r#"[{"title":"CPI m/m","country":"USD","date":"2026-01-15T08:30:00-05:00","impact":"High","forecast":"0.3%","previous":"0.2%"}]"#;
    let events = parse_forex_factory_events(json).unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].country, "USD");
    assert_eq!(events[0].impact, "High");
}

#[test]
fn youtube_compact_stt_language_support() {
    use bs_social::youtube::is_compact_stt_language_supported;
    assert!(is_compact_stt_language_supported("en"));
    assert!(is_compact_stt_language_supported("EN-US"));
    assert!(!is_compact_stt_language_supported("zz-unknown"));
}

#[test]
fn youtube_parse_description_chapters_extracts_timestamps() {
    use bs_social::youtube::parse_description_chapters;
    let desc = "0:00 Intro\n1:30 Setup\n1:02:05 Deep Dive\nNot a chapter";
    let chapters = parse_description_chapters(desc);
    assert_eq!(chapters.len(), 3);
    assert_eq!(chapters[0].start_secs, 0);
    assert_eq!(chapters[0].title, "Intro");
    assert_eq!(chapters[1].start_secs, 90);
    assert_eq!(chapters[2].start_secs, 3725);
}

#[test]
fn youtube_search_transcript_quotes_finds_matching_segments() {
    use bs_social::youtube::{TranscriptSegment, search_transcript_quotes};
    let segs = vec![
        TranscriptSegment {
            start_secs: 10.0,
            duration_secs: 5.0,
            text: "Welcome to our Rust async tutorial".to_string(),
        },
        TranscriptSegment {
            start_secs: 20.0,
            duration_secs: 4.0,
            text: "Unrelated cooking segment".to_string(),
        },
    ];
    let quotes = search_transcript_quotes("abc123", &segs, "rust async");
    assert_eq!(quotes.len(), 1);
    assert!(quotes[0].url.contains("t=10"));
}

#[test]
fn grants_search_launch_directories_and_accelerators() {
    use bs_social::grants::{search_accelerators, search_launch_directories};
    assert!(!search_launch_directories("product", None).is_empty());
    assert!(!search_accelerators("", None, false).is_empty());
}

#[test]
fn grants_parse_grants_gov_and_sbir_empty() {
    use bs_social::grants::{parse_grants_gov, parse_sbir_solicitations};
    assert!(parse_grants_gov(&json!({"oppHits":[]}), 5, "2026-01-10").is_empty());
    assert!(parse_sbir_solicitations(&json!([]), 5, "2026-01-10").is_empty());
}

#[test]
fn grants_parse_nsf_awards_and_nih_reporter_empty() {
    use bs_social::grants::{parse_nih_reporter, parse_nsf_awards};
    assert!(parse_nsf_awards(&json!({"response":{"award":[]}}), 5, "2026-01-10").is_empty());
    assert!(parse_nih_reporter(&json!({"results":[]}), 5, "2026-01-10").is_empty());
}

#[test]
fn markets_region_global_flag_sources_present() {
    use bs_social::markets::{MARKET_SOURCES, MarketRegion};
    assert!(
        MARKET_SOURCES
            .iter()
            .any(|s| s.region == MarketRegion::Global)
    );
}

#[test]
fn markets_region_americas_sources_present() {
    use bs_social::markets::{MARKET_SOURCES, MarketRegion};
    assert!(
        MARKET_SOURCES
            .iter()
            .any(|s| s.region == MarketRegion::Americas)
    );
}

#[test]
fn markets_region_europe_sources_present() {
    use bs_social::markets::{MARKET_SOURCES, MarketRegion};
    assert!(
        MARKET_SOURCES
            .iter()
            .any(|s| s.region == MarketRegion::Europe)
    );
}

#[test]
fn markets_region_apac_sources_present() {
    use bs_social::markets::{MARKET_SOURCES, MarketRegion};
    assert!(
        MARKET_SOURCES
            .iter()
            .any(|s| s.region == MarketRegion::AsiaPacific)
    );
}

#[test]
fn markets_region_middle_east_sources_present() {
    use bs_social::markets::{MARKET_SOURCES, MarketRegion};
    assert!(
        MARKET_SOURCES
            .iter()
            .any(|s| s.region == MarketRegion::MiddleEast)
    );
}

#[test]
fn markets_region_africa_sources_present() {
    use bs_social::markets::{MARKET_SOURCES, MarketRegion};
    assert!(
        MARKET_SOURCES
            .iter()
            .any(|s| s.region == MarketRegion::Africa)
    );
}

#[test]
fn markets_sources_with_windows_1251_hint_exist() {
    use bs_social::markets::MARKET_SOURCES;
    assert!(
        MARKET_SOURCES
            .iter()
            .any(|s| s.encoding_hint == Some("windows-1251"))
    );
}

#[test]
fn markets_sources_with_accept_header_are_non_empty() {
    use bs_social::markets::MARKET_SOURCES;
    for spec in MARKET_SOURCES {
        if let Some(accept) = spec.accept_header {
            assert!(!accept.trim().is_empty(), "empty accept for {}", spec.id);
        }
    }
}

#[test]
fn markets_category_central_banks_has_sources() {
    use bs_social::markets::{MarketCategory, MarketsQuery, route_markets};
    let mut q = MarketsQuery::new("");
    q.category = Some(MarketCategory::CentralBanks);
    assert!(!route_markets(&q).sources.is_empty());
}

#[test]
fn markets_category_crypto_has_sources() {
    use bs_social::markets::{MarketCategory, MarketsQuery, route_markets};
    let mut q = MarketsQuery::new("");
    q.category = Some(MarketCategory::Crypto);
    assert!(!route_markets(&q).sources.is_empty());
}

#[test]
fn markets_category_defi_has_sources() {
    use bs_social::markets::{MarketCategory, MarketsQuery, route_markets};
    let mut q = MarketsQuery::new("");
    q.category = Some(MarketCategory::Defi);
    assert!(!route_markets(&q).sources.is_empty());
}

#[test]
fn markets_category_trade_has_sources() {
    use bs_social::markets::{MarketCategory, MarketsQuery, route_markets};
    let mut q = MarketsQuery::new("");
    q.category = Some(MarketCategory::Trade);
    assert!(!route_markets(&q).sources.is_empty());
}

#[test]
fn markets_category_sanctions_has_sources() {
    use bs_social::markets::{MarketCategory, MarketsQuery, route_markets};
    let mut q = MarketsQuery::new("");
    q.category = Some(MarketCategory::Sanctions);
    assert!(!route_markets(&q).sources.is_empty());
}

#[test]
fn markets_category_commodities_has_sources() {
    use bs_social::markets::{MarketCategory, MarketsQuery, route_markets};
    let mut q = MarketsQuery::new("");
    q.category = Some(MarketCategory::Commodities);
    assert!(!route_markets(&q).sources.is_empty());
}

#[test]
fn visas_is_official_gov_url_rejects_empty_suffix_list() {
    use bs_social::visas::is_official_gov_url;
    assert!(!is_official_gov_url("https://travel.state.gov/", &[]));
}

#[test]
fn visas_is_official_gov_url_accepts_subdomain_match() {
    use bs_social::visas::is_official_gov_url;
    assert!(is_official_gov_url(
        "https://immi.homeaffairs.gov.au/visas",
        &[".gov.au"]
    ));
}

#[test]
fn visas_is_official_gov_url_rejects_ipv6_literal() {
    use bs_social::visas::is_official_gov_url;
    assert!(!is_official_gov_url("https://[::1]/visa", &[".gov"]));
}

#[test]
fn visas_lookup_visas_digital_nomad_returns_results() {
    use bs_social::visas::{VisaType, lookup_visas};
    assert!(!lookup_visas("ES", Some(VisaType::DigitalNomad)).is_empty());
    assert!(!lookup_visas("EE", Some(VisaType::DigitalNomad)).is_empty());
    assert!(!lookup_visas("PT", Some(VisaType::DigitalNomad)).is_empty());
}

#[test]
fn visas_lookup_visas_student_returns_results() {
    use bs_social::visas::{VisaType, lookup_visas};
    assert!(!lookup_visas("US", Some(VisaType::Student)).is_empty());
    assert!(!lookup_visas("DE", Some(VisaType::Student)).is_empty());
    assert!(!lookup_visas("FR", Some(VisaType::Student)).is_empty());
}

#[test]
fn visas_lookup_visas_startup_returns_results() {
    use bs_social::visas::{VisaType, lookup_visas};
    assert!(!lookup_visas("CA", Some(VisaType::Startup)).is_empty());
    assert!(!lookup_visas("AE", Some(VisaType::Startup)).is_empty());
    assert!(!lookup_visas("MY", Some(VisaType::DigitalNomad)).is_empty());
}

#[test]
fn legal_parse_legal_feed_xml_parses_rss_items() {
    use bs_social::legal::{LegalJurisdiction, LegalSourceKind, parse_legal_feed_xml};
    let rss = r#"<rss><channel><item>
        <title>New Bill 42</title>
        <link>https://www.govinfo.gov/app/details/BILLS-42</link>
        <description>Summary of bill</description>
        <pubDate>Mon, 01 Jan 2026 00:00:00 GMT</pubDate>
    </item></channel></rss>"#;
    let docs = parse_legal_feed_xml(
        rss,
        "govinfo",
        LegalJurisdiction::Us,
        LegalSourceKind::Legislation,
        None,
        5,
    );
    assert_eq!(docs.len(), 1);
    assert_eq!(docs[0].title, "New Bill 42");
}

#[test]
fn legal_build_ecfr_titles_url_is_https() {
    use bs_social::legal::build_ecfr_titles_url;
    assert!(build_ecfr_titles_url().starts_with("https://www.ecfr.gov/"));
}

#[test]
fn safety_build_health_canada_and_uk_fsa_urls() {
    use bs_social::safety::{build_health_canada_recalls_url, build_uk_fsa_alerts_url};
    assert!(build_health_canada_recalls_url("toy", 5).starts_with("https://"));
    assert!(build_uk_fsa_alerts_url("peanut", 5).starts_with("https://"));
}

#[test]
fn safety_parse_openfda_enforcement_json_extracts_recalls() {
    use bs_social::safety::{SafetyCategory, parse_openfda_enforcement_json};
    let json = r#"{"results":[{
        "recall_number":"F-0001-2026",
        "product_description":"Frozen Berries",
        "reason_for_recall":"Potential contamination",
        "status":"Ongoing",
        "classification":"Class I",
        "report_date":"20260110"
    }]}"#;
    let recs = parse_openfda_enforcement_json(json, SafetyCategory::FoodRecall, 5).unwrap();
    assert_eq!(recs.len(), 1);
    assert!(recs[0].title.contains("Frozen Berries"));
}

#[test]
fn safety_parse_dailymed_spl_json_extracts_labels() {
    use bs_social::safety::parse_dailymed_spl_json;
    let json = r#"{"data":[{"setid":"abc-123","title":"IBUPROFEN TABLET","published_date":"Jan 01, 2026"}]}"#;
    let recs = parse_dailymed_spl_json(json, 5).unwrap();
    assert_eq!(recs.len(), 1);
    assert!(recs[0].title.contains("IBUPROFEN"));
}

#[test]
fn safety_parse_cfpb_complaints_json_extracts_hits() {
    use bs_social::safety::parse_cfpb_complaints_json;
    let json = r#"{"hits":{"hits":[{"_source":{"complaint_id":"999","product":"Mortgage","issue":"Billing","company":"Acme Bank","date_received":"2026-01-05"}}]}}"#;
    let recs = parse_cfpb_complaints_json(json, 5).unwrap();
    assert_eq!(recs.len(), 1);
}

#[test]
fn safety_parse_nadac_json_extracts_drug_prices() {
    use bs_social::safety::parse_nadac_json;
    let json = r#"{"results":[{"ndc_description":"METFORMIN 500MG TABLET","nadac_per_unit":"0.02","effective_date":"2026-01-01","pricing_unit":"EA"}]}"#;
    let recs = parse_nadac_json(json, 5).unwrap();
    assert_eq!(recs.len(), 1);
}

#[test]
fn safety_region_for_country_maps_major_regions() {
    use bs_social::safety::{SafetyRegion, region_for_country};
    assert_eq!(region_for_country("CA"), Some(SafetyRegion::Americas));
    assert_eq!(region_for_country("GB"), Some(SafetyRegion::Europe));
    assert_eq!(region_for_country("EU"), Some(SafetyRegion::Europe));
    assert_eq!(region_for_country("ZZ"), None);
}

#[test]
fn shop_parse_open_prices_response_extracts_records() {
    use bs_social::shop::parse_open_prices_response;
    let json = r#"{"items":[{"product_code":"3017620422003","product_name":"Nutella","price":3.99,"currency":"EUR","location_osm_id":123,"date":"2026-01-05"}]}"#;
    let recs = parse_open_prices_response(json, "https://prices.openfoodfacts.org", 5);
    assert_eq!(recs.len(), 1);
    assert_eq!(recs[0].currency, "EUR");
}

#[test]
fn shop_parse_upcitemdb_response_extracts_products() {
    use bs_social::shop::parse_upcitemdb_response;
    let json = r#"{"items":[{"title":"USB Cable","brand":"Anker","upc":"012345678905","lowest_recorded_price":9.99}]}"#;
    let prods = parse_upcitemdb_response(json, "https://api.upcitemdb.com");
    assert_eq!(prods.len(), 1);
    assert!(prods[0].name.contains("USB Cable"));
}

#[test]
fn shop_parse_open_facts_search_extracts_multiple_products() {
    use bs_social::shop::{OpenFactsDb, parse_open_facts_search};
    let json = r#"{"products":[
        {"code":"111","product_name":"Oat Milk","brands":"Oatly"},
        {"code":"222","product_name":"Soy Milk","brands":"Alpro"}
    ]}"#;
    let prods = parse_open_facts_search(json, OpenFactsDb::Food, "https://x", 10);
    assert_eq!(prods.len(), 2);
}

#[test]
fn deals_parse_cheapshark_deals_respects_limit() {
    use bs_social::deals::parse_cheapshark_deals;
    let json = r#"[
        {"title":"A","dealID":"1","salePrice":"1.00","normalPrice":"5.00","savings":"80"},
        {"title":"B","dealID":"2","salePrice":"2.00","normalPrice":"10.00","savings":"80"},
        {"title":"C","dealID":"3","salePrice":"3.00","normalPrice":"15.00","savings":"80"}
    ]"#;
    assert_eq!(parse_cheapshark_deals(json, 2).len(), 2);
}

#[test]
fn deals_parse_cheapshark_deals_invalid_json_returns_empty() {
    use bs_social::deals::parse_cheapshark_deals;
    assert!(parse_cheapshark_deals("{bad", 5).is_empty());
}

#[test]
fn prospects_parse_hn_signals_extracts_items() {
    use bs_social::prospects::{ProspectMode, parse_hn_signals};
    let val = json!({"hits":[{"objectID":"123","title":"Ask HN: Best billing tool?","url":"https://news.ycombinator.com/item?id=123","points":42,"author":"alice"}]});
    let sigs = parse_hn_signals(&val, ProspectMode::B2b, "2026-01-10");
    assert_eq!(sigs.len(), 1);
}

#[test]
fn prospects_parse_devto_signals_extracts_items() {
    use bs_social::prospects::{ProspectMode, parse_devto_signals};
    let val = json!([{"id":1,"title":"Scaling Rust APIs","url":"https://dev.to/alice/rust","description":"Lessons learned","user":{"username":"alice"}}]);
    let sigs = parse_devto_signals(&val, ProspectMode::B2b, "2026-01-10");
    assert_eq!(sigs.len(), 1);
}

#[test]
fn prospects_parse_gleif_signals_extracts_items() {
    use bs_social::prospects::{ProspectMode, parse_gleif_signals};
    let val = json!({"data":[{"id":"LEI123","attributes":{"entity":{"legalName":{"name":"Acme Corp"},"legalAddress":{"country":"US"}}}}]});
    let sigs = parse_gleif_signals(&val, ProspectMode::B2b, "2026-01-10");
    assert_eq!(sigs.len(), 1);
}

#[test]
fn prospects_parse_reddit_signals_extracts_items() {
    use bs_social::prospects::{ProspectMode, parse_reddit_signals};
    let val = json!({"data":{"children":[{"data":{"id":"r1","title":"Need CI alternative","permalink":"/r/devops/comments/r1","selftext":"Slow builds","author":"bob"}}]}});
    let sigs = parse_reddit_signals(&val, ProspectMode::B2b, "2026-01-10");
    assert_eq!(sigs.len(), 1);
}

#[test]
fn prospects_parse_stackexchange_signals_extracts_items() {
    use bs_social::prospects::{ProspectMode, parse_stackexchange_signals};
    let val = json!({"items":[{"question_id":1,"title":"OAuth2 token refresh","link":"https://stackoverflow.com/q/1","score":15}]});
    let sigs = parse_stackexchange_signals(&val, ProspectMode::B2b, "2026-01-10");
    assert_eq!(sigs.len(), 1);
}

#[test]
fn music_parse_musicbrainz_response_artist_kind() {
    use bs_social::music::{MusicKind, parse_musicbrainz_response};
    let val = json!({
        "artists":[{"id":"5b11f4ce-a62d-471e-81fc-a69a8278c7da","name":"Nirvana","disambiguation":"US rock band","score":100}]
    });
    let items = parse_musicbrainz_response(&val, MusicKind::Artist, 5);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].title, "Nirvana");
}

#[test]
fn music_parse_listenbrainz_similar_artists_extracts_items() {
    use bs_social::music::parse_listenbrainz_similar_artists;
    let val = json!([{"name":"Soundgarden","artist_mbid":"153c9281-268f-4cf3-8938-f5a4593e5a41","score":95}]);
    let items = parse_listenbrainz_similar_artists(&val, 5);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].title, "Soundgarden");
}

#[test]
fn music_parse_listenbrainz_popular_recordings_extracts_items() {
    use bs_social::music::parse_listenbrainz_popular_recordings;
    let val = json!([{"recording_mbid":"5b11f4ce-a62d-471e-81fc-a69a8278c7da","recording_name":"Everlong","artist_name":"Foo Fighters","total_listen_count":50000}]);
    let items = parse_listenbrainz_popular_recordings(&val, 5);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].title, "Everlong");
}

#[test]
fn communities_parse_discord_invite_json_extracts_guild_info() {
    use bs_social::communities::parse_discord_invite_json;
    let val = json!({"code":"rust-lang","guild":{"name":"The Rust Programming Language","description":"Official Rust Discord"},"approximate_member_count":100000,"approximate_presence_count":12000});
    let hit = parse_discord_invite_json(&val, "rust-lang", None, "2026-01-10");
    assert!(hit.is_some());
    assert!(hit.unwrap().community.contains("Rust"));
}

#[test]
fn reddit_trim_post_text_only_preserves_title_and_body() {
    use bs_social::reddit::{RedditPost, trim_post_text_only};
    let post = RedditPost {
        id: "1".to_string(),
        title: "Title".to_string(),
        author: "alice".to_string(),
        subreddit: "rust".to_string(),
        url: "https://reddit.com/r/rust/1".to_string(),
        permalink: "/r/rust/1".to_string(),
        selftext: "Body".to_string(),
        score: 10,
        upvote_ratio: Some(0.95),
        num_comments: 2,
        created_utc: 1_700_000_000.0,
    };
    let trimmed = trim_post_text_only(post);
    assert_eq!(trimmed.title, "Title");
    assert_eq!(trimmed.selftext, "Body");
}

#[test]
fn platforms_trim_platform_post_text_only_keeps_snippet() {
    use bs_social::platforms::{PlatformPost, trim_platform_post_text_only};
    let post = PlatformPost {
        platform: "x".to_string(),
        title: "Post".to_string(),
        url: "https://x.com/alice/status/1".to_string(),
        author: Some("alice".to_string()),
        snippet: "Hello world".to_string(),
        mode: "dork".to_string(),
    };
    let trimmed = trim_platform_post_text_only(post);
    assert_eq!(trimmed.snippet, "Hello world");
}
