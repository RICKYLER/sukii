use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Product {
    pub id: i64,
    pub vendor_id: String,
    pub vendor: String,
    pub name: String,
    pub local_name: String,
    pub description: String,
    pub category: String,
    pub unit: String,
    pub price_centavos: i64,
    pub image: String,
    #[serde(default)]
    pub image_url: Option<String>,
    pub available: bool,
    pub updated_at: i64,
    pub weight_grams: i64,
    #[serde(default)]
    pub photo_count: i64,
    #[serde(default)]
    pub photos_updated_at: Option<i64>,
}

pub const MAX_PRODUCT_PHOTOS: i64 = 5;

/// A vendor photo as shown to customers (never carries storage keys or owner ids).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct ProductPhoto {
    pub id: String,
    pub url: String,
    pub alt_text: String,
    pub caption: String,
    pub is_cover: bool,
    pub position: i64,
    pub captured_at: i64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProductInput {
    pub name: String,
    pub local_name: String,
    pub description: String,
    pub category: String,
    pub unit: String,
    pub price_centavos: i64,
    pub image: String,
    pub available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProductAvailability {
    pub available: bool,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct CatalogFilter {
    pub search: String,
    pub category: Option<String>,
    pub vendor_id: Option<String>,
}

impl CatalogFilter {
    pub fn matches(&self, product: &Product) -> bool {
        let term = self.search.trim().to_lowercase();
        self.category
            .as_ref()
            .is_none_or(|v| *v == product.category)
            && self
                .vendor_id
                .as_ref()
                .is_none_or(|v| *v == product.vendor_id)
            && [
                &product.name,
                &product.local_name,
                &product.vendor,
                &product.description,
            ]
            .into_iter()
            .any(|field| field.to_lowercase().contains(&term))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct BasketLine {
    pub product_id: i64,
    pub price_centavos: i64,
    pub quantity_milli: i64,
}

/// Customer-facing freshness label for a product's newest photo (Davao is UTC+8 all year).
pub fn photo_freshness(photos_updated_at: Option<i64>, now: i64) -> Option<String> {
    const OFFSET: i64 = 8 * 3600;
    let taken = photos_updated_at?;
    let age = now - taken;
    if age < 60 {
        return Some("Photo just now".into());
    }
    if age < 3600 {
        return Some(format!("Photo {} min ago", age / 60));
    }
    let local = taken + OFFSET;
    let today = (now + OFFSET).div_euclid(86_400);
    let day = local.div_euclid(86_400);
    let secs = local.rem_euclid(86_400);
    let (hour, minute) = (secs / 3600, (secs % 3600) / 60);
    let clock = format!(
        "{}:{minute:02} {}",
        if hour % 12 == 0 { 12 } else { hour % 12 },
        if hour < 12 { "AM" } else { "PM" }
    );
    Some(match today - day {
        0 => format!("Photo today · {clock}"),
        1 => "Photo yesterday".into(),
        n if n < 30 => format!("Photo {n} days ago"),
        _ => "Older photo".into(),
    })
}

#[cfg(test)]
mod photo_tests {
    use super::*;

    // 2026-12-10 21:42:00 UTC = 2026-12-11 05:42 Davao
    const T: i64 = 1_796_938_920;

    #[test]
    fn freshness_labels_follow_davao_day() {
        assert_eq!(photo_freshness(None, T), None);
        assert_eq!(photo_freshness(Some(T), T + 30).unwrap(), "Photo just now");
        assert_eq!(
            photo_freshness(Some(T), T + 600).unwrap(),
            "Photo 10 min ago"
        );
        assert_eq!(
            photo_freshness(Some(T), T + 7200).unwrap(),
            "Photo today · 5:42 AM"
        );
        assert_eq!(
            photo_freshness(Some(T), T + 86_400).unwrap(),
            "Photo yesterday"
        );
        assert_eq!(
            photo_freshness(Some(T), T + 5 * 86_400).unwrap(),
            "Photo 5 days ago"
        );
        assert_eq!(
            photo_freshness(Some(T), T + 60 * 86_400).unwrap(),
            "Older photo"
        );
    }
}

pub type Favorites = std::collections::BTreeSet<i64>;

pub const MAX_PHOTO_BYTES: usize = 5 * 1024 * 1024;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CreateProductDto {
    pub name: String,
    pub description: String,
    pub category: String,
    pub unit: String,
    pub price_centavos: i64,
    pub weight_grams: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UpdatePriceDto {
    pub price_centavos: i64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VendorPaymentProfile {
    pub gcash_number: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct AvatarImage {
    pub image: Option<String>,
}
