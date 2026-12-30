use crate::{
    Api, Page, State, icons,
    resilience::{BusyLease, CatalogLoadState, RetryPanel, user_error_hint},
};
use dioxus::{html::FileData, prelude::*};
use suki_shared::{
    catalog::{BasketLine, CatalogFilter, MAX_PHOTO_BYTES, Product},
    pricing::{MAX_QUANTITY_MILLI, cost, peso},
};

pub(crate) fn active_filter_count(filter: &CatalogFilter) -> usize {
    usize::from(filter.category.is_some()) + usize::from(filter.vendor_id.is_some())
}

pub(crate) fn basket_quantity_for(lines: &[BasketLine], product_id: i64) -> i64 {
    lines
        .iter()
        .find(|item| item.product_id == product_id)
        .map_or(0, |item| item.quantity_milli)
}

#[component]
pub fn Market(favorites_only: bool) -> Element {
    let api = use_context::<Api>();
    let state = use_context::<State>();
    let mut filter = use_signal(CatalogFilter::default);
    let mut drawer = use_signal(|| false);
    let refreshing = use_signal(|| false);
    let chosen = filter();
    let active_filters = active_filter_count(&chosen);
    let catalog_status = (state.catalog_status)();
    let catalog_error = (state.catalog_error)();
    let favorites = state.favorites.read();
    let catalog = state.catalog.read();
    let catalog_empty = catalog.is_empty();
    let vendors: std::collections::BTreeMap<String, String> = catalog
        .iter()
        .map(|p| (p.vendor_id.clone(), p.vendor.clone()))
        .collect();
    let selected_vendor_name = chosen
        .vendor_id
        .as_ref()
        .and_then(|id| vendors.get(id).cloned());
    let filtered = catalog
        .iter()
        .filter(|p| (!favorites_only || favorites.contains(&p.id)) && chosen.matches(p))
        .cloned()
        .collect::<Vec<_>>();
    drop(catalog);
    drop(favorites);

    let basket_lines = state.basket.read();
    let basket_item_count: i64 = basket_lines
        .iter()
        .map(|line| (line.quantity_milli / 1000).max(1))
        .sum();
    let basket_subtotal = basket_lines.iter().try_fold(0_i64, |acc, line| {
        acc.checked_add(cost(line.price_centavos, line.quantity_milli)?)
    });
    let show_floating_basket = !basket_lines.is_empty();
    drop(basket_lines);

    let hero = api.image("/images/hero.jpg");
    rsx! {
        if !favorites_only {
            section { class: "hero", style: hero.map(|path| format!("--hero: url('{path}')")),
                icons::HeroMarketIllustration {}
                div { class: "hero-copy",
                    p { class: "eyebrow", "YOUR NEIGHBORHOOD MARKET" }
                    h1 { "Fresh from Davao’s stalls, to your door." }
                    p { "Handpicked produce, seafood, and pantry finds straight from Bankerohan." }
                    div { class: "hero-chips", aria_label: "Market highlights",
                        span { class: "hero-chip", icons::MapPinIcon {} "Bankerohan Direct" }
                        span { class: "hero-chip", icons::ShieldCheckIcon {} "Live Rider GPS" }
                        span { class: "hero-chip", icons::CashIcon {} "COD & GCash" }
                    }
                }
            }
        }
        section { class: "market",
            div { class: "market-intro",
                div {
                    p { class: "eyebrow", if favorites_only { "SAVED FOR LATER" } else { "FRESH FINDS, EVERY DAY" } }
                    h2 { if favorites_only { "Your favorites" } else { "What’s on your list?" } }
                }
                if favorites_only {
                    button { r#type: "button", class: "quiet back-pill", onclick: move |_| crate::navigate(state, Page::Market, None),
                        icons::ArrowLeftIcon {}
                        "Market"
                    }
                }
            }
            div { class: "search-row",
                span { class: "search-icon", aria_hidden: "true", icons::SearchIcon {} }
                input {
                    r#type: "search",
                    aria_label: "Search products",
                    placeholder: "Search produce, stalls…",
                    value: "{chosen.search}",
                    oninput: move |e| filter.write().search = e.value(),
                }
                if !chosen.search.is_empty() {
                    button {
                        r#type: "button",
                        class: "search-clear",
                        aria_label: "Clear search",
                        onclick: move |_| filter.write().search.clear(),
                        icons::CloseIcon {}
                    }
                }
                button {
                    r#type: "button",
                    class: if active_filters > 0 { "filter-button has-active" } else { "filter-button" },
                    aria_expanded: drawer(),
                    onclick: move |_| drawer.toggle(),
                    icons::SlidersIcon {}
                    span { "Filters" }
                    if active_filters > 0 {
                        span { class: "filter-count tnum", "{active_filters}" }
                    }
                }
            }
            if active_filters > 0 {
                div { class: "active-filters", aria_label: "Active filters",
                    if let Some(cat) = chosen.category.clone() {
                        button {
                            r#type: "button",
                            class: "filter-chip",
                            onclick: move |_| filter.write().category = None,
                            span { "{cat}" }
                            icons::CloseIcon {}
                        }
                    }
                    if let Some(vendor_name) = selected_vendor_name.clone() {
                        button {
                            r#type: "button",
                            class: "filter-chip",
                            onclick: move |_| filter.write().vendor_id = None,
                            span { "{vendor_name}" }
                            icons::CloseIcon {}
                        }
                    }
                    button {
                        r#type: "button",
                        class: "quiet filter-clear-all",
                        onclick: move |_| {
                            let mut f = filter.write();
                            f.category = None;
                            f.vendor_id = None;
                        },
                        "Clear all"
                    }
                }
            }
            if !favorites_only {
                div { class: "section-heading",
                    h3 { "Explore the market" }
                    span { "Browse by category" }
                }
                div { class: "category-list", aria_label: "Product categories",
                    button {
                        r#type: "button",
                        class: if chosen.category.is_none() { "category active" } else { "category" },
                        onclick: move |_| filter.write().category = None,
                        span { class: "category-icon", icons::CategoryIcon { category: None } }
                        span { "All finds" }
                    }
                    for category in state.categories.read().iter().cloned() {
                        {
                            let selected = chosen.category.as_deref() == Some(category.as_str());
                            let category_value = category.clone();
                            rsx! {
                                button {
                                    key: "{category}",
                                    r#type: "button",
                                    class: if selected { "category active" } else { "category" },
                                    onclick: move |_| filter.write().category = Some(category_value.clone()),
                                    span { class: "category-icon", icons::CategoryIcon { category: Some(category.clone()) } }
                                    span { "{category}" }
                                }
                            }
                        }
                    }
                }
            }
            if drawer() {
                div { class: "panel filter-drawer",
                    label { "Category"
                        select { value: chosen.category.clone().unwrap_or_default(), onchange: move |e| filter.write().category = nonempty(e.value()),
                            option { value: "", "All categories" }
                            for category in state.categories.read().iter() {
                                option { key: "{category}", value: "{category}", "{category}" }
                            }
                        }
                    }
                    label { "Vendor"
                        select { value: chosen.vendor_id.clone().unwrap_or_default(), onchange: move |e| filter.write().vendor_id = nonempty(e.value()),
                            option { value: "", "All vendors" }
                            for (id, name) in vendors { option { key: "{id}", value: "{id}", "{name}" } }
                        }
                    }
                }
            }
            div { class: "section-heading picks-heading",
                div { class: "picks-title-wrap",
                    h3 { if favorites_only { "Saved picks" } else { "Fresh from the stalls" } }
                    if !filtered.is_empty() {
                        span { class: "count-pill tnum", "{filtered.len()}" }
                    }
                }
                button { r#type: "button", class: "quiet refresh-link", disabled: refreshing(), onclick: move |_| {
                    let Some(lease) = BusyLease::try_enter(refreshing) else { return; };
                    let api = api.clone();
                    spawn(async move {
                        let _lease = lease;
                        crate::refresh_catalog(&api, state).await;
                    });
                },
                    icons::RefreshIcon {}
                    span { if refreshing() { "Refreshing…" } else { "Refresh" } }
                }
            }
            if !catalog_empty && !catalog_error.is_empty() {
                RetryPanel {
                    message: format!("Catalog refresh failed: {catalog_error}"),
                    busy: refreshing(),
                    onretry: {
                        let api = api.clone();
                        move |_| {
                            let Some(lease) = BusyLease::try_enter(refreshing) else { return; };
                            let api = api.clone();
                            spawn(async move {
                                let _lease = lease;
                                crate::refresh_catalog(&api, state).await;
                            });
                        }
                    }
                }
            }
            if filtered.is_empty() {
                if catalog_empty && catalog_status == CatalogLoadState::Loading {
                    div { class: "skeleton-grid", role: "status", aria_label: "Loading market catalog",
                        for idx in 0..4 {
                            div { key: "skel-{idx}", class: "skeleton-card",
                                div { class: "skeleton-media shimmer" }
                                div { class: "skeleton-body",
                                    div { class: "skeleton-line short shimmer" }
                                    div { class: "skeleton-line shimmer" }
                                    div { class: "skeleton-line mid shimmer" }
                                }
                            }
                        }
                    }
                } else if catalog_empty && catalog_status == CatalogLoadState::Failed {
                    RetryPanel {
                        message: if catalog_error.is_empty() {
                            "Could not load the market catalog. Check your connection and retry.".into()
                        } else {
                            catalog_error
                        },
                        busy: refreshing(),
                        onretry: {
                            let api = api.clone();
                            move |_| {
                                let Some(lease) = BusyLease::try_enter(refreshing) else { return; };
                                let api = api.clone();
                                spawn(async move {
                                    let _lease = lease;
                                    crate::refresh_catalog(&api, state).await;
                                });
                            }
                        }
                    }
                } else {
                    div { class: "empty market-empty",
                        span { class: "empty-icon",
                            if favorites_only {
                                icons::HeartIcon { filled: false }
                            } else {
                                icons::StorefrontIcon {}
                            }
                        }
                        h3 { if favorites_only { "Nothing saved yet" } else { "No finds match that yet" } }
                        p {
                            if favorites_only {
                                "Tap the heart on any product to build your quick-shop list."
                            } else {
                                "Try another keyword or clear your filters to browse all Davao stalls."
                            }
                        }
                        if active_filters > 0 || !chosen.search.is_empty() {
                            button {
                                r#type: "button",
                                class: "primary",
                                onclick: move |_| filter.set(CatalogFilter::default()),
                                "Show all finds"
                            }
                        } else if favorites_only {
                            button {
                                r#type: "button",
                                class: "primary",
                                onclick: move |_| crate::navigate(state, Page::Market, None),
                                "Explore the market"
                            }
                        }
                    }
                }
            }
            div { class: "product-grid",
                for product in filtered { ProductCard { key: "{product.id}", product } }
            }
            if !favorites_only && state.account.read().as_ref().is_some_and(|account| account.has_role(suki_shared::auth::Role::Customer)) {
                CustomerProductRequest {}
            }
        }
        if show_floating_basket {
            div { class: "floating-basket-wrap",
                button {
                    r#type: "button",
                    class: "floating-basket-bar",
                    onclick: move |_| crate::navigate(state, Page::Basket, None),
                    span { class: "floating-basket-meta",
                        span { class: "floating-basket-count tnum", "{basket_item_count}" }
                        span {
                            strong { "View basket" }
                            if let Some(sub) = basket_subtotal {
                                small { class: "tnum", "{peso(sub)} goods" }
                            }
                        }
                    }
                    span { class: "floating-basket-cta",
                        "Checkout"
                        icons::ArrowRightIcon {}
                    }
                }
            }
        }
    }
}

