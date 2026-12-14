use std::collections::BTreeSet;
use std::fmt::Write;

use suki_shared::{
    addresses::{Address, display_address_text},
    auth::SessionAccount,
    catalog::{Product, ProductPhoto, photo_freshness},
    delivery::{grams_rounded_up, line_weight_milligrams, weighted_fee},
    orders::{Order, OrderDetail},
    pricing::{cost, peso},
    realtime::ChatMessage,
};

use crate::data::{PriceItem, get_davao_districts, get_price_index};
use crate::map_ui::render_osm_address_picker;
use crate::templates::{
    OrderChatProps, escape_html, render_arrow_svg, render_customer_header, render_document,
    render_order_chat,
};

pub struct CustomerPortalView<'a> {
    pub session: &'a SessionAccount,
    pub products: &'a [Product],
    pub addresses: &'a [Address],
    pub orders: &'a [Order],
    pub selected_order: Option<&'a OrderDetail>,
    pub messages: &'a [ChatMessage],
    pub basket: &'a [(String, i64)],
    pub search: &'a str,
    pub category: &'a str,
    pub selected_area: &'a str,
    pub map_pin: Option<(f64, f64, i32)>,
    pub notice: Option<&'a str>,
    pub is_error: bool,
}

pub fn davao_barangay_presets() -> &'static [(&'static str, &'static str, f64, f64)] {
    &[
        ("poblacion", "Poblacion (Downtown Davao)", 7.0731, 125.6128),
        ("bajada", "Bajada / J.P. Laurel Ave", 7.0865, 125.6140),
        ("matina", "Matina Crossing & Aplaya", 7.0566, 125.5880),
        ("maa", "Maa / Diversion Road", 7.0850, 125.5810),
        ("buhangin", "Buhangin / Indangan", 7.1056, 125.6230),
        ("lanang", "Lanang / Sasa", 7.0994, 125.6373),
        ("toril", "Toril Poblacion", 7.0186, 125.4975),
    ]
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

pub(crate) fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default()
}

/// Freshness + photo-count chips shown over a product's cover photo.
fn photo_badges(product: &Product, now: i64) -> String {
    let mut out = String::new();
    if let Some(label) = photo_freshness(product.photos_updated_at, now) {
        let _ = write!(
            out,
            r##"<span class="cust-chip">{}</span>"##,
            escape_html(&label)
        );
    }
    if product.photo_count > 1 {
        let _ = write!(
            out,
            r##"<span class="cust-chip cust-chip--count">{} photos</span>"##,
            product.photo_count
        );
    }
    if out.is_empty() {
        out
    } else {
        format!(r##"<div class="cust-chips">{out}</div>"##)
    }
}

pub struct ProductPageView<'a> {
    pub session: &'a SessionAccount,
    pub product: &'a Product,
    pub photos: &'a [ProductPhoto],
    pub selected: usize,
    pub basket_count: usize,
    pub order_count: usize,
    pub now: i64,
}

