use crate::{
    Api, State,
    api::{Live, delay},
    icons, now,
    resilience::{BusyLease, RetryPanel, user_error_hint},
};
use dioxus::prelude::*;
use futures_util::StreamExt;
use reqwest::Method;
use suki_shared::{
    Acknowledged,
    orders::Order,
    realtime::{CourierLocation, Eta, OrderEvent},
    reviews::{OrderReviews, Reputation, ReviewInput},
};

#[component]
pub fn LiveMap(order: Order, mut location: Signal<Option<CourierLocation>>) -> Element {
    let api = use_context::<Api>();
    let state = use_context::<State>();
    let mut eta = use_signal(|| None::<Eta>);
    let mut status = use_signal(|| "Connecting to rider…".to_owned());
    let oid = order.id.clone();
    let stream_api = api.clone();
    use_future(move || {
        let api = stream_api.clone();
        let oid = oid.clone();
        async move {
            let mut backoff = 2_000_u32;
            loop {
                let _ = api.ensure_fresh_session().await;
                let mut stream = api.tracking_events(&oid);
                while let Some(event) = stream.next().await {
                    match event {
                        Live::Connected => {
                            status.set("Live tracking connected".into());
                            backoff = 2_000;
                        }
                        Live::Event(OrderEvent::Location(position)) => location.set(Some(position)),
                        _ => {}
                    }
                }
                if let Err(err) = api
                    .get::<suki_shared::orders::OrderDetail>(&format!("/orders/{oid}"))
                    .await
                    && err.is_terminal_access()
                {
                    status.set("Tracking unavailable".into());
                    return;
                }
                status.set("Reconnecting to rider…".into());
                delay(backoff).await;
                backoff = (backoff * 2).min(15_000);
            }
        }
    });
    let oid = order.id.clone();
    use_future(move || {
        let api = api.clone();
        let oid = oid.clone();
        async move {
            loop {
                if location
                    .peek()
                    .as_ref()
                    .is_some_and(|p| now() - p.reported_at <= 30)
                {
                    eta.set(api.get::<Eta>(&format!("/orders/{oid}/eta")).await.ok());
                } else {
                    eta.set(None);
                    delay(2_000).await;
                    continue;
                }
                delay(35_000).await;
            }
        }
    });
    let pickup = if order.weight_grams.is_some() {
        (
            suki_shared::delivery::BANKEROHAN_LAT,
            suki_shared::delivery::BANKEROHAN_LNG,
        )
    } else {
        state
            .settings
            .read()
            .as_ref()
            .map(|s| (s.pickup_lat, s.pickup_lng))
            .unwrap_or((
                suki_shared::delivery::BANKEROHAN_LAT,
                suki_shared::delivery::BANKEROHAN_LNG,
            ))
    };
    let current = location();
    let destination = (order.lat, order.lng);
    let rider_coords = current.as_ref().map(|p| (p.lat, p.lng));
    let live_connected = status() == "Live tracking connected";
    rsx! {
        section { class: "panel",
            div { class: "line", style: "border: 0; padding: 0; margin-bottom: .35rem;",
                div {
                    p { class: "eyebrow", "LIVE GPS" }
                    h2 { "Follow your delivery" }
                }
                span { class: if live_connected { "pill-tag ok" } else { "pill-tag warn" }, "{status}" }
            }
            crate::map::PureRustMap { pickup, destination, rider: rider_coords }
            div { class: "line", style: "border: 0; padding: 0;",
                div { class: "map-legend-row",
                    span { class: "map-legend-item", span { class: "map-dot map-dot--pickup" } "Pickup" }
                    span { class: "map-legend-item", span { class: "map-dot map-dot--dest" } "Delivery" }
                    span { class: "map-legend-item", span { class: "map-dot map-dot--rider" } "Rider" }
                }
                if let Some(estimate) = eta() {
                    span { class: "pill-tag ok tnum", "About {(estimate.duration_seconds + 59) / 60} min · {estimate.distance_meters} m" }
                }
            }
            if let Some(position) = current {
                p { class: "tnum", style: "margin-top: .45rem;", "Rider: {position.lat:.5}, {position.lng:.5}" if now() - position.reported_at > 15 { " · Last report is stale" } }
            } else { p { class: "muted", style: "margin-top: .45rem;", "Waiting for the rider to share their location." } }
            if eta().is_none() {
                p { class: "muted", "ETA unavailable until a fresh location and route are available." }
            }
            small { class: "muted", "Map tiles by OpenStreetMap; your map view is sent to its tile service." }
        }
    }
}

