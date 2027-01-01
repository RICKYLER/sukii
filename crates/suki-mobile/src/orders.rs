use crate::{
    Api, Page, State,
    api::{Live, delay},
    icons, now,
    resilience::{
        BusyLease, PaymentFailureAction, RetryPanel, classify_payment_failure, user_error_hint,
    },
};
use dioxus::{html::FileData, prelude::*};
use futures_util::{FutureExt, StreamExt};
use reqwest::Method;
use suki_shared::{
    Acknowledged,
    auth::Role,
    orders::{Decision, Order, OrderDetail, Status},
    payments::{Evidence, EvidenceResult},
    pricing::peso,
    realtime::{
        ChatMessage, CourierLocation, LocationSnapshot, MessageInput, OrderEvent, Position,
        PositionResult,
    },
    snapshots::OrderSnapshot,
};

#[component]
pub fn OrderList(messages_only: bool) -> Element {
    let api = use_context::<Api>();
    let state = use_context::<State>();
    let mut orders = use_signal(Vec::<Order>::new);
    let mut loaded = use_signal(|| false);
    let mut error = use_signal(String::new);
    let mut loading = use_signal(|| true);
    let refreshing = use_signal(|| false);
    let mut search = use_signal(String::new);
    let mut filter = use_signal(|| "all");
    let signed_in = state.account.read().is_some();
    let rider = state
        .account
        .read()
        .as_ref()
        .is_some_and(|u| u.has_role(Role::Rider));
    let list_api = api.clone();
    let load = move |silent: bool| {
        let target_flag = if silent { refreshing } else { loading };
        let Some(lease) = BusyLease::try_enter(target_flag) else {
            return;
        };
        let api = list_api.clone();
        spawn(async move {
            let _lease = lease;
            match api.get("/orders").await {
                Ok(items) => {
                    orders.set(items);
                    loaded.set(true);
                    error.set(String::new());
                }
                Err(failure) => error.set(user_error_hint(&failure).to_owned()),
            }
        });
    };
    let first = load.clone();
    use_effect(move || {
        if state.account.read().is_some() {
            first(false);
        } else {
            loading.set(false);
        }
    });
    let sync_load = load.clone();
    let mut last_orders_epoch = use_signal(|| (state.orders_epoch)());
    use_effect(move || {
        let epoch = (state.orders_epoch)();
        if epoch > *last_orders_epoch.peek() {
            last_orders_epoch.set(epoch);
            if state.account.peek().is_some() {
                sync_load(true);
            }
        }
    });
    let term = search().trim().to_lowercase();
    let visible = orders
        .read()
        .iter()
        .filter(|order| {
            let matches_search =
                order.id.to_lowercase().contains(&term) || label(&order.status).contains(&term);
            let matches_filter = match filter() {
                "active" => !matches!(
                    order.status.as_str(),
                    "completed" | "delivered" | "canceled"
                ),
                "delivered" => matches!(order.status.as_str(), "delivered" | "completed"),
                "canceled" => order.status == "canceled",
                _ => true,
            };
            matches_search && matches_filter
        })
        .cloned()
        .collect::<Vec<_>>();
    let refresh_load = load.clone();
    let retry_init_load = load.clone();
    let retry_refresh_load = load.clone();
    rsx! {
        section { class: "orders-page",
            div { class: "page-title",
                div { p { class: "eyebrow", if messages_only { "KEEP IN TOUCH" } else { "YOUR MARKET JOURNEY" } }
                    h1 { if messages_only { "Messages" } else if rider { "Assigned deliveries" } else { "My orders" } }
                }
                if signed_in {
                    div { class: "actions",
                        if (state.live_connected)() {
                            span {
                                class: "badge",
                                style: "margin: 0; font-size: .72rem; padding: .22rem .55rem;",
                                "Live"
                            }
                        }
                        button { class: "quiet refresh-link", disabled: loading(), onclick: move |_| refresh_load(false),
                            icons::RefreshIcon {}
                            span { "Refresh" }
                        }
                    }
                }
            }
            if messages_only { p { class: "page-description", "Choose an order to open its conversation with the people helping you." } }
            if !signed_in {
                div { class: "empty state-empty",
                    span { class: "empty-icon",
                        if messages_only { icons::ChatBubbleIcon {} } else { icons::ReceiptIcon {} }
                    }
                    h2 { "Let’s get you signed in" }
                    p { if messages_only { "Your order conversations will appear here." } else { "Sign in to see your orders and follow their progress." } }
                    button { class: "primary", onclick: move |_| crate::navigate(state, crate::Page::Account, None), "Sign in" }
                }
            } else if loading() && !loaded() {
                div { class: "order-cards", role: "status", aria_label: "Loading orders",
                    for idx in 0..3 {
                        div { key: "order-skel-{idx}", class: "skeleton-row shimmer" }
                    }
                }
            } else if !(error)().is_empty() && !loaded() {
                RetryPanel {
                    message: error(),
                    busy: loading(),
                    onretry: move |_| retry_init_load(false),
                }
            } else {
                if !(error)().is_empty() {
                    RetryPanel {
                        message: format!("Could not refresh orders: {}", error()),
                        busy: loading() || refreshing(),
                        onretry: move |_| retry_refresh_load(false),
                    }
                }
                if !messages_only {
                    div { class: "search-row order-search",
                        span { class: "search-icon", aria_hidden: "true", icons::SearchIcon {} }
                        input { r#type: "search", aria_label: "Search orders", placeholder: "Search by order ID or status…", value: "{search}", oninput: move |e| search.set(e.value()) }
                        if !search().is_empty() {
                            button {
                                r#type: "button",
                                class: "search-clear",
                                aria_label: "Clear search",
                                onclick: move |_| search.set(String::new()),
                                icons::CloseIcon {}
                            }
                        }
                    }
                    div { class: "order-tabs", aria_label: "Filter orders",
                        for (value, title) in [("all", "All"), ("active", "In progress"), ("delivered", "Delivered"), ("canceled", "Canceled")] {
                            button { key: "{value}", aria_pressed: filter() == value, onclick: move |_| filter.set(value), "{title}" }
                        }
                    }
                }
                if visible.is_empty() {
                    div { class: "empty state-empty",
                        span { class: "empty-icon",
                            if messages_only { icons::ChatBubbleIcon {} } else { icons::ReceiptIcon {} }
                        }
                        h2 { if messages_only { "No conversations yet" } else { "Nothing here yet" } }
                        p { if messages_only { "When you place an order, you can chat with your market team here." } else { "Your orders will appear here as they make their way to you." } }
                        if !rider && !messages_only { button { class: "primary", onclick: move |_| crate::navigate(state, crate::Page::Market, None), "Explore the market" } }
                    }
                } else {
                    div { class: "order-cards",
                        for order in visible {
                            {
                                let tone = status_tone(&order.status);
                                rsx! {
                                    button { class: "order-link", key: "{order.id}",
                                        onclick: move |_| crate::navigate(state, (state.page)(), Some(order.id.clone())),
                                        span { class: "order-mark",
                                            if messages_only { icons::ChatBubbleIcon {} } else { icons::ReceiptIcon {} }
                                        }
                                        span { class: "order-copy",
                                            strong { "Order #{short(&order.id)}" }
                                            span { class: "status-pill status-pill--{tone}", "{label(&order.status)}" }
                                        }
                                        if !messages_only { strong { class: "order-total tnum", "{peso(order.estimated_total_centavos)}" } }
                                        span { class: "order-chevron", aria_hidden: "true", icons::ChevronRightIcon {} }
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
pub fn OrderScreen(id: String) -> Element {
    let api = use_context::<Api>();
    let state = use_context::<State>();
    let detail = use_signal(|| None::<OrderDetail>);
    let mut messages = use_signal(Vec::<ChatMessage>::new);
    let mut location = use_signal(|| None::<CourierLocation>);
    let mut connection = use_signal(|| "Connecting…");
    let mut problem = use_signal(String::new);
    let mut terminal_access = use_signal(|| false);
    let retrying = use_signal(|| false);
    let path = format!("/orders/{id}");
    let stream_path = path.clone();
    let stream_api = api.clone();
    use_future(move || {
        let api = stream_api.clone();
        let path = stream_path.clone();
        let id = id.clone();
        async move {
            let mut cursor = 0;
            let mut backoff = 1000;
            loop {
                connection.set("Connecting…");
                if state.account.peek().is_some() {
                    let _ = api.ensure_fresh_session().await;
                }
                let mut events = api.events(&id);
                match snapshot(&api, &path, detail, location, problem).await {
                    Access::Denied => {
                        messages.write().clear();
                        terminal_access.set(true);
                        connection.set("Session unavailable");
                        return;
                    }
                    Access::Retry | Access::Ready => {
                        terminal_access.set(false);
                    }
                }
                if let Access::Denied = catch_up(&api, &path, &mut cursor, messages, problem).await
                {
                    terminal_access.set(true);
                    connection.set("Session unavailable");
                    return;
                }
                let mut tick = Box::pin(delay(10_000).fuse());
                loop {
                    let next = events.next().fuse();
                    futures_util::pin_mut!(next);
                    let event = futures_util::select! {
                        item = next => item,
                        () = tick => Some(Live::Event(OrderEvent::Resync)),
                    };
                    let Some(event) = event else {
                        break;
                    };
                    match event {
                        Live::Connected => {
                            connection.set("Live");
                            backoff = 1000;
                            if let Access::Denied =
                                catch_up(&api, &path, &mut cursor, messages, problem).await
                            {
                                terminal_access.set(true);
                                connection.set("Session unavailable");
                                return;
                            }
                        }
                        Live::Event(event) => {
                            if !matches!(event, OrderEvent::Resync) {
                                connection.set("Live");
                                backoff = 1000;
                            }
                            match event {
                                OrderEvent::Message { message } => {
                                    if push_chat_message(messages, Some(&mut cursor), *message)
                                        .is_err()
                                    {
                                        problem
                                            .set("Chat message failed its integrity check.".into());
                                    }
                                }
                                OrderEvent::Location(position) => {
                                    if detail
                                        .peek()
                                        .as_ref()
                                        .is_some_and(|d| d.order.status == "out_for_delivery")
                                    {
                                        location.set(Some(position));
                                    } else {
                                        snapshot(&api, &path, detail, location, problem).await;
                                    }
                                }
                                OrderEvent::Status { .. } | OrderEvent::Resync => {
                                    if let Access::Denied =
                                        snapshot(&api, &path, detail, location, problem).await
                                    {
                                        messages.write().clear();
                                        terminal_access.set(true);
                                        connection.set("Session unavailable");
                                        return;
                                    }
                                    if let Access::Denied =
                                        catch_up(&api, &path, &mut cursor, messages, problem).await
                                    {
                                        terminal_access.set(true);
                                        connection.set("Session unavailable");
                                        return;
                                    }
                                    tick = Box::pin(delay(10_000).fuse());
                                }
                            }
                        }
                    }
                }
                connection.set("Reconnecting…");
                delay(backoff).await;
                backoff = (backoff * 2).min(15_000);
            }
        }
    });
    let data = (detail)();
    let position = (location)();
    let user = (state.account)();
    let is_rider_only = user
        .as_ref()
        .is_some_and(|u| u.has_role(Role::Rider) && !u.has_role(Role::Admin));
    let shell_class = if is_rider_only {
        "rider-order-shell"
    } else {
        ""
    };
    let rider_total_due = data
        .as_ref()
        .map(|d| {
            d.order
                .final_goods_centavos
                .unwrap_or(d.order.goods_subtotal_centavos)
                + d.order.delivery_fee_centavos
        })
        .unwrap_or_default();
    let rider_nav_url = data
        .as_ref()
        .map(|d| {
            format!(
                "https://www.google.com/maps/dir/?api=1&destination={:.5},{:.5}",
                d.order.lat, d.order.lng
            )
        })
        .unwrap_or_default();
    let back_label = if (state.page)() == crate::Page::Messages {
        "← Back to messages"
    } else {
        "← All orders"
    };
    rsx! {
        div { class: "{shell_class}",
        button { class: "quiet rider-back-btn", onclick: move |_| crate::navigate(state, (state.page)(), None), "{back_label}" }
        if !(problem)().is_empty() {
            if terminal_access() {
                div { class: "notice retry-row", role: "alert",
                    span { "{problem}" }
                    button {
                        r#type: "button",
                        onclick: move |_| crate::navigate(state, Page::Account, None),
                        "Account"
                    }
                }
            } else {
                RetryPanel {
                    message: problem(),
                    busy: retrying(),
                    onretry: {
                        let api = api.clone();
                        let path = path.clone();
                        move |_| {
                            let Some(lease) = BusyLease::try_enter(retrying) else { return; };
                            let (api, path) = (api.clone(), path.clone());
                            spawn(async move {
                                let _lease = lease;
                                if let Access::Denied =
                                    snapshot(&api, &path, detail, location, problem).await
                                {
                                    terminal_access.set(true);
                                    connection.set("Session unavailable");
                                }
                            });
                        }
                    }
                }
            }
        }
        if let Some(data) = data {
            div { class: "order-detail-grid",
                div { style: "display: grid; gap: 1rem;",
                    if is_rider_only {
                        section { class: "panel rider-order-summary",
                            div { class: "rider-card-top",
                                span { class: "rider-order-code", "ORDER #{short(&data.order.id)}" }
                                strong { class: "badge", "{label(&data.order.status)}" }
                            }
                            h1 { class: "rider-order-title", "{suki_shared::addresses::display_address_text(&data.order.address)}" }
                            if data.order.status != "canceled" {
                                div { class: "rider-mini-steps", aria_label: "Order progress",
                                    for (idx, step_name) in ["Assigned", "Pickup", "En route", "Delivered"].iter().enumerate() {
                                        div {
                                            key: "{step_name}",
                                            class: if data.order.status == "completed" || idx < rider_step_index(&data.order.status) {
                                                "rider-mini-step is-done"
                                            } else if idx == rider_step_index(&data.order.status) {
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
                                if data.order.is_cod() && data.order.payment_status == "cod_pending" {
                                    span { class: "rider-meta-chip rider-meta-chip--cod", "Collect {peso(rider_total_due)} cash" }
                                } else if data.order.is_cod() {
                                    span { class: "rider-meta-chip rider-meta-chip--paid", "COD collected" }
                                } else if data.order.payment_status == "paid" {
                                    span { class: "rider-meta-chip rider-meta-chip--paid", "Prepaid · GCash" }
                                } else {
                                    span { class: "rider-meta-chip", "GCash · {label(&data.order.payment_status)}" }
                                }
                                span { class: "rider-meta-chip", "{data.order.distance_meters as f64 / 1000.0:.1} km" }
                                if let Some(grams) = data.order.weight_grams {
                                    span { class: "rider-meta-chip", "{grams as f64 / 1000.0:.1} kg" }
                                }
                                span { class: "rider-meta-chip", "Fee {peso(data.order.delivery_fee_centavos)}" }
                                span { class: "rider-meta-chip rider-meta-chip--total", "Total {peso(rider_total_due)}" }
                            }
                            div { class: "rider-summary-actions",
                                a {
                                    class: "rider-nav-btn",
                                    href: "{rider_nav_url}",
                                    target: "_blank",
                                    rel: "noopener noreferrer",
                                    "Navigate in Maps"
                                }
                            }
                        }
                        if let Some(account) = user.clone() {
                            crate::staff::StaffOrder { data: data.clone(), account, detail }
                        }
                        if user.as_ref().is_some_and(|u| {
                            data.order.courier_id.as_deref() == Some(&u.id)
                                && !matches!(data.order.status.as_str(), "delivered" | "completed" | "canceled")
                        }) {
                            crate::tracking::LiveMap { order: data.order.clone(), location }
                        }
                        if data.order.status == "out_for_delivery"
                            && user.as_ref().is_some_and(|u| data.order.courier_id.as_deref() == Some(&u.id))
                        {
                            section { class: "panel rider-gps-panel",
                                div { class: "line",
                                    h2 { "Live courier GPS" }
                                    small { "{connection}" }
                                }
                                if let Some(position) = position.clone() {
                                    p { class: "muted", "Last pin: {position.lat:.5}, {position.lng:.5} · {davao_date(position.reported_at)}"
                                        if now() - position.reported_at > 15 { " (stale)" }
                                    }
                                } else {
                                    p { class: "muted", "Waiting for your first GPS broadcast." }
                                }
                                CourierReport { path: path.clone() }
                            }
                        }
                    } else {
                        section { class: "panel",
                            p { class: "eyebrow", "MARKET ORDER" }
                            div { class: "line", style: "border: 0; padding: 0;",
                                h1 { "Order #{short(&data.order.id)}" }
                                span { class: "status-pill status-pill--{status_tone(&data.order.status)}", "{label(&data.order.status)}" }
                            }
                            if data.order.status != "canceled" {
                                div { class: "cust-steps", aria_label: "Delivery progress",
                                    for (idx, step_name) in ["Placed", "Confirmed", "Shopping", "On the way", "Delivered"].iter().enumerate() {
                                        div {
                                            key: "{step_name}",
                                            class: if data.order.status == "completed" || idx < customer_step_index(&data.order.status) {
                                                "cust-step is-done"
                                            } else if idx == customer_step_index(&data.order.status) {
                                                "cust-step is-current"
                                            } else {
                                                "cust-step"
                                            },
                                            span { class: "cust-step-bar" }
                                            small { "{step_name}" }
                                        }
                                    }
                                }
                            }
                            if data.snapshot.is_none() {
                                p { class: "muted", "{suki_shared::addresses::display_address_text(&data.order.address)}" }
                                for item in data.items.iter() {
                                    div { class: "line", key: "{item.id}",
                                        span { "{item.name} × {quantity(item.quantity_milli)} {item.unit}" }
                                        strong { class: "tnum", "{peso(item.estimated_cost_centavos)}" }
                                    }
                                }
                                div { class: "line", span { "Estimated goods" } strong { class: "tnum", "{peso(data.order.goods_subtotal_centavos)}" } }
                                div { class: "line", span { "Delivery" } strong { class: "tnum", "{peso(data.order.delivery_fee_centavos)}" } }
                                div { class: "line totals", span { "Estimated total" } strong { class: "tnum", "{peso(data.order.estimated_total_centavos)}" } }
                            }
                            if let Some(final_goods) = data.order.final_goods_centavos {
                                p { class: "tnum", "Final goods: {peso(final_goods)}" }
                            }
                        }
                    }
                    if let Some(snapshot) = &data.snapshot {
                        if is_rider_only {
                            details { class: "panel rider-disclosure",
                                summary { "Order items & checkout receipt ({data.items.len()} items)" }
                                CheckoutReceipt { snapshot: snapshot.clone(), order_id: data.order.id.clone(), payment_status: data.order.payment_status.clone() }
                            }
                        } else {
                            CheckoutReceipt { snapshot: snapshot.clone(), order_id: data.order.id.clone(), payment_status: data.order.payment_status.clone() }
                        }
                    }
                    if !is_rider_only {
                        Payment { data: data.clone(), path: path.clone(), detail }
                    }
                    if user.as_ref().is_some_and(|account| account.has_role(Role::Customer)) {
                        OrderEvidenceUpload { order_id: data.order.id.clone() }
                    }
                    if !is_rider_only
                        && let Some(account) = user.clone().filter(|u| u.has_role(Role::Admin) || u.has_role(Role::Rider))
                    {
                        crate::staff::StaffOrder { data: data.clone(), account, detail }
                    }
                    if user.as_ref().is_some_and(|u| u.has_role(Role::Customer))
                        && matches!(data.order.status.as_str(), "awaiting_payment" | "payment_verification" | "paid" | "confirmed")
                        && !data.payments.iter().any(|p| p.status == "under_verification")
                    {
                        CancelOrder { path: path.clone(), detail }
                    }
                    if user.as_ref().is_some_and(|u| u.has_role(Role::Customer)) {
                        for row in data.adjustments.iter().filter(|row| row.3 == "pending") {
                            Approval { key: "{row.0}", detail, path: path.clone(),
                                endpoint: format!("{path}/adjustments/{}", row.0),
                                title: format!("Spending approval: {}", peso(row.1)), description: row.2.clone() }
                        }
                        for row in data.substitutions.iter().filter(|row| row.5 == "pending") {
                            Approval { key: "{row.0}", detail, path: path.clone(),
                                endpoint: format!("{path}/substitutions/{}", row.0),
                                title: format!("Substitute: {}", row.2),
                                description: format!("{} at {} per unit", quantity(row.3), peso(row.4)) }
                        }
                    }
                    if is_rider_only {
                        details { class: "panel rider-disclosure",
                            summary { "Delivery timeline ({data.history.len()} events)" }
                            ol { class: "timeline",
                                for (index, (status, _, timestamp)) in data.history.iter().enumerate() {
                                    li { key: "{index}", strong { "{label(status)}" } small { class: "muted", " · {davao_date(*timestamp)}" } }
                                }
                            }
                        }
                    } else {
                        section { class: "panel",
                            div { class: "line", style: "border: 0; padding: 0;",
                                h2 { "Delivery timeline" }
                                span { class: if connection() == "Live" { "pill-tag ok" } else { "pill-tag warn" }, "{connection}" }
                            }
                            ol { class: "timeline",
                                for (index, (status, _, timestamp)) in data.history.iter().enumerate() {
                                    li { key: "{index}", strong { "{label(status)}" } small { class: "muted", " · {davao_date(*timestamp)}" } }
                                }
                            }
                            if data.order.status == "out_for_delivery" {
                                if let Some(position) = position {
                                    p { class: "tnum", "Courier location: {position.lat:.5}, {position.lng:.5}" }
                                    p { class: "muted", "Reported {davao_date(position.reported_at)}"
                                        if now() - position.reported_at > 15 { " · Last report is stale" }
                                    }
                                } else {
                                    p { class: "muted", "Waiting for a courier location report." }
                                }
                                if user.as_ref().is_some_and(|u| data.order.courier_id.as_deref() == Some(&u.id) && (u.has_role(Role::Rider) || u.has_role(Role::Admin))) {
                                    CourierReport { path: path.clone() }
                                }
                            }
                        }
                    }
                    if !is_rider_only && user.as_ref().is_some_and(|u| {
                        (u.has_role(Role::Customer) && data.order.status == "out_for_delivery")
                            || (u.has_role(Role::Rider)
                                && data.order.courier_id.as_deref() == Some(&u.id)
                                && !matches!(data.order.status.as_str(), "delivered" | "completed" | "canceled"))
                    }) {
                        crate::tracking::LiveMap { order: data.order.clone(), location }
                    }
                    if user.as_ref().is_some_and(|u| u.has_role(Role::Customer)) && matches!(data.order.status.as_str(), "delivered" | "completed") && data.order.delivered_at.is_some() {
                        crate::tracking::Reviews { order: data.order.clone() }
                    }
                }
                div { class: "sticky-col",
                    Chat { path, messages, status: connection().to_string() }
                }
            }
        } else if (problem)().is_empty() {
            p { "Loading order…" }
        }
        }
    }
}

#[component]
fn OrderEvidenceUpload(order_id: String) -> Element {
    let api = use_context::<Api>();
    let mut caption = use_signal(String::new);
    let mut photo = use_signal(|| None::<FileData>);
    let busy = use_signal(|| false);
    let mut message = use_signal(String::new);
    let mut is_error = use_signal(|| false);
    rsx! {
        section { class: "panel",
            p { class: "eyebrow", "ORDER SUPPORT" }
            h2 { "Report an order issue" }
            p { "Attach a photo if an item is missing, damaged, or incorrect. Only authorized order participants and administrators can view this evidence." }
            form { onsubmit: move |event| {
                event.prevent_default();
                let Some(selected) = photo() else {
                    is_error.set(true);
                    message.set("Select a photo first.".into());
                    return;
                };
                let caption_text = caption().trim().to_owned();
                if caption_text.len() > 500 {
                    is_error.set(true);
                    message.set("Description must be no longer than 500 characters.".into());
                    return;
                }
                let Some(lease) = BusyLease::try_enter(busy) else { return; };
                is_error.set(false);
                message.set("Uploading evidence…".into());
                let api = api.clone();
                let order_id = order_id.clone();
                spawn(async move {
                    let _lease = lease;
                    let result = match selected.read_bytes().await {
                        Ok(bytes)
                            if !bytes.is_empty()
                                && bytes.len() <= suki_shared::catalog::MAX_PHOTO_BYTES =>
                        {
                            api.upload_order_evidence(&order_id, caption_text, bytes.to_vec()).await
                        }
                        Ok(_) => {
                            is_error.set(true);
                            message.set("Photo must be no larger than 5 MiB.".into());
                            return;
                        }
                        Err(_) => {
                            is_error.set(true);
                            message.set("Could not read the selected photo.".into());
                            return;
                        }
                    };
                    match result {
                        Ok(_) => {
                            caption.set(String::new());
                            photo.set(None);
                            is_error.set(false);
                            message.set("Order evidence uploaded.".into());
                        }
                        Err(error) => {
                            is_error.set(true);
                            message.set(user_error_hint(&error).to_owned());
                        }
                    }
                });
            },
                label { "What happened? (optional)"
                    textarea { disabled: busy(), maxlength: "500", value: "{caption}", oninput: move |event| caption.set(event.value()) }
                }
                label { class: "file-trigger",
                    span { class: "inline-icon-text",
                        if let Some(ref selected) = photo() {
                            icons::CheckIcon {}
                            "{selected.name()} · click to replace"
                        } else {
                            icons::UploadIcon {}
                            "Choose evidence photo (JPEG, PNG, WebP · max 5 MiB)"
                        }
                    }
                    input { class: "sr-file-input", r#type: "file", accept: "image/jpeg,image/png,image/webp", disabled: busy(), onchange: move |event| {
                        if busy() { return; }
                        let selected = event.files().into_iter().next();
                        if selected.as_ref().is_some_and(|file| file.size() > suki_shared::catalog::MAX_PHOTO_BYTES as u64) {
                            photo.set(None);
                            is_error.set(true);
                            message.set("Photo exceeds 5 MiB.".into());
                        } else {
                            photo.set(selected);
                            is_error.set(false);
                            message.set(String::new());
                        }
                    } }
                }
                if let Some(file) = photo() { p { "Selected: {file.name()}" } }
                button { class: "primary", disabled: busy(), if busy() { "Uploading…" } else { "Upload order evidence" } }
                if !message().is_empty() {
                    p { role: if is_error() { "alert" } else { "status" }, "{message}" }
                }
            }
        }
    }
}

pub(crate) enum Access {
    Ready,
    Retry,
    Denied,
}

async fn snapshot(
    api: &Api,
    path: &str,
    mut detail: Signal<Option<OrderDetail>>,
    mut location: Signal<Option<CourierLocation>>,
    mut problem: Signal<String>,
) -> Access {
    match api.get::<OrderDetail>(path).await {
        Ok(data) => {
            let active = data.order.status == "out_for_delivery";
            detail.set(Some(data));
            problem.set(String::new());
            if active {
                match api.get(&format!("{path}/location")).await {
                    Ok(LocationSnapshot::Report { position, .. }) => {
                        location.set(Some(position));
                    }
                    Ok(LocationSnapshot::Missing { .. }) => location.set(None),
                    Err(failure) if matches!(failure.status, Some(401 | 403 | 404)) => {
                        detail.set(None);
                        location.set(None);
                        problem.set(failure.to_string());
                        return Access::Denied;
                    }
                    Err(_) => location.set(None),
                }
            } else {
                location.set(None);
            }
            Access::Ready
        }
        Err(failure) => {
            problem.set(failure.to_string());
            if matches!(failure.status, Some(401 | 403 | 404)) {
                detail.set(None);
                location.set(None);
                Access::Denied
            } else {
                Access::Retry
            }
        }
    }
}

pub(crate) fn push_chat_message(
    mut messages: Signal<Vec<ChatMessage>>,
    cursor: Option<&mut i64>,
    message: ChatMessage,
) -> Result<(), &'static str> {
    if !message.is_legacy() && !message.valid_digest() {
        return Err("Chat message failed its integrity check.");
    }
    if let Some(c) = cursor {
        *c = (*c).max(message.id);
    }
    let mut list = messages.write();
    if list.iter().any(|existing| existing.id == message.id) {
        return Ok(());
    }
    let needs_sort = list.last().is_some_and(|last| last.id > message.id);
    list.push(message);
    if needs_sort {
        list.sort_by_key(|m| m.id);
    }
    Ok(())
}

pub(crate) async fn run_order_chat_stream(
    api: Api,
    id: String,
    messages: Signal<Vec<ChatMessage>>,
    mut connection: Signal<&'static str>,
    mut problem: Signal<String>,
) {
    let path = format!("/orders/{id}");
    let mut cursor = 0;
    let mut backoff = 1000;
    loop {
        connection.set("Connecting…");
        let _ = api.ensure_fresh_session().await;
        let mut events = api.events(&id);
        if let Access::Denied = catch_up(&api, &path, &mut cursor, messages, problem).await {
            connection.set("Session unavailable");
            return;
        }
        let mut tick = Box::pin(delay(10_000).fuse());
        loop {
            let next = events.next().fuse();
            futures_util::pin_mut!(next);
            let event = futures_util::select! {
                item = next => item,
                () = tick => Some(Live::Event(OrderEvent::Resync)),
            };
            let Some(event) = event else {
                break;
            };
            match event {
                Live::Connected => {
                    connection.set("Live");
                    backoff = 1000;
                    if let Access::Denied =
                        catch_up(&api, &path, &mut cursor, messages, problem).await
                    {
                        connection.set("Session unavailable");
                        return;
                    }
                }
                Live::Event(OrderEvent::Message { message }) => {
                    connection.set("Live");
                    backoff = 1000;
                    if let Err(msg) = push_chat_message(messages, Some(&mut cursor), *message) {
                        problem.set(msg.into());
                    }
                }
                Live::Event(OrderEvent::Resync | OrderEvent::Status { .. }) => {
                    if let Access::Denied =
                        catch_up(&api, &path, &mut cursor, messages, problem).await
                    {
                        connection.set("Session unavailable");
                        return;
                    }
                    tick = Box::pin(delay(10_000).fuse());
                }
                Live::Event(OrderEvent::Location(_)) => {}
            }
        }
        connection.set("Reconnecting…");
        delay(backoff).await;
        backoff = (backoff * 2).min(15_000);
    }
}

pub(crate) async fn catch_up(
    api: &Api,
    path: &str,
    cursor: &mut i64,
    mut messages: Signal<Vec<ChatMessage>>,
    mut problem: Signal<String>,
) -> Access {
    loop {
        match api
            .get::<Vec<ChatMessage>>(&format!("{path}/messages?after={cursor}"))
            .await
        {
            Ok(page) => {
                let count = page.len();
                for msg in page {
                    if let Err(err) = push_chat_message(messages, Some(cursor), msg) {
                        problem.set(err.into());
                        return Access::Retry;
                    }
                }
                if count < 200 {
                    return Access::Ready;
                }
            }
            Err(failure) => {
                problem.set(failure.to_string());
                if failure.is_terminal_access() {
                    messages.write().clear();
                    return Access::Denied;
                }
                return Access::Retry;
            }
        }
    }
}

#[component]
pub(crate) fn Chat(path: String, messages: Signal<Vec<ChatMessage>>, status: String) -> Element {
    let api = use_context::<Api>();
    let state = use_context::<State>();
    let mut text = use_signal(String::new);
    let busy = use_signal(|| false);
    let mut error = use_signal(String::new);
    let is_rider = state
        .account
        .read()
        .as_ref()
        .is_some_and(|u| u.has_role(Role::Rider));
    let mut last_count = use_signal(|| 0_usize);
    let current_user_id = state.account.read().as_ref().map(|a| a.id.clone());
    use_effect(move || {
        let count = messages.read().len();
        if count != *last_count.peek() {
            last_count.set(count);
            document::eval(
                "document.querySelectorAll('.chat').forEach(el => { el.scrollTop = el.scrollHeight; });",
            );
        }
    });
    rsx! {
        section { class: "panel",
            div { class: "line", style: "border: 0; padding: 0; margin-bottom: .65rem;",
                div {
                    p { class: "eyebrow", style: "margin-bottom: .15rem;", "LIVE CONVERSATION" }
                    h2 { style: "margin: 0;", "Order chat" }
                }
                span {
                    class: if status == "Live" { "pill-tag ok" } else { "pill-tag warn" },
                    "{status}"
                }
            }
            div { class: "chat", role: "log",
                if messages.read().is_empty() { p { class: "muted", "No messages yet. Say hello to coordinate your order." } }
                for message in messages.read().iter() {
                    article {
                        key: "{message.id}",
                        class: if current_user_id.as_deref() == Some(message.sender_id.as_str()) { "self" } else { "" },
                        strong { "{message.sender_name} · " if message.sender_role == "courier" { "rider" } else { "{message.sender_role}" } } small { class: "muted", "{davao_date(message.created_at)}" }
                        p { "{message.content}" }
                        if message.is_legacy() { small { "Historical message · no integrity hash" } }
                    }
                }
            }
            if is_rider {
                div { class: "rider-chat-chips", aria_label: "Quick replies",
                    for preset in ["At Bankerohan market now", "On the way to your pin", "Arrived outside"] {
                        button {
                            key: "{preset}",
                            r#type: "button",
                            class: "rider-chip-btn",
                            disabled: busy(),
                            onclick: move |_| text.set(preset.to_string()),
                            "{preset}"
                        }
                    }
                }
            }
            form { class: "chat-composer", onsubmit: move |event| {
                event.prevent_default();
                if text().trim().is_empty() { return; }
                let Some(lease) = BusyLease::try_enter(busy) else { return; };
                error.set(String::new());
                let body = MessageInput { content: text() };
                let api = api.clone();
                let endpoint = format!("{path}/messages");
                spawn(async move {
                    let _lease = lease;
                    match api.send::<OrderEvent, _>(Method::POST, &endpoint, &body).await {
                        Ok(OrderEvent::Message { message }) => {
                            text.set(String::new());
                            if let Err(msg) = push_chat_message(messages, None, *message) {
                                error.set(msg.into());
                            }
                        }
                        Ok(_) => text.set(String::new()),
                        Err(failure) => error.set(user_error_hint(&failure).to_owned()),
                    }
                });
            },
                textarea {
                    aria_label: "Message",
                    placeholder: "Write a message to your market team…",
                    disabled: busy(),
                    maxlength: "2000",
                    rows: "2",
                    value: "{text}",
                    oninput: move |e| text.set(e.value()),
                }
                button {
                    class: "primary chat-send-btn",
                    aria_label: "Send message",
                    disabled: busy() || text().trim().is_empty(),
                    icons::SendIcon {}
                    span { if busy() { "Sending…" } else { "Send" } }
                }
            }
            if !(error)().is_empty() { p { role: "alert", "{error}" } }
        }
    }
}

#[component]
fn CheckoutReceipt(snapshot: OrderSnapshot, order_id: String, payment_status: String) -> Element {
    let receipt = &snapshot.payload;
    let delivery = &receipt.delivery;
    let delivery_math_valid = delivery.distance_charge_centavos().is_some()
        && (delivery.weight_grams.is_none() || delivery.weight_charge_centavos().is_some());
    let valid = snapshot.valid_digest_for(&order_id) && delivery_math_valid;
    rsx! {
        section { class: "panel",
            h2 { "Checkout receipt" }
            if !valid {
                p { role: "alert", "This receipt failed its integrity check." }
            } else {
                strong { class: "badge", "Verified receipt" }
                p { "{suki_shared::addresses::display_address_text(&receipt.address)} · {davao_date(receipt.created_at)}" }
                for item in &receipt.items {
                    div { class: "line", key: "{item.item_id}",
                        span { "{item.name} · {item.vendor_name} · {quantity(item.quantity_milli)} {item.unit} × {peso(item.unit_price_centavos)}" }
                        strong { "{peso(item.line_total_centavos)}" }
                    }
                    small { "{item.unit_weight_grams} g per {item.unit}" }
                }
                div { class: "line", span { "Goods at checkout" } strong { "{peso(receipt.goods_subtotal_centavos)}" } }
                if let Some(distance_charge) = delivery.distance_charge_centavos() {
                    div { class: "line", span { "Road distance ({delivery.distance_meters} m)" } strong { "{peso(distance_charge)}" } }
                }
                if let Some(weight) = delivery.weight_grams {
                    if let Some(weight_charge) = delivery.weight_charge_centavos() {
                        div { class: "line", span { "Weight charge ({weight} g)" } strong { "{peso(weight_charge)}" } }
                    }
                    if let Some(floor) = delivery.floor_centavos {
                        div { class: "line", span { "Bankerohan minimum ({peso(floor)}) top-up" } strong { "{peso(delivery.floor_top_up_centavos)}" } }
                    }
                } else {
                    div { class: "line", span { "Legacy delivery base fee" } strong { "{peso(delivery.legacy_base_centavos)}" } }
                }
                div { class: "line", span { "Delivery fee" } strong { "{peso(delivery.total_centavos)}" } }
                div { class: "line totals", span { "Locked checkout total" } strong { "{peso(receipt.total_centavos)}" } }
                p { if receipt.payment_method == suki_shared::payments::PaymentMethod::CashOnDelivery { "Cash on delivery" } else { "GCash" }
                    " · Current payment status: {label(&payment_status)}"
                }
                details { summary { "Receipt fingerprint" } code { "{snapshot.snapshot_hash}" } }
            }
        }
    }
}

#[component]
fn Payment(data: OrderDetail, path: String, mut detail: Signal<Option<OrderDetail>>) -> Element {
    let api = use_context::<Api>();
    let state = use_context::<State>();
    let mut reference = use_signal(String::new);
    let busy = use_signal(|| false);
    let mut sync_pending = use_signal(|| false);
    let mut status_note = use_signal(String::new);
    let mut error = use_signal(String::new);
    let paid: i64 = data
        .payments
        .iter()
        .filter(|p| p.status == "paid")
        .filter_map(|p| p.received_amount_centavos)
        .sum();
    let due = data.order.authorized_goods_centavos + data.order.delivery_fee_centavos - paid;
    let can_pay = !data.order.is_cod()
        && due > 0
        && state
            .account
            .read()
            .as_ref()
            .is_some_and(|u| u.has_role(Role::Customer))
        && matches!(
            data.order.status.as_str(),
            "awaiting_payment" | "payment_verification" | "price_adjustment"
        )
        && !data
            .payments
            .iter()
            .any(|p| p.status == "under_verification");
    let qr = state
        .settings
        .read()
        .as_ref()
        .and_then(|settings| api.image(&settings.gcash_qr_url));
    rsx! {
        section { class: "panel",
            h2 { if data.order.is_cod() { "Cash on delivery" } else { "GCash payment" } }
            p { "Payment status: {label(&data.order.payment_status)}" }
            for payment in data.payments.iter() {
                div { class: "line", key: "{payment.id}", span { "Payment · {label(&payment.status)}" } strong { "{peso(payment.claimed_amount_centavos)}" } }
            }
            for (id, amount, status) in data.refunds.iter() {
                div { class: "line", key: "{id}", span { "Refund · {label(status)}" } strong { "{peso(*amount)}" } }
            }
            if data.order.is_cod() && data.order.payment_status == "cod_pending" {
                p { "Pay the assigned rider {peso(data.order.final_goods_centavos.unwrap_or(data.order.goods_subtotal_centavos) + data.order.delivery_fee_centavos)} at handoff." }
            }
            if !status_note().is_empty() {
                p { class: "notice", role: "status", "{status_note}" }
            }
            if sync_pending() {
                RetryPanel {
                    message: "Payment reference submitted; refresh to verify the latest order status.",
                    action_label: "Refresh status",
                    busy: busy(),
                    onretry: {
                        let api = api.clone();
                        let path = path.clone();
                        move |_| {
                            let Some(lease) = BusyLease::try_enter(busy) else { return; };
                            let (api, path) = (api.clone(), path.clone());
                            error.set(String::new());
                            spawn(async move {
                                let _lease = lease;
                                match api.get::<OrderDetail>(&path).await {
                                    Ok(data) => {
                                        detail.set(Some(data));
                                        reference.set(String::new());
                                        sync_pending.set(false);
                                        status_note.set("Payment status updated.".into());
                                    }
                                    Err(failure) => error.set(user_error_hint(&failure).to_owned()),
                                }
                            });
                        }
                    }
                }
            }
            if can_pay && !sync_pending() {
                if let Some(number) = &data.order.gcash_number {
                    p { "Transfer to this vendor's GCash number: " strong { "{number}" } }
                } else if let Some(qr) = qr {
                    img { class: "qr", src: "{qr}", alt: "Operator GCash payment QR" }
                }
                p { "Outstanding: {peso(due)}. Submit the reference after paying. The rider or an administrator will review it." }
                form {
                    onsubmit: move |event| {
                        event.prevent_default();
                        let Some(lease) = BusyLease::try_enter(busy) else { return; };
                        error.set(String::new());
                        status_note.set(String::new());
                        let api = api.clone();
                        let path = path.clone();
                        let evidence = Evidence { reference: reference(), amount_centavos: due };
                        spawn(async move {
                            let _lease = lease;
                            match api.send::<EvidenceResult, _>(Method::POST, &format!("{path}/payments"), &evidence).await {
                                Ok(_) => match api.get::<OrderDetail>(&path).await {
                                    Ok(data) => {
                                        reference.set(String::new());
                                        detail.set(Some(data));
                                        status_note.set("Payment reference submitted for verification.".into());
                                    }
                                    Err(failure) => {
                                        sync_pending.set(true);
                                        error.set(user_error_hint(&failure).to_owned());
                                    }
                                },
                                Err(failure) => {
                                    if classify_payment_failure(&failure) == PaymentFailureAction::RefreshOrderAndKeepReference
                                        && let Ok(updated) = api.get::<OrderDetail>(&path).await
                                        && updated.payments.iter().any(|p| p.status == "under_verification")
                                    {
                                        reference.set(String::new());
                                        detail.set(Some(updated));
                                        status_note.set("Your GCash reference is already recorded and under verification.".into());
                                        return;
                                    }
                                    error.set(user_error_hint(&failure).to_owned());
                                }
                            }
                        });
                    },
                    label { "GCash reference" input { required: true, disabled: busy(), minlength: "6", maxlength: "100", value: "{reference}", oninput: move |e| reference.set(e.value()) } }
                    button { class: "primary", disabled: busy(), if busy() { "Submitting…" } else { "Submit GCash reference" } }
                }
            }
            if !(error)().is_empty() { p { role: "alert", "{error}" } }
        }
    }
}

#[component]
fn CancelOrder(path: String, mut detail: Signal<Option<OrderDetail>>) -> Element {
    let api = use_context::<Api>();
    let mut confirm = use_signal(|| false);
    let busy = use_signal(|| false);
    let mut error = use_signal(String::new);
    rsx! {
        section { class: "panel",
            if confirm() {
                p { "Cancel this order? If a payment was verified, the operator will record a refund." }
                div { class: "actions",
                    button { disabled: busy(), onclick: move |_| {
                        let Some(lease) = BusyLease::try_enter(busy) else { return; };
                        error.set(String::new());
                        let api = api.clone();
                        let path = path.clone();
                        spawn(async move {
                            let _lease = lease;
                            match api.send::<Acknowledged, _>(
                                Method::PATCH, &format!("{path}/status"), &Status { status: "canceled".into() },
                            ).await {
                                Ok(_) => match api.get::<OrderDetail>(&path).await {
                                    Ok(updated) => detail.set(Some(updated)),
                                    Err(failure) => error.set(format!("Order canceled, but refresh failed: {}", user_error_hint(&failure))),
                                },
                                Err(failure) => {
                                    if failure.is_ambiguous_submission()
                                        && let Ok(updated) = api.get::<OrderDetail>(&path).await
                                    {
                                        detail.set(Some(updated));
                                    }
                                    error.set(user_error_hint(&failure).to_owned());
                                }
                            }
                        });
                    }, if busy() { "Canceling…" } else { "Confirm cancellation" } }
                    button { disabled: busy(), onclick: move |_| confirm.set(false), "Keep order" }
                }
            } else {
                button { onclick: move |_| confirm.set(true), "Cancel order" }
            }
            if !(error)().is_empty() { p { role: "alert", "{error}" } }
        }
    }
}

#[component]
fn Approval(
    mut detail: Signal<Option<OrderDetail>>,
    path: String,
    endpoint: String,
    title: String,
    description: String,
) -> Element {
    let api = use_context::<Api>();
    let busy = use_signal(|| false);
    let mut error = use_signal(String::new);
    let mut decide = move |approved| {
        let Some(lease) = BusyLease::try_enter(busy) else {
            return;
        };
        error.set(String::new());
        let (api, path, endpoint) = (api.clone(), path.clone(), endpoint.clone());
        spawn(async move {
            let _lease = lease;
            match api
                .send::<Acknowledged, _>(Method::POST, &endpoint, &Decision { approved })
                .await
            {
                Ok(_) => match api.get(&path).await {
                    Ok(data) => detail.set(Some(data)),
                    Err(failure) => error.set(format!(
                        "Decision saved, but refresh failed: {}",
                        user_error_hint(&failure)
                    )),
                },
                Err(failure) => {
                    if failure.is_ambiguous_submission()
                        && let Ok(data) = api.get(&path).await
                    {
                        detail.set(Some(data));
                    }
                    error.set(user_error_hint(&failure).to_owned());
                }
            }
        });
    };
    let mut decline = decide.clone();
    rsx! {
        section { class: "panel", h2 { "{title}" } p { "{description}" }
            div { class: "actions",
                button { class: "primary", disabled: busy(), onclick: move |_| decide(true), if busy() { "Saving…" } else { "Approve" } }
                button { disabled: busy(), onclick: move |_| decline(false), "Decline" }
            }
            if !(error)().is_empty() { p { role: "alert", "{error}" } }
        }
    }
}

#[component]
fn CourierReport(path: String) -> Element {
    let api = use_context::<Api>();
    let mut lat = use_signal(String::new);
    let mut lng = use_signal(String::new);
    let mut status = use_signal(String::new);
    let busy = use_signal(|| false);
    let mut sharing = use_signal(|| false);
    let location_api = api.clone();
    let order_id = path.trim_start_matches("/orders/").to_owned();
    use_resource(move || {
        let active = sharing();
        let (api, order_id) = (location_api.clone(), order_id.clone());
        async move {
            if !active {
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
                        let body = match serde_json::to_string(&position) {
                            Ok(body) => body,
                            Err(_) => {
                                status.set(
                                    "Could not encode location update. Tracking stopped.".into(),
                                );
                                sharing.set(false);
                                break;
                            }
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
                        status.set("Sharing rider location.".into());
                    }
                    Err(error) => status.set(error),
                }
                delay(5_000).await;
            }
        }
    });
    rsx! {
        div { class: "rider-gps-controls",
            button {
                r#type: "button",
                class: if sharing() { "rider-gps-toggle is-live" } else { "primary rider-gps-toggle" },
                onclick: move |_| {
                    let enabled = !sharing();
                    sharing.set(enabled);
                    status.set(if enabled { "Requesting device location…" } else { "Live location paused." }.into());
                },
                if sharing() { "Pause live GPS" } else { "Broadcast live GPS" }
            }
            if !status().is_empty() {
                p { class: "muted", role: "status", "{status}" }
            }
            details { class: "rider-disclosure",
                summary { "Manual coordinates fallback" }
                form { onsubmit: move |event| {
                    event.prevent_default();
                    if sharing() { return; }
                    let (Ok(lat), Ok(lng)) = (lat().parse::<f64>(), lng().parse::<f64>()) else {
                        status.set("Enter valid coordinates.".into());
                        return;
                    };
                    if !lat.is_finite() || !lng.is_finite() {
                        status.set("Enter valid coordinates.".into());
                        return;
                    }
                    let Some(lease) = BusyLease::try_enter(busy) else { return; };
                    let api = api.clone();
                    let endpoint = format!("{path}/location");
                    spawn(async move {
                        let _lease = lease;
                        let response = api.send::<PositionResult, _>(Method::PUT, &endpoint, &Position { lat, lng, ..Default::default() }).await;
                        status.set(response.map_or_else(|failure| user_error_hint(&failure).to_owned(), |_| "Location reported.".into()));
                    });
                },
                    div { class: "field-pair",
                        label { "Latitude" input { required: true, disabled: busy() || sharing(), inputmode: "decimal", value: "{lat}", oninput: move |e| lat.set(e.value()) } }
                        label { "Longitude" input { required: true, disabled: busy() || sharing(), inputmode: "decimal", value: "{lng}", oninput: move |e| lng.set(e.value()) } }
                    }
                    button { disabled: busy() || sharing(), if busy() { "Sending…" } else { "Send coordinates" } }
                }
            }
        }
    }
}

fn short(id: &str) -> String {
    id.chars().take(8).collect()
}

fn label(status: &str) -> String {
    status.replace('_', " ")
}

fn rider_step_index(status: &str) -> usize {
    match status {
        "paid" | "confirmed" => 0,
        "shopping" | "price_adjustment" | "ready_for_delivery" => 1,
        "out_for_delivery" => 2,
        "delivered" | "completed" => 3,
        _ => 0,
    }
}

pub(crate) fn customer_step_index(status: &str) -> usize {
    match status {
        "awaiting_payment" | "payment_verification" => 0,
        "paid" | "confirmed" => 1,
        "shopping" | "price_adjustment" | "ready_for_delivery" => 2,
        "out_for_delivery" => 3,
        "delivered" | "completed" => 4,
        _ => 0,
    }
}

pub(crate) fn status_tone(status: &str) -> &'static str {
    match status {
        "delivered" | "completed" | "out_for_delivery" => "ok",
        "awaiting_payment" | "payment_verification" | "shopping" | "price_adjustment" => "warn",
        "canceled" => "bad",
        _ => "accent",
    }
}

fn quantity(milli: i64) -> String {
    if milli % 1000 == 0 {
        (milli / 1000).to_string()
    } else {
        format!("{}.{:03}", milli / 1000, milli % 1000)
            .trim_end_matches('0')
            .into()
    }
}

pub(crate) fn davao_date(timestamp: i64) -> String {
    // Davao observes UTC+8 year-round.
    time::OffsetDateTime::from_unix_timestamp(timestamp)
        .map(|utc| {
            let local = utc.to_offset(time::macros::offset!(+8));
            local
                .format(time::macros::format_description!(
                    "[month repr:short] [day], [year] · [hour]:[minute]"
                ))
                .unwrap_or_default()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{customer_step_index, status_tone};

    #[test]
    fn customer_step_index_and_status_tone_cover_order_lifecycle() {
        assert_eq!(customer_step_index("awaiting_payment"), 0);
        assert_eq!(customer_step_index("confirmed"), 1);
        assert_eq!(customer_step_index("shopping"), 2);
        assert_eq!(customer_step_index("out_for_delivery"), 3);
        assert_eq!(customer_step_index("delivered"), 4);

        assert_eq!(status_tone("delivered"), "ok");
        assert_eq!(status_tone("out_for_delivery"), "ok");
        assert_eq!(status_tone("shopping"), "warn");
        assert_eq!(status_tone("canceled"), "bad");
        assert_eq!(status_tone("confirmed"), "accent");
    }
}
