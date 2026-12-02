//! One rounding rule for UI estimates and authoritative MariaDB order snapshots.

pub const DEFAULT_MINIMUM_CENTAVOS: i64 = 45_000;
pub const MAX_GOODS_CENTAVOS: i64 = 100_000_000;
pub const MAX_QUANTITY_MILLI: i64 = 1_000_000;

pub fn cost(price: i64, quantity: i64) -> Option<i64> {
    if !(0..=MAX_GOODS_CENTAVOS).contains(&price) || !(0..=MAX_QUANTITY_MILLI).contains(&quantity) {
        return None;
    }
    Some((price * quantity + 500) / 1000)
}

/// Calculate a delivery fee without allowing negative inputs or integer overflow.
pub fn delivery_fee(base: i64, per_km: i64, meters: i64) -> Option<i64> {
    if base < 0 || per_km < 0 || meters < 0 {
        return None;
    }
    let distance_charge = per_km.checked_mul(meters)?.checked_add(500)? / 1000;
    base.checked_add(distance_charge)
}

pub fn permits_goods_subtotal(goods: i64, minimum: i64) -> bool {
    (minimum..=MAX_GOODS_CENTAVOS).contains(&goods)
}

pub fn peso(centavos: i64) -> String {
    let abs = centavos.unsigned_abs();
    format!(
        "{}₱{}.{:02}",
        if centavos < 0 { "-" } else { "" },
        abs / 100,
        abs % 100
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_round_half_up_without_floating_point() {
        assert_eq!(cost(101, 500), Some(51));
        assert_eq!(cost(1, 499), Some(0));
        assert_eq!(cost(1, 500), Some(1));
        assert_eq!(cost(100, i64::MAX), None);
        assert_eq!(peso(i64::MIN), "-₱92233720368547758.08");
    }

    #[test]
    fn delivery_fee_rejects_negative_inputs_and_overflow() {
        assert_eq!(delivery_fee(6000, 350, 5000), Some(7750));
        assert_eq!(delivery_fee(-1, 350, 5000), None);
        assert_eq!(delivery_fee(6000, -1, 5000), None);
        assert_eq!(delivery_fee(6000, 350, -1), None);
        assert_eq!(delivery_fee(0, i64::MAX, i64::MAX), None);
        assert_eq!(delivery_fee(i64::MAX, 0, 0), Some(i64::MAX));
    }

    #[test]
    fn minimum_and_cap_apply_to_goods_only() {
        assert!(!permits_goods_subtotal(
            DEFAULT_MINIMUM_CENTAVOS - 1,
            DEFAULT_MINIMUM_CENTAVOS
        ));
        assert!(permits_goods_subtotal(
            DEFAULT_MINIMUM_CENTAVOS,
            DEFAULT_MINIMUM_CENTAVOS
        ));
        assert!(!permits_goods_subtotal(
            MAX_GOODS_CENTAVOS + 1,
            DEFAULT_MINIMUM_CENTAVOS
        ));
    }
}
