#![no_main]

use bs_extract::commerce::{Money, ShippingStatus, compute_landed_price, parse_money};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(input) = std::str::from_utf8(data) else {
        return;
    };

    let default_currencies = [None, Some("USD"), Some("EUR"), Some("GBP"), Some("JPY")];
    for default_currency in default_currencies {
        if let Some(money) = parse_money(input, default_currency) {
            let _ = money.is_zero();
            let _ = money.to_major_f64();
            let _ = money.format_display();
            let _ = money.cmp_same_currency(&money);
            let _ = money.checked_add(&money);

            let zero = Money::new(0, money.scale, &money.currency);
            let (landed, _status) = compute_landed_price(&money, Some(&zero));
            assert_eq!(landed.currency, money.currency);

            let other_currency = if money.currency == "USD" { "EUR" } else { "USD" };
            let mismatch_ship = Money::new(500, money.scale, other_currency);
            let (landed_mismatch, status_mismatch) =
                compute_landed_price(&money, Some(&mismatch_ship));
            assert_eq!(landed_mismatch, money);
            assert_eq!(status_mismatch, ShippingStatus::Unknown);
        }
    }

    if let Some((base_s, ship_s)) = input.split_once('|') {
        if let (Some(base), Some(ship)) = (
            parse_money(base_s, Some("USD")),
            parse_money(ship_s, Some("USD")),
        ) {
            let _ = compute_landed_price(&base, Some(&ship));
        }
        if let (Some(base), Some(ship)) = (
            parse_money(base_s, Some("USD")),
            parse_money(ship_s, Some("EUR")),
        ) {
            let (landed, status) = compute_landed_price(&base, Some(&ship));
            if !base.currency.eq_ignore_ascii_case(&ship.currency) && ship.amount_minor > 0 {
                assert_eq!(landed, base);
                assert_eq!(status, ShippingStatus::Unknown);
            }
        }
    }
});
