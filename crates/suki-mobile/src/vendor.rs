use crate::{
    Api, State,
    api::delay,
    orders::{Chat, run_order_chat_stream},
    refresh_catalog,
    resilience::{BusyLease, RetryPanel, user_error_hint},
    staff::{
        format_centavos_input, format_milli_input, parse_peso_to_centavos, parse_unit_to_milli,
    },
};
use dioxus::{html::HasFileData, prelude::*};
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

#[derive(Clone, Copy, PartialEq)]
enum VendorTab {
    All,
    Orders,
    Inventory,
    Payouts,
}

#[derive(Clone, Copy, PartialEq)]
enum StockFilter {
    All,
    Available,
    SoldOut,
}

#[derive(Clone, Copy, PartialEq)]
enum OrderFilter {
    All,
    NeedsAction,
    Confirmed,
}

#[component]
pub fn VendorDashboard(vendor_id: String) -> Element {
    let api = use_context::<Api>();
    let state = use_context::<State>();
    let mut tab = use_signal(|| VendorTab::All);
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
            api.get::<Reputation>(&format!("/reputation/vendor/{id}"))
                .await
        }
    });

    use_future(move || async move {
        loop {
            delay(30_000).await;
            queue.restart();
        }
    });
    let mut last_vendor_sync = use_signal(|| ((state.vendor_epoch)(), (state.orders_epoch)()));
    use_effect(move || {
        let current = ((state.vendor_epoch)(), (state.orders_epoch)());
        if current != *last_vendor_sync.peek() {
            last_vendor_sync.set(current);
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
    let stall_name = products
        .first()
        .map(|p| p.vendor.clone())
        .filter(|v| !v.trim().is_empty())
        .or_else(|| state.account.read().as_ref().map(|a| a.name.clone()))
        .unwrap_or_else(|| "Your stall".into());

    let available_count = products.iter().filter(|p| p.available).count();
    let sold_out_count = products.len().saturating_sub(available_count);
    let (order_count, action_count, settled_centavos, settled_count) = match &*queue.read() {
        Some(Ok(rows)) => (
            rows.len(),
            rows.iter().filter(|r| needs_vendor_action(r)).count(),
            rows.iter()
                .filter_map(|r| r.settlement_amount_centavos)
                .sum::<i64>(),
            rows.iter().filter(|r| r.settlement_recorded).count(),
        ),
        _ => (0, 0, 0, 0),
    };
    let in_stock_hint = if sold_out_count == 0 {
        format!("{} listed · all available", products.len())
    } else {
        format!("{} listed · {sold_out_count} sold out", products.len())
    };
    let action_hint = if action_count == 0 {
        format!("{order_count} total lines")
    } else {
        "Confirm stock availability".to_string()
    };
    let rating_val = match &*reputation.read() {
        Some(Ok(rep)) => format!("{} ★", rep.score),
        _ => "Active".to_string(),
    };
    let rating_hint = match &*reputation.read() {
        Some(Ok(rep)) => format!("{} reviews", rep.total_reviews),
        _ => format!("{settled_count} payouts · {}", peso(settled_centavos)),
    };
    let orders_label = if action_count > 0 {
        format!("Orders ({action_count} pending)")
    } else {
        format!("Orders ({order_count})")
    };
    let active_tab = tab();

    rsx! {
        section { class: "orders-page",
            div { class: "page-title", style: "align-items: center; flex-wrap: wrap; gap: .75rem;",
                div {
                    div { class: "rider-eyebrow-row",
                        span { class: "pill-tag ok", "Verified stall" }
                        p { class: "eyebrow", style: "margin: 0;", "STALL OPERATIONS · BANKEROHAN" }
                    }
                    h1 { "{stall_name}" }
                    p { class: "page-description", style: "margin: .3rem 0 0;",
                        "Manage your daily market catalog, stock status, and incoming order confirmations."
                    }
                }
                button {
                    class: "primary",
                    style: "border-radius: 2rem; padding-inline: 1.15rem;",
                    onclick: move |_| editing.set(Some(None)),
                    "+ Add product"
                }
            }

            div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(9.5rem, 1fr)); gap: .75rem; margin: 1.1rem 0 1rem;",
                {stat_card("In stock", available_count.to_string(), &in_stock_hint, "#1f6e52")}
                {stat_card("Needs action", action_count.to_string(), &action_hint, if action_count > 0 { "#b85c4f" } else { "#6e384b" })}
                {stat_card("Settled", peso(settled_centavos), &format!("{settled_count} payouts"), "#6e384b")}
                {stat_card("Stall rating", rating_val, &rating_hint, "#6e384b")}
            }

            div { class: "order-tabs", role: "tablist", aria_label: "Vendor sections",
                button {
                    aria_pressed: active_tab == VendorTab::All,
                    onclick: move |_| tab.set(VendorTab::All),
                    "Overview"
                }
                button {
                    aria_pressed: active_tab == VendorTab::Orders,
                    onclick: move |_| tab.set(VendorTab::Orders),
                    "{orders_label}"
                }
                button {
                    aria_pressed: active_tab == VendorTab::Inventory,
                    onclick: move |_| tab.set(VendorTab::Inventory),
                    "Inventory ({products.len()})"
                }
                button {
                    aria_pressed: active_tab == VendorTab::Payouts,
                    onclick: move |_| tab.set(VendorTab::Payouts),
                    "GCash & payouts"
                }
            }

            if active_tab == VendorTab::All || active_tab == VendorTab::Orders {
                OrdersSection {
                    queue,
                    onchat: move |id| active_chat.set(Some(id)),
                    onrefresh: move |_| queue.restart(),
                }
            }

            if let Some(id) = active_chat() {
                section { class: "panel", style: "border-left: 4px solid #6e384b;",
                    div { class: "line", style: "margin-bottom: .75rem;",
                        div {
                            p { class: "eyebrow", "LIVE ORDER CHAT" }
                            h2 { style: "margin: 0;", "Order #{short_id(&id)}" }
                        }
                        button { class: "quiet", onclick: move |_| active_chat.set(None), "Close ×" }
                    }
                    VendorChat { key: "{id}", id }
                }
            }

            if active_tab == VendorTab::All || active_tab == VendorTab::Inventory {
                InventorySection {
                    products,
                    onadd: move |_| editing.set(Some(None)),
                    onedit: move |p| editing.set(Some(Some(p))),
                }
            }

            if active_tab == VendorTab::All || active_tab == VendorTab::Payouts {
                PaymentProfile {}
            }
        }

        if let Some(product) = editing() {
            ProductForm {
                key: "{product.as_ref().map_or(0, |p| p.id)}",
                product,
                onclose: move |_| editing.set(None),
            }
        }
    }
}

