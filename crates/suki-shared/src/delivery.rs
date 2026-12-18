use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Destination {
    pub address: String,
    pub lat: f64,
    pub lng: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct DeliveryQuote {
    pub id: String,
    pub address: String,
    pub lat: f64,
    pub lng: f64,
    pub distance_meters: i64,
    pub delivery_fee_centavos: i64,
    pub base_fee_centavos: i64,
    pub per_km_centavos: i64,
    pub expires_at: i64,
    pub weight_grams: Option<i64>,
    pub per_kg_centavos: Option<i64>,
}

pub const BANKEROHAN_LAT: f64 = 7.0644;
pub const BANKEROHAN_LNG: f64 = 125.6027;
pub const MINIMUM_FEE_CENTAVOS: i64 = 8500;
pub const DISTANCE_RATE_CENTAVOS: i64 = 700;
pub const WEIGHT_RATE_CENTAVOS: i64 = 500;
pub const MAX_CART_WEIGHT_GRAMS: i64 = 100_000;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WeightedDestination {
    pub address: String,
    pub lat: f64,
    pub lng: f64,
    pub weight_grams: i64,
}

/// Apply the floor after adding both rates, rounding half up once.
pub fn weighted_fee(meters: i64, grams: i64) -> Option<i64> {
    if meters <= 0 || !(1..=MAX_CART_WEIGHT_GRAMS).contains(&grams) {
        return None;
    }
    let scaled = meters
        .checked_mul(DISTANCE_RATE_CENTAVOS)?
        .checked_add(grams.checked_mul(WEIGHT_RATE_CENTAVOS)?)?;
    Some(((scaled.checked_add(500)?) / 1000).max(MINIMUM_FEE_CENTAVOS))
}

/// Each quantity is expressed in thousandths of the product's selling unit.
pub fn line_weight_milligrams(unit_grams: i64, quantity_milli: i64) -> Option<i64> {
    if !(1..=50_000).contains(&unit_grams)
        || !(1..=crate::pricing::MAX_QUANTITY_MILLI).contains(&quantity_milli)
    {
        return None;
    }
    Some(unit_grams * quantity_milli)
}

/// Round nonnegative milligrams up to whole grams.
pub fn grams_rounded_up(milligrams: i64) -> Option<i64> {
    if milligrams < 0 {
        return None;
    }
    milligrams.checked_add(999).map(|value| value / 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounded_weight_handles_boundaries_without_overflow() {
        assert_eq!(grams_rounded_up(0), Some(0));
        assert_eq!(grams_rounded_up(1), Some(1));
        assert_eq!(grams_rounded_up(1000), Some(1));
        assert_eq!(grams_rounded_up(1001), Some(2));
        assert_eq!(grams_rounded_up(-1), None);
        assert_eq!(grams_rounded_up(i64::MAX), None);
    }

    #[test]
    fn bankerohan_example_quotes() {
        assert_eq!(weighted_fee(3000, 2000), Some(8500));
        assert_eq!(weighted_fee(14_500, 5_500), Some(12_900));
        assert_eq!(weighted_fee(15000, 10000), Some(15500));
        assert_eq!(weighted_fee(15000, 10001), Some(15501));
        assert_eq!(weighted_fee(15001, 10001), Some(15501));
        assert_eq!(weighted_fee(15000, MAX_CART_WEIGHT_GRAMS), Some(60_500));
        assert_eq!(weighted_fee(15000, MAX_CART_WEIGHT_GRAMS + 1), None);
        assert_eq!(weighted_fee(15000, 0), None);
        assert_eq!(weighted_fee(i64::MAX, 10000), None);
    }

    #[test]
    fn documented_pricing_examples_match_canonical_implementation() {
        use crate::pricing::{DEFAULT_MINIMUM_CENTAVOS, cost, delivery_fee, peso};

        let doc = include_str!("../../../docs/DELIVERY_AND_PRICING.md");
        let backend_readme = include_str!("../../suki-backend/README.md");
        let setup_doc = include_str!("../../../docs/SETUP.md");
        let prod_doc = include_str!("../../../docs/PRODUCTION_DEPLOYMENT.md");

        let sub_gram = line_weight_milligrams(500, 501).and_then(grams_rounded_up);
        assert_eq!(sub_gram, Some(251));

        let floor_breakdown = crate::snapshots::delivery_breakdown(
            "q".into(),
            3_000,
            Some(2_000),
            MINIMUM_FEE_CENTAVOS,
            DISTANCE_RATE_CENTAVOS,
        )
        .expect("floor breakdown");
        let floor_fee = floor_breakdown.total_centavos;
        let floor_top_up = floor_breakdown.floor_top_up_centavos;
        let toril_fee = weighted_fee(14_500, 5_500).expect("toril example");
        let above_floor_fee = weighted_fee(15_000, 10_000).expect("above floor example");
        let half_up_exact_fee = weighted_fee(15_000, 10_001).expect("half-up example");
        let combined_half_up_fee = weighted_fee(15_001, 10_001).expect("combined half-up example");
        let min_order_total = DEFAULT_MINIMUM_CENTAVOS + floor_fee;
        let line_round_up = cost(101, 500).expect("half-up line example");
        let line_round_down = cost(1, 499).expect("sub-half line example");

        let legacy_exact = delivery_fee(6_000, 350, 5_000).expect("legacy 5km");
        let legacy_round = delivery_fee(6_000, 350, 1_234).expect("legacy 1.234km");
        let legacy_short = delivery_fee(6_000, 350, 10).expect("legacy 10m");

        for expected in [
            format!("`BANKEROHAN_LAT = {BANKEROHAN_LAT}`, `BANKEROHAN_LNG = {BANKEROHAN_LNG}`"),
            format!(
                "**`{MINIMUM_FEE_CENTAVOS}` centavos** (`{}`)",
                peso(MINIMUM_FEE_CENTAVOS)
            ),
            format!(
                "**`{DISTANCE_RATE_CENTAVOS}` centavos/km** (`{}`/km)",
                peso(DISTANCE_RATE_CENTAVOS)
            ),
            format!(
                "**`{WEIGHT_RATE_CENTAVOS}` centavos/kg** (`{}`/kg)",
                peso(WEIGHT_RATE_CENTAVOS)
            ),
            format!(
                "Goods `{}` (`{DEFAULT_MINIMUM_CENTAVOS}`)",
                peso(DEFAULT_MINIMUM_CENTAVOS)
            ),
            format!(
                "**`{}`** (`{floor_fee}`, top-up `{floor_top_up}`)",
                peso(floor_fee)
            ),
            format!("**`{}`** (`{toril_fee}`)", peso(toril_fee)),
            format!("**`{}`** (`{above_floor_fee}`)", peso(above_floor_fee)),
            format!("**`{}`** (`{half_up_exact_fee}`)", peso(half_up_exact_fee)),
            format!(
                "**`{}`** (`{combined_half_up_fee}`)",
                peso(combined_half_up_fee)
            ),
            "**`251 g`**".to_owned(),
            format!("**`{}`** (`{line_round_up}`)", peso(line_round_up)),
            format!("**`{}`** (`{line_round_down}`)", peso(line_round_down)),
            format!("**`{}`** (`{min_order_total}`)", peso(min_order_total)),
            format!("**`{}`** (`{legacy_exact}`)", peso(legacy_exact)),
            format!("**`{}`** (`{legacy_round}`)", peso(legacy_round)),
            format!("**`{}`** (`{legacy_short}`)", peso(legacy_short)),
        ] {
            assert!(
                doc.contains(&expected),
                "docs/DELIVERY_AND_PRICING.md missing derived figure: {expected}"
            );
        }

        for guide in [backend_readme, setup_doc, prod_doc] {
            assert!(
                guide.contains("DELIVERY_AND_PRICING.md"),
                "guide must link canonical DELIVERY_AND_PRICING.md"
            );
            assert!(guide.contains(&peso(DISTANCE_RATE_CENTAVOS)));
            assert!(guide.contains(&peso(WEIGHT_RATE_CENTAVOS)));
        }
        assert!(
            backend_readme.contains("[Legacy — disabled unless `SUKI_ALLOW_LEGACY_QUOTES=true`]")
        );
        assert!(!setup_doc.trim_end().ends_with('<'));
    }
}
