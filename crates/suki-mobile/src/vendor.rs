use crate::{
    Api, State,
    api::delay,
    orders::catch_up,
    refresh_catalog,
    staff::{
        format_centavos_input, format_milli_input, parse_peso_to_centavos, parse_unit_to_milli,
    },
};
use dioxus::{html::FileData, prelude::*};
use futures_util::{FutureExt, StreamExt};
use reqwest::Method;
use suki_shared::{
    Acknowledged, Created,
    catalog::{
        CreateProductDto, MAX_PHOTO_BYTES, Product, ProductAvailability, UpdatePriceDto,
        VendorPaymentProfile, photo_freshness,
    },
    pricing::peso,
    reviews::Reputation,
    vendors::{Availability, VendorItem},
};

#[component]
pub fn VendorDashboard(vendor_id: String) -> Element {
    let api = use_context::<Api>();
    let state = use_context::<State>();
    let mut tab = use_signal(|| "orders");
    let mut order_filter = use_signal(|| "active");
    let mut search = use_signal(String::new);
    let mut editing = use_signal(|| None::<Option<Product>>);
    let mut active_chat = use_signal(|| None::<String>);

    let queue_api = api.clone();
    let mut queue = use_resource(move || {
        let api = queue_api.clone();
        async move { api.get::<Vec<VendorItem>>("/vendor/items").await }
    });

    let rep_api = api.clone();
    let rep_id = vendor_id.clone();
    let reputation = use_resource(move || {
        let api = rep_api.clone();
        let id = rep_id.clone();
        async move {
            api.get::<Reputation>(&format!("/reviews/reputation/vendor/{id}"))
                .await
        }
    });

    use_future(move || async move {
        loop {
            delay(15_000).await;
            queue.restart();
        }
    });

    let products: Vec<_> = state
        .catalog
        .read()
        .iter()
        .filter(|p| p.vendor_id == vendor_id)
        .cloned()
        .collect();
    let active_products = products.iter().filter(|p| p.available).count();
    let sold_out = products.len().saturating_sub(active_products);
    let stall_name = products
        .first()
        .map(|p| p.vendor.clone())
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "Vendor stall".to_string());

    let all_items = match &*queue.read() {
        Some(Ok(rows)) => rows.clone(),
        _ => Vec::new(),
    };
    let confirmable_count = all_items
        .iter()
        .filter(|r| can_confirm_status(&r.order_status))
        .count();
    let active_items_count = all_items
        .iter()
        .filter(|r| {
            !matches!(
                r.order_status.as_str(),
                "delivered" | "completed" | "canceled"
            )
        })
        .count();
    let settled_centavos: i64 = all_items
        .iter()
        .filter_map(|r| r.settlement_amount_centavos)
        .sum();
    let settled_count = all_items.iter().filter(|r| r.settlement_recorded).count();

    let term = search().trim().to_lowercase();
    let visible_products: Vec<Product> = products
        .iter()
        .filter(|p| {
            term.is_empty()
                || p.name.to_lowercase().contains(&term)
                || p.category.to_lowercase().contains(&term)
                || p.local_name.to_lowercase().contains(&term)
        })
        .cloned()
        .collect();

    let visible_orders: Vec<VendorItem> = all_items
        .iter()
        .filter(|r| match order_filter() {
            "confirm" => can_confirm_status(&r.order_status),
            "settled" => r.settlement_recorded,
            "all" => true,
            _ => !matches!(
                r.order_status.as_str(),
                "delivered" | "completed" | "canceled"
            ),
        })
        .cloned()
        .collect();

    rsx! {
        section { class: "vendor-m-page",
            div { class: "rider-topbar",
                div {
                    div { class: "rider-eyebrow-row",
                        span { class: "rider-pill-tag", "Verified stall" }
                        span { class: "eyebrow", "Bankerohan Market" }
                    }
                    h1 { "{stall_name}" }
                    p { class: "muted rider-subline", "Manage daily peso prices, stock, and incoming basket weights." }
                }
                button {
                    class: "primary vendor-add-cta",
                    onclick: move |_| editing.set(Some(None)),
                    "+ Add product"
                }
            }

            div { class: "rider-kpis",
                div { class: if confirmable_count > 0 { "rider-kpi rider-kpi--alert" } else { "rider-kpi" },
                    small { "To confirm" }
                    strong { "{confirmable_count}" }
                    span { class: "muted", "{active_items_count} active lines" }
                }
                div { class: "rider-kpi",
                    small { "In stock" }
                    strong { "{active_products}" }
                    span { class: "muted", "{products.len()} total · {sold_out} out" }
                }
                div { class: "rider-kpi",
                    small { "Settled" }
                    strong { "{peso(settled_centavos)}" }
                    span { class: "muted", "{settled_count} payouts" }
                }
                div { class: "rider-kpi",
                    small { "Stall rating" }
                    match &*reputation.read() {
                        Some(Ok(rep)) => rsx! {
                            strong { "{rep.score} ★" }
                            span { class: "muted", "{rep.total_reviews} reviews" }
                        },
                        _ => rsx! {
                            strong { "Active" }
                            span { class: "muted", "Verified seller" }
                        }
                    }
                }
            }

            div { class: "order-tabs rider-filters", role: "tablist", aria_label: "Vendor sections",
                button { role: "tab", aria_selected: tab() == "orders", aria_pressed: tab() == "orders", onclick: move |_| tab.set("orders"), "Orders ({active_items_count})" }
                button { role: "tab", aria_selected: tab() == "inventory", aria_pressed: tab() == "inventory", onclick: move |_| tab.set("inventory"), "Inventory ({products.len()})" }
                button { role: "tab", aria_selected: tab() == "payout", aria_pressed: tab() == "payout", onclick: move |_| tab.set("payout"), "GCash payout" }
            }

            if let Some(id) = active_chat() {
                section { class: "panel vendor-m-chat",
                    div { class: "line",
                        h2 { "Order #{id.chars().take(8).collect::<String>()} chat" }
                        button { class: "rider-refresh-btn", onclick: move |_| active_chat.set(None), "Close" }
                    }
                    VendorChat { key: "{id}", id }
                }
            }

            if let Some(product) = editing() {
                ProductForm { key: "{product.as_ref().map_or(0, |p| p.id)}", product, onclose: move |_| editing.set(None) }
            }

            if tab() == "orders" {
                section { class: "vendor-m-section",
                    div { class: "line",
                        h2 { "Incoming orders" }
                        button { class: "rider-refresh-btn", onclick: move |_| queue.restart(), "Refresh" }
                    }
                    div { class: "order-tabs rider-filters", role: "group", aria_label: "Filter incoming orders",
                        button { aria_pressed: order_filter() == "active", onclick: move |_| order_filter.set("active"), "Active ({active_items_count})" }
                        button { aria_pressed: order_filter() == "confirm", onclick: move |_| order_filter.set("confirm"), "To confirm ({confirmable_count})" }
                        button { aria_pressed: order_filter() == "settled", onclick: move |_| order_filter.set("settled"), "Settled ({settled_count})" }
                        button { aria_pressed: order_filter() == "all", onclick: move |_| order_filter.set("all"), "All ({all_items.len()})" }
                    }
                    match &*queue.read() {
                        Some(Ok(_)) if visible_orders.is_empty() => rsx! {
                            div { class: "empty state-empty",
                                span { class: "empty-icon", "🧺" }
                                h3 { "No orders in this view" }
                                p { "Customer basket items assigned to your stall will appear here automatically." }
                            }
                        },
                        Some(Ok(_)) => rsx! {
                            div { class: "rider-queue",
                                for row in visible_orders {
                                    IncomingRow {
                                        key: "{row.item_id}", row: row.clone(),
                                        onchat: move |id| active_chat.set(Some(id)),
                                        onconfirm: move |_| queue.restart(),
                                    }
                                }
                            }
                        },
                        Some(Err(error)) => rsx! { p { class: "notice", role: "alert", "{error}" } },
                        None => rsx! { p { class: "empty", "Loading orders…" } },
                    }
                }
            } else if tab() == "inventory" {
                section { class: "vendor-m-section",
                    div { class: "search-row rider-search",
                        span { class: "search-icon", aria_hidden: "true", "⌕" }
                        input {
                            aria_label: "Search stall inventory",
                            placeholder: "Search your stall items…",
                            value: "{search}",
                            oninput: move |e| search.set(e.value()),
                        }
                        if !search().is_empty() {
                            button {
                                class: "quiet rider-clear-btn",
                                aria_label: "Clear search",
                                onclick: move |_| search.set(String::new()),
                                "×"
                            }
                        }
                    }
                    if products.is_empty() {
                        div { class: "empty state-empty",
                            span { class: "empty-icon", "🥬" }
                            h3 { "Open your Bankerohan stall" }
                            p { "Add your first product with a clear stall photo and peso price so Davao customers can order." }
                            button { class: "primary", onclick: move |_| editing.set(Some(None)), "Add first product" }
                        }
                    } else if visible_products.is_empty() {
                        div { class: "empty state-empty",
                            h3 { "No items match \"{search}\"" }
                            button { class: "rider-refresh-btn", onclick: move |_| search.set(String::new()), "Clear filter" }
                        }
                    } else {
                        div { class: "product-grid vendor-m-grid",
                            for product in visible_products {
                                InventoryRow { key: "{product.id}", product: product.clone(), onedit: move |p| editing.set(Some(Some(p))) }
                            }
                        }
                    }
                }
            } else {
                PaymentProfile {}
            }
        }
    }
}

