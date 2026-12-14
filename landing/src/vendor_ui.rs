use std::fmt::Write;

use suki_shared::{
    auth::SessionAccount,
    catalog::{MAX_PRODUCT_PHOTOS, Product, ProductPhoto, VendorPaymentProfile},
    pricing::peso,
    realtime::ChatMessage,
    reviews::Reputation,
    vendors::VendorItem,
};

use crate::templates::{
    OrderChatProps, escape_html, render_arrow_svg, render_document, render_order_chat,
    render_vendor_header,
};

pub struct VendorPortalView<'a> {
    pub session: &'a SessionAccount,
    pub products: &'a [Product],
    pub categories: &'a [String],
    pub payment_profile: &'a VendorPaymentProfile,
    pub incoming_items: &'a [VendorItem],
    pub reputation: Option<&'a Reputation>,
    pub editing_product: Option<&'a Product>,
    pub editing_photos: &'a [ProductPhoto],
    pub preset: Option<&'a str>,
    pub active_chat_order_id: Option<&'a str>,
    pub chat_messages: &'a [ChatMessage],
    pub search: &'a str,
    pub selected_category: &'a str,
    pub order_filter: &'a str,
    pub notice: Option<&'a str>,
    pub is_error: bool,
}

struct ProductPreset {
    key: &'static str,
    label: &'static str,
    name: &'static str,
    description: &'static str,
    category: &'static str,
    unit: &'static str,
    weight_grams: &'static str,
    price_pesos: &'static str,
}

const STALL_PRESETS: &[ProductPreset] = &[
    ProductPreset {
        key: "tuna",
        label: "Yellowfin Tuna · ₱320/kg",
        name: "Yellowfin Tuna Belly (Bariles)",
        description: "Morning Bankerohan wet-market cut, chilled and trimmed to order.",
        category: "Fish & Seafood",
        unit: "kg",
        weight_grams: "1000",
        price_pesos: "320.00",
    },
    ProductPreset {
        key: "mangoes",
        label: "Davao Mangoes · ₱145/kg",
        name: "Sweet Davao Carabao Mangoes",
        description: "Ripe export-grade Davao mangoes packed per kilogram.",
        category: "Fruits",
        unit: "kg",
        weight_grams: "1000",
        price_pesos: "145.00",
    },
    ProductPreset {
        key: "chicken",
        label: "Whole Chicken · ₱210/kg",
        name: "Fresh Dressed Whole Chicken",
        description: "Cleaned morning poultry from Bankerohan livestock lane.",
        category: "Meat & Poultry",
        unit: "kg",
        weight_grams: "1000",
        price_pesos: "210.00",
    },
    ProductPreset {
        key: "tomatoes",
        label: "Highland Tomatoes · ₱75/kg",
        name: "Kapatagan Highland Tomatoes",
        description: "Firm cooking tomatoes harvested from Davao del Sur farms.",
        category: "Vegetables",
        unit: "kg",
        weight_grams: "1000",
        price_pesos: "75.00",
    },
];

fn encode_query_param(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => {
                let _ = write!(out, "%{:02X}", b);
            }
        }
    }
    out
}

fn product_photo(product: &Product) -> Option<String> {
    product
        .image_url
        .as_deref()
        .filter(|url| url.starts_with("https://"))
        .or_else(|| {
            product
                .image
                .starts_with("/images/vendor/")
                .then_some(product.image.as_str())
        })
        .map(escape_html)
}

