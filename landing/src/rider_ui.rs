use std::fmt::Write;

use suki_shared::{
    auth::SessionAccount,
    delivery::{BANKEROHAN_LAT, BANKEROHAN_LNG},
    orders::{Order, OrderDetail},
    pricing::peso,
    realtime::{ChatMessage, LocationSnapshot},
    reviews::Reputation,
};

use crate::map_ui::render_osm_route_map;
use crate::templates::{
    OrderChatProps, escape_html, render_arrow_svg, render_document, render_order_chat,
    render_rider_header,
};

pub struct RiderPortalView<'a> {
    pub session: &'a SessionAccount,
    pub orders: &'a [Order],
    pub selected_order: Option<&'a OrderDetail>,
    pub messages: &'a [ChatMessage],
    pub rider_location: Option<&'a LocationSnapshot>,
    pub reputation: Option<&'a Reputation>,
    pub filter: &'a str,
    pub notice: Option<&'a str>,
    pub is_error: bool,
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

fn status_badge_class(status: &str) -> &'static str {
    match status {
        "out_for_delivery" | "ready_for_delivery" => "rider-badge rider-badge--accent",
        "shopping" | "price_adjustment" | "cod_pending" => "rider-badge rider-badge--warn",
        "delivered" | "completed" => "rider-badge rider-badge--ok",
        "canceled" => "rider-badge rider-badge--danger",
        _ => "rider-badge",
    }
}

fn short_id(id: &str) -> String {
    id.chars().take(8).collect()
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
        _ => "Inspect order",
    }
}

fn next_rider_transition(
    detail: &OrderDetail,
) -> Option<(&'static str, &'static str, &'static str)> {
    let o = &detail.order;
    match o.status.as_str() {
        "paid" | "confirmed" => Some((
            "shopping",
            "Start market pickup",
            "Begin shopping at Bankerohan stalls and log actual weights and unit prices.",
        )),
        "ready_for_delivery" if o.courier_id.is_some() => Some((
            "out_for_delivery",
            "Start delivery",
            "Leave Bankerohan Public Market and broadcast your route to the customer.",
        )),
        "out_for_delivery" if o.payment_status != "cod_pending" => Some((
            "delivered",
            "Mark delivered",
            "Confirm handoff with the customer at the delivery pin.",
        )),
        "delivered" if o.vendor_id.is_none() || detail.settlement.is_some() => Some((
            "completed",
            "Complete order",
            "Finalize this dispatch and archive it from your active queue.",
        )),
        _ => None,
    }
}

fn render_refresh_svg() -> &'static str {
    r##"<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M13.5 8a5.5 5.5 0 1 1-1.4-3.65"/><polyline points="13.5 2.5 13.5 5.5 10.5 5.5"/></svg>"##
}