pub fn render_customer_product_page(view: &ProductPageView<'_>) -> String {
    let p = view.product;
    let header = render_customer_header(
        view.basket_count,
        view.order_count,
        &view.session.account.name,
        &view.session.account.email,
    );
    let selected = view.selected.min(view.photos.len().saturating_sub(1));
    let main_media_html = match view.photos.get(selected) {
        Some(photo) => format!(
            r#"<img src="{url}" alt="{alt}" width="640" height="480" decoding="async" fetchpriority="high">"#,
            url = escape_html(&photo.url),
            alt = escape_html(if photo.alt_text.is_empty() {
                &p.name
            } else {
                &photo.alt_text
            }),
        ),
        None => match product_photo(p) {
            Some(url) => format!(
                r#"<img src="{url}" alt="{alt}" width="640" height="480" decoding="async" fetchpriority="high">"#,
                alt = escape_html(&p.name),
            ),
            None => r#"<div class="cust-gallery__no-photo" role="img" aria-label="No photo uploaded">No photo uploaded</div>"#.to_string(),
        },
    };
    let main_caption = view
        .photos
        .get(selected)
        .map(|photo| photo.caption.clone())
        .unwrap_or_default();
    let caption_html = if main_caption.is_empty() {
        String::new()
    } else {
        format!(
            r##"<p class="t-small muted">{}</p>"##,
            escape_html(&main_caption)
        )
    };
    let mut thumbs = String::new();
    if view.photos.len() > 1 {
        for (i, photo) in view.photos.iter().enumerate() {
            let cls = if i == selected {
                "cust-thumb is-active"
            } else {
                "cust-thumb"
            };
            let current = if i == selected {
                r#" aria-current="true""#
            } else {
                ""
            };
            let _ = write!(
                thumbs,
                r##"<a class="{cls}" href="/customer/product/{id}?photo={i}#gallery"{current} aria-label="Show photo {n} of {total}"><img src="{url}" alt="" width="96" height="72" loading="lazy" decoding="async"></a>"##,
                id = p.id,
                n = i + 1,
                total = view.photos.len(),
                url = escape_html(&photo.url),
            );
        }
    }
    let thumbs_html = if thumbs.is_empty() {
        String::new()
    } else {
        format!(r##"<div class="cust-thumbs">{thumbs}</div>"##)
    };
    let freshness = photo_freshness(p.photos_updated_at, view.now)
        .map(|l| {
            format!(
                r##"<span class="cust-chip cust-chip--inline">{}</span>"##,
                escape_html(&l)
            )
        })
        .unwrap_or_default();
    let stock = if p.available {
        r##"<span class="rider-badge rider-badge--ok">In stock</span>"##
    } else {
        r##"<span class="rider-badge rider-badge--danger">Out of stock</span>"##
    };
    let disabled = if p.available { "" } else { " disabled" };
    let local = if p.local_name.is_empty() || p.local_name == p.name {
        String::new()
    } else {
        format!(" ({})", escape_html(&p.local_name))
    };
    let arrow = render_arrow_svg();
    let main_html = format!(
        r##"<section class="cust-portal cust-detail-page" aria-labelledby="prod-h">
    <div class="wrap">
        <a class="link" href="/customer#market">← Back to market</a>
        <div class="cust-detail-grid">
            <div id="gallery" class="cust-gallery">
                <div class="cust-gallery__main">
                    {main_media_html}
                    {freshness}
                </div>
                {caption_html}
                {thumbs_html}
            </div>
            <div class="cust-detail-info">
                <span class="t-label muted">{vendor} · {category}</span>
                <h1 id="prod-h">{name}{local}</h1>
                <p class="cust-detail-price"><strong class="t-num">{price}</strong> <span class="muted">per {unit}</span></p>
                <div class="cust-detail-facts">
                    {stock}
                    <span class="rider-badge">{weight} g per {unit}</span>
                    <span class="rider-badge">{count} photo{plural}</span>
                </div>
                <p class="t-body">{desc}</p>
                <form method="post" action="/customer/basket">
                    <input type="hidden" name="op" value="add">
                    <input type="hidden" name="key" value="{id}">
                    <input type="hidden" name="q" value="">
                    <input type="hidden" name="cat" value="">
                    <input type="hidden" name="area" value="">
                    <button type="submit" class="btn btn--primary"{disabled}>Add to basket {arrow}</button>
                </form>
            </div>
        </div>
    </div>
</section>"##,
        main_media_html = main_media_html,
        freshness = freshness,
        caption_html = caption_html,
        thumbs_html = thumbs_html,
        vendor = escape_html(&p.vendor),
        category = escape_html(&p.category),
        name = escape_html(&p.name),
        local = local,
        price = escape_html(&peso(p.price_centavos)),
        unit = escape_html(&p.unit),
        stock = stock,
        weight = p.weight_grams,
        count = view.photos.len().max(1),
        plural = if view.photos.len() > 1 { "s" } else { "" },
        desc = escape_html(&p.description),
        id = p.id,
        disabled = disabled,
        arrow = arrow,
    );
    render_document(
        &format!("{} — {} · Suki Davao", p.name, p.vendor),
        &format!(
            "Photos and details for {} from {} at Bankerohan Public Market.",
            p.name, p.vendor
        ),
        "customer-page",
        &header,
        &main_html,
        "",
    )
}

fn format_qty(qty_milli: i64, unit: &str) -> String {
    let unit = unit.strip_prefix("per ").unwrap_or(unit);
    if qty_milli % 1000 == 0 {
        format!("{} {}", qty_milli / 1000, unit)
    } else {
        format!("{:.1} {}", qty_milli as f64 / 1000.0, unit)
    }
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

fn encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            b' ' => out.push('+'),
            _ => {
                let _ = write!(out, "%{:02X}", byte);
            }
        }
    }
    out
}

enum ResolvedBasketEntry<'a> {
    Live(&'a Product),
    Dawn(&'a PriceItem),
}

fn resolve_basket_entry<'a>(
    key: &str,
    products: &'a [Product],
    dawn_catalog: &'a [PriceItem],
) -> Option<ResolvedBasketEntry<'a>> {
    if let Ok(pid) = key.parse::<i64>()
        && let Some(p) = products.iter().find(|item| item.id == pid)
    {
        return Some(ResolvedBasketEntry::Live(p));
    }
    dawn_catalog
        .iter()
        .find(|item| item.slug == key)
        .map(ResolvedBasketEntry::Dawn)
}

