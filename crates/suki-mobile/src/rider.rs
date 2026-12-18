use crate::{
    Api, Page, State,
    api::{FailureKind, delay},
    orders::davao_date,
    resilience::{BusyLease, RetryPanel, user_error_hint},
};
use dioxus::prelude::*;
use reqwest::Method;
use suki_shared::{
    orders::{Order, Status},
    pricing::peso,
    reviews::Reputation,
};

#[component]
pub fn RiderDashboard(rider_id: String) -> Element {
    let api = use_context::<Api>();
    let state = use_context::<State>();
    let mut filter = use_signal(|| "active");
    let mut search = use_signal(String::new);
    let mut notice = use_signal(String::new);

    let orders_api = api.clone();
    let mut orders = use_resource(move || {
        let api = orders_api.clone();
        async move { api.get::<Vec<Order>>("/orders").await }
    });

    let rep_api = api.clone();
    let rep_id = rider_id.clone();
    let reputation = use_resource(move || {
        let api = rep_api.clone();
        let id = rep_id.clone();
        async move {
            api.get::<Reputation>(&format!("/reputation/rider/{id}"))
                .await
        }
    });
    let mut cached_orders = use_signal(|| None::<Vec<Order>>);
    use_effect(move || {
        if let Some(Ok(rows)) = &*orders.read() {
            cached_orders.set(Some(rows.clone()));
        }
    });

    use_future(move || async move {
        loop {
            delay(30_000).await;
            orders.restart();
        }
    });
    let mut last_orders_epoch = use_signal(|| (state.orders_epoch)());
    use_effect(move || {
        let epoch = (state.orders_epoch)();
        if epoch != *last_orders_epoch.peek() {
            last_orders_epoch.set(epoch);
            orders.restart();
        }
    });

    let all_orders = cached_orders().unwrap_or_default();
    let orders_loading = orders.read().is_none();

    let active_pickups = all_orders
        .iter()
        .filter(|o| {
            matches!(
                o.status.as_str(),
                "paid" | "confirmed" | "shopping" | "ready_for_delivery"
            )
        })
        .count();
    let out_for_delivery: Vec<Order> = all_orders
        .iter()
        .filter(|o| o.status == "out_for_delivery")
        .cloned()
        .collect();
    let cod_due_centavos: i64 = out_for_delivery
        .iter()
        .filter(|o| o.is_cod() && o.payment_status == "cod_pending")
        .map(|o| {
            o.final_goods_centavos.unwrap_or(o.goods_subtotal_centavos) + o.delivery_fee_centavos
        })
        .sum();
    let completed_count = all_orders
        .iter()
        .filter(|o| matches!(o.status.as_str(), "delivered" | "completed"))
        .count();
    let active_nav_url = out_for_delivery.first().map(|r| {
        format!(
            "https://www.google.com/maps/dir/?api=1&destination={:.5},{:.5}",
            r.lat, r.lng
        )
    });

    let term = search().trim().to_lowercase();
    let visible: Vec<Order> = all_orders
        .iter()
        .filter(|o| {
            let matches_filter = match filter() {
                "active" => !matches!(o.status.as_str(), "delivered" | "completed" | "canceled"),
                "pickup" => matches!(
                    o.status.as_str(),
                    "paid" | "confirmed" | "shopping" | "ready_for_delivery"
                ),
                "delivery" => o.status == "out_for_delivery",
                "done" => matches!(o.status.as_str(), "delivered" | "completed"),
                _ => true,
            };
            let matches_search = term.is_empty()
                || o.id.to_lowercase().contains(&term)
                || o.address.to_lowercase().contains(&term)
                || status_label(&o.status).contains(&term);
            matches_filter && matches_search
        })
        .cloned()
        .collect();

    rsx! {
        section { class: "rider-page",
            div { class: "rider-topbar",
                div {
                    div { class: "rider-eyebrow-row",
                        span { class: "rider-pill-tag", "Active courier" }
                        span { class: "eyebrow", "Bankerohan Dispatch" }
                    }
                    h1 { "Rider dashboard" }
                    p { class: "muted rider-subline", "Pickup hub: Bankerohan Public Market · Tap any order for items & route" }
                }
                button {
                    class: "rider-refresh-btn",
                    disabled: orders_loading,
                    onclick: move |_| orders.restart(),
                    if orders_loading { "Refreshing…" } else { "Refresh" }
                }
            }

            div { class: "rider-kpis",
                div { class: "rider-kpi",
                    small { "To pick up" }
                    strong { "{active_pickups}" }
                    span { class: "muted", "At market" }
                }
                div { class: "rider-kpi",
                    small { "Delivering" }
                    strong { "{out_for_delivery.len()}" }
                    span { class: "muted", "On the road" }
                }
                div { class: if cod_due_centavos > 0 { "rider-kpi rider-kpi--alert" } else { "rider-kpi" },
                    small { "Cash to collect" }
                    strong { "{peso(cod_due_centavos)}" }
                    span { class: "muted", "COD at handoff" }
                }
                div { class: "rider-kpi",
                    small { "Rating" }
                    match &*reputation.read() {
                        Some(Ok(rep)) => rsx! {
                            strong { "{rep.score} ★" }
                            span { class: "muted", "{rep.total_deliveries.unwrap_or(completed_count as i64)} trips · {rep.reputation_points} pts" }
                        },
                        _ => rsx! {
                            strong { "{completed_count}" }
                            span { class: "muted", "Completed" }
                        }
                    }
                }
            }

            if let (Some(active_run), Some(nav_url)) = (out_for_delivery.first(), active_nav_url.as_ref()) {
                div { class: "panel rider-active-banner",
                    div { class: "rider-active-banner__copy",
                        span { class: "eyebrow", "Active delivery run · {active_run.distance_meters as f64 / 1000.0:.1} km" }
                        strong { "#{short_id(&active_run.id)} · {suki_shared::addresses::display_address_text(&active_run.address)}" }
                        if active_run.is_cod() && active_run.payment_status == "cod_pending" {
                            span {
                                class: "rider-meta-chip rider-meta-chip--cod",
                                "Collect {peso(active_run.final_goods_centavos.unwrap_or(active_run.goods_subtotal_centavos) + active_run.delivery_fee_centavos)} cash"
                            }
                        } else {
                            span { class: "rider-meta-chip rider-meta-chip--paid", "Prepaid · No cash to collect" }
                        }
                    }
                    div { class: "rider-active-banner__actions",
                        a {
                            class: "rider-nav-btn",
                            href: "{nav_url}",
                            target: "_blank",
                            rel: "noopener noreferrer",
                            "Navigate"
                        }
                        button {
                            class: "primary rider-active-banner__btn",
                            onclick: {
                                let run_id = active_run.id.clone();
                                move |_| {
                                    crate::navigate(state, Page::Orders, Some(run_id.clone()));
                                }
                            },
                            "Open run"
                        }
                    }
                }
            }

            if !out_for_delivery.is_empty() {
                RiderGpsBanner { orders: out_for_delivery.clone() }
            }

            if !notice().is_empty() {
                p { class: "notice", role: "status", "{notice}" }
            }

            div { class: "search-row rider-search",
                span { class: "search-icon", aria_hidden: "true", "⌕" }
                input {
                    aria_label: "Search assigned deliveries",
                    placeholder: "Search order ID or Davao barangay…",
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

            div { class: "order-tabs rider-filters", role: "group", aria_label: "Filter deliveries",
                button { aria_pressed: filter() == "active", onclick: move |_| filter.set("active"), "Active ({active_pickups + out_for_delivery.len()})" }
                button { aria_pressed: filter() == "pickup", onclick: move |_| filter.set("pickup"), "Pickup & shop ({active_pickups})" }
                button { aria_pressed: filter() == "delivery", onclick: move |_| filter.set("delivery"), "Out for delivery ({out_for_delivery.len()})" }
                button { aria_pressed: filter() == "done", onclick: move |_| filter.set("done"), "Delivered ({completed_count})" }
                button { aria_pressed: filter() == "all", onclick: move |_| filter.set("all"), "All ({all_orders.len()})" }
            }

            match &*orders.read() {
                None if cached_orders().is_none() => rsx! { p { class: "empty", role: "status", "Loading assigned deliveries…" } },
                Some(Err(e)) if cached_orders().is_none() => rsx! {
                    RetryPanel {
                        message: user_error_hint(e).to_owned(),
                        busy: orders_loading,
                        onretry: move |_| orders.restart(),
                    }
                },
                _ => rsx! {
                    if let Some(Err(e)) = &*orders.read() {
                        RetryPanel {
                            message: format!("Could not refresh deliveries: {}", user_error_hint(e)),
                            busy: orders_loading,
                            onretry: move |_| orders.restart(),
                        }
                    }
                    if visible.is_empty() {
                        div { class: "empty state-empty rider-empty-box",
                            span { class: "empty-icon", "🛵" }
                            h2 { "No deliveries match this view" }
                            p { "Assigned Bankerohan market orders will appear here as soon as dispatch assigns them to your account." }
                        }
                    } else {
                        div { class: "rider-queue",
                            for order in visible {
                                RiderOrderCard {
                                    key: "{order.id}",
                                    order: order.clone(),
                                    onopen: move |id: String| {
                                        crate::navigate(state, Page::Orders, Some(id));
                                    },
                                    onupdated: move |msg: String| {
                                        notice.set(msg);
                                        orders.restart();
                                    },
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
fn RiderGpsBanner(orders: Vec<Order>) -> Element {
    let api = use_context::<Api>();
    let mut selected_id = use_signal(|| orders.first().map(|o| o.id.clone()).unwrap_or_default());
    let mut sharing = use_signal(|| false);
    let mut status = use_signal(|| "Live location is paused.".to_string());

    let location_api = api.clone();
    use_resource(move || {
        let active = sharing();
        let order_id = selected_id();
        let api = location_api.clone();
        async move {
            if !active || order_id.is_empty() {
                return;
            }
            let source = match crate::gps::Source::new() {
                Ok(source) => source,
                Err(error) => {
                    status.set(error);
                    sharing.set(false);
                    return;
                }
            };
            let mut sender = api.location_sender(&order_id);
            let mut reconnects = 0_u8;
            const BACKOFF_MS: [u32; 3] = [2_000, 4_000, 8_000];
            loop {
                match source.position().await {
                    Ok(position) => {
                        let Ok(body) = serde_json::to_string(&position) else {
                            status.set("Could not encode GPS update.".into());
                            sharing.set(false);
                            break;
                        };
                        if sender.unbounded_send(body).is_err() {
                            if let Some(&wait_ms) = BACKOFF_MS.get(reconnects as usize) {
                                reconnects += 1;
                                status.set(format!(
                                    "Tracking interrupted—reconnecting ({reconnects}/3)…"
                                ));
                                delay(wait_ms).await;
                                sender = api.location_sender(&order_id);
                                continue;
                            }
                            status.set("Tracking disconnected. Tap to resume.".into());
                            sharing.set(false);
                            break;
                        }
                        reconnects = 0;
                        status.set(format!(
                            "Broadcasting live GPS for #{}.",
                            short_id(&order_id)
                        ));
                    }
                    Err(error) => status.set(error),
                }
                delay(5_000).await;
            }
        }
    });

    rsx! {
        section {
            class: if sharing() { "panel rider-gps-card is-live" } else { "panel rider-gps-card" },
            aria_label: "Live delivery GPS",
            div { class: "line",
                div {
                    div { class: "rider-gps-head",
                        span { class: if sharing() { "rider-gps-dot is-live" } else { "rider-gps-dot" }, aria_hidden: "true" }
                        span { class: "eyebrow", "Live GPS tracking" }
                    }
                    h2 { "Share rider location" }
                }
                button {
                    class: if sharing() { "rider-gps-btn" } else { "primary rider-gps-btn" },
                    onclick: move |_| {
                        let next = !sharing();
                        sharing.set(next);
                        status.set(if next {
                            "Requesting device location…".into()
                        } else {
                            "Live location paused.".into()
                        });
                    },
                    if sharing() { "Pause GPS" } else { "Start GPS" }
                }
            }
            if orders.len() > 1 {
                label {
                    "Active delivery"
                    select {
                        disabled: sharing(),
                        value: "{selected_id}",
                        onchange: move |e| selected_id.set(e.value()),
                        for o in &orders {
                            option { key: "{o.id}", value: "{o.id}", "#{short_id(&o.id)} · {o.address}" }
                        }
                    }
                }
            }
            p { class: "muted rider-gps-status", role: "status", "{status}" }
        }
    }
}

#[component]
fn RiderOrderCard(
    order: Order,
    onopen: EventHandler<String>,
    onupdated: EventHandler<String>,
) -> Element {
    let api = use_context::<Api>();
    let busy = use_signal(|| false);
    let mut error = use_signal(String::new);

    let next_step = match order.status.as_str() {
        "paid" | "confirmed" => Some(("shopping", "Start market pickup")),
        "ready_for_delivery" => Some(("out_for_delivery", "Start delivery")),
        "out_for_delivery" if order.payment_status != "cod_pending" => {
            Some(("delivered", "Mark delivered"))
        }
        "delivered" if order.vendor_id.is_none() => Some(("completed", "Complete order")),
        _ => None,
    };

    let order_id = order.id.clone();
    let open_id = order.id.clone();
    let total_due = order
        .final_goods_centavos
        .unwrap_or(order.goods_subtotal_centavos)
        + order.delivery_fee_centavos;
    let km = order.distance_meters as f64 / 1000.0;
    let step_idx = status_step_index(&order.status);

    rsx! {
        article { class: "panel rider-card",
            div { class: "rider-card-top",
                span { class: "rider-order-code", "#{short_id(&order.id)}" }
                span { class: status_pill_class(&order.status), "{status_label(&order.status)}" }
            }
            h3 { class: "rider-card-addr", "{suki_shared::addresses::display_address_text(&order.address)}" }

            if order.status != "canceled" {
                div { class: "rider-mini-steps", aria_label: "Order progress",
                    for (idx, step_name) in ["Assigned", "Pickup", "En route", "Delivered"].iter().enumerate() {
                        div {
                            key: "{step_name}",
                            class: if order.status == "completed" || idx < step_idx {
                                "rider-mini-step is-done"
                            } else if idx == step_idx {
                                "rider-mini-step is-current"
                            } else {
                                "rider-mini-step"
                            },
                            span { class: "rider-mini-bar" }
                            small { "{step_name}" }
                        }
                    }
                }
            }

            div { class: "rider-meta",
                if order.is_cod() && order.payment_status == "cod_pending" {
                    span { class: "rider-meta-chip rider-meta-chip--cod", "Collect {peso(total_due)} cash" }
                } else if order.is_cod() {
                    span { class: "rider-meta-chip rider-meta-chip--paid", "COD collected" }
                } else if order.payment_status == "paid" {
                    span { class: "rider-meta-chip rider-meta-chip--paid", "Prepaid · GCash" }
                } else {
                    span { class: "rider-meta-chip", "GCash · {status_label(&order.payment_status)}" }
                }
                span { class: "rider-meta-chip", "{km:.1} km" }
                if let Some(grams) = order.weight_grams {
                    span { class: "rider-meta-chip", "{grams as f64 / 1000.0:.1} kg" }
                }
                span { class: "rider-meta-chip", "Fee {peso(order.delivery_fee_centavos)}" }
                span { class: "rider-meta-chip rider-meta-chip--total", "Total {peso(total_due)}" }
            }

            div { class: "rider-next-box",
                span { class: "rider-next-label", "{next_action_hint(&order)}" }
                small { class: "muted", "Updated {davao_date(order.updated_at)} PHT" }
            }

            if !error().is_empty() {
                p { role: "alert", "{error}" }
            }

            div { class: "rider-actions",
                if let Some((next_status, label)) = next_step {
                    button {
                        class: "primary",
                        disabled: busy(),
                        onclick: move |_| {
                            let Some(lease) = BusyLease::try_enter(busy) else {
                                return;
                            };
                            let api = api.clone();
                            let id = order_id.clone();
                            let next = next_status.to_string();
                            error.set(String::new());
                            spawn(async move {
                                let _lease = lease;
                                let res = api
                                    .send::<serde_json::Value, _>(
                                        Method::PATCH,
                                        &format!("/orders/{id}/status"),
                                        &Status { status: next.clone() },
                                    )
                                    .await;
                                match res {
                                    Ok(_) => onupdated.call(format!(
                                        "Order #{} updated to {}.",
                                        short_id(&id),
                                        status_label(&next)
                                    )),
                                    Err(e) => {
                                        if matches!(e.kind, FailureKind::Conflict) {
                                            onupdated.call(format!(
                                                "Order #{} changed on the server; queue refreshed.",
                                                short_id(&id)
                                            ));
                                        }
                                        error.set(user_error_hint(&e).to_owned());
                                    }
                                }
                            });
                        },
                        if busy() { "Updating…" } else { "{label}" }
                    }
                }
                button {
                    class: "rider-open-btn",
                    disabled: busy(),
                    onclick: move |_| onopen.call(open_id.clone()),
                    "Open workspace"
                }
            }
        }
    }
}

fn short_id(id: &str) -> String {
    id.chars().take(8).collect()
}

fn status_label(status: &str) -> String {
    status.replace('_', " ")
}

fn status_step_index(status: &str) -> usize {
    match status {
        "paid" | "confirmed" => 0,
        "shopping" | "price_adjustment" | "ready_for_delivery" => 1,
        "out_for_delivery" => 2,
        "delivered" | "completed" => 3,
        _ => 0,
    }
}

fn status_pill_class(status: &str) -> &'static str {
    match status {
        "out_for_delivery" | "ready_for_delivery" => "badge rider-status rider-status--accent",
        "shopping" | "price_adjustment" => "badge rider-status rider-status--warn",
        "delivered" | "completed" => "badge rider-status rider-status--ok",
        "canceled" => "badge rider-status rider-status--danger",
        _ => "badge rider-status",
    }
}

fn next_action_hint(order: &Order) -> &'static str {
    match order.status.as_str() {
        "paid" | "confirmed" => "Next: Start market pickup",
        "shopping" => "Next: Reconcile stall purchases",
        "ready_for_delivery" => "Next: Start delivery run",
        "out_for_delivery" if order.is_cod() && order.payment_status == "cod_pending" => {
            "Next: Collect COD & mark delivered"
        }
        "out_for_delivery" => "Next: Deliver to customer",
        "delivered" if order.vendor_id.is_some() => "Next: Record vendor settlement",
        "delivered" => "Next: Complete order",
        "completed" => "Completed",
        "canceled" => "Canceled",
        _ => "Open workspace",
    }
}