fn stat_card(label: &str, value: String, hint: &str, accent: &str) -> Element {
    rsx! {
        div { class: "panel", style: "margin: 0; padding: .9rem 1rem;",
            p { class: "eyebrow", style: "margin-bottom: .3rem;", "{label}" }
            div {
                class: "tnum",
                style: "font-family: Georgia, serif; font-size: 1.55rem; font-weight: 600; line-height: 1.1; color: {accent};",
                "{value}"
            }
            small { style: "display: block; margin-top: .25rem;", "{hint}" }
        }
    }
}

#[component]
fn OrdersSection(
    queue: Resource<Result<Vec<VendorItem>, crate::api::Failure>>,
    onchat: EventHandler<String>,
    onrefresh: EventHandler<()>,
) -> Element {
    let mut filter = use_signal(|| OrderFilter::All);
    let selected_filter = filter();
    let loading = queue.read().is_none();
    rsx! {
        section { class: "panel",
            div { class: "line", style: "margin-bottom: .65rem;",
                div {
                    p { class: "eyebrow", "FULFILLMENT QUEUE" }
                    h2 { "Incoming orders" }
                }
                button { class: "quiet refresh-link", disabled: loading, onclick: move |_| onrefresh.call(()), if loading { "Refreshing…" } else { "Refresh ↻" } }
            }
            match &*queue.read() {
                Some(Ok(rows)) => {
                    let needs = rows.iter().filter(|r| needs_vendor_action(r)).count();
                    let confirmed = rows.iter().filter(|r| r.available_quantity_milli.is_some()).count();
                    let visible: Vec<_> = rows.iter().filter(|r| match selected_filter {
                        OrderFilter::All => true,
                        OrderFilter::NeedsAction => needs_vendor_action(r),
                        OrderFilter::Confirmed => r.available_quantity_milli.is_some(),
                    }).cloned().collect();
                    rsx! {
                        if !rows.is_empty() {
                            div { class: "order-tabs", style: "padding: .25rem 0 .85rem;",
                                button { aria_pressed: selected_filter == OrderFilter::All, onclick: move |_| filter.set(OrderFilter::All), "All ({rows.len()})" }
                                button { aria_pressed: selected_filter == OrderFilter::NeedsAction, onclick: move |_| filter.set(OrderFilter::NeedsAction), "Needs confirmation ({needs})" }
                                button { aria_pressed: selected_filter == OrderFilter::Confirmed, onclick: move |_| filter.set(OrderFilter::Confirmed), "Confirmed ({confirmed})" }
                            }
                        }
                        if visible.is_empty() {
                            div { class: "empty state-empty", style: "margin-top: .4rem; border: 0; box-shadow: none; padding: 1.8rem 1rem;",
                                span { class: "empty-icon", "▤" }
                                h3 { if rows.is_empty() { "No incoming orders yet" } else { "No orders in this filter" } }
                                p { if rows.is_empty() { "New customer orders for your stall will appear here automatically." } else { "Switch filter tabs above to view other order items." } }
                            }
                        } else {
                            div { class: "order-cards",
                                for row in visible {
                                    IncomingRow {
                                        key: "{row.item_id}",
                                        row,
                                        onchat: move |id| onchat.call(id),
                                        onconfirm: move |_| onrefresh.call(()),
                                    }
                                }
                            }
                        }
                    }
                }
                Some(Err(error)) => rsx! {
                    RetryPanel {
                        message: user_error_hint(error).to_owned(),
                        onretry: move |_| onrefresh.call(()),
                    }
                },
                None => rsx! { p { class: "muted", role: "status", "Loading incoming orders…" } },
            }
        }
    }
}