#[component]
pub fn Reviews(order: Order) -> Element {
    let api = use_context::<Api>();
    let mut reviews = use_signal(|| None::<OrderReviews>);
    let mut error = use_signal(String::new);
    let loading = use_signal(|| false);
    let path = format!("/orders/{}/reviews", order.id);
    let fetch_api = api.clone();
    let fetch_path = path.clone();
    let mut reload = move || {
        let Some(lease) = BusyLease::try_enter(loading) else {
            return;
        };
        let (api, path) = (fetch_api.clone(), fetch_path.clone());
        error.set(String::new());
        spawn(async move {
            let _lease = lease;
            match api.get(&path).await {
                Ok(data) => reviews.set(Some(data)),
                Err(e) => error.set(user_error_hint(&e).to_owned()),
            }
        });
    };
    let init_reload = reload.clone();
    use_future(move || {
        let mut init_reload = init_reload.clone();
        async move {
            init_reload();
        }
    });
    rsx! {
        section { class: "panel", h2 { "How was your order?" }
            p { "Your feedback helps local stalls and riders grow." }
            if !error().is_empty() {
                RetryPanel {
                    message: error(),
                    busy: loading(),
                    onretry: move |_| reload(),
                }
            }
            if let Some(data) = reviews() {
                if let Some(id) = order.vendor_id.clone() {
                    ReputationBadge { kind: "vendor".to_owned(), id, reviews }
                    ReviewForm { path: path.clone(), kind: "vendor".to_owned(), submitted: data.vendor.is_some(), reviews }
                }
                if let Some(id) = order.courier_id.clone() {
                    ReputationBadge { kind: "rider".to_owned(), id, reviews }
                    ReviewForm { path: path.clone(), kind: "rider".to_owned(), submitted: data.rider.is_some(), reviews }
                }
            } else if error().is_empty() { p { role: "status", "Loading reviews…" } }
        }
    }
}

#[component]
fn ReviewForm(
    path: String,
    kind: String,
    submitted: bool,
    mut reviews: Signal<Option<OrderReviews>>,
) -> Element {
    let api = use_context::<Api>();
    let mut rating = use_signal(|| 0u8);
    let mut comment = use_signal(String::new);
    let mut tags = use_signal(Vec::<String>::new);
    let busy = use_signal(|| false);
    let mut error = use_signal(String::new);
    let title = if kind == "vendor" { "Stall" } else { "Rider" };
    let choices = if kind == "vendor" {
        ["quality", "packaging", "accuracy"]
    } else {
        ["speed", "handling", "courtesy"]
    };
    rsx! {
        div { class: "review-form", h3 { "{title}" }
            if submitted { p { "Thanks! Your {title.to_lowercase()} review was submitted." } }
            else {
                p { "Choose a rating" }
                div { class: "rating-stars", role: "group", aria_label: "Rating for {title}",
                    for n in 1..=5u8 {
                        button { r#type: "button", class: if n <= rating() { "star selected" } else { "star" }, aria_label: "{n} stars", aria_pressed: rating() == n, disabled: busy(), onclick: move |_| rating.set(n),
                            icons::StarIcon { filled: n <= rating() }
                        }
                    }
                }
                div { class: "review-tags", aria_label: "Choose tags",
                    for tag in choices {
                        button { r#type: "button", disabled: busy(), aria_pressed: tags.read().iter().any(|value| value == tag), onclick: move |_| {
                            let mut selected = tags.write();
                            if let Some(i) = selected.iter().position(|value| value == tag) { selected.remove(i); } else { selected.push(tag.to_owned()); }
                        }, "{tag}" }
                    }
                }
                label { "Comment (optional)" textarea { disabled: busy(), maxlength: "1000", value: "{comment}", oninput: move |e| comment.set(e.value()) } }
                button { class: "primary", disabled: busy() || rating() == 0, onclick: move |_| {
                    if rating() == 0 { return; }
                    let Some(lease) = BusyLease::try_enter(busy) else { return; };
                    error.set(String::new());
                    let body = ReviewInput { rating: rating(), comment: Some(comment()), tags: tags() };
                    let api = api.clone(); let path = path.clone(); let kind = kind.clone();
                    spawn(async move {
                        let _lease = lease;
                        match api.send::<Acknowledged, _>(Method::POST, &format!("{path}/{kind}"), &body).await {
                            Ok(_) => match api.get(&path).await {
                                Ok(data) => reviews.set(Some(data)),
                                Err(e) => error.set(format!("Review submitted, but refresh failed: {}", user_error_hint(&e))),
                            },
                            Err(e) => {
                                if e.is_ambiguous_submission()
                                    && let Ok(data) = api.get(&path).await
                                {
                                    reviews.set(Some(data));
                                }
                                error.set(user_error_hint(&e).to_owned());
                            }
                        }
                    });
                }, if busy() { "Submitting…" } else { "Submit {title.to_lowercase()} review" } }
                if !error().is_empty() { p { role: "alert", "{error}" } }
            }
        }
    }
}

#[component]
fn ReputationBadge(kind: String, id: String, reviews: Signal<Option<OrderReviews>>) -> Element {
    let api = use_context::<Api>();
    let mut score = use_signal(|| None::<Reputation>);
    use_resource(move || {
        let _ = reviews();
        let api = api.clone();
        let endpoint = format!("/reputation/{kind}/{id}");
        async move {
            score.set(api.get(&endpoint).await.ok());
        }
    });
    rsx! {
        if let Some(value) = score() {
            p { class: "muted",
                if value.total_reviews == 0 { "New · no ratings yet" }
                else { "★ {value.score} · {value.total_reviews} " if value.total_reviews == 1 { "review" } else { "reviews" } }
                " · {value.reputation_points} points"
            }
        }
    }
}
