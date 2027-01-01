use crate::{
    Api, State,
    resilience::{BusyLease, RetryPanel, user_error_hint},
};
use dioxus::prelude::*;
use reqwest::Method;
use serde::Serialize;
use suki_shared::{
    Acknowledged, StatusResult,
    admin::{AuditEntry, PendingApplicant, Reports, UserUpdate},
    auth::{Account, Role},
    crypto::{IntegrityReport, SnapshotVerification, gcash_reference_hash},
    orders::{Assignment, Item, OrderDetail, Purchase, Reconciliation, Status},
    payments::{CashCollection, Payment, RefundReference, Verification},
    pricing::peso,
};

#[component]
pub fn AdminDashboard() -> Element {
    let mut approvals = use_signal(|| true);
    rsx! {
        div { class: "page-title", h1 { "Admin dashboard" } }
        div { class: "order-tabs", role: "group", aria_label: "Admin dashboard sections",
            button { aria_pressed: approvals(), onclick: move |_| approvals.set(true), "Pending Approvals" }
            button { aria_pressed: !approvals(), onclick: move |_| approvals.set(false), "Operations" }
        }
        if approvals() { ApprovalQueue {} } else { AdminOperations {} }
    }
}

#[component]
fn ApprovalQueue() -> Element {
    let api = use_context::<Api>();
    let state = use_context::<State>();
    let mut queue = use_resource(move || {
        let api = api.clone();
        async move {
            api.get::<Vec<PendingApplicant>>("/admin/pending-approvals")
                .await
        }
    });
    let mut last_admin_epoch = use_signal(|| (state.admin_epoch)());
    use_effect(move || {
        let epoch = (state.admin_epoch)();
        if epoch > *last_admin_epoch.peek() {
            last_admin_epoch.set(epoch);
            queue.restart();
        }
    });
    let mut notice = use_signal(String::new);
    rsx! {
        section { aria_label: "Pending applications",
            div { class: "line",
                div { p { class: "eyebrow", "MARKET ONBOARDING" } h2 { "Applications to review" } }
                button { onclick: move |_| queue.restart(), "Refresh list" }
            }
            p { role: "status", "{notice}" }
            match &*queue.read() {
                Some(Ok(rows)) => rsx! {
                    if rows.is_empty() { div { class: "empty state-empty", h3 { "No pending applications" }
                        p { "New vendor and rider registrations will appear here." }
                    } } else {
                        small { "{rows.len()} pending · Oldest first" }
                        for applicant in rows {
                            ApplicantCard { key: "{applicant.id}", applicant: applicant.clone(),
                                ondecision: move |(id, feedback): (String, String)| {
                                    if let Some(Ok(rows)) = queue.write().as_mut() {
                                        rows.retain(|row| row.id != id);
                                    }
                                    notice.set(feedback);
                                },
                            }
                        }
                    }
                },
                Some(Err(e)) => rsx! {
                    RetryPanel {
                        message: user_error_hint(e).to_owned(),
                        onretry: move |_| queue.restart(),
                    }
                },
                None => rsx! { p { role: "status", "Loading applications…" } },
            }
        }
    }
}

#[component]
fn ApplicantCard(
    applicant: PendingApplicant,
    ondecision: EventHandler<(String, String)>,
) -> Element {
    let api = use_context::<Api>();
    let busy = use_signal(|| false);
    let mut error = use_signal(String::new);
    let id = applicant.id.clone();
    let name = applicant.name.clone();
    let mut decide = move |approve: bool| {
        let Some(lease) = BusyLease::try_enter(busy) else {
            return;
        };
        error.set(String::new());
        let (action, past) = if approve {
            ("approve", "approved")
        } else {
            ("reject", "rejected")
        };
        let (api, id, name) = (api.clone(), id.clone(), name.clone());
        spawn(async move {
            let _lease = lease;
            let result = api
                .send::<Acknowledged, _>(Method::POST, &format!("/admin/users/{id}/{action}"), &())
                .await;
            match result {
                Ok(_) => ondecision.call((id, format!("{name}’s account was {past}."))),
                Err(e) if e.status == Some(409) => {
                    ondecision.call((id, format!("{name}’s application is no longer pending.")))
                }
                Err(e) => error.set(user_error_hint(&e).to_owned()),
            }
        });
    };
    let mut reject = decide.clone();
    rsx! {
        article { class: "panel applicant",
            p { class: "eyebrow", if applicant.role == "vendor" { "VENDOR" } else { "RIDER" } }
            h3 { "{applicant.name}" }
            dl {
                dt { "Email" } dd { "{applicant.email}" }
                dt { "Contact number" } dd { "{applicant.phone}" }
                if let Some(stall) = &applicant.stall_name { dt { "Stall" } dd { "{stall}" } }
                dt { "Registered" } dd { "{crate::orders::davao_date(applicant.created_at)} PHT" }
            }
            div { class: "applicant-actions",
                button { class: "primary", disabled: busy(), onclick: move |_| decide(true), "Approve Account" }
                button { disabled: busy(), onclick: move |_| reject(false), "Reject Account" }
            }
            if !error().is_empty() { p { role: "alert", "{error}" } }
        }
    }
}