#[component]
fn CustomerProductRequest() -> Element {
    let api = use_context::<Api>();
    let mut description = use_signal(String::new);
    let mut photos = use_signal(Vec::<FileData>::new);
    let busy = use_signal(|| false);
    let mut message = use_signal(String::new);
    let mut is_error = use_signal(|| false);
    rsx! {
        section { class: "panel request-panel",
            p { class: "eyebrow", "CAN’T FIND IT?" }
            h2 { "Request a product" }
            p { class: "muted", "Tell us what you’re looking for from Bankerohan and attach up to three reference photos." }
            form { onsubmit: move |event| {
                event.prevent_default();
                let selected = photos();
                if selected.is_empty() || selected.len() > 3 {
                    is_error.set(true);
                    message.set("Choose one to three photos.".into());
                    return;
                }
                let description_text = description().trim().to_owned();
                if description_text.len() < 5 || description_text.len() > 1000 {
                    is_error.set(true);
                    message.set("Description must be 5–1000 characters.".into());
                    return;
                }
                let Some(lease) = BusyLease::try_enter(busy) else { return; };
                is_error.set(false);
                message.set("Preparing your request…".into());
                let api = api.clone();
                spawn(async move {
                    let _lease = lease;
                    let mut uploads = Vec::with_capacity(selected.len());
                    for file in selected {
                        match file.read_bytes().await {
                            Ok(bytes)
                                if !bytes.is_empty() && bytes.len() <= MAX_PHOTO_BYTES =>
                            {
                                uploads.push(bytes.to_vec());
                            }
                            _ => {
                                is_error.set(true);
                                message.set("A photo could not be read or exceeds 5 MiB.".into());
                                return;
                            }
                        }
                    }
                    match api.upload_customer_product_request(description_text, uploads).await {
                        Ok(_) => {
                            description.set(String::new());
                            photos.set(Vec::new());
                            is_error.set(false);
                            message.set("Product request submitted.".into());
                        }
                        Err(error) => {
                            is_error.set(true);
                            message.set(user_error_hint(&error).to_owned());
                        }
                    }
                });
            },
                label { "What product are you looking for?"
                    textarea { required: true, disabled: busy(), maxlength: "1000", placeholder: "e.g., Fresh Davao pomelo, 2 kg", value: "{description}", oninput: move |event| description.set(event.value()) }
                }
                label { class: "file-trigger",
                    span { class: "inline-icon-text",
                        if photos().is_empty() {
                            icons::UploadIcon {}
                            "Attach reference photos (up to 3 · max 5 MiB each)"
                        } else {
                            icons::CheckIcon {}
                            "{photos().len()} photo(s) selected · tap to change"
                        }
                    }
                    input { class: "sr-file-input", r#type: "file", accept: "image/jpeg,image/png,image/webp", multiple: true, disabled: busy(), onchange: move |event| {
                        if busy() { return; }
                        let selected = event.files().into_iter().take(4).collect::<Vec<_>>();
                        if selected.len() > 3 || selected.iter().any(|file| file.size() > MAX_PHOTO_BYTES as u64) {
                            photos.set(Vec::new());
                            is_error.set(true);
                            message.set("Choose up to three photos, each no larger than 5 MiB.".into());
                        } else {
                            photos.set(selected);
                            is_error.set(false);
                            message.set(String::new());
                        }
                    } }
                }
                button { class: "primary", disabled: busy(), if busy() { "Submitting…" } else { "Submit product request" } }
                if !message().is_empty() {
                    p { role: if is_error() { "alert" } else { "status" }, "{message}" }
                }
            }
        }
    }
}