fn render_order_stepper(status: &str) -> String {
    if status == "canceled" {
        return r##"<div class="rider-stepper-canceled" role="status">This delivery order was canceled.</div>"##
            .to_string();
    }

    let current_idx = match status {
        "paid" | "confirmed" => 0,
        "shopping" | "price_adjustment" | "ready_for_delivery" => 1,
        "out_for_delivery" => 2,
        "delivered" | "completed" => 3,
        _ => 0,
    };

    let steps = [
        ("Assigned", "Dispatch ready"),
        ("Pickup", "Stall weights"),
        ("En route", "Live route"),
        ("Delivered", "Handoff & settle"),
    ];

    let mut out = String::from(r##"<ol class="rider-stepper" aria-label="Order progress">"##);
    for (idx, (title, sub)) in steps.iter().enumerate() {
        let cls = if status == "completed" || idx < current_idx {
            "rider-step is-done"
        } else if idx == current_idx {
            "rider-step is-current"
        } else {
            "rider-step"
        };
        let num = idx + 1;
        let _ = write!(
            out,
            r##"<li class="{cls}">
                <span class="rider-step__dot" aria-hidden="true">{num}</span>
                <div class="rider-step__copy">
                    <strong>{title}</strong>
                    <span>{sub}</span>
                </div>
            </li>"##
        );
    }
    out.push_str("</ol>");
    out
}

fn render_mobile_action_bar(selected: Option<&OrderDetail>, filter: &str) -> String {
    let Some(detail) = selected else {
        return String::new();
    };
    let o = &detail.order;
    let arrow = render_arrow_svg();

    if let Some((next_status, label, _)) = next_rider_transition(detail) {
        return format!(
            r##"<nav class="actionbar rider-actionbar" aria-label="Quick rider action">
    <form class="rider-actionbar__form" method="post" action="/rider/orders/{id}/status">
        <input type="hidden" name="status" value="{next_status}">
        <input type="hidden" name="filter" value="{filter}">
        <button type="submit" class="btn btn--primary rider-actionbar__btn">{label} {arrow}</button>
    </form>
</nav>"##,
            id = escape_html(&o.id),
            next_status = next_status,
            filter = escape_html(filter),
            label = label,
            arrow = arrow,
        );
    }

    if o.status == "out_for_delivery" && o.is_cod() && o.payment_status == "cod_pending" {
        let cash_due =
            o.final_goods_centavos.unwrap_or(o.goods_subtotal_centavos) + o.delivery_fee_centavos;
        return format!(
            r##"<nav class="actionbar rider-actionbar" aria-label="Quick rider action">
    <a class="btn btn--primary rider-actionbar__btn" href="#cod-handoff">Collect COD · {due} {arrow}</a>
</nav>"##,
            due = escape_html(&peso(cash_due)),
            arrow = arrow,
        );
    }

    if o.status == "shopping" {
        return format!(
            r##"<nav class="actionbar rider-actionbar" aria-label="Quick rider action">
    <a class="btn btn--primary rider-actionbar__btn" href="#reconcile-section">Review stall items {arrow}</a>
</nav>"##,
            arrow = arrow,
        );
    }

    if o.vendor_id.is_some() && o.status == "delivered" && detail.settlement.is_none() {
        return format!(
            r##"<nav class="actionbar rider-actionbar" aria-label="Quick rider action">
    <a class="btn btn--primary rider-actionbar__btn" href="#vendor-settlement">Settle vendor receipt {arrow}</a>
</nav>"##,
            arrow = arrow,
        );
    }

    String::new()
}

pub fn render_rider_portal(view: &RiderPortalView<'_>) -> String {
    let acc = &view.session.account;
    let arrow = render_arrow_svg();
    let refresh_icon = render_refresh_svg();

    let active_orders: Vec<&Order> = view
        .orders
        .iter()
        .filter(|o| !matches!(o.status.as_str(), "delivered" | "completed" | "canceled"))
        .collect();
    let out_count = view
        .orders
        .iter()
        .filter(|o| o.status == "out_for_delivery")
        .count();
    let completed_count = view
        .orders
        .iter()
        .filter(|o| matches!(o.status.as_str(), "delivered" | "completed"))
        .count();
    let total_count = view.orders.len();
    let cod_due_centavos: i64 = view
        .orders
        .iter()
        .filter(|o| {
            o.status == "out_for_delivery" && o.is_cod() && o.payment_status == "cod_pending"
        })
        .map(|o| {
            o.final_goods_centavos.unwrap_or(o.goods_subtotal_centavos) + o.delivery_fee_centavos
        })
        .sum();

    let (rep_score, rep_meta) = match view.reputation {
        Some(rep) => (
            format!("{} ★", escape_html(&rep.score)),
            format!(
                "{} trips · {} pts",
                rep.total_deliveries.unwrap_or(completed_count as i64),
                rep.reputation_points
            ),
        ),
        None => (
            format!("{completed_count}"),
            "Completed deliveries".to_string(),
        ),
    };

    let filtered: Vec<&Order> = view
        .orders
        .iter()
        .filter(|o| match view.filter {
            "active" => !matches!(o.status.as_str(), "delivered" | "completed" | "canceled"),
            "delivery" => o.status == "out_for_delivery",
            "done" => matches!(o.status.as_str(), "delivered" | "completed"),
            _ => true,
        })
        .collect();

    let notice_html = match view.notice {
        Some(msg) if !msg.is_empty() => {
            let cls = if view.is_error {
                "form__status is-error"
            } else {
                "form__status is-ok"
            };
            let role = if view.is_error { "alert" } else { "status" };
            format!(r#"<p class="{cls}" role="{role}">{}</p>"#, escape_html(msg))
        }
        _ => String::new(),
    };

    let mut queue_html = String::new();
    if filtered.is_empty() {
        queue_html.push_str(
            r##"<div class="rider-empty-queue">
                <strong>No deliveries in this queue right now.</strong>
                <p class="t-small muted">New Bankerohan market orders assigned by dispatch will appear here automatically on refresh.</p>
            </div>"##,
        );
    } else {
        let selected_id = view
            .selected_order
            .map(|d| d.order.id.as_str())
            .unwrap_or("");
        for o in &filtered {
            let sel_cls = if o.id == selected_id {
                " is-selected"
            } else {
                ""
            };
            let km = o.distance_meters as f64 / 1000.0;
            let total = o.final_goods_centavos.unwrap_or(o.goods_subtotal_centavos)
                + o.delivery_fee_centavos;
            let pay_pill = if o.is_cod() && o.payment_status == "cod_pending" {
                format!(
                    r##"<span class="rider-pay-pill rider-pay-pill--cod">Collect {} cash</span>"##,
                    escape_html(&peso(total))
                )
            } else if o.is_cod() {
                r##"<span class="rider-pay-pill rider-pay-pill--ok">COD collected</span>"##
                    .to_string()
            } else if o.payment_status == "paid" {
                r##"<span class="rider-pay-pill rider-pay-pill--ok">Prepaid · GCash</span>"##
                    .to_string()
            } else {
                format!(
                    r##"<span class="rider-pay-pill">GCash · {}</span>"##,
                    escape_html(&status_badge_label(&o.payment_status))
                )
            };
            let badge_cls = status_badge_class(&o.status);
            let hint = next_action_hint(o);
            let weight_chip = o
                .weight_grams
                .map(|g| format!(r##"<span>{:.1} kg</span>"##, g as f64 / 1000.0))
                .unwrap_or_default();

            let _ = write!(
                queue_html,
                r##"<a class="rider-order-card{sel_cls}" href="/rider?filter={filter}&order={id}#workspace">
                    <div class="rider-order-card__top">
                        <span class="rider-order-id">#{short}</span>
                        <span class="{badge_cls}">{status}</span>
                    </div>
                    <strong class="rider-order-card__addr">{addr}</strong>
                    <div class="rider-order-card__meta">
                        {pay_pill}
                        <span>{km:.1} km</span>
                        {weight_chip}
                        <span>Fee {fee}</span>
                        <span class="rider-order-card__total">Total {total}</span>
                    </div>
                    <div class="rider-order-card__foot">
                        <span class="rider-next-hint">{hint}</span>
                        {arrow}
                    </div>
                </a>"##,
                sel_cls = sel_cls,
                filter = escape_html(view.filter),
                id = escape_html(&o.id),
                short = escape_html(&short_id(&o.id)),
                badge_cls = badge_cls,
                status = escape_html(&status_badge_label(&o.status)),
                addr = escape_html(&o.address),
                pay_pill = pay_pill,
                km = km,
                weight_chip = weight_chip,
                fee = escape_html(&peso(o.delivery_fee_centavos)),
                total = escape_html(&peso(total)),
                hint = escape_html(hint),
                arrow = arrow,
            );
        }
    }

    let workspace_html = render_workspace(
        view.selected_order,
        view.messages,
        view.rider_location,
        view.filter,
        filtered.len(),
    );

    let filter_pills = [
        ("active", format!("Active queue ({})", active_orders.len())),
        ("delivery", format!("Out for delivery ({out_count})")),
        ("done", format!("Delivered ({completed_count})")),
        ("all", format!("All orders ({total_count})")),
    ]
    .iter()
    .map(|(key, label)| {
        let cls = if view.filter == *key {
            "rider-filter is-active"
        } else {
            "rider-filter"
        };
        format!(r##"<a class="{cls}" href="/rider?filter={key}#queue">{label}</a>"##)
    })
    .collect::<Vec<_>>()
    .join("");

    let cod_kpi_cls = if cod_due_centavos > 0 {
        "rider-kpi rider-kpi--alert"
    } else {
        "rider-kpi"
    };
    let layout_cls = if view.selected_order.is_some() {
        "rider-layout has-selection"
    } else {
        "rider-layout"
    };
    let action_bar_html = render_mobile_action_bar(view.selected_order, view.filter);
    let body_cls = if action_bar_html.is_empty() {
        "rider-page"
    } else {
        "rider-page has-actionbar"
    };

    let header = render_rider_header(active_orders.len(), &acc.name, &acc.email);
    let main_html = format!(
        r##"<section id="queue" class="rider-shell" data-enter aria-labelledby="rider-h">
    <div class="wrap">
        <div class="rider-topbar">
            <div class="rider-topbar__head">
                <div class="rider-eyebrow">
                    <span class="rider-badge rider-badge--accent">Active courier</span>
                    <span class="t-label muted">Bankerohan Dispatch · Davao City</span>
                </div>
                <h1 id="rider-h">{name} — Active Dispatch</h1>
                <p class="rider-lead">Pickup hub: Bankerohan Public Market · Base ₱85.00 · ₱7.00/km · ₱5.00/kg</p>
            </div>
            <div class="rider-topbar__actions">
                <a class="btn btn--secondary rider-refresh" href="/rider?filter={filter}#queue">{refresh_icon} Refresh queue</a>
            </div>
        </div>

        <div class="rider-kpis" aria-label="Dispatch summary">
            <div class="rider-kpi">
                <span class="t-label muted">Active queue</span>
                <strong>{active_len}</strong>
                <span>Assigned pickups &amp; runs</span>
            </div>
            <div class="rider-kpi">
                <span class="t-label muted">Out for delivery</span>
                <strong>{out_count}</strong>
                <span>En route to customers</span>
            </div>
            <div class="{cod_kpi_cls}">
                <span class="t-label muted">COD to collect</span>
                <strong>{cod_due}</strong>
                <span>Pending cash at handoff</span>
            </div>
            <div class="rider-kpi">
                <span class="t-label muted">Reputation</span>
                <strong>{rep_score}</strong>
                <span>{rep_meta}</span>
            </div>
        </div>

        <nav class="rider-filters" aria-label="Filter assigned orders">
            {filter_pills}
        </nav>

        {notice_html}

        <div class="{layout_cls}">
            <aside class="rider-queue" aria-label="Assigned delivery queue">
                <div class="rider-panel__head">
                    <div>
                        <span class="t-label muted">Dispatch queue</span>
                        <h2>Assigned deliveries</h2>
                    </div>
                    <span class="rider-badge">{filtered_len} shown</span>
                </div>
                <div class="rider-queue__list">
                    {queue_html}
                </div>
            </aside>
            <div id="workspace" class="rider-workspace" aria-label="Order workspace">
                {workspace_html}
            </div>
        </div>
    </div>
</section>"##,
        name = escape_html(&acc.name),
        filter = escape_html(view.filter),
        refresh_icon = refresh_icon,
        active_len = active_orders.len(),
        out_count = out_count,
        cod_kpi_cls = cod_kpi_cls,
        cod_due = escape_html(&peso(cod_due_centavos)),
        rep_score = rep_score,
        rep_meta = escape_html(&rep_meta),
        filter_pills = filter_pills,
        notice_html = notice_html,
        layout_cls = layout_cls,
        filtered_len = filtered.len(),
        queue_html = queue_html,
        workspace_html = workspace_html,
    );

    let footer_html = format!(
        r##"<footer class="auth-footer">
    <div class="wrap grid">
        <span class="span-5">Bankerohan Public Market · Davao City</span>
        <span class="span-6 start-7">Suki Davao · Rider Dispatch</span>
    </div>
</footer>
{action_bar_html}"##
    );

    render_document(
        "Rider Dispatch — Suki Davao",
        "Delivery rider dispatch portal for Bankerohan Public Market orders.",
        body_cls,
        &header,
        &main_html,
        &footer_html,
    )
}

fn render_workspace(
    selected: Option<&OrderDetail>,
    messages: &[ChatMessage],
    rider_location: Option<&LocationSnapshot>,
    filter: &str,
    queue_count: usize,
) -> String {
    let Some(detail) = selected else {
        let hub_map = render_osm_route_map(
            (BANKEROHAN_LAT, BANKEROHAN_LNG),
            (7.0731, 125.6128),
            None,
            None,
        );
        return format!(
            r##"<div class="rider-empty-hub">
            <div class="rider-panel__head">
                <div>
                    <span class="t-label muted">Live street map</span>
                    <h2>Bankerohan Public Market Hub</h2>
                </div>
                <span class="rider-badge rider-badge--accent">Davao City</span>
            </div>
            {hub_map}
            <ol class="rider-checklist">
                <li>
                    <span class="rider-checklist__step">01</span>
                    <div><strong>Accept dispatch</strong><span>Admin assigns paid or COD market orders to your courier account.</span></div>
                </li>
                <li>
                    <span class="rider-checklist__step">02</span>
                    <div><strong>Reconcile stall prices</strong><span>Record actual market weight and unit prices during shopping.</span></div>
                </li>
                <li>
                    <span class="rider-checklist__step">03</span>
                    <div><strong>Collect COD / verify GCash</strong><span>Collect cash on delivery at handoff or confirm verified GCash payment.</span></div>
                </li>
                <li>
                    <span class="rider-checklist__step">04</span>
                    <div><strong>Deliver &amp; settle</strong><span>Report coordinates en route, hand off order, and record vendor settlement.</span></div>
                </li>
            </ol>
        </div>"##,
        );
    };

    let o = &detail.order;
    let arrow = render_arrow_svg();
    let total =
        o.final_goods_centavos.unwrap_or(o.goods_subtotal_centavos) + o.delivery_fee_centavos;
    let km = o.distance_meters as f64 / 1000.0;
    let weight_display = o
        .weight_grams
        .map(|g| format!("{:.1} kg", g as f64 / 1000.0))
        .unwrap_or_else(|| "Standard".to_string());
    let directions_url = format!(
        "https://www.google.com/maps/dir/?api=1&origin={BANKEROHAN_LAT:.4},{BANKEROHAN_LNG:.4}&destination={:.5},{:.5}",
        o.lat, o.lng
    );
    let rider_coords = rider_location.and_then(|loc| match loc {
        LocationSnapshot::Report { position, .. } => Some((position.lat, position.lng)),
        _ => None,
    });
    let live_id = (o.status == "out_for_delivery").then_some(o.id.as_str());
    let route_map = render_osm_route_map(
        (BANKEROHAN_LAT, BANKEROHAN_LNG),
        (o.lat, o.lng),
        rider_coords,
        live_id,
    );
    let stepper_html = render_order_stepper(&o.status);

    let mut out = String::new();
    let _ = write!(
        out,
        r##"<div class="rider-mobile-nav">
            <a class="rider-back-queue" href="/rider?filter={filter}#queue">← All assigned ({queue_count})</a>
            <a class="rider-back-queue" href="#order-chat">Chat ({msg_len})</a>
        </div>
        <div class="rider-ws-head">
            <div>
                <span class="rider-order-id">Order #{short}</span>
                <h2>{addr}</h2>
            </div>
            <span class="{badge_cls}">{status}</span>
        </div>
        {stepper_html}
        <div class="rider-summary-grid" aria-label="Order financial and route metrics">
            <div class="rider-summary-cell">
                <span class="t-label muted">Payment</span>
                <strong>{method}</strong>
                <span class="t-small muted">{pay_status}</span>
            </div>
            <div class="rider-summary-cell">
                <span class="t-label muted">Route</span>
                <strong>{km:.1} km</strong>
                <span class="t-small muted">Weight · {weight}</span>
            </div>
            <div class="rider-summary-cell">
                <span class="t-label muted">Delivery fee</span>
                <strong>{fee}</strong>
                <span class="t-small muted">Weighted rate</span>
            </div>
            <div class="rider-summary-cell rider-summary-cell--accent">
                <span class="t-label muted">Total due</span>
                <strong>{total}</strong>
                <span class="t-small muted">Goods + delivery</span>
            </div>
        </div>"##,
        filter = escape_html(filter),
        queue_count = queue_count,
        msg_len = messages.len(),
        short = escape_html(&short_id(&o.id)),
        addr = escape_html(&o.address),
        badge_cls = status_badge_class(&o.status),
        status = escape_html(&status_badge_label(&o.status)),
        stepper_html = stepper_html,
        method = if o.is_cod() { "COD" } else { "GCash" },
        pay_status = escape_html(&status_badge_label(&o.payment_status)),
        km = km,
        weight = escape_html(&weight_display),
        fee = escape_html(&peso(o.delivery_fee_centavos)),
        total = escape_html(&peso(total)),
    );

    if let Some((next_status, label, helper)) = next_rider_transition(detail) {
        let _ = write!(
            out,
            r##"<div class="rider-action-banner">
                <div class="rider-action-banner__copy">
                    <span class="t-label">Next dispatch step</span>
                    <p class="t-small muted">{helper}</p>
                </div>
                <form method="post" action="/rider/orders/{id}/status">
                    <input type="hidden" name="status" value="{next_status}">
                    <input type="hidden" name="filter" value="{filter}">
                    <button type="submit" class="btn btn--primary">{label} {arrow}</button>
                </form>
            </div>"##,
            helper = helper,
            id = escape_html(&o.id),
            next_status = next_status,
            filter = escape_html(filter),
            label = label,
            arrow = arrow,
        );
    } else if o.status == "out_for_delivery" && o.is_cod() && o.payment_status == "cod_pending" {
        out.push_str(
            r##"<div class="rider-action-banner rider-action-banner--warn">
                <div class="rider-action-banner__copy">
                    <span class="t-label">Cash collection required</span>
                    <p class="t-small muted">Record the COD cash received at handoff below before marking this order delivered.</p>
                </div>
                <a class="btn btn--secondary" href="#cod-handoff">Go to COD handoff</a>
            </div>"##,
        );
    }

    let _ = write!(
        out,
        r##"<div class="rider-map-section">
            {route_map}
            <div class="rider-route-actions">
                <a class="btn btn--primary" href="{directions_url}" target="_blank" rel="noopener noreferrer">Get directions {arrow}</a>
                <a class="btn btn--secondary" href="/rider?filter={filter}&order={id}#workspace">Refresh map</a>
            </div>
        </div>"##,
        route_map = route_map,
        directions_url = directions_url,
        arrow = arrow,
        filter = escape_html(filter),
        id = escape_html(&o.id),
    );

    if o.status == "shopping" {
        let recorded_count = detail
            .items
            .iter()
            .filter(|i| i.actual_cost_centavos.is_some())
            .count();
        let total_items = detail.items.len();
        let _ = write!(
            out,
            r##"<div id="reconcile-section" class="rider-panel">
                <div class="rider-panel__head">
                    <h3>Market pickup &amp; purchase reconciliation</h3>
                    <span class="rider-badge">{recorded_count}/{total_items} recorded</span>
                </div>"##
        );
        for item in &detail.items {
            let qty_val = item.actual_quantity_milli.unwrap_or(item.quantity_milli);
            let price_val = item
                .actual_unit_price_centavos
                .unwrap_or(item.unit_price_centavos);
            let qty_str = format_milli_input(qty_val);
            let price_str = format_centavos_input(price_val);
            let est_qty_str = format_milli_input(item.quantity_milli);
            let est_price_str = format_centavos_input(item.unit_price_centavos);
            let checked = if item.unavailable { " checked" } else { "" };
            let item_badge = if item.unavailable {
                r##"<span class="rider-badge rider-badge--danger">Unavailable</span>"##
            } else if item.actual_cost_centavos.is_some() {
                r##"<span class="rider-badge rider-badge--ok">Recorded</span>"##
            } else {
                r##"<span class="rider-badge">Pending</span>"##
            };
            let _ = write!(
                out,
                r##"<form class="rider-item-row" method="post" action="/rider/orders/{oid}/items/{iid}/purchase">
                    <input type="hidden" name="filter" value="{filter}">
                    <div class="rider-item-row__head">
                        <div>
                            <strong>{name}</strong>
                            <span class="t-label muted">Est: {est_qty_str} {unit} @ ₱{est_price_str} ({est})</span>
                        </div>
                        {item_badge}
                    </div>
                    <div class="rider-form-grid">
                        <div class="auth-field">
                            <label class="auth-label" for="qty-{iid}">Actual quantity ({unit})</label>
                            <input id="qty-{iid}" class="auth-input" type="text" inputmode="decimal" name="actual_quantity" value="{qty_str}" required>
                            <div class="rider-quick-row">
                                <button type="button" class="rider-chip-btn" data-step-target="qty-{iid}" data-step="-0.5">-0.5</button>
                                <button type="button" class="rider-chip-btn" data-step-target="qty-{iid}" data-step="0.5">+0.5</button>
                                <button type="button" class="rider-chip-btn" data-fill-target="qty-{iid}" data-fill-val="{est_qty_str}">Est. qty</button>
                            </div>
                        </div>
                        <div class="auth-field">
                            <label class="auth-label" for="price-{iid}">Actual unit price (₱)</label>
                            <input id="price-{iid}" class="auth-input" type="text" inputmode="decimal" name="actual_unit_price_pesos" value="{price_str}" required>
                            <div class="rider-quick-row">
                                <button type="button" class="rider-chip-btn" data-fill-target="price-{iid}" data-fill-val="{est_price_str}">Use ₱{est_price_str}</button>
                            </div>
                        </div>
                    </div>
                    <div class="rider-item-row__foot">
                        <label class="rider-check">
                            <input type="checkbox" name="unavailable" value="1"{checked}>
                            <span>Mark item unavailable</span>
                        </label>
                        <button type="submit" class="btn btn--secondary">Save purchase</button>
                    </div>
                </form>"##,
                oid = escape_html(&o.id),
                iid = escape_html(&item.id),
                filter = escape_html(filter),
                name = escape_html(&item.name),
                unit = escape_html(&item.unit),
                est_qty_str = est_qty_str,
                est_price_str = est_price_str,
                est = escape_html(&peso(item.estimated_cost_centavos)),
                item_badge = item_badge,
                qty_str = qty_str,
                price_str = price_str,
                checked = checked,
            );
        }
        let all_recorded = detail
            .items
            .iter()
            .all(|i| i.actual_cost_centavos.is_some());
        let disabled = if all_recorded { "" } else { " disabled" };
        let _ = write!(
            out,
            r##"<form method="post" action="/rider/orders/{oid}/reconcile" class="rider-reconcile-foot">
                <input type="hidden" name="filter" value="{filter}">
                <button type="submit" class="btn btn--primary"{disabled}>Reconcile purchases {arrow}</button>
            </form>
            </div>"##,
            oid = escape_html(&o.id),
            filter = escape_html(filter),
            disabled = disabled,
            arrow = arrow,
        );
    } else {
        let item_count = detail.items.len();
        let _ = write!(
            out,
            r##"<details class="rider-panel rider-disclosure" open>
                <summary class="rider-disclosure__summary">
                    <span>Order items</span>
                    <span class="rider-badge">{item_count} items</span>
                </summary>
                <ul class="rider-items-ledger">"##
        );
        for item in &detail.items {
            let cost_val = item
                .actual_cost_centavos
                .unwrap_or(item.estimated_cost_centavos);
            let qty_milli = item.actual_quantity_milli.unwrap_or(item.quantity_milli);
            let qty_str = format!(
                "{} {}",
                format_milli_input(qty_milli),
                escape_html(&item.unit)
            );
            let _ = write!(
                out,
                r##"<li>
                    <div>
                        <strong>{}</strong>
                        <span class="t-small muted">{qty_str}</span>
                    </div>
                    <strong class="rider-ledger-amt">{}</strong>
                </li>"##,
                escape_html(&item.name),
                escape_html(&peso(cost_val))
            );
        }
        out.push_str("</ul></details>");
    }

    if o.is_cod() && o.payment_status == "cod_pending" && o.status == "out_for_delivery" {
        let cash_due =
            o.final_goods_centavos.unwrap_or(o.goods_subtotal_centavos) + o.delivery_fee_centavos;
        let cash_due_pesos = format_centavos_input(cash_due);
        let _ = write!(
            out,
            r##"<div id="cod-handoff" class="rider-panel rider-panel--highlight">
                <div class="rider-panel__head">
                    <h3>Cash on delivery handoff</h3>
                    <span class="rider-badge rider-badge--warn">COD due {due}</span>
                </div>
                <p class="t-small muted">Cash due at handoff: <strong>{due}</strong></p>
                <form class="auth-form" method="post" action="/rider/orders/{oid}/collect-cash">
                    <input type="hidden" name="filter" value="{filter}">
                    <div class="auth-field">
                        <label class="auth-label" for="cod-amount">Cash received (₱)</label>
                        <input id="cod-amount" class="auth-input" type="text" inputmode="decimal" name="amount_pesos" value="{cash_due_pesos}" required>
                        <div class="rider-quick-row">
                            <button type="button" class="rider-chip-btn" data-fill-target="cod-amount" data-fill-val="{cash_due_pesos}">Exact {due}</button>
                        </div>
                    </div>
                    <button type="submit" class="btn btn--primary">Record cash collected {arrow}</button>
                </form>
            </div>"##,
            due = escape_html(&peso(cash_due)),
            cash_due_pesos = cash_due_pesos,
            oid = escape_html(&o.id),
            filter = escape_html(filter),
            arrow = arrow,
        );
    }

    if let Some(settlement) = &detail.settlement {
        let _ = write!(
            out,
            r##"<div id="vendor-settlement" class="rider-panel">
                <div class="rider-panel__head">
                    <h3>Vendor settlement</h3>
                    <span class="rider-badge rider-badge--ok">Settled</span>
                </div>
                <p class="t-small">Recorded <strong>{amt}</strong> · Ref <code>{ref_code}</code></p>
            </div>"##,
            amt = escape_html(&peso(settlement.amount_centavos)),
            ref_code = escape_html(&settlement.reference),
        );
    } else if o.vendor_id.is_some() && o.status == "delivered" {
        let _ = write!(
            out,
            r##"<div id="vendor-settlement" class="rider-panel rider-panel--highlight">
                <div class="rider-panel__head">
                    <h3>Vendor settlement</h3>
                    <span class="rider-badge rider-badge--warn">Action needed</span>
                </div>
                <p class="t-small muted">Record the vendor settlement receipt before completing this order.</p>
                <form class="auth-form" method="post" action="/rider/orders/{oid}/settle-vendor">
                    <input type="hidden" name="filter" value="{filter}">
                    <div class="auth-field">
                        <label class="auth-label" for="settle-ref">Settlement reference</label>
                        <input id="settle-ref" class="auth-input" type="text" name="reference" minlength="6" maxlength="100" required placeholder="GCash / receipt reference">
                    </div>
                    <button type="submit" class="btn btn--primary">Record vendor settlement {arrow}</button>
                </form>
            </div>"##,
            oid = escape_html(&o.id),
            filter = escape_html(filter),
            arrow = arrow,
        );
    }

    if o.status == "out_for_delivery" {
        let _ = write!(
            out,
            r##"<details class="rider-panel rider-disclosure" open>
                <summary class="rider-disclosure__summary">
                    <span>Report delivery coordinates</span>
                    <span class="rider-badge">Live GPS</span>
                </summary>
                <div class="rider-disclosure__body">
                    <div class="rider-panel__head">
                        <span class="t-small muted">Tap to fill your phone GPS or adjust manually.</span>
                        <button type="button" id="rider-geo-fill" class="btn btn--secondary rider-btn-sm">Use device GPS</button>
                    </div>
                    <form class="auth-form" method="post" action="/rider/orders/{oid}/location">
                        <input type="hidden" name="filter" value="{filter}">
                        <div class="rider-form-grid">
                            <div class="auth-field">
                                <label class="auth-label" for="loc-lat">Latitude</label>
                                <input id="loc-lat" class="auth-input" type="number" step="0.00001" name="lat" value="{lat:.5}" required>
                            </div>
                            <div class="auth-field">
                                <label class="auth-label" for="loc-lng">Longitude</label>
                                <input id="loc-lng" class="auth-input" type="number" step="0.00001" name="lng" value="{lng:.5}" required>
                            </div>
                        </div>
                        <button type="submit" class="btn btn--secondary">Update rider location</button>
                    </form>
                </div>
            </details>"##,
            oid = escape_html(&o.id),
            filter = escape_html(filter),
            lat = o.lat,
            lng = o.lng,
        );
    }

    let oid_enc = escape_html(&o.id);
    let filter_esc = escape_html(filter);
    let post_action = format!("/rider/orders/{oid_enc}/messages");
    let refresh_href = format!("/rider?filter={filter_esc}&order={oid_enc}#order-chat");
    let chat_html = render_order_chat(&OrderChatProps {
        section_id: "order-chat",
        heading_id: "rider-chat-h",
        eyebrow: "Delivery & stall thread",
        title: "Order chat",
        viewer_role: "courier",
        messages,
        post_action: &post_action,
        refresh_href: &refresh_href,
        close_href: None,
        input_id: "rider-chat-input",
        placeholder: "Message customer or vendor…",
        empty_text: "No messages on this order yet.",
        quick_replies: &[
            "At Bankerohan market now",
            "On the way to your pin",
            "Arrived outside",
        ],
        hidden_fields: &[("filter", filter)],
        use_js_fill_chips: true,
    });
    out.push_str(&chat_html);

    if !detail.history.is_empty() {
        let history_len = detail.history.len();
        let _ = write!(
            out,
            r##"<details class="rider-panel rider-disclosure">
                <summary class="rider-disclosure__summary">
                    <span>Status timeline</span>
                    <span class="rider-badge">{history_len} events</span>
                </summary>
                <ol class="rider-timeline">"##
        );
        for (status, _, _) in &detail.history {
            let _ = write!(
                out,
                "<li><span>{}</span></li>",
                escape_html(&status_badge_label(status))
            );
        }
        out.push_str("</ol></details>");
    }

    out.push_str(
        r##"<script>
(function(){
  document.querySelectorAll('[data-fill-target]').forEach(function(btn){
    btn.addEventListener('click', function(){
      var target = document.getElementById(btn.getAttribute('data-fill-target'));
      if(target){ target.value = btn.getAttribute('data-fill-val') || ''; target.focus(); }
    });
  });
  document.querySelectorAll('[data-step-target]').forEach(function(btn){
    btn.addEventListener('click', function(){
      var target = document.getElementById(btn.getAttribute('data-step-target'));
      if(!target) return;
      var cur = parseFloat(target.value);
      if(isNaN(cur)) cur = 0;
      var step = parseFloat(btn.getAttribute('data-step')) || 0;
      var next = Math.max(0, Math.round((cur + step) * 1000) / 1000);
      target.value = String(next);
    });
  });
  var gpsBtn = document.getElementById('rider-geo-fill');
  var latEl = document.getElementById('loc-lat');
  var lngEl = document.getElementById('loc-lng');
  if(gpsBtn && latEl && lngEl){
    gpsBtn.addEventListener('click', function(){
      if(!navigator.geolocation){ gpsBtn.textContent = 'GPS unavailable'; return; }
      gpsBtn.textContent = 'Locating…';
      navigator.geolocation.getCurrentPosition(function(pos){
        latEl.value = pos.coords.latitude.toFixed(5);
        lngEl.value = pos.coords.longitude.toFixed(5);
        gpsBtn.textContent = 'GPS filled';
      }, function(){
        gpsBtn.textContent = 'GPS denied';
      }, { enableHighAccuracy: true, timeout: 8000 });
    });
  }
})();
</script>"##,
    );

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use suki_shared::{auth::Account, realtime::CourierLocation};

    fn sample_session() -> SessionAccount {
        SessionAccount {
            account: Account {
                id: "rider-1".into(),
                name: "Juan Rider".into(),
                email: "juan@suki.example".into(),
                phone: "+639171234567".into(),
                role: "courier".into(),
                status: "active".into(),
            },
            admin_access: false,
            approved_at: Some(1_700_000_000),
        }
    }

    fn sample_order(status: &str) -> Order {
        Order {
            id: "ord-12345678".into(),
            customer_id: "cust-1".into(),
            courier_id: Some("rider-1".into()),
            status: status.into(),
            payment_status: "cod_pending".into(),
            payment_method: "cash_on_delivery".into(),
            vendor_id: Some("vend-1".into()),
            gcash_number: None,
            weight_grams: Some(2500),
            address: "Matina Crossing, Davao City".into(),
            lat: 7.0566,
            lng: 125.5880,
            distance_meters: 3400,
            delivery_fee_centavos: 8500,
            goods_subtotal_centavos: 32000,
            estimated_total_centavos: 40500,
            final_goods_centavos: None,
            authorized_goods_centavos: 32000,
            created_at: 1_700_000_000,
            updated_at: 1_700_000_100,
            delivered_at: None,
        }
    }

    #[test]
    fn rider_portal_renders_empty_queue() {
        let session = sample_session();
        let html = render_rider_portal(&RiderPortalView {
            session: &session,
            orders: &[],
            selected_order: None,
            messages: &[],
            rider_location: None,
            reputation: None,
            filter: "active",
            notice: None,
            is_error: false,
        });
        assert!(html.contains("Juan Rider — Active Dispatch"));
        assert!(html.contains("Active queue (0)"));
        assert!(html.contains("https://tile.openstreetmap.org/"));
        assert!(html.contains("No deliveries in this queue right now."));
    }

    #[test]
    fn rider_portal_renders_cod_and_location_workspace() {
        let session = sample_session();
        let order = sample_order("out_for_delivery");
        let detail = OrderDetail {
            order: order.clone(),
            items: vec![],
            payments: vec![],
            refunds: vec![],
            adjustments: vec![],
            substitutions: vec![],
            history: vec![("out_for_delivery".into(), "rider-1".into(), 1_700_000_100)],
            snapshot: None,
            settlement: None,
        };
        let html = render_rider_portal(&RiderPortalView {
            session: &session,
            orders: &[order],
            selected_order: Some(&detail),
            messages: &[],
            rider_location: Some(&LocationSnapshot::Report {
                position: CourierLocation {
                    lat: 7.0610,
                    lng: 125.5950,
                    reported_at: 1_700_000_120,
                    heading: None,
                    speed: None,
                    observed_at: None,
                },
                stale: false,
            }),
            reputation: None,
            filter: "active",
            notice: Some("Location updated."),
            is_error: false,
        });
        assert!(html.contains("Cash on delivery handoff"));
        assert!(html.contains("Report delivery coordinates"));
        assert!(html.contains("Get directions"));
        assert!(html.contains("[7.06100,125.59500]"));
        assert!(html.contains("Next: Collect COD &amp; mark delivered"));
        assert!(html.contains("Location updated."));
        assert!(html.contains("aria-label=\"Order progress\""));
        assert!(html.contains("rider-layout has-selection"));
        assert!(html.contains("rider-actionbar"));
        assert!(html.contains("name=\"amount_pesos\" value=\"405.00\""));
        assert!(html.contains("Collect ₱405.00 cash"));
        assert!(html.contains("At Bankerohan market now"));
    }

    #[test]
    fn rider_portal_renders_shopping_reconciliation_and_chat() {
        let session = sample_session();
        let order = sample_order("shopping");
        let detail = OrderDetail {
            order: order.clone(),
            items: vec![suki_shared::orders::Item {
                id: "item-1".into(),
                product_id: 1,
                vendor_id: "vend-1".into(),
                name: "Yellowfin Tuna Belly".into(),
                unit: "kg".into(),
                unit_price_centavos: 32000,
                quantity_milli: 1500,
                estimated_cost_centavos: 48000,
                actual_quantity_milli: Some(1500),
                actual_unit_price_centavos: Some(31500),
                actual_cost_centavos: Some(47250),
                unavailable: false,
            }],
            payments: vec![],
            refunds: vec![],
            adjustments: vec![],
            substitutions: vec![],
            history: vec![
                ("paid".into(), "cust-1".into(), 1_700_000_000),
                ("shopping".into(), "rider-1".into(), 1_700_000_050),
            ],
            snapshot: None,
            settlement: None,
        };
        let msgs = vec![
            ChatMessage {
                id: 1,
                order_id: order.id.clone(),
                sender_id: "cust-1".into(),
                sender_name: "Maria".into(),
                sender_role: "customer".into(),
                content: "Please pick fresh cuts.".into(),
                created_at: 1_700_000_060,
                nonce: None,
                hash: None,
                signature: None,
            },
            ChatMessage {
                id: 2,
                order_id: order.id.clone(),
                sender_id: "rider-1".into(),
                sender_name: "Juan Rider".into(),
                sender_role: "courier".into(),
                content: "At Bankerohan seafood wing now.".into(),
                created_at: 1_700_000_070,
                nonce: None,
                hash: None,
                signature: None,
            },
        ];
        let html = render_rider_portal(&RiderPortalView {
            session: &session,
            orders: &[order],
            selected_order: Some(&detail),
            messages: &msgs,
            rider_location: None,
            reputation: None,
            filter: "active",
            notice: None,
            is_error: false,
        });
        assert!(html.contains("Market pickup &amp; purchase reconciliation"));
        assert!(html.contains("1/1 recorded"));
        assert!(html.contains("Yellowfin Tuna Belly"));
        assert!(html.contains("suki-chat__msg--self"));
        assert!(html.contains("Reconcile purchases"));
        assert!(html.contains("name=\"actual_quantity\" value=\"1.5\""));
        assert!(html.contains("name=\"actual_unit_price_pesos\" value=\"315.00\""));
    }
}