#[component]
fn PaymentProfile() -> Element {
    let api = use_context::<Api>();
    let mut number = use_signal(String::new);
    let mut ready = use_signal(|| false);
    let mut message = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let load = api.clone();
    use_future(move || {
        let load = load.clone();
        async move {
            match load
                .get::<VendorPaymentProfile>("/vendor/payment-profile")
                .await
            {
                Ok(value) => {
                    number.set(value.gcash_number.unwrap_or_default());
                    ready.set(true);
                }
                Err(error) => message.set(error.to_string()),
            }
        }
    });
    rsx! {
        section { class: "panel vendor-m-card",
            p { class: "eyebrow", "PAYOUT SETTINGS" }
            h2 { "Direct GCash payout" }
            p { class: "muted", "Customers see this 11-digit number only on GCash orders. Leave blank to accept cash on delivery only." }
            form { onsubmit: move |e| {
                e.prevent_default();
                if busy() || !ready() { return; }
                let api = api.clone();
                let raw = number().trim().to_owned();
                let body = VendorPaymentProfile { gcash_number: (!raw.is_empty()).then_some(raw) };
                busy.set(true);
                spawn(async move {
                    let result = async {
                        api.confirm_sensitive_action().await?;
                        api.send::<Acknowledged, _>(Method::PUT, "/vendor/payment-profile", &body).await
                    }.await;
                    message.set(result.map_or_else(|e| e.to_string(), |_| "GCash payout number saved.".into()));
                    busy.set(false);
                });
            },
                label { "11-digit GCash mobile number"
                    input {
                        r#type: "tel",
                        inputmode: "numeric",
                        maxlength: "11",
                        placeholder: "09171234567",
                        disabled: busy() || !ready(),
                        value: "{number}",
                        oninput: move |e| number.set(e.value()),
                    }
                }
                button { class: "primary", disabled: busy() || !ready(), "Save GCash number" }
                if !message().is_empty() { p { class: "notice", role: "status", "{message}" } }
            }
        }
    }
}