fn nonempty(value: String) -> Option<String> {
    (!value.is_empty()).then_some(value)
}

#[component]
fn ProductCard(product: Product) -> Element {
    let api = use_context::<Api>();
    let mut state = use_context::<State>();
    let id = product.id;
    let price = product.price_centavos;
    let vendor_id = product.vendor_id.clone();
    let favorites = state.favorites.read();
    let favorite = favorites.contains(&id);
    drop(favorites);
    let in_basket_milli = basket_quantity_for(&state.basket.read(), id);
    let in_basket_units = in_basket_milli / 1000;
    let locked = state.pending.read().is_some();
    let photo = api.product_image(&product);
    rsx! {
        article { class: if !product.available { "product-card is-soldout" } else { "product-card" },
            div { class: "product-photo",
                if let Some(photo) = photo {
                    img { src: "{photo}", alt: "", loading: "lazy" }
                } else {
                    div { class: "product-photo-placeholder", role: "img", aria_label: "No photo uploaded",
                        icons::ProductPlaceholderArt {}
                    }
                }
                if let Some(label) = suki_shared::catalog::photo_freshness(product.photos_updated_at, crate::now()) {
                    span { class: "photo-chip", "{label}" if product.photo_count > 1 { " · {product.photo_count}" } }
                }
                button {
                    r#type: "button",
                    class: if favorite { "heart is-favorite" } else { "heart" },
                    aria_pressed: favorite,
                    aria_label: if favorite { "Remove {product.name} from favorites" } else { "Save {product.name} to favorites" },
                    onclick: move |_| {
                        let mut favorites = state.favorites.write();
                        if !favorites.remove(&id) { favorites.insert(id); }
                    },
                    icons::HeartIcon { filled: favorite }
                }
            }
            div { class: "product-info",
                small { class: "product-vendor", "{product.vendor}" }
                h3 { "{product.name}" }
                if !product.local_name.is_empty() {
                    p { class: "muted product-sub", "{product.local_name}" }
                } else if !product.description.is_empty() {
                    p { class: "muted product-sub", "{product.description}" }
                }

                div { class: "product-foot",
                    div { class: "product-price",
                        strong { class: "tnum", "{peso(price)}" }
                        small { class: "muted", "/ {product.unit}" }
                    }
                    if !product.available {
                        span { class: "soldout-tag", "Sold out" }
                    } else if in_basket_units > 0 {
                        div { class: "qty-stepper", role: "group", aria_label: "{product.name} quantity",
                            button {
                                r#type: "button",
                                disabled: locked,
                                aria_label: "Decrease {product.name} quantity",
                                onclick: move |_| {
                                    let mut basket = state.basket.write();
                                    if let Some(pos) = basket.iter().position(|item| item.product_id == id) {
                                        if basket[pos].quantity_milli <= 1000 {
                                            basket.remove(pos);
                                        } else {
                                            basket[pos].quantity_milli -= 1000;
                                        }
                                    }
                                },
                                icons::MinusIcon {}
                            }
                            span { class: "tnum", "{in_basket_units}" }
                            button {
                                r#type: "button",
                                disabled: locked || in_basket_milli >= MAX_QUANTITY_MILLI,
                                aria_label: "Increase {product.name} quantity",
                                onclick: move |_| {
                                    let mut basket = state.basket.write();
                                    if let Some(item) = basket.iter_mut().find(|item| item.product_id == id) {
                                        item.quantity_milli = (item.quantity_milli + 1000).min(MAX_QUANTITY_MILLI);
                                    }
                                },
                                icons::PlusIcon {}
                            }
                        }
                    } else {
                        button {
                            r#type: "button",
                            class: "primary add-pill",
                            disabled: locked,
                            aria_label: "Add {product.name} to basket",
                            onclick: move |_| {
                                let has_other_vendor = state.basket.read().iter().any(|item| {
                                    state.catalog.read().iter().any(|p| p.id == item.product_id && p.vendor_id != vendor_id)
                                });
                                if has_other_vendor {
                                    state.notice.set("Finish this stall's basket before adding products from another vendor.".into());
                                    return;
                                }
                                let mut basket = state.basket.write();
                                if let Some(item) = basket.iter_mut().find(|item| item.product_id == id) {
                                    item.quantity_milli = (item.quantity_milli + 1000).min(MAX_QUANTITY_MILLI);
                                } else {
                                    basket.push(BasketLine { product_id: id, price_centavos: price, quantity_milli: 1000 });
                                }
                            },
                            icons::PlusIcon {}
                            span { "Add" }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_filter_count_and_basket_lookup_work_accurately() {
        let mut f = CatalogFilter::default();
        assert_eq!(active_filter_count(&f), 0);
        f.category = Some("Fruits".into());
        assert_eq!(active_filter_count(&f), 1);
        f.vendor_id = Some("v1".into());
        assert_eq!(active_filter_count(&f), 2);

        let lines = vec![BasketLine {
            product_id: 42,
            price_centavos: 12_500,
            quantity_milli: 3_000,
        }];
        assert_eq!(basket_quantity_for(&lines, 42), 3_000);
        assert_eq!(basket_quantity_for(&lines, 99), 0);
    }
}