fn status_badge_label(status: &str) -> String {
    status
        .split('_')
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn short_id(id: &str) -> String {
    id.chars().take(8).collect()
}

fn can_confirm_item(status: &str) -> bool {
    matches!(
        status,
        "confirmed" | "paid" | "shopping" | "price_adjustment"
    )
}

fn is_active_order_item(status: &str) -> bool {
    !matches!(status, "delivered" | "completed" | "canceled")
}

fn render_gallery_panel(product: Option<&Product>, photos: &[ProductPhoto]) -> String {
    let Some(product) = product else {
        return String::new();
    };
    let count = photos.len() as i64;
    let mut items = String::new();
    for photo in photos {
        let cover_ctl = if photo.is_cover {
            r##"<span class="vendor-status vendor-status--ok">Cover photo</span>"##.to_string()
        } else {
            format!(
                r##"<form method="post" action="/vendor/goods/{pid}/photos/{id}/cover"><button type="submit" class="btn btn--secondary vendor-btn-sm">Set as cover</button></form>"##,
                pid = product.id,
                id = escape_html(&photo.id),
            )
        };
        let remove_ctl = format!(
            r##"<form method="post" action="/vendor/goods/{pid}/photos/{id}/delete"><button type="submit" class="btn btn--secondary vendor-btn-sm">Remove</button></form>"##,
            pid = product.id,
            id = escape_html(&photo.id),
        );
        let caption = if photo.caption.is_empty() {
            String::new()
        } else {
            format!(
                r##"<span class="t-small muted">{}</span>"##,
                escape_html(&photo.caption)
            )
        };
        let _ = write!(
            items,
            r##"<li class="vendor-photo">
                <img src="{url}" alt="{alt}" width="160" height="120" loading="lazy" decoding="async">
                {caption}
                <div class="vendor-photo__actions">{cover_ctl}{remove_ctl}</div>
            </li>"##,
            url = escape_html(&photo.url),
            alt = escape_html(&photo.alt_text),
            caption = caption,
            cover_ctl = cover_ctl,
            remove_ctl = remove_ctl,
        );
    }
    let add_form = if count < MAX_PRODUCT_PHOTOS {
        format!(
            r##"<form class="auth-form" method="post" action="/vendor/goods/{pid}/photos" enctype="multipart/form-data">
                <div class="auth-field">
                    <label class="auth-label" for="gallery-photo">Add another photo</label>
                    <input class="auth-input vendor-file-input" id="gallery-photo" name="photo" type="file" accept="image/jpeg,image/png,image/webp" required>
                </div>
                <div class="auth-field">
                    <label class="auth-label" for="gallery-caption">Caption (optional)</label>
                    <input class="auth-input" id="gallery-caption" name="caption" type="text" maxlength="160" placeholder="Fresh catch, packed on ice">
                </div>
                <button type="submit" class="btn btn--secondary">Upload photo</button>
            </form>"##,
            pid = product.id,
        )
    } else {
        r##"<p class="t-small muted">You reached the 5-photo limit. Remove one to add another.</p>"##.to_string()
    };
    format!(
        r##"<section class="vendor-panel" id="photo-gallery" aria-labelledby="gallery-h">
            <div class="vendor-panel__head">
                <div>
                    <span class="t-label muted">Customers see these on the product page</span>
                    <h2 id="gallery-h">Photo gallery ({count}/{max})</h2>
                </div>
            </div>
            <ul class="vendor-photos">{items}</ul>
            {add_form}
        </section>"##,
        count = count,
        max = MAX_PRODUCT_PHOTOS,
        items = items,
        add_form = add_form,
    )
}

fn format_centavos_input(centavos: i64) -> String {
    let whole = centavos / 100;
    let frac = (centavos % 100).abs();
    format!("{whole}.{frac:02}")
}

fn format_milli_input(qty_milli: i64) -> String {
    if qty_milli % 1000 == 0 {
        format!("{}", qty_milli / 1000)
    } else if qty_milli % 100 == 0 {
        format!("{}.{}", qty_milli / 1000, (qty_milli % 1000) / 100)
    } else if qty_milli % 10 == 0 {
        format!("{}.{:02}", qty_milli / 1000, (qty_milli % 1000) / 10)
    } else {
        format!("{}.{:03}", qty_milli / 1000, qty_milli % 1000)
    }
}

fn format_milli(qty_milli: i64, unit: &str) -> String {
    format!("{} {}", format_milli_input(qty_milli), escape_html(unit))
}

pub fn render_vendor_portal(view: &VendorPortalView<'_>) -> String {
    let acc = &view.session.account;
    let arrow = render_arrow_svg();

    let total_products = view.products.len();
    let active_products = view.products.iter().filter(|p| p.available).count();
    let sold_out_products = total_products.saturating_sub(active_products);

    let active_order_items = view
        .incoming_items
        .iter()
        .filter(|i| is_active_order_item(&i.order_status))
        .count();
    let confirmable_count = view
        .incoming_items
        .iter()
        .filter(|item| can_confirm_item(&item.order_status))
        .count();
    let settled_count = view
        .incoming_items
        .iter()
        .filter(|item| item.settlement_recorded)
        .count();
    let settled_centavos: i64 = view
        .incoming_items
        .iter()
        .filter_map(|item| item.settlement_amount_centavos)
        .sum();

    let has_gcash = view
        .payment_profile
        .gcash_number
        .as_deref()
        .is_some_and(|n| !n.trim().is_empty());

    let (gcash_val, gcash_sub) = match view.payment_profile.gcash_number.as_deref() {
        Some(num) if !num.trim().is_empty() => (
            escape_html(num),
            "GCash & cash on delivery active".to_string(),
        ),
        _ => (
            "COD only".to_string(),
            "Add 09xx number to enable GCash".to_string(),
        ),
    };

    let (rep_val, rep_sub) = match view.reputation {
        Some(rep) => (
            format!("{} ★", escape_html(&rep.score)),
            format!(
                "{} reviews · {} pts",
                rep.total_reviews, rep.reputation_points
            ),
        ),
        None if settled_centavos > 0 => (
            escape_html(&peso(settled_centavos)),
            format!("{settled_count} settled order lines"),
        ),
        None => (
            "5.00 ★".to_string(),
            "Verified Bankerohan stall".to_string(),
        ),
    };

    let stall_title = view
        .products
        .first()
        .map(|p| p.vendor.as_str())
        .filter(|v| !v.trim().is_empty())
        .unwrap_or(&acc.name);

    let notice_html = match view.notice {
        Some(msg) if !msg.trim().is_empty() => {
            let cls = if view.is_error {
                "form__status is-error"
            } else {
                "form__status is-ok"
            };
            let role = if view.is_error { "alert" } else { "status" };
            format!(
                r##"<p class="{cls}" role="{role}">{}</p>"##,
                escape_html(msg)
            )
        }
        _ => String::new(),
    };

    // Category filter pills
    let mut cat_pills = String::new();
    let all_active = if view.selected_category.is_empty() {
        " is-active"
    } else {
        ""
    };
    let _ = write!(
        cat_pills,
        r##"<a class="vendor-pill{all_active}" href="/vendor#inventory">All ({total_products})</a>"##
    );
    for cat in view.categories {
        let count = view.products.iter().filter(|p| p.category == *cat).count();
        let active_cls = if view.selected_category == cat {
            " is-active"
        } else {
            ""
        };
        let _ = write!(
            cat_pills,
            r##"<a class="vendor-pill{active_cls}" href="/vendor?cat={cat_enc}#inventory">{cat_esc} ({count})</a>"##,
            cat_enc = encode_query_param(cat),
            cat_esc = escape_html(cat),
        );
    }

    // Filter products for inventory grid
    let search_lower = view.search.trim().to_lowercase();
    let filtered_products: Vec<&Product> = view
        .products
        .iter()
        .filter(|p| {
            let cat_ok = view.selected_category.is_empty() || p.category == view.selected_category;
            let search_ok = search_lower.is_empty()
                || p.name.to_lowercase().contains(&search_lower)
                || p.local_name.to_lowercase().contains(&search_lower)
                || p.category.to_lowercase().contains(&search_lower);
            cat_ok && search_ok
        })
        .collect();

    let inventory_body = if total_products == 0 {
        let gcash_step_state = if has_gcash {
            "Direct GCash enabled"
        } else {
            "Cash on delivery active (add GCash optional)"
        };
        let mut preset_chips = String::new();
        for p in STALL_PRESETS {
            let active_preset = if view.preset == Some(p.key) {
                " is-active"
            } else {
                ""
            };
            let _ = write!(
                preset_chips,
                r##"<a class="vendor-pill{active_preset}" href="/vendor?preset={key}#product-editor">{label}</a>"##,
                key = p.key,
                label = escape_html(p.label),
            );
        }
        format!(
            r##"<div class="vendor-onboarding">
                <div class="vendor-onboarding__copy">
                    <span class="t-label muted">Stall launch guide</span>
                    <h3 class="vendor-subhead">Open your Bankerohan catalog in one minute.</h3>
                    <p class="t-body">Pick a market starter template below to pre-fill the product editor, attach a real stall photo, and publish live prices to Davao customers.</p>
                    <ol class="vendor-steps">
                        <li class="is-done"><strong>1. Vendor stall approved</strong><span>Active Bankerohan seller session verified.</span></li>
                        <li class="is-done"><strong>2. Payout method ready</strong><span>{gcash_step_state}.</span></li>
                        <li><strong>3. Publish first stall item</strong><span>Choose a starter item or enter your own produce details.</span></li>
                    </ol>
                    <div class="vendor-presets">
                        <span class="t-label muted">Quick-fill market templates</span>
                        <div class="vendor-filters">{preset_chips}</div>
                    </div>
                </div>
                <div class="vendor-onboarding__media">
                    <img src="/assets/images/hero.jpg" alt="Fresh produce and harvest crates at Bankerohan Public Market" width="640" height="440" decoding="async">
                </div>
            </div>"##,
            gcash_step_state = escape_html(gcash_step_state),
        )
    } else if filtered_products.is_empty() {
        format!(
            r##"<div class="vendor-empty">
                <h3 class="t-card">No stall items match this filter.</h3>
                <p class="t-body">Clear the category or search filter to view all {total_products} published listings.</p>
                <div><a class="btn btn--secondary" href="/vendor#inventory">Show all stall items</a></div>
            </div>"##
        )
    } else {
        let mut cards = String::from(r##"<div class="vendor-grid">"##);
        for product in &filtered_products {
            let pid = product.id;
            let photo_html = match product_photo(product) {
                Some(photo) => format!(
                    r#"<img src="{photo}" alt="{name}" width="400" height="260" loading="lazy" decoding="async">"#,
                    name = escape_html(&product.name),
                ),
                None => r#"<div class="vendor-product__no-photo" role="img" aria-label="No photo uploaded"><strong>No photo uploaded</strong></div>"#.to_string(),
            };
            let avail_badge = if product.available {
                r##"<span class="vendor-status vendor-status--ok">In stock</span>"##
            } else {
                r##"<span class="vendor-status vendor-status--warn">Sold out</span>"##
            };
            let toggle_label = if product.available {
                "Mark sold out"
            } else {
                "Restock item"
            };
            let next_avail = if product.available { "false" } else { "true" };
            let price_decimal = format_centavos_input(product.price_centavos);
            let _ = write!(
                cards,
                r##"<article class="vendor-product">
                    <div class="vendor-product__media">
                        {photo_html}
                    </div>
                    <div class="vendor-product__body">
                        <div class="vendor-product__top">
                            <span class="t-label muted">{category}</span>
                            {avail_badge}
                        </div>
                        <h3 class="t-card">{name}</h3>
                        <div class="vendor-product__price-row">
                            <strong class="vendor-price-tag">{price_peso}</strong>
                            <span class="t-small muted">per {unit} · {weight} g</span>
                        </div>
                        <form class="vendor-inline-form" method="post" action="/vendor/goods/{pid}/price">
                            <label class="auth-label" for="price-{pid}">Update price (₱ PHP)</label>
                            <div class="vendor-inline-row">
                                <input class="auth-input" id="price-{pid}" name="price_pesos" type="text" inputmode="decimal" required value="{price_decimal}">
                                <button type="submit" class="btn btn--secondary vendor-btn-sm">Save price</button>
                            </div>
                        </form>
                        <div class="vendor-product__actions">
                            <form method="post" action="/vendor/goods/{pid}/availability">
                                <input type="hidden" name="available" value="{next_avail}">
                                <button type="submit" class="btn btn--secondary vendor-btn-sm">{toggle_label}</button>
                            </form>
                            <a class="btn btn--secondary vendor-btn-sm" href="/vendor?edit={pid}#product-editor">Edit item</a>
                        </div>
                    </div>
                </article>"##,
                photo_html = photo_html,
                name = escape_html(&product.name),
                category = escape_html(&product.category),
                price_peso = escape_html(&peso(product.price_centavos)),
                unit = escape_html(&product.unit),
                weight = product.weight_grams,
                price_decimal = escape_html(&price_decimal),
            );
        }
        cards.push_str("</div>");
        cards
    };

    // Product editor (Edit existing, Pre-fill from preset, or Blank Add)
    let matched_preset = view
        .preset
        .and_then(|key| STALL_PRESETS.iter().find(|p| p.key == key));

    let (
        editor_kicker,
        editor_title,
        editor_action,
        ed_name,
        ed_desc,
        ed_cat,
        ed_unit,
        ed_grams,
        ed_price_pesos,
        photo_required,
        photo_hint,
        submit_label,
        cancel_link,
    ) = if let Some(p) = view.editing_product {
        (
            "Editing live item",
            format!("Edit {}", escape_html(&p.name)),
            format!("/vendor/goods/{}", p.id),
            escape_html(&p.name),
            escape_html(&p.description),
            p.category.clone(),
            escape_html(&p.unit),
            p.weight_grams.to_string(),
            format_centavos_input(p.price_centavos),
            "",
            "Leave empty to keep the current product photo, or upload a new JPEG/PNG/WebP.",
            "Save changes",
            r##"<a class="btn btn--secondary vendor-btn-sm" href="/vendor#inventory">Cancel edit</a>"##,
        )
    } else if let Some(pr) = matched_preset {
        (
            "Template loaded",
            "Add stall product".to_string(),
            "/vendor/goods".to_string(),
            escape_html(pr.name),
            escape_html(pr.description),
            pr.category.to_string(),
            escape_html(pr.unit),
            pr.weight_grams.to_string(),
            pr.price_pesos.to_string(),
            " required",
            "Attach a clear stall photo (JPEG, PNG, or WebP up to 5 MiB) to publish.",
            "Publish product",
            r##"<a class="btn btn--secondary vendor-btn-sm" href="/vendor#product-editor">Clear template</a>"##,
        )
    } else {
        (
            "Catalog listing",
            "Add stall product".to_string(),
            "/vendor/goods".to_string(),
            String::new(),
            String::new(),
            view.categories
                .first()
                .cloned()
                .unwrap_or_else(|| "Vegetables".into()),
            "kg".to_string(),
            "1000".to_string(),
            String::new(),
            " required",
            "JPEG, PNG, or WebP up to 5 MiB. Stored on Suki media storage.",
            "Publish product",
            "",
        )
    };

    let mut category_options = String::new();
    for cat in view.categories {
        let selected = if *cat == ed_cat { " selected" } else { "" };
        let _ = write!(
            category_options,
            r##"<option value="{c}"{selected}>{c}</option>"##,
            c = escape_html(cat),
        );
    }

    let current_gcash = view
        .payment_profile
        .gcash_number
        .as_deref()
        .map(escape_html)
        .unwrap_or_default();

    // Order filter pills
    let total_orders = view.incoming_items.len();
    let order_tabs = [
        ("active", format!("Active ({active_order_items})")),
        ("confirm", format!("To confirm ({confirmable_count})")),
        ("settled", format!("Settled ({settled_count})")),
        ("all", format!("All ({total_orders})")),
    ];
    let mut order_filter_pills = String::new();
    for (key, label) in &order_tabs {
        let cls = if view.order_filter == *key {
            "vendor-pill is-active"
        } else {
            "vendor-pill"
        };
        let _ = write!(
            order_filter_pills,
            r##"<a class="{cls}" href="/vendor?order_filter={key}#incoming">{label}</a>"##,
            label = escape_html(label),
        );
    }

    let filtered_items: Vec<&VendorItem> = view
        .incoming_items
        .iter()
        .filter(|item| match view.order_filter {
            "confirm" => can_confirm_item(&item.order_status),
            "settled" => item.settlement_recorded,
            "all" => true,
            _ => is_active_order_item(&item.order_status),
        })
        .collect();

    // Incoming orders list
    let mut incoming_html = String::new();
    if filtered_items.is_empty() {
        let empty_msg = match view.order_filter {
            "confirm" => "No order lines are waiting for stock confirmation right now.",
            "settled" => {
                "Completed rider settlements for your stall will appear here with reference numbers."
            }
            _ => {
                "New Bankerohan basket items assigned to your stall appear here for stock confirmation and rider pickup."
            }
        };
        let _ = write!(
            incoming_html,
            r##"<div class="vendor-empty">
                <h3 class="t-card">No order lines in this queue.</h3>
                <p class="t-body">{empty_msg}</p>
            </div>"##
        );
    } else {
        for item in &filtered_items {
            let item_id = escape_html(&item.item_id);
            let order_id = escape_html(&item.order_id);
            let order_short = escape_html(&short_id(&item.order_id));
            let status_label = escape_html(&status_badge_label(&item.order_status));
            let qty_display = format_milli(item.quantity_milli, &item.unit);
            let max_unit_str = format_milli_input(item.quantity_milli);

            let price_line = match (item.unit_price_centavos, item.line_total_centavos) {
                (Some(unit_c), Some(line_c)) => {
                    let prefix = if item.snapshot_verified {
                        "Checkout snapshot"
                    } else {
                        "Order price"
                    };
                    format!(
                        r##"<p class="t-small muted">{prefix}: <strong>{u}</strong> / {unit} · Line total <strong>{l}</strong></p>"##,
                        u = escape_html(&peso(unit_c)),
                        unit = escape_html(&item.unit),
                        l = escape_html(&peso(line_c)),
                    )
                }
                _ => String::new(),
            };

            let settlement_line = if item.settlement_recorded {
                match (
                    item.settlement_amount_centavos,
                    item.settlement_reference.as_deref(),
                ) {
                    (Some(amt), Some(rf)) if !rf.trim().is_empty() => format!(
                        r##"<p class="t-small"><span class="vendor-status vendor-status--ok">Settled</span> {amt_peso} · Ref {rf}</p>"##,
                        amt_peso = escape_html(&peso(amt)),
                        rf = escape_html(rf),
                    ),
                    (Some(amt), _) => format!(
                        r##"<p class="t-small"><span class="vendor-status vendor-status--ok">Settled</span> {amt_peso}</p>"##,
                        amt_peso = escape_html(&peso(amt)),
                    ),
                    _ => r##"<p class="t-small"><span class="vendor-status vendor-status--ok">Settled</span> Vendor payout recorded</p>"##.to_string(),
                }
            } else {
                String::new()
            };

            let confirm_form = if can_confirm_item(&item.order_status) {
                let default_unit = format_milli_input(
                    item.available_quantity_milli.unwrap_or(item.quantity_milli),
                );
                format!(
                    r##"<form class="vendor-inline-form" method="post" action="/vendor/items/{item_id}/confirm">
                        <label class="auth-label" for="avail-{item_id}">Available quantity ({unit}, max {max_unit_str})</label>
                        <div class="vendor-inline-row">
                            <input class="auth-input" id="avail-{item_id}" name="available_qty" type="text" inputmode="decimal" required value="{default_unit}">
                            <button type="submit" class="btn btn--primary vendor-btn-sm">Confirm stock</button>
                        </div>
                    </form>"##,
                    unit = escape_html(&item.unit),
                )
            } else {
                String::new()
            };

            let chat_btn = if item.chat_enabled {
                format!(
                    r##"<a class="btn btn--secondary vendor-btn-sm" href="/vendor?chat={order_id}#vendor-chat">Open order chat</a>"##
                )
            } else {
                String::new()
            };

            let _ = write!(
                incoming_html,
                r##"<article class="vendor-order-row">
                    <div class="vendor-order-row__top">
                        <div>
                            <span class="t-label muted">Order #{order_short}</span>
                            <h3 class="t-card">{name} · {qty_display}</h3>
                        </div>
                        <span class="vendor-status">{status_label}</span>
                    </div>
                    {price_line}
                    {settlement_line}
                    {confirm_form}
                    <div class="vendor-order-row__foot">
                        {chat_btn}
                    </div>
                </article>"##,
                name = escape_html(&item.name),
            );
        }
    }

    // Optional order chat panel
    let chat_panel = if let Some(chat_oid) = view.active_chat_order_id {
        let chat_oid_esc = escape_html(chat_oid);
        let chat_short = escape_html(&short_id(chat_oid));
        let post_action = format!("/vendor/orders/{chat_oid_esc}/messages");
        let refresh_href = format!("/vendor?chat={chat_oid_esc}#vendor-chat");
        let title = format!("Order #{chat_short} chat");
        render_order_chat(&OrderChatProps {
            section_id: "vendor-chat",
            heading_id: "vendor-chat-h",
            eyebrow: "Private order thread",
            title: &title,
            viewer_role: "vendor",
            messages: view.chat_messages,
            post_action: &post_action,
            refresh_href: &refresh_href,
            close_href: Some("/vendor#incoming"),
            input_id: "vendor-chat-body",
            placeholder: "Type a stall packing or weight update…",
            empty_text: "No messages yet. Let the customer or assigned rider know when their stall items are packed.",
            quick_replies: &[
                "Items packed and ready for rider",
                "Fresh stock confirmed at stall",
                "Weight adjusted — please check",
            ],
            hidden_fields: &[],
        })
    } else {
        String::new()
    };

    let gallery_html = render_gallery_panel(view.editing_product, view.editing_photos);
    let stall_title_esc = escape_html(stall_title);
    let gcash_sub_esc = escape_html(&gcash_sub);
    let rep_sub_esc = escape_html(&rep_sub);
    let selected_cat_esc = escape_html(view.selected_category);
    let search_val_esc = escape_html(view.search);

    let header = render_vendor_header(active_order_items, &acc.name, &acc.email);
    let main_html = format!(
        r##"<section class="vendor-shell" data-enter aria-labelledby="vendor-h">
    <div class="wrap">
        <div class="vendor-topbar">
            <div class="vendor-topbar__head">
                <div class="vendor-eyebrow">
                    <span class="vendor-status vendor-status--ok">Verified Bankerohan Stall</span>
                    <span class="t-label muted">Davao City Dawn Dispatch</span>
                </div>
                <h1 id="vendor-h">{stall_title_esc}</h1>
                <p class="t-body vendor-lead">Publish daily wet-market prices in pesos, update stock in one click, and confirm basket weights before rider pickup.</p>
            </div>
            <div class="vendor-topbar__actions">
                <a class="btn btn--secondary" href="/vendor">Refresh stall</a>
                <a class="btn btn--primary" href="#product-editor">Add stall product {arrow}</a>
            </div>
        </div>

        {notice_html}

        <div class="vendor-kpis">
            <div class="vendor-kpi">
                <span class="t-label muted">Active listings</span>
                <strong>{active_products}</strong>
                <span>{total_products} published · {sold_out_products} sold out</span>
            </div>
            <div class="vendor-kpi">
                <span class="t-label muted">Order queue</span>
                <strong>{active_order_items}</strong>
                <span>{confirmable_count} awaiting confirmation</span>
            </div>
            <div class="vendor-kpi">
                <span class="t-label muted">Direct GCash</span>
                <strong>{gcash_val}</strong>
                <span>{gcash_sub_esc}</span>
            </div>
            <div class="vendor-kpi">
                <span class="t-label muted">Stall standing</span>
                <strong>{rep_val}</strong>
                <span>{rep_sub_esc}</span>
            </div>
        </div>

        <nav class="vendor-mobile-jump" aria-label="Quick stall sections">
            <a class="vendor-pill" href="#incoming">Orders ({active_order_items})</a>
            <a class="vendor-pill" href="#inventory">Inventory ({active_products})</a>
            <a class="vendor-pill vendor-pill--primary" href="#product-editor">+ Add item</a>
            <a class="vendor-pill" href="#gcash-h">GCash</a>
        </nav>

        <div class="vendor-layout">
            <div class="vendor-main">
                <section class="vendor-panel" id="inventory" aria-labelledby="inventory-h">
                    <div class="vendor-panel__head">
                        <div>
                            <span class="t-label muted">Bankerohan catalog</span>
                            <h2 id="inventory-h">Stall inventory</h2>
                        </div>
                        <form class="vendor-search" method="get" action="/vendor#inventory">
                            <input type="hidden" name="cat" value="{selected_cat_esc}">
                            <label class="sr-only" for="vendor-search">Search stall inventory</label>
                            <input class="auth-input" id="vendor-search" name="q" type="search" value="{search_val_esc}" placeholder="Search produce, seafood, unit…">
                            <button type="submit" class="btn btn--secondary vendor-btn-sm">Filter items</button>
                        </form>
                    </div>
                    <div class="vendor-filters" role="navigation" aria-label="Product categories">
                        {cat_pills}
                    </div>
                    {inventory_body}
                </section>

                <section class="vendor-panel" id="incoming" aria-labelledby="incoming-h">
                    <div class="vendor-panel__head">
                        <div>
                            <span class="t-label muted">Fulfillment &amp; settlements</span>
                            <h2 id="incoming-h">Incoming stall orders</h2>
                        </div>
                        <a class="btn btn--secondary vendor-btn-sm" href="/vendor#incoming">Refresh orders</a>
                    </div>
                    <div class="vendor-filters" role="navigation" aria-label="Order status filter">
                        {order_filter_pills}
                    </div>
                    <div class="vendor-orders-list">
                        {incoming_html}
                    </div>
                </section>

                {chat_panel}
            </div>

            <aside class="vendor-side">
                <section class="vendor-panel" id="product-editor" aria-labelledby="editor-h">
                    <div class="vendor-panel__head">
                        <div>
                            <span class="t-label muted">{editor_kicker}</span>
                            <h2 id="editor-h">{editor_title}</h2>
                        </div>
                        {cancel_link}
                    </div>
                    <form class="auth-form" method="post" action="{editor_action}" enctype="multipart/form-data">
                        <div class="auth-field">
                            <label class="auth-label" for="prod-name">Product name</label>
                            <input class="auth-input" id="prod-name" name="name" type="text" required maxlength="120" value="{ed_name}" placeholder="Yellowfin Tuna Belly">
                        </div>
                        <div class="auth-field">
                            <label class="auth-label" for="prod-cat">Market category</label>
                            <select class="auth-input" id="prod-cat" name="category" required>
                                {category_options}
                            </select>
                        </div>
                        <div class="vendor-field-pair">
                            <div class="auth-field">
                                <label class="auth-label" for="prod-price">Price in PHP (₱)</label>
                                <input class="auth-input" id="prod-price" name="price_pesos" type="text" inputmode="decimal" required value="{ed_price_pesos}" placeholder="320.00">
                            </div>
                            <div class="auth-field">
                                <label class="auth-label" for="prod-unit">Selling unit</label>
                                <input class="auth-input" id="prod-unit" name="unit" type="text" required maxlength="30" value="{ed_unit}" placeholder="kg">
                            </div>
                        </div>
                        <div class="auth-field">
                            <label class="auth-label" for="prod-grams">Net weight per unit (grams)</label>
                            <input class="auth-input" id="prod-grams" name="weight_grams" type="number" required min="1" max="50000" value="{ed_grams}">
                        </div>
                        <div class="auth-field">
                            <label class="auth-label" for="prod-desc">Stall notes &amp; cut details</label>
                            <textarea class="auth-input vendor-textarea" id="prod-desc" name="description" maxlength="4000" rows="2" placeholder="Morning catch, cleaned and packed on ice…">{ed_desc}</textarea>
                        </div>
                        <div class="auth-field">
                            <label class="auth-label" for="prod-photo">Product photo</label>
                            <input class="auth-input vendor-file-input" id="prod-photo" name="photo" type="file" accept="image/jpeg,image/png,image/webp"{photo_required}>
                            <span class="t-label muted">{photo_hint}</span>
                        </div>
                        <button type="submit" class="btn btn--primary">{submit_label} {arrow}</button>
                    </form>
                </section>

                {gallery_html}

                <section class="vendor-panel" aria-labelledby="gcash-h">
                    <div class="vendor-panel__head">
                        <div>
                            <span class="t-label muted">Payout number</span>
                            <h2 id="gcash-h">Direct GCash payout</h2>
                        </div>
                    </div>
                    <p class="t-body">Shown only to customers paying your stall via GCash. Leave blank to accept cash on delivery only.</p>
                    <form class="auth-form" method="post" action="/vendor/payment-profile">
                        <div class="auth-field">
                            <label class="auth-label" for="vendor-gcash">11-digit GCash mobile number</label>
                            <input class="auth-input" id="vendor-gcash" name="gcash_number" type="tel" inputmode="numeric" maxlength="11" pattern="(09[0-9]{{9}})?" placeholder="09171234567" value="{current_gcash}">
                        </div>
                        <button type="submit" class="btn btn--secondary">Save GCash number</button>
                    </form>
                </section>
            </aside>
        </div>
    </div>
</section>
<div class="actionbar vendor-actionbar" role="region" aria-label="Vendor quick action">
    <a class="btn btn--primary" href="#product-editor">Add stall product {arrow}</a>
</div>"##
    );

    let footer = r##"<footer class="auth-footer">
    <div class="wrap auth-footer__inner">
        <span>Bankerohan Public Market · Davao City</span>
        <span>Suki Davao Vendor Portal · 100% Pure Rust</span>
    </div>
</footer>"##;

    render_document(
        "Bankerohan Vendor Stall: Manage Prices & Orders — Suki Davao",
        "Publish daily Bankerohan stall prices in pesos, manage stock availability, configure GCash payouts, and confirm incoming market orders.",
        "vendor-page has-actionbar",
        &header,
        &main_html,
        footer,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use suki_shared::auth::Account;

    fn sample_session() -> SessionAccount {
        SessionAccount {
            account: Account {
                id: "vend-1".into(),
                name: "Ate Rosa Stall".into(),
                email: "rosa@suki.example".into(),
                phone: "09171234567".into(),
                role: "vendor".into(),
                status: "active".into(),
            },
            admin_access: false,
            approved_at: Some(1_700_000_000),
        }
    }

    fn sample_product() -> Product {
        Product {
            id: 42,
            vendor_id: "vend-1".into(),
            vendor: "Ate Rosa Market Stall".into(),
            name: "Yellowfin Tuna".into(),
            local_name: "Bariles".into(),
            description: "Fresh morning catch".into(),
            category: "Fish & Seafood".into(),
            unit: "kg".into(),
            price_centavos: 32_000,
            image: String::new(),
            image_url: None,
            available: true,
            updated_at: 1_700_000_000,
            weight_grams: 1000,
            photo_count: 0,
            photos_updated_at: Some(1_700_000_000),
        }
    }

    fn sample_item() -> VendorItem {
        VendorItem {
            item_id: "item-1".into(),
            order_id: "ord-12345678".into(),
            name: "Yellowfin Tuna".into(),
            quantity_milli: 2000,
            unit: "kg".into(),
            order_status: "paid".into(),
            chat_enabled: true,
            available_quantity_milli: Some(2000),
            unit_price_centavos: Some(32_000),
            line_total_centavos: Some(64_000),
            snapshot_verified: true,
            settlement_recorded: true,
            settlement_amount_centavos: Some(64_000),
            settlement_reference: Some("SETTLE-001".into()),
        }
    }

    #[test]
    fn vendor_portal_renders_zero_js_and_all_sections() {
        let session = sample_session();
        let products = vec![sample_product()];
        let categories = vec![
            "Vegetables".into(),
            "Fruits".into(),
            "Meat & Poultry".into(),
            "Fish & Seafood".into(),
            "Pantry & Others".into(),
        ];
        let profile = VendorPaymentProfile {
            gcash_number: Some("09171234567".into()),
        };
        let items = vec![sample_item()];
        let msgs = vec![ChatMessage {
            id: 1,
            order_id: "ord-12345678".into(),
            sender_id: "cust-1".into(),
            sender_role: "customer".into(),
            sender_name: "Maria Santos".into(),
            content: "Fresh belly cut please".into(),
            created_at: 1_700_000_100,
            nonce: None,
            hash: None,
            signature: None,
        }];

        let html = render_vendor_portal(&VendorPortalView {
            session: &session,
            products: &products,
            categories: &categories,
            payment_profile: &profile,
            incoming_items: &items,
            reputation: None,
            editing_product: Some(&products[0]),
            editing_photos: &[],
            preset: None,
            active_chat_order_id: Some("ord-12345678"),
            chat_messages: &msgs,
            search: "",
            selected_category: "",
            order_filter: "active",
            notice: Some("Product saved."),
            is_error: false,
        });

        assert!(!html.contains("<script"));
        assert!(!html.contains(".js"));
        assert!(html.contains(r#"<meta name="page-type" content="software">"#));
        assert!(html.contains("Ate Rosa Market Stall"));
        assert!(html.contains("No photo uploaded"));
        assert!(!html.contains("/assets/images/fish.jpg"));
        assert!(html.contains("/vendor/payment-profile"));
        assert!(html.contains("/vendor/goods/42/price"));
        assert!(html.contains(r#"value="320.00""#));
        assert!(html.contains("/vendor/goods/42/availability"));
        assert!(html.contains("/vendor/items/item-1/confirm"));
        assert!(html.contains("/vendor/orders/ord-12345678/messages"));
        assert!(html.contains("Fresh belly cut please"));
        assert!(html.contains(r#"class="vendor-mobile-jump""#));
        assert!(html.contains(r#"class="actionbar vendor-actionbar""#));
        assert!(html.contains(r#"class="vendor-page has-actionbar""#));
        assert!(html.contains(r#"href="/vendor" aria-current="page""#));

        if std::env::var_os("SUKI_DUMP_VENDOR_HTML").is_some()
            || std::env::var_os("SUKI_DUMP_CHAT_HTML").is_some()
        {
            let _ = std::fs::write("../.taste-skill/vendor-live.html", &html);
        }
    }

    #[test]
    fn empty_vendor_portal_renders_onboarding_and_preset_fill() {
        let session = sample_session();
        let categories = vec![
            "Vegetables".into(),
            "Fruits".into(),
            "Meat & Poultry".into(),
            "Fish & Seafood".into(),
            "Pantry & Others".into(),
        ];
        let profile = VendorPaymentProfile { gcash_number: None };
        let html = render_vendor_portal(&VendorPortalView {
            session: &session,
            products: &[],
            categories: &categories,
            payment_profile: &profile,
            incoming_items: &[],
            reputation: None,
            editing_product: None,
            editing_photos: &[],
            preset: Some("tuna"),
            active_chat_order_id: None,
            chat_messages: &[],
            search: "",
            selected_category: "",
            order_filter: "active",
            notice: None,
            is_error: false,
        });

        assert!(!html.contains("<script"));
        assert!(html.contains("Open your Bankerohan catalog in one minute."));
        assert!(html.contains("Yellowfin Tuna Belly (Bariles)"));
        assert!(html.contains(r#"value="320.00""#));

        if std::env::var_os("SUKI_DUMP_VENDOR_HTML").is_some() {
            let _ = std::fs::write("../.taste-skill/vendor-empty.html", &html);
        }
    }

    #[test]
    fn gallery_panel_lists_photos_with_cover_and_limit() {
        let product = sample_product();
        let photos: Vec<ProductPhoto> = (0..5)
            .map(|i| ProductPhoto {
                id: format!("p{i}"),
                url: format!("https://cdn.example/{i}.jpg"),
                alt_text: "Tuna".into(),
                caption: String::new(),
                is_cover: i == 0,
                position: i,
                captured_at: 1,
            })
            .collect();
        let html = render_gallery_panel(Some(&product), &photos);
        assert!(html.contains("Photo gallery (5/5)"));
        assert!(html.contains("Cover photo"));
        assert!(html.contains("/vendor/goods/42/photos/p1/cover"));
        assert!(html.contains("/vendor/goods/42/photos/p1/delete"));
        assert!(html.contains("5-photo limit"));
        let one = render_gallery_panel(Some(&product), &photos[..1]);
        assert!(one.contains("Upload photo"));
        assert!(one.contains("/vendor/goods/42/photos/p0/delete"));
        assert!(render_gallery_panel(None, &photos).is_empty());
    }
}