#[component]
fn InventorySection(
    products: Vec<Product>,
    onadd: EventHandler<()>,
    onedit: EventHandler<Product>,
) -> Element {
    let mut search = use_signal(String::new);
    let mut stock = use_signal(|| StockFilter::All);
    let mut category = use_signal(|| None::<String>);

    let term = search().trim().to_lowercase();
    let stock_filter = stock();
    let cat_filter = category();
    let mut categories: Vec<String> = products.iter().map(|p| p.category.clone()).collect();
    categories.sort();
    categories.dedup();

    let filtered: Vec<_> = products
        .iter()
        .filter(|p| {
            let matches_stock = match stock_filter {
                StockFilter::All => true,
                StockFilter::Available => p.available,
                StockFilter::SoldOut => !p.available,
            };
            let matches_cat = cat_filter.as_ref().is_none_or(|c| &p.category == c);
            let matches_search = term.is_empty()
                || p.name.to_lowercase().contains(&term)
                || p.local_name.to_lowercase().contains(&term)
                || p.category.to_lowercase().contains(&term);
            matches_stock && matches_cat && matches_search
        })
        .cloned()
        .collect();

    rsx! {
        section { class: "panel",
            div { class: "line", style: "margin-bottom: .75rem; flex-wrap: wrap;",
                div {
                    p { class: "eyebrow", "STALL CATALOG" }
                    h2 { "Your inventory" }
                }
                button { class: "primary", onclick: move |_| onadd.call(()), "+ Add product" }
            }

            if !products.is_empty() {
                div { class: "search-row", style: "margin-bottom: .65rem;",
                    span { class: "search-icon", aria_hidden: "true", "⌕" }
                    input {
                        r#type: "search",
                        aria_label: "Search your products",
                        placeholder: "Filter inventory by name or category",
                        value: "{search}",
                        oninput: move |e| search.set(e.value()),
                    }
                }
                div { class: "order-tabs", style: "padding: .15rem 0 .75rem;",
                    button { aria_pressed: stock_filter == StockFilter::All, onclick: move |_| stock.set(StockFilter::All), "All ({products.len()})" }
                    button { aria_pressed: stock_filter == StockFilter::Available, onclick: move |_| stock.set(StockFilter::Available), "In stock" }
                    button { aria_pressed: stock_filter == StockFilter::SoldOut, onclick: move |_| stock.set(StockFilter::SoldOut), "Sold out" }
                    for cat in categories {
                        {
                            let is_selected = cat_filter.as_deref() == Some(cat.as_str());
                            let cat_value = cat.clone();
                            rsx! {
                                button {
                                    key: "{cat}",
                                    aria_pressed: is_selected,
                                    onclick: move |_| {
                                        if category.read().as_deref() == Some(cat_value.as_str()) {
                                            category.set(None);
                                        } else {
                                            category.set(Some(cat_value.clone()));
                                        }
                                    },
                                    "{cat}"
                                }
                            }
                        }
                    }
                }
            }

            if products.is_empty() {
                div { class: "empty state-empty", style: "border: 0; box-shadow: none; padding: 2rem 1rem;",
                    span { class: "empty-icon", "🧺" }
                    h3 { "Your stall is ready to open" }
                    p { "Add your first fresh product with a photo, unit weight, and peso price so customers can order from you." }
                    button { class: "primary", onclick: move |_| onadd.call(()), "Add first product" }
                }
            } else if filtered.is_empty() {
                div { class: "empty state-empty", style: "border: 0; box-shadow: none; padding: 1.6rem 1rem;",
                    span { class: "empty-icon", "⌕" }
                    h3 { "No matching products" }
                    p { "Try clearing your search term or switching stock filters." }
                }
            } else {
                div { class: "product-grid", style: "grid-template-columns: repeat(auto-fill, minmax(min(100%, 16rem), 1fr));",
                    for product in filtered {
                        InventoryRow {
                            key: "{product.id}",
                            product: product.clone(),
                            onedit: move |p| onedit.call(p),
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn PaymentProfile() -> Element {
    let api = use_context::<Api>();
    let mut number = use_signal(String::new);
    let mut ready = use_signal(|| false);
    let busy = use_signal(|| false);
    let mut message = use_signal(String::new);
    let mut load_error = use_signal(String::new);
    let mut is_error = use_signal(|| false);
    let load = api.clone();
    let mut profile_res = use_resource(move || {
        let api = load.clone();
        async move {
            api.get::<VendorPaymentProfile>("/vendor/payment-profile")
                .await
        }
    });
    use_effect(move || match &*profile_res.read() {
        Some(Ok(profile)) => {
            number.set(profile.gcash_number.clone().unwrap_or_default());
            ready.set(true);
            load_error.set(String::new());
        }
        Some(Err(error)) => {
            ready.set(false);
            load_error.set(user_error_hint(error).to_owned());
        }
        None => {}
    });
    let has_gcash = !number().trim().is_empty();
    rsx! {
        section { class: "panel",
            div { class: "line", style: "margin-bottom: .5rem; flex-wrap: wrap;",
                div {
                    p { class: "eyebrow", "PAYMENTS & SETTLEMENT" }
                    h2 { "Direct GCash payouts" }
                }
                span {
                    class: if !ready() { "pill-tag" } else if has_gcash { "pill-tag ok" } else { "pill-tag warn" },
                    if !load_error().is_empty() { "Load failed" } else if !ready() { "Loading…" } else if has_gcash { "GCash active" } else { "COD only" }
                }
            }
            p { class: "muted", style: "font-size: .88rem;",
                "Customers see this 11-digit number only on orders placed with GCash. Leave it blank to accept Cash on Delivery only."
            }
            if !load_error().is_empty() {
                RetryPanel {
                    message: load_error(),
                    onretry: move |_| {
                        load_error.set(String::new());
                        profile_res.restart();
                    },
                }
            }
            form { onsubmit: move |e| {
                e.prevent_default();
                if !ready() { return; }
                let Some(lease) = BusyLease::try_enter(busy) else { return; };
                let api = api.clone();
                let raw = number().trim().to_owned();
                let body = VendorPaymentProfile { gcash_number: (!raw.is_empty()).then_some(raw) };
                is_error.set(false);
                message.set(String::new());
                spawn(async move {
                    let _lease = lease;
                    let result = async {
                        api.confirm_sensitive_action().await?;
                        api.send::<Acknowledged, _>(Method::PUT, "/vendor/payment-profile", &body).await
                    }.await;
                    match result {
                        Ok(_) => {
                            is_error.set(false);
                            message.set("GCash payout profile saved.".into());
                        }
                        Err(err) => {
                            is_error.set(true);
                            message.set(user_error_hint(&err).to_owned());
                        }
                    }
                });
            },
                div { class: "field-pair", style: "align-items: end; flex-wrap: wrap;",
                    label { style: "min-width: 14rem;",
                        "11-digit GCash mobile number"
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
                    button { class: "primary", style: "flex: 0 0 auto;", disabled: busy() || !ready(),
                        if busy() { "Saving…" } else { "Save payment profile" }
                    }
                }
                if !message().is_empty() {
                    p {
                        role: if is_error() { "alert" } else { "status" },
                        style: if is_error() { "margin: .2rem 0 0; font-size: .85rem;" } else { "margin: .2rem 0 0; font-size: .85rem; color: #1f6e52;" },
                        "{message}"
                    }
                }
            }
        }
    }
}

#[component]
fn InventoryRow(product: Product, onedit: EventHandler<Product>) -> Element {
    let api = use_context::<Api>();
    let mut state = use_context::<State>();
    let mut price = use_signal(|| format_centavos_input(product.price_centavos));
    let busy = use_signal(|| false);
    let mut row_error = use_signal(String::new);
    let pid = product.id;
    let available = product.available;
    let toggle_api = api.clone();
    let edit = product.clone();
    let photo = api.product_image(&product);
    let freshness = photo_freshness(product.photos_updated_at, crate::now());
    let preview_peso = parse_peso_to_centavos(&price()).map(peso);

    rsx! {
        article { class: "product-card", style: if !available { "opacity: .88;" } else { "" },
            div { class: "product-photo",
                if let Some(url) = photo {
                    img { src: "{url}", alt: "{product.name}", loading: "lazy" }
                } else {
                    div { class: "product-photo-placeholder", role: "img", aria_label: "No photo uploaded", "🧺" }
                }
                span {
                    style: if available {
                        "position: absolute; top: .55rem; left: .55rem; padding: .22rem .6rem; border-radius: 2rem; font-size: .7rem; font-weight: 700; background: #e5f2ec; color: #1f6e52;"
                    } else {
                        "position: absolute; top: .55rem; left: .55rem; padding: .22rem .6rem; border-radius: 2rem; font-size: .7rem; font-weight: 700; background: #fdf0ed; color: #9c2820;"
                    },
                    if available { "In stock" } else { "Sold out" }
                }
                if let Some(label) = freshness {
                    span { class: "photo-chip", "{label}" if product.photo_count > 1 { " · {product.photo_count} photos" } }
                }
            }
            div { class: "product-info",
                small { "{product.category} · {product.weight_grams} g" }
                h3 { "{product.name}" }
                if !product.local_name.is_empty() {
                    p { class: "muted", style: "margin-bottom: .35rem;", "{product.local_name}" }
                }
                p { class: "tnum", style: "font-size: 1rem; font-weight: 700; color: #6e384b; margin-bottom: .65rem;",
                    "{peso(product.price_centavos)}"
                    span { class: "muted", style: "font-weight: 500; font-size: .82rem;", " / {product.unit}" }
                }

                form {
                    style: "margin-bottom: .6rem; padding-top: .55rem; border-top: 1px solid #f1e9e3;",
                    onsubmit: move |e| {
                        e.prevent_default();
                        let Some(price_centavos) = parse_peso_to_centavos(&price()) else {
                            row_error.set("Enter a valid PHP price such as 120.00.".into());
                            return;
                        };
                        let Some(lease) = BusyLease::try_enter(busy) else { return; };
                        let api = api.clone();
                        let product_name = product.name.clone();
                        row_error.set(String::new());
                        spawn(async move {
                            let _lease = lease;
                            match api.send::<Acknowledged, _>(Method::PATCH, &format!("/vendor/goods/{pid}/price"), &UpdatePriceDto { price_centavos }).await {
                                Ok(_) => {
                                    state.notice.set(format!("Updated {product_name} price."));
                                    refresh_catalog(&api, state).await;
                                }
                                Err(error) => row_error.set(user_error_hint(&error).to_owned()),
                            }
                        });
                    },
                    label { style: "font-size: .78rem;",
                        if let Some(p) = preview_peso {
                            "Quick price in PHP ({p})"
                        } else {
                            "Quick price in PHP (₱)"
                        }
                        div { style: "display: flex; gap: .4rem; align-items: center;",
                            input {
                                r#type: "text",
                                inputmode: "decimal",
                                required: true,
                                disabled: busy(),
                                style: "min-height: 38px;",
                                value: "{price}",
                                oninput: move |e| price.set(e.value()),
                            }
                            button {
                                style: "min-height: 38px; padding: .35rem .7rem; flex: 0 0 auto;",
                                disabled: busy(),
                                if busy() { "…" } else { "Save" }
                            }
                        }
                    }
                }

                if !row_error().is_empty() {
                    p { role: "alert", style: "font-size: .82rem; margin: 0 0 .5rem;", "{row_error}" }
                }

                div { class: "line", style: "gap: .45rem; margin-top: auto; border: 0; padding: 0;",
                    button {
                        style: "flex: 1; font-size: .82rem;",
                        disabled: busy(),
                        onclick: move |_| {
                            let Some(lease) = BusyLease::try_enter(busy) else { return; };
                            let api = toggle_api.clone();
                            row_error.set(String::new());
                            spawn(async move {
                                let _lease = lease;
                                match api.send::<Acknowledged, _>(Method::PATCH, &format!("/vendor/goods/{pid}/availability"), &ProductAvailability { available: !available }).await {
                                    Ok(_) => refresh_catalog(&api, state).await,
                                    Err(error) => row_error.set(user_error_hint(&error).to_owned()),
                                }
                            });
                        },
                        if available { "Mark sold out" } else { "Restock" }
                    }
                    button {
                        class: "primary",
                        style: "font-size: .82rem;",
                        disabled: busy(),
                        onclick: move |_| onedit.call(edit.clone()),
                        "Edit"
                    }
                }
            }
        }
    }
}

#[derive(Clone)]
struct PhotoSelection {
    name: String,
    size_bytes: usize,
    bytes: Vec<u8>,
    data_url: String,
}

#[component]
fn ProductForm(product: Option<Product>, onclose: EventHandler<()>) -> Element {
    let api = use_context::<Api>();
    let mut state = use_context::<State>();
    let pid = product.as_ref().map(|p| p.id);
    let existing_photo = product.as_ref().and_then(|p| api.product_image(p));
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
    use_effect(move || {
        if category.peek().is_empty()
            && let Some(first) = state.categories.read().first().cloned()
        {
            category.set(first);
        }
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
    let mut photo_selection = use_signal(|| None::<PhotoSelection>);
    let reading_photo = use_signal(|| false);
    let busy = use_signal(|| false);
    let mut error = use_signal(String::new);
    let preview_peso = parse_peso_to_centavos(&price()).map(peso);
    let selected = photo_selection();

    rsx! {
        div {
            class: "modal-backdrop",
            ondragover: move |e| e.prevent_default(),
            ondrop: move |e| e.prevent_default(),
            dialog { open: true, class: "panel editor",
                div { class: "line", style: "margin-bottom: 1rem; padding-bottom: .7rem; border-bottom: 1px solid #f1e9e3;",
                    div {
                        p { class: "eyebrow", if pid.is_some() { "UPDATE LISTING" } else { "NEW LISTING" } }
                        h2 { style: "margin: 0;", if pid.is_some() { "Edit product" } else { "Add product" } }
                    }
                    button {
                        r#type: "button",
                        class: "quiet",
                        aria_label: "Close editor",
                        disabled: busy(),
                        onclick: move |_| onclose.call(()),
                        "×"
                    }
                }
                form { onsubmit: move |e| {
                    e.prevent_default();
                    if reading_photo() { return; }
                    let Ok(weight_grams) = grams().trim().parse::<i64>() else {
                        error.set("Enter unit weight in grams as a whole number (e.g. 1000).".into());
                        return;
                    };
                    let Some(price_centavos) = parse_peso_to_centavos(&price()) else {
                        error.set("Enter a valid PHP price (e.g. 120.00).".into());
                        return;
                    };
                    let chosen_photo = photo_selection().map(|p| p.bytes);
                    if pid.is_none() && chosen_photo.is_none() {
                        error.set("Select a JPEG, PNG or WebP photo.".into());
                        return;
                    }
                    let Some(lease) = BusyLease::try_enter(busy) else { return; };
                    let chosen_category = {
                        let current = category();
                        if current.is_empty() {
                            state.categories.peek().first().cloned().unwrap_or_default()
                        } else {
                            current
                        }
                    };
                    let body = CreateProductDto { name: name(), description: description(), category: chosen_category, unit: unit(), weight_grams, price_centavos };
                    let api = api.clone();
                    error.set(String::new());
                    spawn(async move {
                        let _lease = lease;
                        let result = if let Some(id) = pid {
                            api.upload::<Acknowledged>(Method::PUT, &format!("/vendor/goods/{id}"), &body, chosen_photo).await.map(|_| ())
                        } else {
                            api.upload::<Created<u64>>(Method::POST, "/vendor/goods", &body, chosen_photo).await.map(|_| ())
                        };
                        match result {
                            Ok(()) => {
                                refresh_catalog(&api, state).await;
                                state.notice.set(
                                    if pid.is_some() {
                                        "Product updated on the market."
                                    } else {
                                        "Product posted and now live on the market!"
                                    }
                                    .into(),
                                );
                                onclose.call(());
                            }
                            Err(failure) => error.set(user_error_hint(&failure).to_owned()),
                        }
                    });
                },
                    div { class: "editor-grid",
                        div { style: "display: grid; gap: .65rem;",
                            div {
                                class: "photo-preview",
                                ondragover: move |e| e.prevent_default(),
                                ondrop: move |e| {
                                    e.prevent_default();
                                    if busy() { return; }
                                    if let Some(file) = e.files().into_iter().next() {
                                        load_photo_selection(file, photo_selection, reading_photo, error);
                                    }
                                },
                                if let Some(ref preview) = selected {
                                    img { src: "{preview.data_url}", alt: "Selected product preview" }
                                    span { class: "photo-badge", "Preview ready" }
                                } else if let Some(ref current_url) = existing_photo {
                                    img { src: "{current_url}", alt: "Current product photo" }
                                    span { class: "photo-badge", "Current photo" }
                                } else {
                                    div { style: "text-align: center; padding: 1.25rem; color: #74656a;",
                                        div { style: "font-size: 2rem; margin-bottom: .35rem;", "📷" }
                                        strong { style: "display: block; color: #261b1f; font-size: .88rem;", "Photo preview" }
                                        small { "Drop an image here or browse below to preview it immediately." }
                                    }
                                }
                            }
                            label { class: "file-trigger",
                                span {
                                    if pid.is_some() {
                                        "↑ Replace product photo (JPEG, PNG, WebP · optional)"
                                    } else {
                                        "↑ Choose product photo (JPEG, PNG, WebP · max 5 MiB)"
                                    }
                                }
                                input {
                                    class: "sr-file-input",
                                    r#type: "file",
                                    accept: "image/jpeg,image/png,image/webp",
                                    disabled: busy(),
                                    onchange: move |e| {
                                        if let Some(file) = e.files().into_iter().next() {
                                            load_photo_selection(file, photo_selection, reading_photo, error);
                                        }
                                    },
                                }
                            }
                            if reading_photo() {
                                small { class: "muted", "Generating live preview…" }
                            } else if let Some(ref preview) = selected {
                                div { class: "line", style: "border: 0; padding: 0;",
                                    small { class: "muted", "{preview.name} · {format_bytes(preview.size_bytes)}" }
                                    button {
                                        r#type: "button",
                                        class: "quiet",
                                        style: "min-height: 30px; padding: .2rem .5rem; font-size: .78rem;",
                                        disabled: busy(),
                                        onclick: move |_| photo_selection.set(None),
                                        "Clear"
                                    }
                                }
                            }
                            if let Some(ref p) = preview_peso {
                                div { style: "padding: .6rem .75rem; border-radius: .75rem; background: #faf7f2; border: 1px solid #f1e9e3;",
                                    p { class: "eyebrow", style: "margin-bottom: .15rem;", "LIVE STOREFRONT PRICE" }
                                    strong { class: "tnum", style: "color: #6e384b; font-size: 1.05rem;", "{p}" }
                                    span { class: "muted", style: "font-size: .84rem;", " / {unit}" }
                                }
                            }
                        }
                        div { style: "display: grid; gap: .65rem;",
                            label { "Product name"
                                input { required: true, disabled: busy(), maxlength: "120", placeholder: "e.g., Fresh Davao Mangoes", value: "{name}", oninput: move |e| name.set(e.value()) }
                            }
                            label { "Description & cut notes"
                                textarea { disabled: busy(), maxlength: "4000", placeholder: "Quality notes, ripeness, or harvest details", value: "{description}", oninput: move |e| description.set(e.value()) }
                            }
                            label { "Category"
                                select { required: true, disabled: busy(), value: "{category}", onchange: move |e| category.set(e.value()),
                                    for option in state.categories.read().iter() { option { key: "{option}", value: "{option}", "{option}" } }
                                }
                            }
                            div { class: "field-pair",
                                label { "Selling unit"
                                    input { required: true, disabled: busy(), maxlength: "30", placeholder: "kg, bundle, tray", value: "{unit}", oninput: move |e| unit.set(e.value()) }
                                }
                                label { "Weight per unit (grams)"
                                    input { r#type: "number", required: true, disabled: busy(), min: "1", max: "50000", value: "{grams}", oninput: move |e| grams.set(e.value()) }
                                }
                            }
                            label {
                                if let Some(ref p) = preview_peso {
                                    "Price in PHP ({p})"
                                } else {
                                    "Price in PHP (e.g. 120.00)"
                                }
                                input { r#type: "text", inputmode: "decimal", required: true, disabled: busy(), placeholder: "120.00", value: "{price}", oninput: move |e| price.set(e.value()) }
                            }
                        }
                    }
                    if !error().is_empty() { p { role: "alert", "{error}" } }
                    div { class: "actions", style: "margin-top: .85rem; padding-top: .75rem; border-top: 1px solid #f1e9e3; justify-content: flex-end;",
                        button { r#type: "button", disabled: busy(), onclick: move |_| onclose.call(()), "Cancel" }
                        button { class: "primary", disabled: busy() || reading_photo(), if busy() { "Saving & optimizing…" } else { "Save product" } }
                    }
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
    let busy = use_signal(|| false);
    let mut row_error = use_signal(String::new);
    let can_confirm = can_confirm_status(&row.order_status);
    let needs_action = needs_vendor_action(&row);
    let (badge_bg, badge_fg, badge_text) = status_style(&row.order_status, needs_action);

    rsx! {
        article {
            class: "panel",
            style: if needs_action {
                "margin: 0; padding: .95rem; border-color: #d96b52; background: #fffdfb;"
            } else {
                "margin: 0; padding: .95rem;"
            },
            div { style: "display: flex; align-items: flex-start; gap: .8rem;",
                span { class: "order-mark", aria_hidden: "true",
                    if needs_action { "⏳" } else { "✓" }
                }
                div { style: "flex: 1; min-width: 0;",
                    div { class: "line", style: "border: 0; padding: 0; align-items: flex-start; flex-wrap: wrap;",
                        div {
                            strong { style: "font-size: 1rem; color: #261b1f;", "{row.name}" }
                            small { style: "display: block; margin-top: .15rem;",
                                "Order #{short_id(&row.order_id)} · Requested {max_qty_str} {row.unit}"
                            }
                        }
                        span {
                            style: "padding: .25rem .65rem; border-radius: 2rem; font-size: .72rem; font-weight: 700; text-transform: capitalize; background: {badge_bg}; color: {badge_fg};",
                            "{badge_text}"
                        }
                    }

                    if let (Some(unit_price), Some(line_total)) = (row.unit_price_centavos, row.line_total_centavos) {
                        div { style: "margin-top: .55rem; padding: .5rem .65rem; border-radius: .65rem; background: #faf7f2; display: flex; justify-content: space-between; flex-wrap: wrap; gap: .4rem; font-size: .84rem;",
                            span { class: "muted",
                                if row.snapshot_verified { "Checkout locked · " } else { "Order estimate · " }
                                "{peso(unit_price)} / {row.unit}"
                            }
                            strong { class: "tnum", style: "color: #6e384b;", "{peso(line_total)}" }
                        }
                    }

                    if let Some(confirmed) = row.available_quantity_milli.map(format_milli_input) {
                        p { style: "margin: .45rem 0 0; font-size: .82rem; color: #1f6e52;",
                            "Confirmed available: {confirmed} {row.unit}"
                        }
                    }

                    if row.settlement_recorded {
                        p { style: "margin: .35rem 0 0; font-size: .82rem; color: #1f6e52;",
                            if let Some(amt) = row.settlement_amount_centavos { "Settled: {peso(amt)}" } else { "Settlement recorded" }
                            if let Some(rf) = row.settlement_reference.as_deref().filter(|s| !s.is_empty()) { " · Ref: {rf}" }
                        }
                    }

                    if can_confirm || row.chat_enabled {
                        div { style: "margin-top: .7rem; display: flex; flex-direction: column; gap: .55rem;",
                            if can_confirm {
                                form {
                                    style: "gap: .45rem;",
                                    onsubmit: move |e| {
                                        e.prevent_default();
                                        let Some(available_quantity_milli) = parse_unit_to_milli(&quantity()) else {
                                            row_error.set("Enter a valid available quantity (e.g. 1.5).".into());
                                            return;
                                        };
                                        let Some(lease) = BusyLease::try_enter(busy) else { return; };
                                        let available_quantity_milli = available_quantity_milli.clamp(0, max_qty_milli);
                                        let api = api.clone();
                                        let path = format!("/vendor/items/{}", row.item_id);
                                        row_error.set(String::new());
                                        spawn(async move {
                                            let _lease = lease;
                                            match api.send::<Acknowledged, _>(Method::PUT, &path, &Availability { available_quantity_milli }).await {
                                                Ok(_) => onconfirm.call(()),
                                                Err(error) => {
                                                    row_error.set(user_error_hint(&error).to_owned());
                                                    state.notice.set(error.to_string());
                                                }
                                            }
                                        });
                                    },
                                    label { style: "font-size: .8rem;",
                                        "Available quantity ({row.unit}, max {max_qty_str})"
                                        div { style: "display: flex; flex-wrap: wrap; gap: .4rem; align-items: center;",
                                            input {
                                                r#type: "text",
                                                inputmode: "decimal",
                                                required: true,
                                                disabled: busy(),
                                                style: "flex: 1; min-width: 7rem;",
                                                value: "{quantity}",
                                                oninput: move |e| quantity.set(e.value()),
                                            }
                                            button {
                                                r#type: "button",
                                                disabled: busy(),
                                                onclick: move |_| {
                                                    let cur = parse_unit_to_milli(&quantity()).unwrap_or(0);
                                                    quantity.set(format_milli_input((cur - 500).max(0)));
                                                },
                                                "-0.5"
                                            }
                                            button {
                                                r#type: "button",
                                                disabled: busy(),
                                                onclick: move |_| {
                                                    let cur = parse_unit_to_milli(&quantity()).unwrap_or(0);
                                                    quantity.set(format_milli_input((cur + 500).min(max_qty_milli)));
                                                },
                                                "+0.5"
                                            }
                                            button {
                                                r#type: "button",
                                                disabled: busy(),
                                                onclick: {
                                                    let full = max_qty_str.clone();
                                                    move |_| quantity.set(full.clone())
                                                },
                                                "Full ({max_qty_str})"
                                            }
                                            button {
                                                r#type: "button",
                                                disabled: busy(),
                                                onclick: move |_| quantity.set("0".into()),
                                                "Out of stock"
                                            }
                                            button { class: "primary", disabled: busy(),
                                                if busy() { "Saving…" } else { "Confirm availability" }
                                            }
                                        }
                                    }
                                    if !row_error().is_empty() {
                                        p { role: "alert", style: "margin: .2rem 0 0; font-size: .82rem;", "{row_error}" }
                                    }
                                }
                            }
                            if row.chat_enabled {
                                div { class: "actions",
                                    button { onclick: move |_| onchat.call(row.order_id.clone()), "Open order chat" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn VendorChat(id: String) -> Element {
    let api = use_context::<Api>();
    let messages = use_signal(Vec::new);
    let connection = use_signal(|| "Connecting…");
    let error = use_signal(String::new);
    let path = format!("/orders/{id}");
    use_future(move || {
        let (api, id) = (api.clone(), id.clone());
        async move {
            run_order_chat_stream(api, id, messages, connection, error).await;
        }
    });
    rsx! {
        if !error().is_empty() { p { class: "notice", role: "alert", "{error}" } }
        Chat { path, messages, status: connection().to_string() }
    }
}

fn can_confirm_status(status: &str) -> bool {
    matches!(
        status,
        "confirmed" | "paid" | "shopping" | "price_adjustment"
    )
}

fn needs_vendor_action(row: &VendorItem) -> bool {
    can_confirm_status(&row.order_status) && row.available_quantity_milli.is_none()
}

fn short_id(id: &str) -> String {
    id.chars().take(8).collect()
}

fn status_style(status: &str, needs_action: bool) -> (&'static str, &'static str, String) {
    if needs_action {
        return ("#fff4d7", "#785212", "Action needed".into());
    }
    match status {
        "completed" | "delivered" => ("#e5f2ec", "#1f6e52", status.replace('_', " ")),
        "canceled" | "cancelled" => ("#fdf0ed", "#9c2820", status.replace('_', " ")),
        _ => ("#f0e1e5", "#6e384b", status.replace('_', " ")),
    }
}

fn load_photo_selection(
    file: dioxus::html::FileData,
    mut photo_selection: Signal<Option<PhotoSelection>>,
    mut reading_photo: Signal<bool>,
    mut error: Signal<String>,
) {
    if file.size() > MAX_PHOTO_BYTES as u64 {
        photo_selection.set(None);
        error.set("Photo exceeds 5 MiB.".into());
        return;
    }
    let file_name = file.name();
    reading_photo.set(true);
    error.set(String::new());
    spawn(async move {
        match file.read_bytes().await {
            Ok(data) if !data.is_empty() && data.len() <= MAX_PHOTO_BYTES => {
                let raw = data.to_vec();
                match image_data_url(&raw, &file_name) {
                    Some(data_url) => {
                        let size_bytes = raw.len();
                        photo_selection.set(Some(PhotoSelection {
                            name: file_name,
                            size_bytes,
                            bytes: raw,
                            data_url,
                        }));
                    }
                    None => {
                        photo_selection.set(None);
                        error.set("Unsupported image format. Use JPEG, PNG, or WebP.".into());
                    }
                }
            }
            _ => {
                photo_selection.set(None);
                error.set("Cannot read the photo or it is larger than 5 MiB.".into());
            }
        }
        reading_photo.set(false);
    });
}

fn image_data_url(bytes: &[u8], file_name: &str) -> Option<String> {
    let mime = if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) {
        "image/png"
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        "image/jpeg"
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else {
        let lower = file_name.to_ascii_lowercase();
        if lower.ends_with(".png") {
            "image/png"
        } else if lower.ends_with(".webp") {
            "image/webp"
        } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
            "image/jpeg"
        } else {
            return None;
        }
    };
    Some(format!("data:{mime};base64,{}", encode_base64(bytes)))
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = *chunk.get(1).unwrap_or(&0) as usize;
        let b2 = *chunk.get(2).unwrap_or(&0) as usize;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[(triple >> 18) & 0x3f] as char);
        out.push(TABLE[(triple >> 12) & 0x3f] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(triple >> 6) & 0x3f] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[triple & 0x3f] as char
        } else {
            '='
        });
    }
    out
}

fn format_bytes(bytes: usize) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{} KiB", bytes.div_ceil(1024))
    }
}