#[component]
fn AdminOperations() -> Element {
    let api = use_context::<Api>();
    let state = use_context::<State>();
    let accounts_api = api.clone();
    let mut accounts = use_resource(move || {
        let api = accounts_api.clone();
        async move { api.get::<Vec<Account>>("/admin/users").await }
    });
    let mut dashboard = use_resource(move || {
        let api = api.clone();
        async move {
            let (pending, reports, audit) = futures_util::join!(
                api.get::<Vec<Payment>>("/admin/payments/pending"),
                api.get::<Reports>("/admin/reports"),
                api.get::<Vec<AuditEntry>>("/admin/audit"),
            );
            Ok::<_, crate::api::Failure>((pending?, reports?, audit?))
        }
    });
    let mut last_sync = use_signal(|| ((state.admin_epoch)(), (state.orders_epoch)()));
    use_effect(move || {
        let current = ((state.admin_epoch)(), (state.orders_epoch)());
        if current != *last_sync.peek() {
            last_sync.set(current);
            accounts.restart();
            dashboard.restart();
        }
    });
    rsx! {
        div { class: "line", h2 { "Operations" } button { onclick: move |_| { accounts.restart(); dashboard.restart(); }, "Refresh dashboard" } }
        details { class: "panel", summary { "Account and role management" }
            match &*accounts.read() {
                Some(Ok(rows)) => rsx! {
                    for account in rows.iter().filter(|a| a.status != "pending_approval") {
                        ManageUser { key: "{account.id}-{account.role}-{account.status}", account: account.clone(), onsaved: move |_| accounts.restart() }
                    }
                },
                Some(Err(error)) => rsx! {
                    RetryPanel {
                        message: user_error_hint(error).to_owned(),
                        onretry: move |_| accounts.restart(),
                    }
                },
                None => rsx! { p { role: "status", "Loading accounts…" } },
            }
        }
        match &*dashboard.read() {
            Some(Ok((pending, reports, audit))) => rsx! {
                section { class: "panel", h2 { "GCash reference audit" }
                    if pending.is_empty() { p { "No pending references." } }
                    for payment in pending { VerifyPayment { key: "{payment.id}", payment: payment.clone(), onsaved: move |_| dashboard.restart() } }
                }
                section { class: "panel", h2 { "Transaction history" }
                    p { "View an order to assign a rider or record a processed refund." }
                    for order in reports.orders.iter().take(30) {
                        OrderLink { key: "{order.order_id}", id: order.order_id.clone(), caption: format!("{} collected · {} refunded", peso(order.received_centavos), peso(order.refunds_centavos)) }
                    }
                }
                IntegrityInspector { recent_ids: reports.orders.iter().take(30).map(|order| order.order_id.clone()).collect::<Vec<_>>() }
                details { class: "panel", summary { "Recent audit activity" }
                    for event in audit.iter().take(30) {
                        p { key: "{event.id}", "{event.action} · {event.entity_id}" }
                    }
                }
            },
            Some(Err(error)) => rsx! {
                RetryPanel {
                    message: user_error_hint(error).to_owned(),
                    onretry: move |_| dashboard.restart(),
                }
            },
            None => rsx! { p { role: "status", "Loading dashboard…" } },
        }
    }
}

#[component]
fn IntegrityInspector(recent_ids: Vec<String>) -> Element {
    let api = use_context::<Api>();
    let mut order = use_signal(String::new);
    let mut result = use_signal(|| None::<Result<IntegrityReport, crate::api::Failure>>);
    let mut busy = use_signal(|| false);
    rsx! {
        section { class: "panel",
            h2 { "Order integrity inspector" }
            form { onsubmit: move |event| {
                event.prevent_default();
                let id = order().trim().to_owned();
                if busy() || id.len() != 36 || !id.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-') { return; }
                busy.set(true);
                result.set(None);
                let api = api.clone();
                spawn(async move {
                    result.set(Some(api.get(&format!("/admin/orders/{id}/integrity")).await));
                    busy.set(false);
                });
            },
                label { "Order ID" input { required: true, list: "integrity-order-options", pattern: "[0-9a-fA-F\\-]{{36}}", value: "{order}", oninput: move |e| order.set(e.value()) } }
                datalist { id: "integrity-order-options",
                    for id in &recent_ids { option { key: "{id}", value: "{id}" } }
                }
                button { disabled: busy(), "Verify order integrity" }
            }
            match result.read().as_ref() {
                Some(Ok(report)) => rsx! {
                    p { "Order " code { "{report.order_id}" } }
                    p { role: "status", "{report.transactions_verified} transaction entries and {report.messages_verified} chat messages verified. {report.legacy_messages} older messages have no signature." }
                    match report.snapshot {
                        SnapshotVerification::Verified => rsx! { p { "Checkout receipt signature verified." } },
                        SnapshotVerification::Legacy => rsx! { p { "This order predates signed checkout receipts." } },
                        SnapshotVerification::Invalid => rsx! { p { role: "alert", "Checkout receipt failed verification." } },
                    }
                    if report.transactions_verified == 0 && report.first_invalid_transaction.is_none() {
                        p { "This order has no signed transaction entries." }
                    }
                    if let Some(id) = report.first_invalid_transaction {
                        p { role: "alert", "Transaction entry {id} failed verification." }
                    }
                    if let Some(id) = report.first_invalid_message {
                        p { role: "alert", "Chat message {id} failed verification." }
                    }
                    for entry in &report.recent {
                        p { key: "{entry.id}", "#{entry.id} · {entry.event} · "
                            if let Some(tag) = &entry.tag { code { "{tag}" } } else { "Unsigned" }
                        }
                    }
                },
                Some(Err(error)) => rsx! { p { role: "alert", "{error}" } },
                None if busy() => rsx! { p { role: "status", "Checking order integrity…" } },
                None => rsx! {},
            }
        }
    }
}

