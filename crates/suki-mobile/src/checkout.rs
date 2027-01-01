use crate::{
    Api, Page, State, icons, now,
    resilience::{
        BusyLease, CheckoutFailureAction, RetryPanel, classify_checkout_failure, user_error_hint,
    },
};
use dioxus::prelude::*;
use reqwest::Method;
use suki_shared::{
    addresses::Address,
    auth::Role,
    catalog::BasketLine,
    delivery::{
        DeliveryQuote, MAX_CART_WEIGHT_GRAMS, WeightedDestination, grams_rounded_up,
        line_weight_milligrams,
    },
    orders::{Checkout, CheckoutItem, CheckoutResult},
    payments::PaymentMethod,
    pricing::{MAX_QUANTITY_MILLI, cost, permits_goods_subtotal, peso},
};

const DAVAO_AREAS: [(&str, &str, f64, f64); 7] = [
    ("poblacion", "Poblacion", 7.0731, 125.6128),
    ("bajada", "Bajada", 7.0865, 125.6140),
    ("matina", "Matina", 7.0566, 125.5880),
    ("maa", "Maa", 7.0850, 125.5810),
    ("buhangin", "Buhangin", 7.1056, 125.6230),
    ("lanang", "Lanang", 7.0994, 125.6373),
    ("toril", "Toril", 7.0186, 125.4975),
];

pub(crate) fn minimum_progress_pct(subtotal: i64, minimum: i64) -> u8 {
    if minimum <= 0 {
        return 100;
    }
    if subtotal <= 0 {
        return 0;
    }
    let scaled = (subtotal as i128).saturating_mul(100) / (minimum as i128);
    scaled.clamp(0, 100) as u8
}

