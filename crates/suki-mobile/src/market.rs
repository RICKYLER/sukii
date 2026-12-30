use crate::{
    Api, Page, State,
    resilience::{BusyLease, CatalogLoadState, RetryPanel, user_error_hint},
};
use dioxus::{html::FileData, prelude::*};
use suki_shared::{
    catalog::MAX_PHOTO_BYTES,
    catalog::{BasketLine, CatalogFilter, Product},
    pricing::{MAX_QUANTITY_MILLI, peso},
};

#[component]
pub fn Market(favorites_only: bool) -> Element {
    let api = use_context::<Api>();
    let state = use_context::<State>();
    let mut filter = use_signal(CatalogFilter::default);
    let mut drawer = use_signal(|| false);
    let refreshing = use_signal(|| false);
    let chosen = filter();
    let catalog_status = (state.catalog_status)();
    let catalog_error = (state.catalog_error)();
    let favorites = state.favorites.read();
    let catalog = state.catalog.read();
    let catalog_empty = catalog.is_empty();
    let vendors: std::collections::BTreeMap<_, _> =
        catalog.iter().map(|p| (&p.vendor_id, &p.vendor)).collect();
    let filtered = catalog
        .iter()
        .filter(|p| (!favorites_only || favorites.contains(&p.id)) && chosen.matches(p))
        .cloned()
        .collect::<Vec<_>>();
    let hero = api.image("/images/hero.jpg");
    rsx! {
        if !favorites_only {
            section { class: "hero", style: hero.map(|path| format!("--hero: url('{path}')")),
                div { class: "hero-copy",
                    p { class: "eyebrow", "YOUR NEIGHBORHOOD MARKET" }
                    h1 { "A little closer to fresh." }
                    p { "Good food, good people, straight from Davao’s market." }
                    span { class: "hero-location", "✦  From Bankerohan, with care" }
                }
            }
        }
        section { class: "market",
            div { class: "market-intro",
                div { p { class: "eyebrow", if favorites_only { "SAVED FOR LATER" } else { "FRESH FINDS, EVERY DAY" } }
                    h2 { if favorites_only { "Your favorites" } else { "What’s on your list?" } }
                }
                if !favorites_only {
                    button { r#type: "button", class: "favorites-link", onclick: move |_| crate::navigate(state, Page::Favorites, None), "♡  Favorites" }
                } else {
                    button { r#type: "button", class: "quiet", onclick: move |_| crate::navigate(state, Page::Market, None), "← Market" }
                }
            }
            div { class: "search-row",
                span { class: "search-icon", aria_hidden: "true", "⌕" }
                input { r#type: "search", aria_label: "Search products", placeholder: "Search produce, stalls and more", value: "{chosen.search}", oninput: move |e| filter.write().search = e.value() }
                button { r#type: "button", class: "filter-button", aria_expanded: drawer(), onclick: move |_| drawer.toggle(), "Filters" }
            }
            if !favorites_only {
                div { class: "section-heading", h3 { "Explore the market" } span { "Browse by category" } }
                div { class: "category-list", aria_label: "Product categories",
                    button { r#type: "button", class: if chosen.category.is_none() { "category active" } else { "category" }, onclick: move |_| filter.write().category = None,
                        span { class: "category-icon", "✳" } span { "All finds" }
                    }
                    for category in state.categories.read().iter().cloned() {
                        {
                            let selected = chosen.category.as_deref() == Some(category.as_str());
                            let icon = category_icon(&category);
                            let category_value = category.clone();
                            rsx! { button { key: "{category}", r#type: "button", class: if selected { "category active" } else { "category" },
                                onclick: move |_| filter.write().category = Some(category_value.clone()),
                                span { class: "category-icon", "{icon}" } span { "{category}" }
                            } }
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
            div { class: "section-heading picks-heading", h3 { if favorites_only { "Saved picks" } else { "Fresh from the stalls" } }
                button { r#type: "button", class: "quiet refresh-link", disabled: refreshing(), onclick: move |_| {
                    let Some(lease) = BusyLease::try_enter(refreshing) else { return; };
                    let api = api.clone();
                    spawn(async move {
                        let _lease = lease;
                        crate::refresh_catalog(&api, state).await;
                    });
                }, if refreshing() { "Refreshing…" } else { "Refresh ↻" } }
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
                    p { class: "empty", role: "status", "Loading market…" }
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
                    div { class: "empty market-empty", span { class: "empty-icon", "✳" }
                        h3 { if favorites_only { "Nothing saved yet" } else { "No finds just yet" } }
                        p { if favorites_only { "Tap the heart on a product to save it here." } else { "Try another search or category, or check back for fresh picks." } }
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
        section { class: "panel",
            p { class: "eyebrow", "CAN’T FIND IT?" }
            h2 { "Request a product" }
            p { "Tell us what you’re looking for and attach up to three reference photos." }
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
                    textarea { required: true, disabled: busy(), maxlength: "1000", value: "{description}", oninput: move |event| description.set(event.value()) }
                }
                label { class: "file-trigger",
                    span {
                        if photos().is_empty() {
                            "↑ Attach reference photos (up to 3 · max 5 MiB each)"
                        } else {
                            "✓ {photos().len()} photo(s) selected · click to change"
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

fn category_icon(category: &str) -> &'static str {
    match category {
        "Vegetables" => "🥬",
        "Fruits" => "🍊",
        "Meat & Poultry" => "🍗",
        "Fish & Seafood" => "🐟",
        _ => "🧺",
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
    let favorites = state.favorites.read();
    let favorite = favorites.contains(&id);
    let photo = api.product_image(&product);
    rsx! {
        article { class: "product-card",
            div { class: "product-photo",
                if let Some(photo) = photo {
                    img { src: "{photo}", alt: "", loading: "lazy" }
                } else {
                    div { class: "product-photo-placeholder", role: "img", aria_label: "No photo uploaded", "🧺" }
                }
                if let Some(label) = suki_shared::catalog::photo_freshness(product.photos_updated_at, crate::now()) {
                    span { class: "photo-chip", "{label}" if product.photo_count > 1 { " · {product.photo_count} photos" } }
                }
                button { r#type: "button", class: "heart", aria_pressed: favorite,
                    aria_label: if favorite { "Remove {product.name} from favorites" } else { "Save {product.name} to favorites" },
                    onclick: move |_| {
                        let mut favorites = state.favorites.write();
                        if !favorites.remove(&id) { favorites.insert(id); }
                    },
                    if favorite { "♥" } else { "♡" }
                }
            }
            div { class: "product-info",
                small { "{product.vendor}" }
                h3 { "{product.name}" }
                if !product.local_name.is_empty() {
                    p { class: "muted", "{product.local_name}" }
                } else if !product.description.is_empty() {
                    p { class: "muted", style: "display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden;", "{product.description}" }
                }

                div { class: "line",
                    span { strong { class: "tnum", "{peso(price)}" } small { class: "muted", " / {product.unit}" } }
                    button { r#type: "button", class: "primary", disabled: !product.available || state.pending.read().is_some(),
                        aria_label: "Add {product.name} to basket",
                        onclick: move |_| {
                            let has_other_vendor = state.basket.read().iter().any(|item| {
                                state.catalog.read().iter().any(|p| p.id == item.product_id && p.vendor_id != product.vendor_id)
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
                        if product.available { "+" } else { "Sold out" }
                    }
                }
            }
        }
    }
}