pub fn render_customer_portal(view: &CustomerPortalView<'_>) -> String {
    let arrow = render_arrow_svg();
    let dawn_catalog = get_price_index();
    let districts = get_davao_districts();
    let showing_live_catalog = !view.products.is_empty();

    let basket_item_count = view
        .basket
        .iter()
        .filter(|(key, _)| resolve_basket_entry(key, view.products, &dawn_catalog).is_some())
        .count();

    let header = render_customer_header(
        basket_item_count,
        view.orders.len(),
        &view.session.account.name,
        &view.session.account.email,
    );

    let notice_html = match view.notice {
        Some(msg) if !msg.is_empty() => {
            let cls = if view.is_error {
                "form__status is-error"
            } else {
                "form__status is-ok"
            };
            format!(r#"<p class="{cls}" role="status">{}</p>"#, escape_html(msg))
        }
        _ => String::new(),
    };

    let categories: BTreeSet<&str> = if showing_live_catalog {
        view.products
            .iter()
            .map(|p| p.category.as_str())
            .filter(|c| !c.is_empty())
            .collect()
    } else {
        dawn_catalog.iter().map(|p| p.category).collect()
    };

    let mut cat_pills = String::new();
    let all_active = if view.category.is_empty() {
        " is-active"
    } else {
        ""
    };
    let _ = write!(
        cat_pills,
        r##"<a class="pill cust-cat{all_active}" href="/customer?q={q}#market">All</a>"##,
        q = encode_query(view.search),
    );
    for cat in categories {
        let active = if view.category == cat {
            " is-active"
        } else {
            ""
        };
        let _ = write!(
            cat_pills,
            r##"<a class="pill cust-cat{active}" href="/customer?q={q}&amp;cat={c}#market">{label}</a>"##,
            q = encode_query(view.search),
            c = encode_query(cat),
            label = escape_html(cat),
        );
    }

    let term = view.search.trim().to_lowercase();
    let mut product_cards = String::new();

    if showing_live_catalog {
        let filtered: Vec<&Product> = view
            .products
            .iter()
            .filter(|p| {
                (view.category.is_empty() || p.category == view.category)
                    && (term.is_empty()
                        || p.name.to_lowercase().contains(&term)
                        || p.local_name.to_lowercase().contains(&term)
                        || p.vendor.to_lowercase().contains(&term)
                        || p.description.to_lowercase().contains(&term))
            })
            .collect();

        if filtered.is_empty() {
            let _ = write!(
                product_cards,
                r##"<div class="cust-empty">
                    <p class="t-card">No stall products match "{q}".</p>
                    <p class="t-small muted">Clear your search filter to view all live Bankerohan listings.</p>
                    <a class="btn btn--secondary" href="/customer#market">Reset market filter {arrow}</a>
                </div>"##,
                q = escape_html(view.search.trim()),
            );
        } else {
            for p in &filtered {
                let avail_note = if p.available {
                    ""
                } else {
                    r#"<span class="cust-out">Out of stock</span>"#
                };
                let btn_disabled = if p.available { "" } else { " disabled" };
                let img_html = match product_photo(p) {
                    Some(img) => format!(
                        r#"<img src="{img}" alt="{name}" width="320" height="220" loading="lazy" decoding="async">"#,
                        name = escape_html(&p.name),
                    ),
                    None => r#"<div class="cust-product__no-photo" role="img" aria-label="No photo uploaded">No photo uploaded</div>"#.to_string(),
                };
                let local = if p.local_name.is_empty() || p.local_name == p.name {
                    String::new()
                } else {
                    format!(" ({})", escape_html(&p.local_name))
                };
                let _ = write!(
                    product_cards,
                    r##"<article class="cust-product">
                        <div class="cust-product__media">
                            <a class="cust-product__link" href="/customer/product/{id}" aria-label="View photos and details for {name}">
                                {img_html}
                            </a>
                            {badges}
                        </div>
                        <div class="cust-product__body">
                            <span class="t-label muted">{vendor} · {category}</span>
                            <h3 class="t-card">{name}{local}</h3>
                            <p class="t-small muted">{desc}</p>
                            <div class="cust-product__foot">
                                <div>
                                    <strong class="t-num">{price}</strong>
                                    <span class="t-label muted"> {unit}</span>
                                    {avail_note}
                                </div>
                                <form method="post" action="/customer/basket">
                                    <input type="hidden" name="op" value="add">
                                    <input type="hidden" name="key" value="{id}">
                                    <input type="hidden" name="q" value="{q}">
                                    <input type="hidden" name="cat" value="{cat}">
                                    <input type="hidden" name="area" value="{area}">
                                    <button type="submit" class="btn btn--primary cust-add-btn"{btn_disabled}>Add to basket</button>
                                </form>
                            </div>
                        </div>
                    </article>"##,
                    img_html = img_html,
                    badges = photo_badges(p, now_secs()),
                    name = escape_html(&p.name),
                    vendor = escape_html(&p.vendor),
                    category = escape_html(&p.category),
                    local = local,
                    desc = escape_html(&p.description),
                    price = escape_html(&peso(p.price_centavos)),
                    unit = escape_html(&p.unit),
                    avail_note = avail_note,
                    id = p.id,
                    q = escape_html(view.search),
                    cat = escape_html(view.category),
                    area = escape_html(view.selected_area),
                    btn_disabled = btn_disabled,
                );
            }
        }
    } else {
        let filtered_dawn: Vec<&PriceItem> = dawn_catalog
            .iter()
            .filter(|item| {
                (view.category.is_empty() || item.category == view.category)
                    && (term.is_empty()
                        || item.name.to_lowercase().contains(&term)
                        || item.category.to_lowercase().contains(&term)
                        || item.origin_market.to_lowercase().contains(&term))
            })
            .collect();

        if filtered_dawn.is_empty() {
            let _ = write!(
                product_cards,
                r##"<div class="cust-empty">
                    <p class="t-card">No dawn items match "{q}".</p>
                    <p class="t-small muted">Reset the category or search filter to browse all Bankerohan staples.</p>
                    <a class="btn btn--secondary" href="/customer#market">Show all produce {arrow}</a>
                </div>"##,
                q = escape_html(view.search.trim()),
            );
        } else {
            for item in filtered_dawn {
                let _ = write!(
                    product_cards,
                    r##"<article class="cust-product">
                        <div class="cust-product__media">
                            <img src="{img}" alt="{name}" width="320" height="220" loading="lazy" decoding="async">
                        </div>
                        <div class="cust-product__body">
                            <span class="t-label muted">{origin} · {category}</span>
                            <h3 class="t-card">{name}</h3>
                            <p class="t-small muted">Supermarket avg {super_price} · Save {savings}%</p>
                            <div class="cust-product__foot">
                                <div>
                                    <strong class="t-num">{pal_price}</strong>
                                    <span class="t-label muted"> {unit}</span>
                                </div>
                                <form method="post" action="/customer/basket">
                                    <input type="hidden" name="op" value="add">
                                    <input type="hidden" name="key" value="{slug}">
                                    <input type="hidden" name="q" value="{q}">
                                    <input type="hidden" name="cat" value="{cat}">
                                    <input type="hidden" name="area" value="{area}">
                                    <button type="submit" class="btn btn--primary cust-add-btn">Add to basket {arrow}</button>
                                </form>
                            </div>
                        </div>
                    </article>"##,
                    img = escape_html(item.image_path),
                    name = escape_html(item.name),
                    origin = escape_html(item.origin_market),
                    category = escape_html(item.category),
                    super_price = escape_html(&peso(item.supermarket_centavos)),
                    savings = item.savings_percent,
                    pal_price = escape_html(&peso(item.palengke_centavos)),
                    unit = escape_html(item.unit),
                    slug = escape_html(item.slug),
                    q = escape_html(view.search),
                    cat = escape_html(view.category),
                    area = escape_html(view.selected_area),
                    arrow = arrow,
                );
            }
        }
    }

    let mut basket_rows = String::new();
    let mut subtotal_centavos: i64 = 0;
    let mut retail_centavos: i64 = 0;
    let mut total_mg: i64 = 0;
    let mut has_live_items = false;
    let mut basket_count: usize = 0;

    for (key, qty_milli) in view.basket {
        let Some(entry) = resolve_basket_entry(key, view.products, &dawn_catalog) else {
            continue;
        };
        basket_count += 1;
        let (name, unit, price_centavos, retail_unit_centavos, weight_grams) = match entry {
            ResolvedBasketEntry::Live(p) => {
                has_live_items = true;
                (
                    p.name.as_str(),
                    p.unit.as_str(),
                    p.price_centavos,
                    p.price_centavos,
                    p.weight_grams,
                )
            }
            ResolvedBasketEntry::Dawn(item) => (
                item.name,
                item.unit,
                item.palengke_centavos,
                item.supermarket_centavos,
                1_000,
            ),
        };
        let line_centavos = cost(price_centavos, *qty_milli).unwrap_or(0);
        let retail_line = cost(retail_unit_centavos, *qty_milli).unwrap_or(0);
        subtotal_centavos = subtotal_centavos.saturating_add(line_centavos);
        retail_centavos = retail_centavos.saturating_add(retail_line);
        if let Some(mg) = line_weight_milligrams(weight_grams, *qty_milli) {
            total_mg = total_mg.saturating_add(mg);
        }
        let _ = write!(
            basket_rows,
            r##"<div class="cust-basket__row">
                <div class="cust-basket__info">
                    <strong>{name}</strong>
                    <span class="t-small muted">{qty} · {line_price}</span>
                </div>
                <div class="cust-basket__qty">
                    <form method="post" action="/customer/basket">
                        <input type="hidden" name="op" value="dec">
                        <input type="hidden" name="key" value="{key}">
                        <input type="hidden" name="q" value="{q}">
                        <input type="hidden" name="cat" value="{cat}">
                        <input type="hidden" name="area" value="{area}">
                        <button type="submit" class="cust-qty-btn" aria-label="Decrease {name}">−</button>
                    </form>
                    <form method="post" action="/customer/basket">
                        <input type="hidden" name="op" value="inc">
                        <input type="hidden" name="key" value="{key}">
                        <input type="hidden" name="q" value="{q}">
                        <input type="hidden" name="cat" value="{cat}">
                        <input type="hidden" name="area" value="{area}">
                        <button type="submit" class="cust-qty-btn" aria-label="Increase {name}">+</button>
                    </form>
                    <form method="post" action="/customer/basket">
                        <input type="hidden" name="op" value="remove">
                        <input type="hidden" name="key" value="{key}">
                        <input type="hidden" name="q" value="{q}">
                        <input type="hidden" name="cat" value="{cat}">
                        <input type="hidden" name="area" value="{area}">
                        <button type="submit" class="cust-qty-btn" aria-label="Remove {name}">×</button>
                    </form>
                </div>
            </div>"##,
            key = escape_html(key),
            q = escape_html(view.search),
            cat = escape_html(view.category),
            area = escape_html(view.selected_area),
            name = escape_html(name),
            qty = escape_html(&format_qty(*qty_milli, unit)),
            line_price = escape_html(&peso(line_centavos)),
        );
    }

    let total_grams = grams_rounded_up(total_mg).unwrap_or(0);
    let weight_label = format!("{:.2} kg", total_grams as f64 / 1000.0);

    let selected_district = districts
        .iter()
        .find(|d| d.name == view.selected_area)
        .unwrap_or(&districts[0]);
    let est_delivery = if total_grams > 0 {
        weighted_fee(selected_district.distance_meters, total_grams).unwrap_or(8_500)
    } else {
        0
    };
    let est_total = subtotal_centavos.saturating_add(est_delivery);
    let est_savings = retail_centavos.saturating_sub(subtotal_centavos).max(0);

    let mut district_options = String::new();
    for d in &districts {
        let sel = if d.name == selected_district.name {
            " selected"
        } else {
            ""
        };
        let _ = write!(
            district_options,
            r#"<option value="{name}"{sel}>{name} ({km:.1} km)</option>"#,
            name = escape_html(d.name),
            sel = sel,
            km = d.distance_km,
        );
    }

    let mut addr_options = String::new();
    for addr in view.addresses {
        let _ = write!(
            addr_options,
            r#"<option value="{}">{} — {}</option>"#,
            escape_html(&addr.id),
            escape_html(&display_address_text(&addr.label)),
            escape_html(&display_address_text(&addr.address)),
        );
    }

    let mut preset_options = String::new();
    for (slug, label, lat, lng) in davao_barangay_presets() {
        let _ = write!(
            preset_options,
            r#"<option value="{slug}" data-lat="{lat:.5}" data-lng="{lng:.5}">{label}</option>"#
        );
    }
    let (_, _, preset_lat, preset_lng) = davao_barangay_presets()[0];
    let (default_lat, default_lng, map_zoom) = view.map_pin.unwrap_or((preset_lat, preset_lng, 14));
    let address_picker_html = render_osm_address_picker((default_lat, default_lng), map_zoom);

    let saved_addr_summary = if view.addresses.is_empty() {
        r#"<span class="t-small muted">No saved Davao addresses yet. Add one below when checking out.</span>"#.to_string()
    } else {
        format!(
            r#"<span class="t-small muted">{} saved Davao delivery address(es) ready.</span>"#,
            view.addresses.len()
        )
    };

    let checkout_controls = if basket_count == 0 {
        format!(
            r#"<div class="cust-basket__empty">
                <p class="t-small muted">Select items in Bankerohan Market to build your basket and compute delivery.</p>
                {saved_addr_summary}
            </div>"#
        )
    } else if has_live_items {
        let address_block = if view.addresses.is_empty() {
            r#"<div class="cust-step-hint">
                <strong>Step 1: Save a Davao delivery address</strong>
                <p class="t-small muted">Enter a label and full street/district (at least 10 characters) below to unlock delivery quote &amp; checkout.</p>
            </div>"#
                .to_string()
        } else {
            format!(
                r##"<form class="cust-checkout-form" method="post" action="/customer/checkout">
                    <div class="auth-field">
                        <label class="auth-label" for="cust-address">Deliver to</label>
                        <select id="cust-address" class="auth-input" name="address_id" required>{addr_options}</select>
                    </div>
                    <div class="auth-field">
                        <label class="auth-label" for="cust-payment">Payment method</label>
                        <select id="cust-payment" class="auth-input" name="payment_method">
                            <option value="cash_on_delivery">Cash on Delivery</option>
                            <option value="gcash">GCash</option>
                        </select>
                    </div>
                    <button type="submit" class="btn btn--primary auth-submit">Place order {arrow}</button>
                </form>"##,
                addr_options = addr_options,
            )
        };
        format!(
            r##"<div class="cust-basket__totals">
                <div><span class="t-small muted">Goods subtotal</span><strong class="t-num">{subtotal}</strong></div>
                <div><span class="t-small muted">Parcel weight</span><strong>{weight}</strong></div>
            </div>
            <p class="t-small muted">Minimum goods order: ₱450.00 before delivery.</p>
            {address_block}
            <form method="post" action="/customer/basket">
                <input type="hidden" name="op" value="clear">
                <input type="hidden" name="q" value="{q}">
                <input type="hidden" name="cat" value="{cat}">
                <input type="hidden" name="area" value="{area}">
                <button type="submit" class="btn btn--secondary cust-clear-btn">Clear basket</button>
            </form>"##,
            q = escape_html(view.search),
            cat = escape_html(view.category),
            area = escape_html(view.selected_area),
            subtotal = escape_html(&peso(subtotal_centavos)),
            weight = escape_html(&weight_label),
            address_block = address_block,
        )
    } else {
        let savings_line = if est_savings > 0 {
            format!(
                r#"<div><span class="t-small muted">Estimated retail savings</span><strong class="t-num">{}</strong></div>"#,
                escape_html(&peso(est_savings))
            )
        } else {
            String::new()
        };
        format!(
            r##"<form class="cust-area-form" method="get" action="/customer">
                <input type="hidden" name="q" value="{q}">
                <input type="hidden" name="cat" value="{cat}">
                <div class="auth-field">
                    <label class="auth-label" for="cust-area">Delivery area estimate</label>
                    <div class="cust-pay-row">
                        <select id="cust-area" class="auth-input" name="area">{district_options}</select>
                        <button type="submit" class="btn btn--secondary">Update</button>
                    </div>
                </div>
            </form>
            <div class="cust-basket__totals">
                <div><span class="t-small muted">Goods subtotal</span><strong class="t-num">{subtotal}</strong></div>
                <div><span class="t-small muted">Parcel weight</span><strong>{weight}</strong></div>
                <div><span class="t-small muted">Estimated delivery ({dist})</span><strong class="t-num">{delivery}</strong></div>
                {savings_line}
                <div><strong>Estimated total</strong><strong class="t-num">{total}</strong></div>
            </div>
            <p class="t-small muted">Live checkout unlocks once verified Bankerohan vendors publish stall inventory.</p>
            <form method="post" action="/customer/basket">
                <input type="hidden" name="op" value="clear">
                <button type="submit" class="btn btn--secondary cust-clear-btn">Clear basket</button>
            </form>"##,
            q = escape_html(view.search),
            cat = escape_html(view.category),
            district_options = district_options,
            subtotal = escape_html(&peso(subtotal_centavos)),
            weight = escape_html(&weight_label),
            dist = escape_html(selected_district.name),
            delivery = escape_html(&peso(est_delivery)),
            savings_line = savings_line,
            total = escape_html(&peso(est_total)),
        )
    };

    let mut order_cards = String::new();
    if view.orders.is_empty() {
        order_cards.push_str(
            r#"<div class="cust-order-empty"><p class="t-small muted">No orders placed yet. Placed Bankerohan orders, live statuses, and receipts will track here.</p></div>"#,
        );
    } else {
        for o in view.orders {
            let short_id: String = o.id.chars().take(8).collect();
            let selected = view.selected_order.is_some_and(|d| d.order.id == o.id);
            let cls = if selected {
                "cust-order is-selected"
            } else {
                "cust-order"
            };
            let _ = write!(
                order_cards,
                r##"<a class="{cls}" href="/customer?order={id}#orders">
                    <div>
                        <strong>Order #{short_id}</strong>
                        <span class="t-small muted">{addr}</span>
                    </div>
                    <div class="cust-order__meta">
                        <span class="pill">{status}</span>
                        <strong class="t-num">{total}</strong>
                    </div>
                </a>"##,
                id = encode_query(&o.id),
                short_id = escape_html(&short_id),
                addr = escape_html(&display_address_text(&o.address)),
                status = escape_html(&status_badge_label(&o.status)),
                total = escape_html(&peso(o.estimated_total_centavos)),
            );
        }
    }

    let order_detail_html = if let Some(detail) = view.selected_order {
        let ord = &detail.order;
        let mut items_html = String::new();
        for item in &detail.items {
            let _ = write!(
                items_html,
                r#"<li><span>{} ({})</span><strong class="t-num">{}</strong></li>"#,
                escape_html(&item.name),
                escape_html(&format_qty(item.quantity_milli, &item.unit)),
                escape_html(&peso(item.estimated_cost_centavos)),
            );
        }
        let payment_form = if !ord.is_cod()
            && matches!(ord.status.as_str(), "awaiting_payment" | "price_adjustment")
        {
            format!(
                r##"<form class="cust-pay-form" method="post" action="/customer/orders/{id}/payment">
                    <label class="auth-label" for="gcash-ref">Submit GCash reference number</label>
                    <div class="cust-pay-row">
                        <input id="gcash-ref" class="auth-input" type="text" name="reference" minlength="6" maxlength="64" required placeholder="GCash ref #">
                        <input type="hidden" name="amount_centavos" value="{amount}">
                        <button type="submit" class="btn btn--primary">Send reference</button>
                    </div>
                </form>"##,
                id = encode_query(&ord.id),
                amount = ord.estimated_total_centavos,
            )
        } else {
            String::new()
        };

        let short_id: String = ord.id.chars().take(8).collect();
        let enc_oid = encode_query(&ord.id);
        let chat_action = format!("/customer/orders/{enc_oid}/messages");
        let chat_refresh = format!("/customer?order={enc_oid}#order-chat");
        let chat_title = format!("Order #{short_id} chat");
        let chat_html = render_order_chat(&OrderChatProps {
            section_id: "order-chat",
            heading_id: "cust-chat-h",
            eyebrow: "Market & rider thread",
            title: &chat_title,
            viewer_role: "customer",
            messages: view.messages,
            post_action: &chat_action,
            refresh_href: &chat_refresh,
            close_href: None,
            input_id: "cust-chat-body",
            placeholder: "Ask the vendor about freshness or message your rider…",
            empty_text: "No messages yet. Ask your Bankerohan stall about stock or message your assigned rider.",
            quick_replies: &[
                "Please pick fresh, firm cuts",
                "Message or call upon arrival",
                "Thank you",
            ],
            hidden_fields: &[],
            use_js_fill_chips: false,
        });
        let msg_count = view.messages.len();

        format!(
            r##"<div class="cust-detail">
                <div class="cust-detail__head">
                    <h3>Order #{short_id}</h3>
                    <div class="suki-chat__head-actions">
                        <a class="btn btn--secondary suki-chat__action" href="#order-chat">Chat ({msg_count})</a>
                        <span class="pill">{status}</span>
                    </div>
                </div>
                <p class="t-small muted">{address}</p>
                <ul class="cust-detail__items">{items_html}</ul>
                <div class="cust-detail__summary">
                    <span>Delivery fee: <strong>{fee}</strong></span>
                    <span>Estimated total: <strong class="t-num">{total}</strong></span>
                </div>
                {payment_form}
                {chat_html}
            </div>"##,
            short_id = escape_html(&short_id),
            status = escape_html(&status_badge_label(&ord.status)),
            address = escape_html(&display_address_text(&ord.address)),
            items_html = items_html,
            fee = escape_html(&peso(ord.delivery_fee_centavos)),
            total = escape_html(&peso(ord.estimated_total_centavos)),
            payment_form = payment_form,
        )
    } else {
        String::new()
    };

    let stats_line = if showing_live_catalog {
        format!(
            "{} · {} live Bankerohan items · {} orders",
            escape_html(&view.session.account.email),
            view.products.len(),
            view.orders.len(),
        )
    } else {
        format!(
            "{} · {} dawn palengke benchmarks · {} orders",
            escape_html(&view.session.account.email),
            dawn_catalog.len(),
            view.orders.len(),
        )
    };

    let main_html = format!(
        r##"<section class="cust-portal bg-mist" data-enter aria-labelledby="cust-h">
    <div class="wrap">
        <div class="cust-header">
            <div>
                <span class="pill">Customer Portal · Bankerohan Direct</span>
                <h1 id="cust-h">Welcome, {name}.</h1>
                <p class="t-small muted">{stats_line}</p>
            </div>
        </div>
        {notice_html}
        <div class="cust-layout">
            <div class="cust-main">
                <section id="market" class="cust-card">
                    <div class="cust-card__head">
                        <div>
                            <span class="t-label muted">Bankerohan Direct Catalog</span>
                            <h2>Bankerohan Market</h2>
                        </div>
                        <form class="cust-search" method="get" action="/customer">
                            <input type="hidden" name="cat" value="{cat}">
                            <input class="auth-input" type="search" name="q" value="{q}" placeholder="Search market">
                            <button type="submit" class="btn btn--secondary">Search</button>
                        </form>
                    </div>
                    <div class="cust-cats">{cat_pills}</div>
                    <div class="cust-grid">{product_cards}</div>
                </section>

                <section id="orders" class="cust-card">
                    <div class="cust-card__head">
                        <div>
                            <span class="t-label muted">Order Tracking</span>
                            <h2>My Orders</h2>
                        </div>
                    </div>
                    <div class="cust-orders">{order_cards}</div>
                    {order_detail_html}
                </section>
            </div>

            <aside id="basket" class="cust-side">
                <div class="cust-card cust-basket">
                    <div class="cust-basket__head">
                        <span class="t-label muted">Customer Checkout</span>
                        <h2>Your Basket ({basket_count})</h2>
                    </div>
                    <div class="cust-basket__rows">{basket_rows}</div>
                    {checkout_controls}
                    <details class="cust-addr-box"{addr_open_attr}>
                        <summary class="auth-label">+ Add Davao delivery address</summary>
                        <form class="auth-form" method="post" action="/customer/addresses">
                            <div class="auth-field">
                                <label class="auth-label" for="addr-label">Label</label>
                                <input id="addr-label" class="auth-input" type="text" name="label" required minlength="1" maxlength="40" placeholder="Home, Kitchen, Office">
                            </div>
                            <div class="auth-field">
                                <label class="auth-label" for="addr-area">Davao Area</label>
                                <select id="addr-area" class="auth-input" name="area">{preset_options}</select>
                            </div>
                            {address_picker_html}
                            <div class="rider-form-grid">
                                <div class="auth-field">
                                    <label class="auth-label" for="addr-lat">Latitude</label>
                                    <input id="addr-lat" class="auth-input" type="number" step="0.00001" name="lat" value="{default_lat:.5}" required>
                                </div>
                                <div class="auth-field">
                                    <label class="auth-label" for="addr-lng">Longitude</label>
                                    <input id="addr-lng" class="auth-input" type="number" step="0.00001" name="lng" value="{default_lng:.5}" required>
                                </div>
                            </div>
                            <div class="auth-field">
                                <label class="auth-label" for="addr-street">Street and district</label>
                                <input id="addr-street" class="auth-input" type="text" name="address" required minlength="10" maxlength="200" placeholder="Rizal Street, Poblacion District, Davao City">
                                <span class="t-small muted">At least 10 characters — include street and district.</span>
                            </div>
                            <button type="submit" class="btn btn--secondary cust-clear-btn">Save address</button>
                        </form>
                    </details>
                </div>
            </aside>
        </div>
    </div>
</section>"##,
        name = escape_html(&view.session.account.name),
        stats_line = stats_line,
        notice_html = notice_html,
        cat = escape_html(view.category),
        q = escape_html(view.search),
        cat_pills = cat_pills,
        product_cards = product_cards,
        order_cards = order_cards,
        order_detail_html = order_detail_html,
        basket_count = basket_count,
        basket_rows = basket_rows,
        checkout_controls = checkout_controls,
        addr_open_attr = if view.addresses.is_empty() || view.map_pin.is_some() {
            " open"
        } else {
            ""
        },
        preset_options = preset_options,
        address_picker_html = address_picker_html,
        default_lat = default_lat,
        default_lng = default_lng,
    );

    let footer_html = r##"<footer class="auth-footer">
    <div class="wrap auth-footer__inner">
        <span>Bankerohan Public Market · Davao City</span>
        <span>Suki Davao Customer Portal · 100% Pure Rust</span>
    </div>
</footer>"##;

    render_document(
        "Customer Portal — Suki Davao",
        "Browse Bankerohan Market stalls, manage your basket, and track orders.",
        "customer-page",
        &header,
        &main_html,
        footer_html,
    )
}

#[cfg(test)]
mod photo_tests {
    use super::*;
    use suki_shared::auth::{Account, SessionAccount};

    fn session() -> SessionAccount {
        SessionAccount {
            account: Account {
                id: "c1".into(),
                name: "Maria Santos".into(),
                email: "maria@suki.example".into(),
                phone: "+639171234567".into(),
                role: "customer".into(),
                status: "active".into(),
            },
            admin_access: false,
            approved_at: Some(1),
        }
    }

    fn product() -> Product {
        Product {
            id: 7,
            vendor_id: "v1".into(),
            vendor: "Ate Rosa Stall".into(),
            name: "Yellowfin Tuna".into(),
            local_name: "Bariles".into(),
            description: "Fresh morning catch".into(),
            category: "Fish & Seafood".into(),
            unit: "kg".into(),
            price_centavos: 32_000,
            image: "/images/vendor/a.jpg".into(),
            image_url: Some("https://cdn.example/images/a.jpg".into()),
            available: true,
            updated_at: 1,
            weight_grams: 1000,
            photo_count: 2,
            photos_updated_at: Some(1_796_938_920),
        }
    }

    fn photos() -> Vec<ProductPhoto> {
        ["a", "b"]
            .iter()
            .enumerate()
            .map(|(i, id)| ProductPhoto {
                id: (*id).into(),
                url: format!("https://cdn.example/images/{id}.jpg"),
                alt_text: format!("Tuna angle {id}"),
                caption: if i == 1 {
                    "Packed on ice".into()
                } else {
                    String::new()
                },
                is_cover: i == 0,
                position: i as i64,
                captured_at: 1_796_938_920,
            })
            .collect()
    }

    #[test]
    fn card_badges_show_freshness_and_count() {
        let html = photo_badges(&product(), 1_796_938_920 + 7200);
        assert!(html.contains("Photo today · 5:42 AM"));
        assert!(html.contains("2 photos"));
        let mut none = product();
        none.photos_updated_at = None;
        none.photo_count = 1;
        assert!(photo_badges(&none, 0).is_empty());
    }

    #[test]
    fn product_without_vendor_photo_renders_neutral_placeholder() {
        let session = session();
        let mut product = product();
        product.image.clear();
        product.image_url = None;
        product.photo_count = 0;
        product.photos_updated_at = None;
        let html = render_customer_product_page(&ProductPageView {
            session: &session,
            product: &product,
            photos: &[],
            selected: 0,
            basket_count: 0,
            order_count: 0,
            now: 1_796_938_920,
        });

        assert!(html.contains("No photo uploaded"));
        assert!(!html.contains("/assets/images/"));
    }

    #[test]
    fn product_page_renders_gallery_and_hides_internals() {
        let session = session();
        let p = product();
        let ph = photos();
        let html = render_customer_product_page(&ProductPageView {
            session: &session,
            product: &p,
            photos: &ph,
            selected: 1,
            basket_count: 0,
            order_count: 0,
            now: 1_796_938_920 + 7200,
        });
        assert!(html.contains("Ate Rosa Stall"));
        assert!(html.contains("https://cdn.example/images/b.jpg"));
        assert!(html.contains("Packed on ice"));
        assert!(html.contains("/customer/product/7?photo=0#gallery"));
        assert!(html.contains("Photo today · 5:42 AM"));
        assert!(html.contains("1000 g per kg"));
        assert!(!html.contains("object_key"));
        assert!(!html.contains("v1\""));
    }

    #[test]
    fn customer_portal_renders_order_chat_with_zero_js() {
        let session = session();
        let order = Order {
            id: "ord-99887766".into(),
            customer_id: "c1".into(),
            vendor_id: Some("v1".into()),
            courier_id: Some("r1".into()),
            status: "shopping".into(),
            payment_status: "paid".into(),
            payment_method: "gcash".into(),
            gcash_number: Some("09171234567".into()),
            weight_grams: Some(2000),
            address: "Poblacion, Davao City".into(),
            lat: 7.0731,
            lng: 125.6128,
            distance_meters: 1500,
            delivery_fee_centavos: 8500,
            goods_subtotal_centavos: 64000,
            estimated_total_centavos: 72500,
            final_goods_centavos: None,
            authorized_goods_centavos: 64000,
            created_at: 1_700_000_000,
            updated_at: 1_700_000_050,
            delivered_at: None,
        };
        let detail = OrderDetail {
            order: order.clone(),
            items: vec![],
            payments: vec![],
            refunds: vec![],
            adjustments: vec![],
            substitutions: vec![],
            history: vec![],
            settlement: None,
            snapshot: None,
        };
        let msgs = vec![
            ChatMessage {
                id: 1,
                order_id: order.id.clone(),
                sender_id: "v1".into(),
                sender_role: "vendor".into(),
                sender_name: "Ate Rosa".into(),
                content: "Fresh tuna belly packed on ice.".into(),
                created_at: 1_700_000_100,
                nonce: None,
                hash: None,
                signature: None,
            },
            ChatMessage {
                id: 2,
                order_id: order.id.clone(),
                sender_id: "c1".into(),
                sender_role: "customer".into(),
                sender_name: "Maria Santos".into(),
                content: "Thank you Ate Rosa!".into(),
                created_at: 1_700_000_160,
                nonce: None,
                hash: None,
                signature: None,
            },
        ];

        let html = render_customer_portal(&CustomerPortalView {
            session: &session,
            products: &[],
            addresses: &[],
            orders: &[order],
            selected_order: Some(&detail),
            messages: &msgs,
            basket: &[],
            search: "",
            category: "",
            selected_area: "",
            map_pin: None,
            notice: None,
            is_error: false,
        });

        assert!(!html.contains("<script"));
        assert!(html.contains(r#"id="order-chat""#));
        assert!(html.contains(r#"action="/customer/orders/ord-99887766/messages""#));
        assert!(html.contains("Fresh tuna belly packed on ice."));
        assert!(html.contains("suki-chat__msg--self"));
        assert!(html.contains("Chat (2)"));
        if std::env::var_os("SUKI_DUMP_CHAT_HTML").is_some() {
            let _ = std::fs::write("../.taste-skill/customer-chat.html", &html);
        }
    }
}