#[component]
pub fn Basket() -> Element {
    let api = use_context::<Api>();
    let mut state = use_context::<State>();
    let mut address = use_signal(String::new);
    let mut latitude = use_signal(String::new);
    let mut longitude = use_signal(String::new);
    let mut selected_area = use_signal(|| Option::<&'static str>::None);
    let mut payment = use_signal(|| PaymentMethod::CashOnDelivery);
    let mut quote = use_signal(|| None::<DeliveryQuote>);
    let mut addresses = use_signal(Vec::<Address>::new);
    let mut addresses_error = use_signal(String::new);
    let mut error = use_signal(String::new);
    let busy = use_signal(|| false);
    let customer = state
        .account
        .read()
        .as_ref()
        .is_some_and(|a| a.has_role(Role::Customer));
    let signed_in = state.account.read().is_some();
    let addr_api = api.clone();
    let mut load_addresses = use_resource(move || {
        let api = addr_api.clone();
        async move {
            if !customer {
                return Ok(Vec::new());
            }
            api.get::<Vec<Address>>("/addresses").await
        }
    });
    use_effect(move || match &*load_addresses.read() {
        Some(Ok(saved)) => {
            addresses.set(saved.clone());
            addresses_error.set(String::new());
        }
        Some(Err(err)) => addresses_error.set(err.to_string()),
        None => {}
    });

    let lines = (state.basket)();
    let catalog = state.catalog.read();
    let settings = (state.settings)();
    let subtotal_result = lines.iter().try_fold(0_i64, |total, line| {
        total.checked_add(cost(line.price_centavos, line.quantity_milli)?)
    });
    let subtotal_valid = subtotal_result.is_some();
    let subtotal = subtotal_result.unwrap_or_default();
    let pending = (state.pending)();
    let allow_edit = !busy() && pending.is_none();
    let minimum_met = subtotal_valid
        && settings
            .as_ref()
            .is_some_and(|s| permits_goods_subtotal(subtotal, s.minimum_centavos));
    let has_changes = lines.iter().any(|line| {
        !catalog.iter().any(|product| {
            product.id == line.product_id
                && product.available
                && product.price_centavos == line.price_centavos
        })
    });
    let mut vendors = std::collections::BTreeSet::new();
    let milligrams = lines.iter().try_fold(0_i64, |total, line| {
        let product = catalog.iter().find(|p| p.id == line.product_id)?;
        vendors.insert(&product.vendor_id);
        total.checked_add(line_weight_milligrams(
            product.weight_grams,
            line.quantity_milli,
        )?)
    });
    let weight_grams = milligrams.and_then(grams_rounded_up);
    let single_vendor = vendors.len() == 1;
    let valid_weight =
        weight_grams.is_some_and(|grams| (1..=MAX_CART_WEIGHT_GRAMS).contains(&grams));
    let quoted = weight_grams.and_then(|grams| (quote)().filter(|q| q.weight_grams == Some(grams)));
    let can_checkout = minimum_met
        && !has_changes
        && single_vendor
        && valid_weight
        && quoted.as_ref().is_some_and(|q| q.expires_at > now());
    let active_step = if can_checkout || pending.is_some() {
        2
    } else if minimum_met && single_vendor && valid_weight {
        1
    } else {
        0
    };
    let quote_api = api.clone();
    rsx! {
        section { class: "orders-page",
            div { class: "page-title",
                div {
                    p { class: "eyebrow", "BASKET & CHECKOUT" }
                    h1 { "Your basket" }
                }
                if !lines.is_empty() {
                    span { class: "pill-tag tnum", "{lines.len()} item line(s)" }
                }
            }
            if lines.is_empty() && pending.is_none() {
                div { class: "empty state-empty",
                    span { class: "empty-icon", icons::BasketIcon {} }
                    h2 { "Your basket is empty" }
                    p { "Explore fresh produce, seafood, and pantry staples from Davao stalls." }
                    button { r#type: "button", class: "primary", onclick: move |_| crate::navigate(state, Page::Market, None), "Browse the market" }
                }
            } else {
                div { class: "checkout-steps", aria_label: "Checkout steps",
                    for (idx, step_label) in ["1. Basket", "2. Delivery pin", "3. Confirm"].iter().enumerate() {
                        div {
                            key: "{step_label}",
                            class: if idx < active_step {
                                "checkout-step is-done"
                            } else if idx == active_step {
                                "checkout-step is-current"
                            } else {
                                "checkout-step"
                            },
                            span { class: "checkout-step-bar" }
                            small { "{step_label}" }
                        }
                    }
                }
                div { class: "checkout-grid",
                    div { style: "display: grid; gap: 1rem;",
                        section { class: "panel",
                            div { class: "line", style: "border: 0; padding: 0 0 .5rem;",
                                h2 { "Items from your stall" }
                                if let Some(weight_grams) = weight_grams {
                                    span { class: "pill-tag tnum", "{weight_grams} g est." }
                                }
                            }
                            for line in lines.iter().cloned() {
                                BasketRow { key: "{line.product_id}", line: line.clone(), editable: allow_edit }
                            }
                            div { class: "line totals",
                                span { "Goods subtotal" }
                                strong { class: "tnum", "{peso(subtotal)}" }
                            }
                            if let Some(settings) = settings {
                                {
                                    let pct = minimum_progress_pct(subtotal, settings.minimum_centavos);
                                    let remaining = settings.minimum_centavos.saturating_sub(subtotal);
                                    rsx! {
                                        div { class: "min-progress",
                                            div { class: "min-progress-head",
                                                if minimum_met {
                                                    span { class: "min-progress-ok",
                                                        icons::CheckIcon {}
                                                        "Minimum goods order met ({peso(settings.minimum_centavos)})"
                                                    }
                                                } else {
                                                    span { class: "muted",
                                                        "Add "
                                                        strong { class: "tnum", "{peso(remaining)}" }
                                                        " more to reach {peso(settings.minimum_centavos)} minimum"
                                                    }
                                                }
                                                small { class: "tnum muted", "{pct}%" }
                                            }
                                            div { class: "min-progress-track",
                                                span {
                                                    class: if minimum_met { "min-progress-fill is-ok" } else { "min-progress-fill" },
                                                    style: "width: {pct}%;",
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            if !lines.is_empty() {
                                div { class: "actions", style: "margin-top: .75rem;",
                                    span { class: if single_vendor { "pill-tag ok" } else { "pill-tag bad" },
                                        if single_vendor { "Single stall ready" } else { "Multiple stalls selected" }
                                    }
                                    span { class: if valid_weight { "pill-tag ok" } else { "pill-tag bad" },
                                        if valid_weight { "Within 100 kg limit" } else { "Invalid basket weight" }
                                    }
                                }
                                if weight_grams.is_none() {
                                    p { class: "notice", role: "alert", "Basket weight could not be validated. Remove invalid items and try again." }
                                }
                                if !single_vendor { p { class: "notice", "Choose items from one vendor stall per order." } }
                                if !valid_weight { p { class: "notice", "The basket must weigh between 1 g and 100 kg." } }
                            }
                            if has_changes && allow_edit {
                                p { class: "notice", "The catalog changed. Review affected items before you continue." }
                            }
                        }
                    }
                    div { class: "sticky-col",
                        if !signed_in {
                            section { class: "panel",
                                p { class: "eyebrow", "READY TO ORDER?" }
                                h2 { "Sign in to check out" }
                                p { class: "muted", "Save delivery addresses, get live quotes, and track your rider." }
                                button { r#type: "button", class: "primary", style: "width: 100%;", onclick: move |_| crate::navigate(state, Page::Account, None), "Sign in to check out" }
                            }
                        } else if !customer {
                            section { class: "panel", p { "Checkout is available to customer accounts." } }
                        } else if !lines.is_empty() || pending.is_some() {
                            section { class: "panel",
                                p { class: "eyebrow", "DELIVERY & PAYMENT" }
                                h2 { "Delivery and checkout" }
                                if pending.is_none() {
                                    form { style: "margin-top: .85rem;",
                                        onsubmit: move |event| {
                                            event.prevent_default();
                                            let (Ok(lat), Ok(lng)) = (latitude().parse::<f64>(), longitude().parse::<f64>()) else {
                                                error.set("Enter valid latitude and longitude.".into());
                                                return;
                                            };
                                            if !lat.is_finite() || !lng.is_finite() {
                                                error.set("Enter valid latitude and longitude.".into());
                                                return;
                                            }
                                            if !subtotal_valid || !single_vendor || !valid_weight || has_changes { return; }
                                            let Some(weight_grams) = weight_grams else {
                                                error.set("Basket weight could not be validated.".into());
                                                return;
                                            };
                                            let Some(lease) = BusyLease::try_enter(busy) else { return; };
                                            let destination = WeightedDestination { address: address(), lat, lng, weight_grams };
                                            let api = quote_api.clone();
                                            quote.set(None);
                                            error.set(String::new());
                                            spawn(async move {
                                                let _lease = lease;
                                                match api.send(Method::POST, "/quotes/delivery", &destination).await {
                                                    Ok(result) => quote.set(Some(result)),
                                                    Err(failure) => error.set(user_error_hint(&failure).to_owned()),
                                                }
                                            });
                                        },
                                        fieldset { disabled: !allow_edit,
                                            if !addresses_error().is_empty() {
                                                RetryPanel {
                                                    message: format!("Could not load saved addresses: {}", addresses_error()),
                                                    onretry: move |_| load_addresses.restart(),
                                                }
                                            }
                                            if !addresses.read().is_empty() {
                                                label { "Saved addresses"
                                                    select { onchange: move |event| {
                                                        if let Some(saved) = addresses.read().iter().find(|saved| saved.id == event.value()) {
                                                            address.set(suki_shared::addresses::display_address_text(&saved.address));
                                                            latitude.set(saved.lat.to_string());
                                                            longitude.set(saved.lng.to_string());
                                                            selected_area.set(None);
                                                            quote.set(None);
                                                        }
                                                    },
                                                        option { value: "", "Choose a saved address" }
                                                        for saved in addresses.read().iter() {
                                                            option { key: "{saved.id}", value: "{saved.id}", "{suki_shared::addresses::display_address_text(&saved.label)}" }
                                                        }
                                                    }
                                                }
                                            }
                                            div { class: "area-picker",
                                                label { "Davao area quick-pin" }
                                                div { class: "area-chips", role: "group", aria_label: "Davao area quick-pin",
                                                    for (key, name, area_lat, area_lng) in DAVAO_AREAS {
                                                        button {
                                                            key: "{key}",
                                                            r#type: "button",
                                                            class: if selected_area() == Some(key) { "area-chip is-selected" } else { "area-chip" },
                                                            aria_pressed: selected_area() == Some(key),
                                                            disabled: !allow_edit,
                                                            onclick: move |_| {
                                                                selected_area.set(Some(key));
                                                                latitude.set(format!("{area_lat:.5}"));
                                                                longitude.set(format!("{area_lng:.5}"));
                                                                quote.set(None);
                                                            },
                                                            "{name}"
                                                        }
                                                    }
                                                }
                                            }
                                            label { "Delivery address"
                                                input {
                                                    required: true,
                                                    minlength: "10",
                                                    maxlength: "500",
                                                    placeholder: "Street, barangay, nearest landmark",
                                                    value: "{address}",
                                                    oninput: move |e| { address.set(e.value()); quote.set(None); },
                                                }
                                            }
                                            div { class: "field-pair",
                                                label { "Latitude" input { required: true, inputmode: "decimal", placeholder: "7.0644", value: "{latitude}", oninput: move |e| { latitude.set(e.value()); selected_area.set(None); quote.set(None); } } }
                                                label { "Longitude" input { required: true, inputmode: "decimal", placeholder: "125.6078", value: "{longitude}", oninput: move |e| { longitude.set(e.value()); selected_area.set(None); quote.set(None); } } }
                                            }
                                            if let (Ok(plat), Ok(plng)) = (latitude().parse::<f64>(), longitude().parse::<f64>()) {
                                                if plat.is_finite() && plng.is_finite() {
                                                    crate::map::PureRustMap {
                                                        pickup: (suki_shared::delivery::BANKEROHAN_LAT, suki_shared::delivery::BANKEROHAN_LNG),
                                                        destination: (plat, plng),
                                                        rider: None,
                                                    }
                                                    div { class: "map-legend-row",
                                                        span { class: "map-legend-item", span { class: "map-dot map-dot--pickup" } "Bankerohan Pickup" }
                                                        span { class: "map-legend-item", span { class: "map-dot map-dot--dest" } "Your Delivery Pin" }
                                                    }
                                                }
                                            }
                                            button { r#type: "submit", style: "width: 100%;", disabled: !single_vendor || !valid_weight || has_changes, "Get Bankerohan delivery quote" }
                                        }
                                    }
                                    div { style: "margin-top: .95rem; display: grid; gap: .5rem;",
                                        label { "Payment method" }
                                        div { class: "pay-cards", role: "group", aria_label: "Payment method",
                                            button {
                                                r#type: "button",
                                                class: if payment() == PaymentMethod::CashOnDelivery { "pay-card is-selected" } else { "pay-card" },
                                                disabled: !allow_edit,
                                                aria_pressed: payment() == PaymentMethod::CashOnDelivery,
                                                onclick: move |_| payment.set(PaymentMethod::CashOnDelivery),
                                                span { class: "pay-card-icon", icons::CashIcon {} }
                                                span { class: "pay-card-copy",
                                                    strong { "Cash on delivery" }
                                                    small { "Pay rider at doorstep" }
                                                }
                                            }
                                            button {
                                                r#type: "button",
                                                class: if payment() == PaymentMethod::Gcash { "pay-card is-selected" } else { "pay-card" },
                                                disabled: !allow_edit,
                                                aria_pressed: payment() == PaymentMethod::Gcash,
                                                onclick: move |_| payment.set(PaymentMethod::Gcash),
                                                span { class: "pay-card-icon", icons::PhonePayIcon {} }
                                                span { class: "pay-card-copy",
                                                    strong { "GCash transfer" }
                                                    small { "Submit reference after order" }
                                                }
                                            }
                                        }
                                    }
                                    p { class: "muted", style: "font-size: .78rem; margin-top: .65rem;", "Delivery rates: ₱85.00 minimum · ₱7.00/km · ₱5.00/kg." }
                                    if let Some(q) = &quoted {
                                        div { class: "quote-card",
                                            div { class: "line", span { "Road distance" } strong { class: "tnum", "{q.distance_meters} m" } }
                                            div { class: "line", span { "Delivery fee" } strong { class: "tnum", "{peso(q.delivery_fee_centavos)}" } }
                                            if let Some(total) = subtotal.checked_add(q.delivery_fee_centavos) {
                                                div { class: "line totals", span { "Estimated total" } strong { class: "tnum", "{peso(total)}" } }
                                            } else {
                                                p { role: "alert", "The estimated total exceeds the supported amount." }
                                            }
                                        }
                                    }
                                } else {
                                    div { class: "notice", role: "status",
                                        p { "Your last order submission did not finish cleanly and may already have been received." }
                                        p { class: "muted", style: "margin-bottom: 0;", "Tap Confirm last submission to safely check or finish it using the same idempotency key without placing a duplicate order." }
                                    }
                                }
                                if !(error)().is_empty() { p { role: "alert", "{error}" } }
                                button { r#type: "button", class: "primary", style: "width: 100%; margin-top: .5rem;", disabled: busy() || (pending.is_none() && !can_checkout),
                                    onclick: move |_| {
                                        let request = if let Some(existing) = (state.pending)() {
                                            existing
                                        } else {
                                            if !subtotal_valid {
                                                error.set("Basket subtotal could not be validated.".into());
                                                return;
                                            }
                                            let Some(weight_grams) = weight_grams else {
                                                error.set("Basket weight could not be validated.".into());
                                                return;
                                            };
                                            let Some(q) = (quote)().filter(|q| q.expires_at > now() && q.weight_grams == Some(weight_grams)) else {
                                                error.set("The quote expired. Get an updated quote.".into());
                                                return;
                                            };
                                            Checkout {
                                                quote_id: q.id,
                                                payment_method: payment(),
                                                idempotency_key: uuid::Uuid::new_v4().to_string(),
                                                items: lines.iter().map(|line| CheckoutItem {
                                                    product_id: line.product_id, quantity_milli: line.quantity_milli,
                                                    expected_price_centavos: line.price_centavos,
                                                }).collect(),
                                            }
                                        };
                                        let Some(lease) = BusyLease::try_enter(busy) else { return; };
                                        error.set(String::new());
                                        let api = api.clone();
                                        spawn(async move {
                                            let _lease = lease;
                                            if let Err(reason) = api.confirm_sensitive_action().await {
                                                error.set(reason.to_string());
                                                return;
                                            }
                                            state.pending.set(Some(request.clone()));
                                            match api.send::<CheckoutResult, _>(Method::POST, "/orders/checkout", &request).await {
                                                Ok(result) => {
                                                    state.pending.set(None);
                                                    state.basket.write().clear();
                                                    let valid = result.snapshot.as_ref().is_some_and(|snapshot| snapshot.valid_digest_for(&result.id));
                                                    state.notice.set(if result.snapshot_invalid {
                                                        "Order already placed. Its checkout receipt failed verification. Contact support before paying."
                                                    } else if !valid {
                                                        "Order placed. Open the order to check its checkout receipt."
                                                    } else { match request.payment_method {
                                                        PaymentMethod::Gcash => "Order placed. Open the order to see the vendor's GCash number and submit your reference.",
                                                        PaymentMethod::CashOnDelivery => "Order placed. Pay your rider when your order arrives.",
                                                    }}.into());
                                                    crate::navigate(state, Page::Orders, Some(result.id));
                                                }
                                                Err(failure) => {
                                                    if classify_checkout_failure(&failure) == CheckoutFailureAction::ClearPendingAndQuote {
                                                        state.pending.set(None);
                                                        quote.set(None);
                                                    }
                                                    error.set(user_error_hint(&failure).to_owned());
                                                }
                                            }
                                        });
                                    },
                                    if busy() { "Please wait…" } else if pending.is_some() { "Confirm last submission" } else { "Place order" }
                                }
                                if pending.is_some() {
                                    div { class: "actions", style: "margin-top: .5rem;",
                                        button {
                                            r#type: "button",
                                            disabled: busy(),
                                            onclick: move |_| crate::navigate(state, Page::Orders, None),
                                            "View my orders"
                                        }
                                        button {
                                            r#type: "button",
                                            class: "quiet",
                                            disabled: busy(),
                                            onclick: move |_| {
                                                state.pending.set(None);
                                                quote.set(None);
                                                error.set(String::new());
                                            },
                                            "Discard & edit basket"
                                        }
                                    }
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
fn BasketRow(line: BasketLine, editable: bool) -> Element {
    let api = use_context::<Api>();
    let mut state = use_context::<State>();
    let catalog = state.catalog.read();
    let product = catalog.iter().find(|p| p.id == line.product_id);
    let name = product.map_or("Unavailable product", |p| &p.name);
    let unit = product.map_or("", |p| &p.unit);
    let photo = product.and_then(|p| api.product_image(p));
    let new_price = product
        .filter(|p| p.available && p.price_centavos != line.price_centavos)
        .map(|p| p.price_centavos);
    let id = line.product_id;
    let units = line.quantity_milli / 1000;
    let amount = cost(line.price_centavos, line.quantity_milli);
    rsx! {
        div { class: "basket-row",
            div { class: "basket-row-main",
                div { class: "basket-thumb",
                    if let Some(photo) = photo {
                        img { src: "{photo}", alt: "", loading: "lazy" }
                    } else {
                        icons::ProductPlaceholderArt {}
                    }
                }
                div { class: "basket-row-body",
                    div { class: "line", style: "padding: 0;",
                        strong { "{name}" }
                        if let Some(amount) = amount {
                            strong { class: "tnum", "{peso(amount)}" }
                        } else {
                            strong { role: "alert", "Invalid amount" }
                        }
                    }
                    div { class: "line", style: "padding: .35rem 0 0;",
                        small { class: "muted tnum", "{peso(line.price_centavos)} / {unit}" }
                        div { class: "basket-row-controls",
                            div { class: "qty-stepper", role: "group", aria_label: "{name} quantity",
                                button {
                                    r#type: "button",
                                    disabled: !editable || line.quantity_milli <= 1000,
                                    aria_label: "Decrease {name} quantity",
                                    onclick: move |_| quantity(&mut state, id, -1000),
                                    icons::MinusIcon {}
                                }
                                span { class: "tnum", "{units}" }
                                button {
                                    r#type: "button",
                                    disabled: !editable || line.quantity_milli >= MAX_QUANTITY_MILLI,
                                    aria_label: "Increase {name} quantity",
                                    onclick: move |_| quantity(&mut state, id, 1000),
                                    icons::PlusIcon {}
                                }
                            }
                            button {
                                r#type: "button",
                                disabled: !editable,
                                class: "quiet icon-remove",
                                aria_label: "Remove {name}",
                                onclick: move |_| state.basket.write().retain(|v| v.product_id != id),
                                icons::TrashIcon {}
                            }
                        }
                    }
                }
            }
            if let Some(new_price) = new_price {
                button { r#type: "button", disabled: !editable,
                    onclick: move |_| {
                        if let Some(v) = state.basket.write().iter_mut().find(|v| v.product_id == id) {
                            v.price_centavos = new_price;
                        }
                    },
                    "Accept new price: {peso(new_price)}"
                }
            } else if product.is_none_or(|p| !p.available) {
                p { class: "notice", "This item is unavailable. Remove it to check out." }
            }
        }
    }
}

fn quantity(state: &mut State, id: i64, delta: i64) {
    if let Some(item) = state.basket.write().iter_mut().find(|v| v.product_id == id)
        && let Some(next) = item.quantity_milli.checked_add(delta)
    {
        item.quantity_milli = next.clamp(1000, MAX_QUANTITY_MILLI);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimum_progress_pct_handles_boundaries_cleanly() {
        assert_eq!(minimum_progress_pct(0, 25_000), 0);
        assert_eq!(minimum_progress_pct(-500, 25_000), 0);
        assert_eq!(minimum_progress_pct(12_500, 25_000), 50);
        assert_eq!(minimum_progress_pct(25_000, 25_000), 100);
        assert_eq!(minimum_progress_pct(90_000, 25_000), 100);
        assert_eq!(minimum_progress_pct(1_000, 0), 100);
    }
}