#[component]
fn OrderLink(id: String, caption: String) -> Element {
    let state = use_context::<State>();
    rsx! {
        p { button { class: "order-link", onclick: move |_| {
            crate::navigate(state, crate::Page::Orders, Some(id.clone()));
        }, "Order {id.chars().take(8).collect::<String>()} · {caption}" } }
    }
}

#[component]
fn ManageUser(account: Account, onsaved: EventHandler<()>) -> Element {
    let state = use_context::<State>();
    let mut role = use_signal(|| account.role.clone());
    let mut status = use_signal(|| account.status.clone());
    let id = account.id.clone();
    let api = use_context::<Api>();
    let busy = use_signal(|| false);
    let mut message = use_signal(String::new);
    let mut is_error = use_signal(|| false);
    let self_user = state.account.read().as_ref().is_some_and(|u| u.id == id);
    let rejected = account.status == suki_shared::auth::AccountStatus::Rejected.as_str();
    rsx! {
        form { class: "order-link", onsubmit: move |e| {
            e.prevent_default();
            if self_user { return; }
            let Some(lease) = BusyLease::try_enter(busy) else { return; };
            let path = format!("/admin/users/{id}");
            let body = UserUpdate { role: role(), status: status() };
            let api = api.clone();
            is_error.set(false);
            message.set(String::new());
            spawn(async move {
                let _lease = lease;
                match api.send::<Acknowledged, _>(Method::PATCH, &path, &body).await {
                    Ok(_) => {
                        is_error.set(false);
                        message.set("Account updated.".into());
                        onsaved.call(());
                    }
                    Err(e) => {
                        is_error.set(true);
                        message.set(user_error_hint(&e).to_owned());
                    }
                }
            });
        },
            strong { "{account.name} · {account.email}" }
            if rejected {
                p { "Application rejected" }
            } else if !self_user {
                label { "Role" select { disabled: busy(), value: "{role}", onchange: move |e| role.set(e.value()),
                    option { value: "customer", "Customer" }
                    option { value: "vendor", "Vendor" }
                    option { value: "courier", "Rider" }
                    option { value: "admin", "Admin" }
                } }
                label { "Status" select { disabled: busy(), value: "{status}", onchange: move |e| status.set(e.value()),
                    for value in ["pending", "active", "suspended", "deactivated"] {
                        option { value: "{value}", "{value}" }
                    }
                } }
                button { disabled: busy(), if busy() { "Saving…" } else { "Save account" } }
                if !message().is_empty() {
                    p { role: if is_error() { "alert" } else { "status" }, "{message}" }
                }
            }
        }
    }
}

