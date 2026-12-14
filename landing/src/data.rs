use serde::Serialize;
use std::time::Instant;
use suki_shared::{
    delivery::{MINIMUM_FEE_CENTAVOS, weighted_fee},
    pricing::{cost, peso},
};

#[derive(Debug, Clone, Serialize)]
pub struct MarketHub {
    pub id: &'static str,
    pub name: &'static str,
    pub tag: &'static str,
    pub description: &'static str,
    pub specialties: &'static [&'static str],
    pub operating_hours: &'static str,
    pub active_vendors: u32,
    pub location: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct PriceItem {
    pub slug: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub unit: &'static str,
    pub palengke_centavos: i64,
    pub supermarket_centavos: i64,
    pub palengke_price: f64,
    pub supermarket_price: f64,
    pub savings_percent: u32,
    pub image_path: &'static str,
    pub origin_market: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct DavaoDistrict {
    pub name: &'static str,
    pub distance_meters: i64,
    pub distance_km: f64,
    pub est_minutes: u32,
    pub delivery_fee: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BasketLine {
    pub slug: &'static str,
    pub qty_milli: i64,
}

#[derive(Debug, Clone)]
pub struct ResolvedBasketLine {
    pub item: PriceItem,
    pub qty_milli: i64,
    pub line_centavos: i64,
}

#[derive(Debug, Clone)]
pub struct ComputedQuote {
    pub district: DavaoDistrict,
    pub active_preset: &'static str,
    pub lines: Vec<ResolvedBasketLine>,
    pub basket_param: String,
    pub subtotal_centavos: i64,
    pub delivery_centavos: i64,
    pub retail_total_centavos: i64,
    pub total_centavos: i64,
    pub savings_centavos: i64,
    pub savings_percent: u32,
    pub quote_available: bool,
    pub calculated_in_microseconds: u64,
}

impl ComputedQuote {
    pub fn subtotal_peso(&self) -> String {
        peso(self.subtotal_centavos)
    }

    pub fn delivery_peso(&self) -> String {
        if self.quote_available {
            peso(self.delivery_centavos)
        } else {
            "Unavailable".into()
        }
    }

    pub fn retail_total_peso(&self) -> String {
        if self.quote_available {
            peso(self.retail_total_centavos)
        } else {
            "Unavailable".into()
        }
    }

    pub fn total_peso(&self) -> String {
        if self.quote_available {
            peso(self.total_centavos)
        } else {
            "Unavailable".into()
        }
    }

    pub fn savings_peso(&self) -> String {
        if self.quote_available {
            peso(self.savings_centavos)
        } else {
            "Unavailable".into()
        }
    }

    pub fn savings_percent_label(&self) -> String {
        if self.quote_available {
            format!("{}%", self.savings_percent)
        } else {
            "Unavailable".into()
        }
    }
}

pub fn get_market_hubs() -> Vec<MarketHub> {
    vec![
        MarketHub {
            id: "bankerohan-produce",
            name: "Bankerohan Produce Bagsakan",
            tag: "Wholesale & Upland Produce Wing",
            description: "Our flagship central bagsakan hall along the Davao River. Direct wholesale drops of Marilog highland cabbage, tomatoes, carrots, and native eggplants.",
            specialties: &[
                "Marilog Highland Cabbage",
                "Organic Highland Carrots",
                "Native Davao Tomatoes",
                "Davao Eggplant (Talong)",
            ],
            operating_hours: "24 Hours (Wholesale Bagsakan: 11:00 PM - 6:00 AM)",
            active_vendors: 68,
            location: "Produce Pavilion, Bankerohan Public Market",
        },
        MarketHub {
            id: "bankerohan-seafood",
            name: "Bankerohan Wet & Seafood Wing",
            tag: "Dawn Gulf Catch & Ice Dock",
            description: "Fresh morning Davao Gulf tuna steaks, coastal catch, and ice-packed seafood weighed directly at our partner Bankerohan wet market stalls.",
            specialties: &[
                "Yellowfin Tuna Loins",
                "Ice-Packed Coastal Fish",
                "Fresh Cleaned Cuts",
                "Weighted Stall Packs",
            ],
            operating_hours: "4:00 AM - 7:30 PM (Daily Dawn Weighing)",
            active_vendors: 42,
            location: "Wet Market Wing, Bankerohan Public Market",
        },
        MarketHub {
            id: "bankerohan-poultry",
            name: "Bankerohan Meat & Fruit Arcade",
            tag: "Native Poultry & Davao Fruits",
            description: "Verified dressed poultry stalls paired with Davao Puyat durian, sweet mangoes, and ripe lakatan bananas consolidated inside Bankerohan.",
            specialties: &[
                "Fresh Dressed Chicken",
                "Davao Puyat Durian",
                "Sweet Davao Mangoes",
                "Lakatan Prime Bananas",
            ],
            operating_hours: "5:00 AM - 8:00 PM (Bankerohan Cold Consolidation)",
            active_vendors: 38,
            location: "Fruit & Meat Annex, Bankerohan Public Market",
        },
    ]
}

pub fn get_price_index() -> Vec<PriceItem> {
    vec![
        PriceItem {
            slug: "tuna",
            name: "Yellowfin Tuna Steak",
            category: "Seafood",
            unit: "per kg",
            palengke_centavos: 38_000,
            supermarket_centavos: 59_000,
            palengke_price: 380.00,
            supermarket_price: 590.00,
            savings_percent: 36,
            image_path: "/assets/images/fish.jpg",
            origin_market: "Bankerohan Seafood Wing",
        },
        PriceItem {
            slug: "durian",
            name: "Davao Puyat Durian",
            category: "Fruits",
            unit: "per kg",
            palengke_centavos: 16_000,
            supermarket_centavos: 28_000,
            palengke_price: 160.00,
            supermarket_price: 280.00,
            savings_percent: 43,
            image_path: "/assets/images/hero.jpg",
            origin_market: "Bankerohan Fruit Arcade",
        },
        PriceItem {
            slug: "mangoes",
            name: "Sweet Davao Mangoes",
            category: "Fruits",
            unit: "per kg",
            palengke_centavos: 14_000,
            supermarket_centavos: 22_000,
            palengke_price: 140.00,
            supermarket_price: 220.00,
            savings_percent: 36,
            image_path: "/assets/images/mangoes.jpg",
            origin_market: "Bankerohan Fruit Arcade",
        },
        PriceItem {
            slug: "cabbage",
            name: "Highland Fresh Cabbage",
            category: "Vegetables",
            unit: "per kg",
            palengke_centavos: 4_500,
            supermarket_centavos: 8_500,
            palengke_price: 45.00,
            supermarket_price: 85.00,
            savings_percent: 47,
            image_path: "/assets/images/cabbage.jpg",
            origin_market: "Bankerohan Bagsakan",
        },
        PriceItem {
            slug: "tomatoes",
            name: "Native Davao Tomatoes",
            category: "Vegetables",
            unit: "per kg",
            palengke_centavos: 6_000,
            supermarket_centavos: 10_500,
            palengke_price: 60.00,
            supermarket_price: 105.00,
            savings_percent: 43,
            image_path: "/assets/images/tomatoes.jpg",
            origin_market: "Bankerohan Bagsakan",
        },
        PriceItem {
            slug: "chicken",
            name: "Fresh Whole Dressed Chicken",
            category: "Meat & Poultry",
            unit: "per kg",
            palengke_centavos: 21_000,
            supermarket_centavos: 31_500,
            palengke_price: 210.00,
            supermarket_price: 315.00,
            savings_percent: 33,
            image_path: "/assets/images/chicken.jpg",
            origin_market: "Bankerohan Meat Section",
        },
        PriceItem {
            slug: "carrots",
            name: "Organic Highland Carrots",
            category: "Vegetables",
            unit: "per kg",
            palengke_centavos: 6_500,
            supermarket_centavos: 11_000,
            palengke_price: 65.00,
            supermarket_price: 110.00,
            savings_percent: 41,
            image_path: "/assets/images/carrots.jpg",
            origin_market: "Bankerohan Bagsakan",
        },
        PriceItem {
            slug: "eggplant",
            name: "Davao Native Eggplant (Talong)",
            category: "Vegetables",
            unit: "per kg",
            palengke_centavos: 5_000,
            supermarket_centavos: 9_000,
            palengke_price: 50.00,
            supermarket_price: 90.00,
            savings_percent: 44,
            image_path: "/assets/images/eggplant.jpg",
            origin_market: "Bankerohan Bagsakan",
        },
        PriceItem {
            slug: "bananas",
            name: "Lakatan Prime Bananas",
            category: "Fruits",
            unit: "per kg",
            palengke_centavos: 6_500,
            supermarket_centavos: 10_500,
            palengke_price: 65.00,
            supermarket_price: 105.00,
            savings_percent: 38,
            image_path: "/assets/images/bananas.jpg",
            origin_market: "Bankerohan Fruit Arcade",
        },
    ]
}

pub fn get_davao_districts() -> Vec<DavaoDistrict> {
    vec![
        DavaoDistrict {
            name: "Poblacion (Downtown)",
            distance_meters: 2_400,
            distance_km: 2.4,
            est_minutes: 18,
            delivery_fee: 85.00,
        },
        DavaoDistrict {
            name: "Bajada / J.P. Laurel",
            distance_meters: 4_800,
            distance_km: 4.8,
            est_minutes: 22,
            delivery_fee: 85.00,
        },
        DavaoDistrict {
            name: "Lanang / Sasa",
            distance_meters: 8_200,
            distance_km: 8.2,
            est_minutes: 28,
            delivery_fee: 85.00,
        },
        DavaoDistrict {
            name: "Matina (Crossing & Aplaya)",
            distance_meters: 5_500,
            distance_km: 5.5,
            est_minutes: 25,
            delivery_fee: 85.00,
        },
        DavaoDistrict {
            name: "Buhangin / Indangan",
            distance_meters: 9_000,
            distance_km: 9.0,
            est_minutes: 32,
            delivery_fee: 85.50,
        },
        DavaoDistrict {
            name: "Maa / Diversion Road",
            distance_meters: 6_200,
            distance_km: 6.2,
            est_minutes: 26,
            delivery_fee: 85.00,
        },
        DavaoDistrict {
            name: "Toril Poblacion",
            distance_meters: 14_500,
            distance_km: 14.5,
            est_minutes: 38,
            delivery_fee: 124.00,
        },
        DavaoDistrict {
            name: "Calinan / Mintal",
            distance_meters: 19_800,
            distance_km: 19.8,
            est_minutes: 45,
            delivery_fee: 161.10,
        },
    ]
}

pub fn preset_lines(preset: &str) -> Vec<BasketLine> {
    match preset {
        "fruit" => vec![
            BasketLine {
                slug: "durian",
                qty_milli: 2_000,
            },
            BasketLine {
                slug: "mangoes",
                qty_milli: 1_500,
            },
            BasketLine {
                slug: "bananas",
                qty_milli: 2_000,
            },
        ],
        "greens" => vec![
            BasketLine {
                slug: "cabbage",
                qty_milli: 2_000,
            },
            BasketLine {
                slug: "carrots",
                qty_milli: 1_500,
            },
            BasketLine {
                slug: "eggplant",
                qty_milli: 1_500,
            },
        ],
        _ => vec![
            BasketLine {
                slug: "tuna",
                qty_milli: 1_500,
            },
            BasketLine {
                slug: "durian",
                qty_milli: 2_000,
            },
            BasketLine {
                slug: "cabbage",
                qty_milli: 1_000,
            },
        ],
    }
}

pub fn encode_basket(lines: &[BasketLine]) -> String {
    lines
        .iter()
        .map(|l| format!("{}:{}", l.slug, l.qty_milli))
        .collect::<Vec<_>>()
        .join(",")
}

pub fn parse_basket(raw: Option<&str>, preset: Option<&str>) -> Vec<BasketLine> {
    if let Some(raw_str) = raw {
        let catalog = get_price_index();
        let mut parsed = Vec::new();
        for part in raw_str.split(',').filter(|p| !p.trim().is_empty()) {
            if let Some((slug, qty_str)) = part.split_once(':')
                && let Some(item) = catalog.iter().find(|c| c.slug == slug.trim())
                && let Ok(qty) = qty_str.trim().parse::<i64>()
                && (500..=100_000).contains(&qty)
            {
                parsed.push(BasketLine {
                    slug: item.slug,
                    qty_milli: qty,
                });
            }
        }
        return parsed;
    }

    preset_lines(preset.unwrap_or("seafood"))
}

pub fn apply_basket_action(lines: &mut Vec<BasketLine>, action: &str) -> Option<&'static str> {
    let catalog = get_price_index();
    if let Some(preset_name) = action.strip_prefix("preset:") {
        let normalized = match preset_name {
            "fruit" => "fruit",
            "greens" => "greens",
            _ => "seafood",
        };
        *lines = preset_lines(normalized);
        return Some(normalized);
    }

    if let Some(slug) = action.strip_prefix("add:") {
        if let Some(item) = catalog.iter().find(|c| c.slug == slug) {
            if let Some(existing) = lines.iter_mut().find(|l| l.slug == item.slug) {
                existing.qty_milli = (existing.qty_milli + 500).min(100_000);
            } else {
                lines.push(BasketLine {
                    slug: item.slug,
                    qty_milli: 1_000,
                });
            }
        }
        return Some("custom");
    }

    if let Some(slug) = action.strip_prefix("inc:") {
        if let Some(existing) = lines.iter_mut().find(|l| l.slug == slug) {
            existing.qty_milli = (existing.qty_milli + 500).min(100_000);
        }
        return Some("custom");
    }

    if let Some(slug) = action.strip_prefix("dec:") {
        if let Some(pos) = lines.iter().position(|l| l.slug == slug) {
            if lines[pos].qty_milli <= 500 {
                lines.remove(pos);
            } else {
                lines[pos].qty_milli -= 500;
            }
        }
        return Some("custom");
    }

    None
}

pub fn compute_quote(
    district_name: Option<&str>,
    active_preset: &str,
    lines: &[BasketLine],
) -> ComputedQuote {
    let start_time = Instant::now();
    let districts = get_davao_districts();
    let district = district_name
        .and_then(|name| {
            let needle = name.to_lowercase();
            districts
                .iter()
                .find(|d| d.name.to_lowercase().contains(&needle))
                .cloned()
        })
        .unwrap_or_else(|| districts[0].clone());

    let catalog = get_price_index();
    let mut resolved = Vec::with_capacity(lines.len());
    let mut subtotal_centavos: i64 = 0;
    let mut retail_subtotal_centavos: i64 = 0;
    let mut total_grams: i64 = 0;

    for line in lines {
        if let Some(item) = catalog.iter().find(|c| c.slug == line.slug)
            && let Some(line_cents) = cost(item.palengke_centavos, line.qty_milli)
            && let Some(retail_cents) = cost(item.supermarket_centavos, line.qty_milli)
        {
            subtotal_centavos = subtotal_centavos.saturating_add(line_cents);
            retail_subtotal_centavos = retail_subtotal_centavos.saturating_add(retail_cents);
            total_grams = total_grams.saturating_add(line.qty_milli);
            resolved.push(ResolvedBasketLine {
                item: item.clone(),
                qty_milli: line.qty_milli,
                line_centavos: line_cents,
            });
        }
    }

    let (delivery_centavos, quote_available) = if total_grams > 0 {
        match weighted_fee(district.distance_meters, total_grams) {
            Some(fee) => (fee, true),
            None => (0, false),
        }
    } else {
        (MINIMUM_FEE_CENTAVOS, true)
    };

    let total_centavos = if quote_available {
        subtotal_centavos.saturating_add(delivery_centavos)
    } else {
        0
    };
    let retail_total_centavos = if quote_available {
        retail_subtotal_centavos.saturating_add(delivery_centavos)
    } else {
        0
    };
    let savings_centavos = if quote_available {
        (retail_total_centavos - total_centavos).max(0)
    } else {
        0
    };
    let savings_percent = if quote_available && retail_total_centavos > 0 {
        ((savings_centavos * 100) / retail_total_centavos) as u32
    } else {
        0
    };

    let normalized_preset = match active_preset {
        "fruit" | "greens" | "seafood" | "custom" => match active_preset {
            "fruit" => "fruit",
            "greens" => "greens",
            "custom" => "custom",
            _ => "seafood",
        },
        _ => "seafood",
    };

    ComputedQuote {
        district,
        active_preset: normalized_preset,
        lines: resolved,
        basket_param: encode_basket(lines),
        subtotal_centavos,
        delivery_centavos,
        retail_total_centavos,
        total_centavos,
        savings_centavos,
        savings_percent,
        quote_available,
        calculated_in_microseconds: start_time.elapsed().as_micros() as u64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oversized_basket_does_not_fall_back_to_minimum_delivery_fee() {
        let lines = [
            BasketLine {
                slug: "tuna",
                qty_milli: 60_000,
            },
            BasketLine {
                slug: "cabbage",
                qty_milli: 60_000,
            },
        ];
        let quote = compute_quote(None, "custom", &lines);

        assert!(!quote.quote_available);
        assert_eq!(quote.delivery_peso(), "Unavailable");
        assert_eq!(quote.total_peso(), "Unavailable");
        assert_eq!(quote.retail_total_peso(), "Unavailable");
    }

    #[test]
    fn default_seafood_quote_uses_suki_shared_centavos() {
        let lines = preset_lines("seafood");
        let q = compute_quote(Some("Poblacion (Downtown)"), "seafood", &lines);
        // 1.5kg tuna (570.00) + 2.0kg durian (320.00) + 1.0kg cabbage (45.00) = 935.00 = 93_500 centavos
        assert_eq!(q.subtotal_centavos, 93_500);
        // 2.4km + 4.5kg -> floor at MINIMUM_FEE_CENTAVOS (85.00)
        assert_eq!(q.delivery_centavos, 8_500);
        assert_eq!(q.total_centavos, 102_000);
        assert_eq!(q.total_peso(), "₱1020.00");
    }

    #[test]
    fn toril_distance_scales_delivery_fee_with_suki_shared() {
        let lines = preset_lines("fruit");
        let q = compute_quote(Some("Toril Poblacion"), "fruit", &lines);
        // 14.5km * 700 + 5.5kg * 500 = 10_150 + 2_750 = 12_900 centavos (₱129.00)
        assert_eq!(q.delivery_centavos, 12_900);
        assert_eq!(q.delivery_peso(), "₱129.00");
    }

    #[test]
    fn basket_actions_increment_decrement_and_add_cleanly() {
        let mut lines = preset_lines("seafood");
        apply_basket_action(&mut lines, "inc:tuna");
        assert_eq!(lines[0].qty_milli, 2_000);

        apply_basket_action(&mut lines, "dec:cabbage");
        assert_eq!(lines[2].qty_milli, 500);
        apply_basket_action(&mut lines, "dec:cabbage");
        assert_eq!(lines.len(), 2);

        apply_basket_action(&mut lines, "add:mangoes");
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[2].slug, "mangoes");
        assert_eq!(lines[2].qty_milli, 1_000);

        let encoded = encode_basket(&lines);
        let reparsed = parse_basket(Some(&encoded), None);
        assert_eq!(reparsed, lines);
    }
}