#[component]
fn InventoryRow(product: Product, onedit: EventHandler<Product>) -> Element {
    let api = use_context::<Api>();
    let mut state = use_context::<State>();
    let mut price = use_signal(|| format_centavos_input(product.price_centavos));
    let mut busy = use_signal(|| false);
    let pid = product.id;
    let available = product.available;
    let toggle_api = api.clone();
    let edit = product.clone();
    let photo = api.product_image(&product);
    let freshness = photo_freshness(product.photos_updated_at, crate::now());
    rsx! {
        article { class: "product-card vendor-m-product",
            div { class: "product-photo",
                if let Some(url) = photo {
                    img { src: "{url}", alt: "{product.name}", loading: "lazy" }
                }
                if let Some(label) = freshness {
                    span { class: "photo-chip", "{label}" if product.photo_count > 1 { " · {product.photo_count} photos" } }
                }
            }
            div { class: "product-info",
                div { class: "rider-card-top",
                    small { "{product.category}" }
                    span {
                        class: if available { "badge rider-status rider-status--ok" } else { "badge rider-status rider-status--warn" },
                        if available { "In stock" } else { "Sold out" }
                    }
                }
                h3 { "{product.name}" }
                p { class: "vendor-m-price", strong { "{peso(product.price_centavos)}" } span { class: "muted", " / {product.unit} · {product.weight_grams} g" } }
                form { class: "vendor-m-inline", onsubmit: move |e| {
                    e.prevent_default();
                    if busy() { return; }
                    let Some(price_centavos) = parse_peso_to_centavos(&price()) else {
                        state.notice.set("Enter a valid PHP price such as 320.00.".into());
                        return;
                    };
                    let api = api.clone();
                    let product_name = product.name.clone();
                    busy.set(true);
                    spawn(async move {
                        match api.send::<Acknowledged, _>(Method::PATCH, &format!("/vendor/goods/{pid}/price"), &UpdatePriceDto { price_centavos }).await {
                            Ok(_) => {
                                state.notice.set(format!("Updated {} price.", product_name));
                                refresh_catalog(&api, state).await;
                            }
                            Err(error) => state.notice.set(error.to_string()),
                        }
                        busy.set(false);
                    });
                },
                    label { "Price in PHP (₱)"
                        div { class: "vendor-m-inline-row",
                            input { r#type: "text", inputmode: "decimal", required: true, value: "{price}", oninput: move |e| price.set(e.value()) }
                            button { class: "primary", disabled: busy(), "Save" }
                        }
                    }
                }
                div { class: "rider-actions",
                    button {
                        class: "rider-open-btn",
                        disabled: busy(),
                        onclick: move |_| {
                            if busy() { return; }
                            let api = toggle_api.clone();
                            busy.set(true);
                            spawn(async move {
                                match api.send::<Acknowledged, _>(Method::PATCH, &format!("/vendor/goods/{pid}/availability"), &ProductAvailability { available: !available }).await {
                                    Ok(_) => refresh_catalog(&api, state).await,
                                    Err(error) => state.notice.set(error.to_string()),
                                }
                                busy.set(false);
                            });
                        },
                        if available { "Mark sold out" } else { "Restock" }
                    }
                    button { class: "rider-open-btn", disabled: busy(), onclick: move |_| onedit.call(edit.clone()), "Edit item" }
                }
            }
        }
    }
}

#[component]
fn ProductForm(product: Option<Product>, onclose: EventHandler<()>) -> Element {
    let api = use_context::<Api>();
    let state = use_context::<State>();
    let pid = product.as_ref().map(|p| p.id);
    let mut name = use_signal(|| product.as_ref().map_or(String::new(), |p| p.name.clone()));
    let mut description = use_signal(|| {
        product
            .as_ref()
            .map_or(String::new(), |p| p.description.clone())
    });
    let mut category = use_signal(|| {
        product.as_ref().map_or_else(
            || state.categories.peek().first().cloned().unwrap_or_default(),
            |p| p.category.clone(),
        )
    });
    let mut unit = use_signal(|| product.as_ref().map_or("kg".into(), |p| p.unit.clone()));
    let mut grams = use_signal(|| {
        product
            .as_ref()
            .map_or(1000, |p| p.weight_grams)
            .to_string()
    });
    let mut price = use_signal(|| {
        product
            .as_ref()
            .map_or(String::new(), |p| format_centavos_input(p.price_centavos))
    });
    let mut file = use_signal(|| None::<FileData>);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(String::new);
    rsx! {
        dialog { open: true, class: "panel editor vendor-m-editor",
            div { class: "line",
                h2 { if pid.is_some() { "Edit product" } else { "Add stall product" } }
                button { r#type: "button", class: "quiet", disabled: busy(), onclick: move |_| onclose.call(()), "×" }
            }
            form { onsubmit: move |e| {
                e.prevent_default();
                if busy() { return; }
                let Ok(weight_grams) = grams().trim().parse::<i64>() else {
                    error.set("Enter unit weight in grams (e.g. 1000).".into());
                    return;
                };
                let Some(price_centavos) = parse_peso_to_centavos(&price()) else {
                    error.set("Enter a valid PHP price (e.g. 320.00).".into());
                    return;
                };
                let selected = file();
                if pid.is_none() && selected.is_none() {
                    error.set("Select a JPEG, PNG or WebP stall photo.".into());
                    return;
                }
                let body = CreateProductDto { name: name(), description: description(), category: category(), unit: unit(), weight_grams, price_centavos };
                let api = api.clone();
                busy.set(true);
                error.set(String::new());
                spawn(async move {
                    let photo = if let Some(selected) = selected {
                        match selected.read_bytes().await {
                            Ok(data) if data.len() <= MAX_PHOTO_BYTES => Some(data.to_vec()),
                            _ => { error.set("Cannot read the photo or it is larger than 5 MiB.".into()); busy.set(false); return; }
                        }
                    } else { None };
                    let result = if let Some(id) = pid {
                        api.upload::<Acknowledged>(Method::PUT, &format!("/vendor/goods/{id}"), &body, photo).await.map(|_| ())
                    } else {
                        api.upload::<Created<u64>>(Method::POST, "/vendor/goods", &body, photo).await.map(|_| ())
                    };
                    match result {
                        Ok(()) => { refresh_catalog(&api, state).await; busy.set(false); onclose.call(()); }
                        Err(failure) => { error.set(failure.to_string()); busy.set(false); }
                    }
                });
            },
                label { "Product name" input { required: true, maxlength: "120", placeholder: "Yellowfin Tuna Belly", value: "{name}", oninput: move |e| name.set(e.value()) } }
                label { "Category" select { required: true, value: "{category}", onchange: move |e| category.set(e.value()),
                    for option in state.categories.read().iter() { option { key: "{option}", value: "{option}", "{option}" } }
                } }
                div { class: "field-pair",
                    label { "Price in PHP (₱)" input { r#type: "text", inputmode: "decimal", required: true, placeholder: "320.00", value: "{price}", oninput: move |e| price.set(e.value()) } }
                    label { "Selling unit" input { required: true, maxlength: "30", placeholder: "kg", value: "{unit}", oninput: move |e| unit.set(e.value()) } }
                }
                label { "Net weight per unit (grams)" input { r#type: "number", required: true, min: "1", max: "50000", value: "{grams}", oninput: move |e| grams.set(e.value()) } }
                label { "Stall notes & cut details" textarea { maxlength: "4000", placeholder: "Morning catch, cleaned and packed on ice…", value: "{description}", oninput: move |e| description.set(e.value()) } }
                label { "Product photo (JPEG, PNG or WebP)" input { r#type: "file", accept: "image/jpeg,image/png,image/webp", onchange: move |e| {
                    let selected = e.files().into_iter().next();
                    if selected.as_ref().is_some_and(|f| f.size() > MAX_PHOTO_BYTES as u64) {
                        file.set(None);
                        error.set("Photo exceeds 5 MiB.".into());
                    } else { file.set(selected); error.set(String::new()); }
                } } }
                if let Some(file) = file() { p { class: "muted", "Selected: {file.name()}" } }
                if !error().is_empty() { p { class: "notice", role: "alert", "{error}" } }
                div { class: "rider-actions",
                    button { class: "primary", disabled: busy(), "Save product" }
                    button { r#type: "button", class: "rider-open-btn", disabled: busy(), onclick: move |_| onclose.call(()), "Cancel" }
                }
            }
        }
    }
}

#[component]
fn IncomingRow(
    row: VendorItem,
    onchat: EventHandler<String>,
    onconfirm: EventHandler<()>,
) -> Element {
    let api = use_context::<Api>();
    let mut state = use_context::<State>();
    let max_qty_milli = row.quantity_milli;
    let max_qty_str = format_milli_input(max_qty_milli);
    let init_qty = row.available_quantity_milli.unwrap_or(max_qty_milli);
    let mut quantity = use_signal(|| format_milli_input(init_qty));
    let mut busy = use_signal(|| false);
    let can_confirm = can_confirm_status(&row.order_status);
    let status_cls = if row.settlement_recorded {
        "badge rider-status rider-status--ok"
    } else if can_confirm {
        "badge rider-status rider-status--warn"
    } else {
        "badge rider-status rider-status--accent"
    };
    let short_oid: String = row.order_id.chars().take(8).collect();
    rsx! {
        article { class: "panel rider-card",
            div { class: "rider-card-top",
                span { class: "rider-order-code", "ORDER #{short_oid}" }
                span { class: "{status_cls}", "{row.order_status.replace('_', \" \")}" }
            }
            h3 { class: "rider-card-addr", "{row.name} · {max_qty_str} {row.unit}" }
            div { class: "rider-meta",
                if let (Some(unit_price), Some(line_total)) = (row.unit_price_centavos, row.line_total_centavos) {
                    span { class: "rider-meta-chip",
                        if row.snapshot_verified { "Snapshot {peso(unit_price)}/{row.unit}" } else { "{peso(unit_price)}/{row.unit}" }
                    }
                    span { class: "rider-meta-chip rider-meta-chip--total", "Line {peso(line_total)}" }
                }
                if row.settlement_recorded {
                    span { class: "rider-meta-chip rider-meta-chip--paid",
                        if let Some(amt) = row.settlement_amount_centavos { "Settled {peso(amt)}" } else { "Settled" }
                    }
                }
            }
            if row.settlement_recorded {
                if let Some(rf) = row.settlement_reference.as_deref().filter(|s| !s.is_empty()) {
                    small { class: "muted", "Settlement ref: {rf}" }
                }
            }
            if can_confirm {
                form { class: "vendor-m-confirm", onsubmit: move |e| {
                    e.prevent_default();
                    if busy() { return; }
                    let Some(available_quantity_milli) = parse_unit_to_milli(&quantity()) else {
                        state.notice.set("Enter a valid available quantity (e.g. 1.5).".into());
                        return;
                    };
                    let available_quantity_milli = available_quantity_milli.clamp(0, max_qty_milli);
                    let api = api.clone();
                    let path = format!("/vendor/items/{}", row.item_id);
                    busy.set(true);
                    spawn(async move {
                        match api.send::<Acknowledged, _>(Method::PUT, &path, &Availability { available_quantity_milli }).await {
                            Ok(_) => onconfirm.call(()),
                            Err(error) => state.notice.set(error.to_string()),
                        }
                        busy.set(false);
                    });
                },
                    label { "Available qty ({row.unit}, max {max_qty_str})"
                        input { r#type: "text", inputmode: "decimal", required: true, value: "{quantity}", oninput: move |e| quantity.set(e.value()) }
                    }
                    div { class: "rider-quick-row",
                        button {
                            r#type: "button",
                            class: "rider-chip-btn",
                            onclick: move |_| {
                                let cur = parse_unit_to_milli(&quantity()).unwrap_or(0);
                                quantity.set(format_milli_input((cur - 500).max(0)));
                            },
                            "-0.5"
                        }
                        button {
                            r#type: "button",
                            class: "rider-chip-btn",
                            onclick: move |_| {
                                let cur = parse_unit_to_milli(&quantity()).unwrap_or(0);
                                quantity.set(format_milli_input((cur + 500).min(max_qty_milli)));
                            },
                            "+0.5"
                        }
                        button {
                            r#type: "button",
                            class: "rider-chip-btn",
                            onclick: {
                                let full = max_qty_str.clone();
                                move |_| quantity.set(full.clone())
                            },
                            "Full ({max_qty_str})"
                        }
                    }
                    div { class: "rider-actions",
                        button { class: "primary", disabled: busy(), "Confirm stock" }
                        if row.chat_enabled {
                            button { r#type: "button", class: "rider-open-btn", onclick: move |_| onchat.call(row.order_id.clone()), "Order chat" }
                        }
                    }
                }
            } else if row.chat_enabled {
                div { class: "rider-actions",
                    button { r#type: "button", class: "rider-open-btn", onclick: move |_| onchat.call(row.order_id.clone()), "Order chat" }
                }
            }
        }
    }
}

#[component]
fn VendorChat(id: String) -> Element {
    let api = use_context::<Api>();
    let messages = use_signal(Vec::new);
    let error = use_signal(String::new);
    let path = format!("/orders/{id}");
    let chat_path = path.clone();
    use_future(move || {
        let (api, id, path) = (api.clone(), id.clone(), chat_path.clone());
        async move {
            let mut cursor = 0;
            loop {
                let mut events = api.events(&id);
                catch_up(&api, &path, &mut cursor, messages, error).await;
                loop {
                    let next = events.next().fuse();
                    let timeout = delay(10_000).fuse();
                    futures_util::pin_mut!(next, timeout);
                    let event = futures_util::select! { event = next => event, () = timeout => Some(crate::api::Live::Connected) };
                    if event.is_none() {
                        break;
                    }
                    catch_up(&api, &path, &mut cursor, messages, error).await;
                }
                delay(2_000).await;
            }
        }
    });
    rsx! {
        if !error().is_empty() { p { class: "notice", role: "alert", "{error}" } }
        crate::orders::Chat { path, messages }
    }
}

fn can_confirm_status(status: &str) -> bool {
    matches!(
        status,
        "confirmed" | "paid" | "shopping" | "price_adjustment"
    )
}