#[component]
fn StaffPayments(order_id: String, onsaved: EventHandler<()>) -> Element {
    let api = use_context::<Api>();
    let path = format!("/orders/{order_id}/payments");
    let mut payments = use_resource(move || {
        let api = api.clone();
        let path = path.clone();
        async move { api.get::<Vec<Payment>>(&path).await }
    });
    rsx! {
        match &*payments.read() {
            Some(Ok(rows)) => rsx! {
                for payment in rows.iter() {
                    VerifyPayment { key: "{payment.id}", payment: payment.clone(), onsaved }
                }
                if rows.is_empty() {
                    p { "No payments are waiting for verification." }
                }
            },
            Some(Err(err)) => rsx! {
                RetryPanel {
                    message: format!("Unable to load payment verification details: {}", user_error_hint(err)),
                    onretry: move |_| payments.restart(),
                }
            },
            None => rsx! { p { role: "status", "Loading payment verification details…" } }
        }
    }
}
#[component]
fn VerifyPayment(payment: Payment, onsaved: EventHandler<()>) -> Element {
    let api = use_context::<Api>();
    let busy = use_signal(|| false);
    let mut received = use_signal(String::new);
    let mut error = use_signal(String::new);
    let order = payment.order_id.clone();
    let reference = payment.reference.clone();
    let amount = payment.claimed_amount_centavos;
    let reference_valid =
        payment.reference_hash.as_deref() == Some(&gcash_reference_hash(&reference));
    let reference_display = match (reference_valid, &payment.reference_hash) {
        (true, Some(hash)) => format!("Reference fingerprint: {hash}"),
        (false, Some(_)) => {
            "Reference fingerprint mismatch. Review the order integrity report.".into()
        }
        _ => "Reference fingerprint unavailable.".into(),
    };
    let mut submit = move |approved: bool| {
        if !reference_valid {
            return;
        }
        let expected = if approved {
            received().parse::<i64>().ok()
        } else {
            Some(0)
        };
        let Some(received_amount_centavos) = expected else {
            error.set("Enter the actual amount received in centavos.".into());
            return;
        };
        let Some(lease) = BusyLease::try_enter(busy) else {
            return;
        };
        error.set(String::new());
        let endpoint = format!("/payments/{}/verify", payment.id);
        let api = api.clone();
        spawn(async move {
            let _lease = lease;
            match api
                .send::<StatusResult, _>(
                    Method::POST,
                    &endpoint,
                    &Verification {
                        approved,
                        received_amount_centavos,
                    },
                )
                .await
            {
                Ok(_) => {
                    error.set(String::new());
                    onsaved.call(());
                }
                Err(e) => {
                    if e.is_ambiguous_submission() {
                        onsaved.call(());
                    }
                    error.set(user_error_hint(&e).to_owned());
                }
            }
        });
    };
    let mut reject = submit.clone();
    rsx! {
        article { class: "order-link",
            OrderLink { id: order, caption: format!("{reference} · {}", peso(amount)) }
            p { "{reference_display}" }
            label { "Amount received (centavos)" input { r#type: "number", min: "0", disabled: busy() || !reference_valid, value: "{received}", oninput: move |e| received.set(e.value()) } }
            div { class: "actions",
                button { disabled: busy() || !reference_valid, onclick: move |_| submit(true), if busy() { "Verifying…" } else { "Verify payment" } }
                button { disabled: busy() || !reference_valid, onclick: move |_| reject(false), "Reject unpaid reference" }
            }
            if !error().is_empty() { p { role: "alert", "{error}" } }
        }
    }
}

#[component]
pub fn StaffOrder(
    data: OrderDetail,
    account: Account,
    mut detail: Signal<Option<OrderDetail>>,
) -> Element {
    let api = use_context::<Api>();
    let path = format!("/orders/{}", data.order.id);
    let mut message = use_signal(String::new);
    let mut error = use_signal(String::new);
    let busy = use_signal(|| false);
    let mut reference = use_signal(String::new);
    let cash_due_centavos = data
        .order
        .final_goods_centavos
        .unwrap_or(data.order.goods_subtotal_centavos)
        + data.order.delivery_fee_centavos;
    let cash_due_pesos = format_centavos_input(cash_due_centavos);
    let mut received = use_signal(|| cash_due_pesos.clone());
    let mut rider_id = use_signal(String::new);
    let admin = account.has_role(Role::Admin);
    let assigned = data.order.courier_id.as_deref() == Some(&account.id);
    let refresh_api = api.clone();
    let refresh_path = path.clone();
    let refresh = move |_| {
        let Some(lease) = BusyLease::try_enter(busy) else {
            return;
        };
        let api = refresh_api.clone();
        let path = refresh_path.clone();
        error.set(String::new());
        spawn(async move {
            let _lease = lease;
            match api.get(&path).await {
                Ok(updated) => detail.set(Some(updated)),
                Err(err) => error.set(user_error_hint(&err).to_owned()),
            }
        });
    };
    let mutate_api = api.clone();
    let mutate_path = path.clone();
    let mutate = move |(method, endpoint, body): (Method, String, serde_json::Value)| {
        let Some(lease) = BusyLease::try_enter(busy) else {
            return;
        };
        let api = mutate_api.clone();
        let root = mutate_path.clone();
        message.set(String::new());
        error.set(String::new());
        spawn(async move {
            let _lease = lease;
            match api
                .send::<serde_json::Value, _>(method, &endpoint, &body)
                .await
            {
                Ok(_) => match api.get(&root).await {
                    Ok(updated) => {
                        detail.set(Some(updated));
                        message.set("Order updated.".into());
                    }
                    Err(err) => error.set(format!(
                        "Change saved, but order refresh failed: {}",
                        user_error_hint(&err)
                    )),
                },
                Err(err) => {
                    if err.is_ambiguous_submission()
                        && let Ok(updated) = api.get(&root).await
                    {
                        detail.set(Some(updated));
                    }
                    error.set(user_error_hint(&err).to_owned());
                }
            }
        });
    };
    let next = match data.order.status.as_str() {
        "paid" | "confirmed" => Some(("shopping", "Start market pickup")),
        "ready_for_delivery" if data.order.courier_id.is_some() => {
            Some(("out_for_delivery", "Start delivery"))
        }
        "out_for_delivery" if data.order.payment_status != "cod_pending" => {
            Some(("delivered", "Mark delivered"))
        }
        "delivered" if data.order.vendor_id.is_none() || data.settlement.is_some() => {
            Some(("completed", "Complete order"))
        }
        _ => None,
    };
    let mut change_status = mutate.clone();
    let mut assign = mutate.clone();
    let mut collect = mutate.clone();
    let mut settle = mutate.clone();
    let status_path = format!("{path}/status");
    let assignment_path = format!("{path}/assign");
    let collect_path = format!("{path}/cash-collection");
    let settle_path = format!("{path}/vendor-settlement");
    let reconcile_path = format!("{path}/reconcile");
    let parsed_cash = parse_peso_to_centavos(&received());
    rsx! {
        section { class: "panel rider-op-panel",
            div { class: "line",
                div {
                    p { class: "eyebrow", if admin { "ADMIN OPERATIONS" } else { "RIDER WORKSPACE" } }
                    h2 { if admin { "Order operations" } else { "Rider pickup and payment" } }
                }
            }
            if admin && !matches!(data.order.status.as_str(), "out_for_delivery" | "delivered" | "completed" | "canceled") {
                div { class: "rider-op-card",
                    label { "Rider account ID" input { disabled: busy(), value: "{rider_id}", oninput: move |e| rider_id.set(e.value()) } }
                    button { class: "primary", disabled: busy() || rider_id().trim().is_empty(), onclick: move |_| assign((
                        Method::PUT, assignment_path.clone(), body(&Assignment { courier_id: rider_id().trim().into() })
                    )), if busy() { "Saving…" } else { "Assign rider" } }
                    RiderDirectory {}
                }
            }
            if show_staff_payment_verification(
                admin,
                data.order.vendor_id.as_deref(),
                data.order.is_cod(),
            ) {
                div { class: "rider-op-card",
                    if let Some(number) = &data.order.gcash_number {
                        p { "Verify the transfer against the vendor's GCash number: " strong { "{number}" } }
                    }
                    StaffPayments { order_id: data.order.id.clone(), onsaved: refresh.clone() }
                }
            } else if assigned && data.order.vendor_id.is_some() && !data.order.is_cod() {
                div { class: "rider-op-card",
                    p {
                        if data.order.payment_status == "paid" {
                            "Customer GCash payment has been verified by an administrator."
                        } else {
                            "Customer GCash payment is verified by an administrator before pickup and delivery."
                        }
                    }
                }
            }
            if assigned || admin {
                if let Some((status, title)) = next {
                    div { class: "rider-op-banner",
                        button { class: "primary", disabled: busy(), onclick: move |_| change_status((
                            Method::PATCH, status_path.clone(), body(&Status { status: status.into() })
                        )), "{title}" }
                    }
                }
                if data.order.status == "shopping" {
                    {
                        let recorded_count = data
                            .items
                            .iter()
                            .filter(|i| i.actual_cost_centavos.is_some())
                            .count();
                        let total_items = data.items.len();
                        let pct = (recorded_count * 100)
                            .checked_div(total_items)
                            .unwrap_or(100);
                        let remaining = total_items.saturating_sub(recorded_count);
                        rsx! {
                            div { class: "rider-op-list",
                                div { class: "rider-reconcile-head",
                                    strong { "Market pickup checklist ({recorded_count}/{total_items} saved)" }
                                    div { class: "rider-progress", aria_hidden: "true",
                                        span { class: "rider-progress__bar", style: "width: {pct}%" }
                                    }
                                }
                                for item in &data.items {
                                    PurchaseRow { key: "{item.id}", item: item.clone(), path: path.clone(), onsaved: refresh.clone() }
                                }
                                if remaining > 0 {
                                    p { class: "muted rider-reconcile-hint", "Save {remaining} more item(s) above to unlock Reconcile purchases." }
                                }
                                button { class: "primary", disabled: busy() || remaining > 0, onclick: move |_| {
                                    let Some(lease) = BusyLease::try_enter(busy) else { return; };
                                    let api = api.clone();
                                    let endpoint = reconcile_path.clone();
                                    let root_path = path.clone();
                                    message.set(String::new());
                                    error.set(String::new());
                                    spawn(async move {
                                        let _lease = lease;
                                        match api.send::<Reconciliation, _>(Method::POST, &endpoint, &()).await {
                                            Ok(_) => match api.get::<OrderDetail>(&root_path).await {
                                                Ok(updated) => {
                                                    detail.set(Some(updated));
                                                    message.set("Purchases reconciled.".into());
                                                }
                                                Err(e) => error.set(format!("Reconciled, but refresh failed: {}", user_error_hint(&e))),
                                            },
                                            Err(e) => {
                                                if e.is_ambiguous_submission()
                                                    && let Ok(updated) = api.get::<OrderDetail>(&root_path).await
                                                {
                                                    detail.set(Some(updated));
                                                }
                                                error.set(user_error_hint(&e).to_owned());
                                            }
                                        }
                                    });
                                }, if busy() { "Reconciling…" } else { "Reconcile purchases" } }
                            }
                        }
                    }
                }
            }
            if assigned && data.order.is_cod() && data.order.payment_status == "cod_pending" && data.order.status == "out_for_delivery" {
                div { class: "rider-op-card rider-op-card--alert",
                    p { "Cash due at handoff: " strong { "{peso(cash_due_centavos)}" } "." }
                    label { "Cash received (₱)"
                        input {
                            r#type: "text",
                            inputmode: "decimal",
                            disabled: busy(),
                            value: "{received}",
                            oninput: move |e| received.set(e.value()),
                        }
                    }
                    div { class: "rider-quick-row",
                        button {
                            r#type: "button",
                            class: "rider-chip-btn",
                            disabled: busy(),
                            onclick: {
                                let exact = cash_due_pesos.clone();
                                move |_| received.set(exact.clone())
                            },
                            "Exact {peso(cash_due_centavos)}"
                        }
                    }
                    button {
                        class: "primary",
                        disabled: busy() || parsed_cash.is_none(),
                        onclick: move |_| {
                            if let Some(amount_centavos) = parsed_cash {
                                collect((Method::POST, collect_path.clone(), body(&CashCollection { amount_centavos })));
                            }
                        },
                        "Record cash collected"
                    }
                }
            }
            if let Some(settlement) = &data.settlement {
                div { class: "rider-op-card",
                    p { "Vendor settlement recorded: " strong { "{peso(settlement.amount_centavos)}" } " · {settlement.reference}" }
                }
            } else if assigned && data.order.vendor_id.is_some() && data.order.status == "delivered" {
                div { class: "rider-op-card rider-op-card--alert",
                    p { if data.order.is_cod() {
                        "Transfer the reconciled goods proceeds to the vendor and record the receipt."
                    } else {
                        "Confirm the vendor received the direct transfer. Do not send a second payment."
                    } }
                    label { "Vendor settlement reference" input { disabled: busy(), value: "{reference}", oninput: move |e| reference.set(e.value()) } }
                    button { class: "primary", disabled: busy() || reference().trim().len() < 6, onclick: move |_| settle((
                        Method::POST, settle_path.clone(), body(&RefundReference { reference: reference() })
                    )), if busy() { "Saving…" } else { "Record vendor settlement" } }
                }
            }
            if admin && matches!(data.order.status.as_str(), "ready_for_delivery" | "out_for_delivery" | "delivered" | "completed" | "canceled") {
                for (id, amount, status) in data.refunds.iter().filter(|r| r.2 == "pending") {
                    RefundRow { key: "{id}", id: id.clone(), amount: *amount, status: status.clone(), onsaved: refresh.clone() }
                }
            }
            if !error().is_empty() {
                RetryPanel {
                    message: error(),
                    action_label: "Refresh order",
                    busy: busy(),
                    onretry: refresh.clone(),
                }
            }
            if !message().is_empty() {
                p { class: "notice", role: "status", "{message}" }
            }
        }
    }
}

#[component]
fn RiderDirectory() -> Element {
    let api = use_context::<Api>();
    let mut accounts = use_resource(move || {
        let api = api.clone();
        async move { api.get::<Vec<Account>>("/admin/users").await }
    });
    rsx! {
        details { summary { "Active rider accounts" }
            match &*accounts.read() {
                Some(Ok(accounts)) => rsx! {
                    for account in accounts.iter().filter(|a| a.role == "courier" && a.status == "active") {
                        p { key: "{account.id}", "{account.name} · {account.id}" }
                    }
                },
                Some(Err(err)) => rsx! {
                    RetryPanel {
                        message: user_error_hint(err).to_owned(),
                        onretry: move |_| accounts.restart(),
                    }
                },
                None => rsx! { p { class: "muted", role: "status", "Loading active riders…" } },
            }
        }
    }
}

#[component]
fn RefundRow(id: String, amount: i64, status: String, onsaved: EventHandler<()>) -> Element {
    let api = use_context::<Api>();
    let mut reference = use_signal(String::new);
    let busy = use_signal(|| false);
    let mut error = use_signal(String::new);
    rsx! {
        form { onsubmit: move |e| {
            e.prevent_default();
            let Some(lease) = BusyLease::try_enter(busy) else { return; };
            error.set(String::new());
            let api = api.clone();
            let path = format!("/refunds/{id}/process");
            let body = RefundReference { reference: reference() };
            spawn(async move {
                let _lease = lease;
                match api.send::<Acknowledged, _>(Method::POST, &path, &body).await {
                    Ok(_) => onsaved.call(()),
                    Err(e) => {
                        if e.is_ambiguous_submission() {
                            onsaved.call(());
                        }
                        error.set(user_error_hint(&e).to_owned());
                    }
                }
            });
        },
            p { "Refund {peso(amount)} · {status}" }
            label { "Receipt for refund already sent" input { required: true, disabled: busy(), minlength: "6", maxlength: "100", value: "{reference}", oninput: move |e| reference.set(e.value()) } }
            button { disabled: busy(), if busy() { "Recording…" } else { "Record refund" } }
            if !error().is_empty() { p { role: "alert", "{error}" } }
        }
    }
}

#[component]
fn PurchaseRow(item: Item, path: String, onsaved: EventHandler<()>) -> Element {
    let api = use_context::<Api>();
    let init_qty_milli = item.actual_quantity_milli.unwrap_or(item.quantity_milli);
    let init_price_centavos = item
        .actual_unit_price_centavos
        .unwrap_or(item.unit_price_centavos);
    let est_qty_str = format_milli_input(item.quantity_milli);
    let est_price_str = format_centavos_input(item.unit_price_centavos);
    let mut quantity = use_signal(|| format_milli_input(init_qty_milli));
    let mut price = use_signal(|| format_centavos_input(init_price_centavos));
    let mut unavailable = use_signal(|| item.unavailable);
    let busy = use_signal(|| false);
    let mut status_msg = use_signal(String::new);
    let mut is_error = use_signal(|| false);
    let live_actual = if unavailable() {
        Some(0)
    } else {
        parse_unit_to_milli(&quantity())
            .zip(parse_peso_to_centavos(&price()))
            .and_then(|(q, p)| suki_shared::pricing::cost(p, q))
    };
    let card_class = if item.unavailable {
        "rider-purchase-card is-unavailable"
    } else if item.actual_cost_centavos.is_some() {
        "rider-purchase-card is-recorded"
    } else {
        "rider-purchase-card is-pending"
    };
    let status_chip = if item.unavailable {
        ("rider-status rider-status--danger", "Unavailable")
    } else if item.actual_cost_centavos.is_some() {
        ("rider-status rider-status--ok", "Saved")
    } else {
        ("rider-status rider-status--warn", "Needs save")
    };
    rsx! {
        form { class: "{card_class}", onsubmit: move |e| {
            e.prevent_default();
            let input = if unavailable() {
                Purchase { actual_quantity_milli: 0, actual_unit_price_centavos: 0, unavailable: true }
            } else {
                let Some(actual_quantity_milli) = parse_unit_to_milli(&quantity()) else {
                    is_error.set(true);
                    status_msg.set("Enter a valid quantity (e.g. 1.5).".into());
                    return;
                };
                let Some(actual_unit_price_centavos) = parse_peso_to_centavos(&price()) else {
                    is_error.set(true);
                    status_msg.set("Enter a valid PHP price (e.g. 320.00).".into());
                    return;
                };
                Purchase { actual_quantity_milli, actual_unit_price_centavos, unavailable: false }
            };
            let Some(lease) = BusyLease::try_enter(busy) else { return; };
            let api = api.clone();
            let endpoint = format!("{path}/items/{}/purchase", item.id);
            is_error.set(false);
            status_msg.set(String::new());
            spawn(async move {
                let _lease = lease;
                match api.send::<suki_shared::orders::PurchaseResult, _>(Method::PUT, &endpoint, &input).await {
                    Ok(_) => {
                        is_error.set(false);
                        status_msg.set("Purchase recorded.".into());
                        onsaved.call(());
                    }
                    Err(e) => {
                        is_error.set(true);
                        status_msg.set(user_error_hint(&e).to_owned());
                    }
                }
            });
        },
            div { class: "rider-card-top",
                div {
                    strong { "{item.name}" }
                    div { small { class: "muted", "Est: {est_qty_str} {item.unit} @ ₱{est_price_str}" } }
                }
                span { class: "{status_chip.0}", "{status_chip.1}" }
            }
            label { class: "check", input { r#type: "checkbox", disabled: busy(), checked: unavailable(), onchange: move |e| unavailable.set(e.checked()) } "Mark item unavailable" }
            div { class: "field-pair",
                label { "Actual qty ({item.unit})"
                    input { r#type: "text", inputmode: "decimal", required: true, disabled: busy(), value: "{quantity}", oninput: move |e| quantity.set(e.value()) }
                    div { class: "rider-quick-row",
                        button {
                            r#type: "button",
                            class: "rider-chip-btn",
                            disabled: busy(),
                            onclick: move |_| {
                                let cur = parse_unit_to_milli(&quantity()).unwrap_or(0);
                                quantity.set(format_milli_input((cur - 500).max(0)));
                            },
                            "-0.5"
                        }
                        button {
                            r#type: "button",
                            class: "rider-chip-btn",
                            disabled: busy(),
                            onclick: move |_| {
                                let cur = parse_unit_to_milli(&quantity()).unwrap_or(0);
                                quantity.set(format_milli_input(cur + 500));
                            },
                            "+0.5"
                        }
                        button {
                            r#type: "button",
                            class: "rider-chip-btn",
                            disabled: busy(),
                            onclick: {
                                let q = est_qty_str.clone();
                                move |_| quantity.set(q.clone())
                            },
                            "Est."
                        }
                    }
                }
                label { "Unit price (₱)"
                    input { r#type: "text", inputmode: "decimal", required: true, disabled: busy(), value: "{price}", oninput: move |e| price.set(e.value()) }
                    div { class: "rider-quick-row",
                        button {
                            r#type: "button",
                            class: "rider-chip-btn",
                            disabled: busy(),
                            onclick: {
                                let p = est_price_str.clone();
                                move |_| price.set(p.clone())
                            },
                            "Use ₱{est_price_str}"
                        }
                    }
                }
            }
            div { class: "line",
                small { class: "muted",
                    if unavailable() {
                        "Marked unavailable (₱0.00)"
                    } else if let Some(total) = live_actual {
                        "Actual line total: " strong { "{peso(total)}" }
                    } else {
                        "Enter valid qty & price"
                    }
                }
            }
            button { class: "primary", disabled: busy(), if busy() { "Recording…" } else { "Record purchase" } }
            if !status_msg().is_empty() {
                p { role: if is_error() { "alert" } else { "status" }, "{status_msg}" }
            }
        }
    }
}

fn body(value: &impl Serialize) -> serde_json::Value {
    serde_json::to_value(value).expect("staff input is serializable")
}

pub(crate) fn format_centavos_input(centavos: i64) -> String {
    let whole = centavos / 100;
    let frac = (centavos % 100).abs();
    format!("{whole}.{frac:02}")
}

pub(crate) fn format_milli_input(qty_milli: i64) -> String {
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

pub(crate) fn parse_peso_to_centavos(raw: &str) -> Option<i64> {
    let cleaned = raw
        .trim()
        .trim_start_matches('₱')
        .trim_start_matches("PHP")
        .trim_start_matches("php")
        .trim()
        .replace(',', "");
    if cleaned.is_empty() {
        return None;
    }
    let (whole_str, frac_str) = match cleaned.split_once('.') {
        Some((w, f)) => (w, f),
        None => (cleaned.as_str(), ""),
    };
    if (whole_str.is_empty() && frac_str.is_empty())
        || !whole_str.bytes().all(|b| b.is_ascii_digit())
        || !frac_str.bytes().all(|b| b.is_ascii_digit())
        || frac_str.len() > 2
    {
        return None;
    }
    let whole: i64 = if whole_str.is_empty() {
        0
    } else {
        whole_str.parse().ok()?
    };
    let frac: i64 = match frac_str.len() {
        0 => 0,
        1 => frac_str.parse::<i64>().ok()?.checked_mul(10)?,
        2 => frac_str.parse().ok()?,
        _ => return None,
    };
    let total = whole.checked_mul(100)?.checked_add(frac)?;
    (total > 0).then_some(total)
}

pub(crate) fn parse_unit_to_milli(raw: &str) -> Option<i64> {
    let cleaned = raw.trim().replace(',', "");
    if cleaned.is_empty() {
        return None;
    }
    let (whole_str, frac_str) = match cleaned.split_once('.') {
        Some((w, f)) => (w, f),
        None => (cleaned.as_str(), ""),
    };
    if (whole_str.is_empty() && frac_str.is_empty())
        || !whole_str.bytes().all(|b| b.is_ascii_digit())
        || !frac_str.bytes().all(|b| b.is_ascii_digit())
        || frac_str.len() > 3
    {
        return None;
    }
    let whole: i64 = if whole_str.is_empty() {
        0
    } else {
        whole_str.parse().ok()?
    };
    let frac: i64 = match frac_str.len() {
        0 => 0,
        1 => frac_str.parse::<i64>().ok()?.checked_mul(100)?,
        2 => frac_str.parse::<i64>().ok()?.checked_mul(10)?,
        3 => frac_str.parse().ok()?,
        _ => return None,
    };
    whole.checked_mul(1000)?.checked_add(frac)
}

fn show_staff_payment_verification(is_admin: bool, vendor_id: Option<&str>, is_cod: bool) -> bool {
    is_admin && vendor_id.is_some() && !is_cod
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_admins_load_staff_payment_verification_panel() {
        assert!(show_staff_payment_verification(
            true,
            Some("vendor-1"),
            false
        ));
        assert!(!show_staff_payment_verification(
            false,
            Some("vendor-1"),
            false
        ));
        assert!(!show_staff_payment_verification(
            true,
            Some("vendor-1"),
            true
        ));
        assert!(!show_staff_payment_verification(true, None, false));
    }

    #[test]
    fn peso_and_unit_parsers_work_accurately() {
        assert_eq!(parse_peso_to_centavos("405.00"), Some(40_500));
        assert_eq!(parse_peso_to_centavos("₱320.5"), Some(32_050));
        assert_eq!(parse_peso_to_centavos("0"), None);
        assert_eq!(parse_peso_to_centavos("-5"), None);
        assert_eq!(parse_peso_to_centavos("12.345"), None);

        assert_eq!(parse_unit_to_milli("1.5"), Some(1500));
        assert_eq!(parse_unit_to_milli("0.25"), Some(250));
        assert_eq!(parse_unit_to_milli("0"), Some(0));
        assert_eq!(parse_unit_to_milli("-1"), None);

        assert_eq!(format_centavos_input(40_500), "405.00");
        assert_eq!(format_milli_input(1500), "1.5");
        assert_eq!(format_milli_input(2000), "2");
    }
}
