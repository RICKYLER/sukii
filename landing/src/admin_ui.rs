use std::fmt::Write;

use suki_shared::{
    admin::{AuditEntry, PendingApplicant, Reports, Settings},
    auth::{Account, SessionAccount},
    crypto::{IntegrityReport, SnapshotVerification, gcash_reference_hash},
    orders::{Order, OrderDetail},
    payments::Payment,
    pricing::peso,
};

use crate::templates::{escape_html, render_admin_header, render_arrow_svg, render_document};

pub struct AdminPortalView<'a> {
    pub session: &'a SessionAccount,
    pub tab: &'a str,
    pub pending_approvals: &'a [PendingApplicant],
    pub pending_payments: &'a [Payment],
    pub orders: &'a [Order],
    pub selected_order: Option<&'a OrderDetail>,
    pub integrity_report: Option<&'a IntegrityReport>,
    pub users: &'a [Account],
    pub categories: &'a [String],
    pub reports: Option<&'a Reports>,
    pub audit_logs: &'a [AuditEntry],
    pub settings: Option<&'a Settings>,
    pub user_query: &'a str,
    pub notice: Option<&'a str>,
    pub is_error: bool,
}

fn short_id(id: &str) -> String {
    id.chars().take(8).collect()
}

fn format_centavos_input(centavos: i64) -> String {
    let whole = centavos / 100;
    let frac = (centavos % 100).abs();
    format!("{whole}.{frac:02}")
}

fn format_davao_datetime(unix_secs: i64) -> String {
    let local = unix_secs.saturating_add(8 * 3600);
    let days = local.div_euclid(86_400);
    let secs = local.rem_euclid(86_400);
    let hh = secs / 3600;
    let mm = (secs % 3600) / 60;
    // Civil-from-days (Howard Hinnant algorithm)
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y = y + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02} PHT")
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

fn render_approvals_tab(pending: &[PendingApplicant], arrow: &str) -> String {
    if pending.is_empty() {
        return r##"<section class="vendor-panel" aria-labelledby="approvals-h">
            <div class="vendor-panel__head">
                <div>
                    <span class="t-label muted">Market onboarding</span>
                    <h2 id="approvals-h">Pending applications</h2>
                </div>
                <a class="btn btn--secondary vendor-btn-sm" href="/admin?tab=approvals">Refresh queue</a>
            </div>
            <div class="vendor-empty">
                <h3 class="t-card">No pending vendor or rider applications.</h3>
                <p class="t-body">New Bankerohan vendor stalls and courier registrations appear here for activation.</p>
            </div>
        </section>"##
            .to_string();
    }

    let mut cards = String::new();
    for app in pending {
        let uid = escape_html(&app.id);
        let (role_label, grant_label) = if app.role == "vendor" {
            ("Vendor Stall", "Grant vendor access")
        } else {
            ("Delivery Rider", "Grant rider access")
        };
        let stall_row = match app.stall_name.as_deref().filter(|s| !s.trim().is_empty()) {
            Some(stall) => format!(
                "<div><dt>Stall name</dt><dd>{}</dd></div>",
                escape_html(stall)
            ),
            None => String::new(),
        };
        let _ = write!(
            cards,
            r##"<article class="admin-card">
                <div class="admin-card__head">
                    <div>
                        <span class="t-label muted">{role_label}</span>
                        <h3 class="t-card">{name}</h3>
                    </div>
                    <span class="vendor-status vendor-status--ok">Pending</span>
                </div>
                <dl class="admin-dl">
                    <div><dt>Email</dt><dd>{email}</dd></div>
                    <div><dt>Phone</dt><dd>{phone}</dd></div>
                    {stall_row}
                    <div><dt>Applied</dt><dd>{applied}</dd></div>
                </dl>
                <div class="admin-actions">
                    <form method="post" action="/admin/users/{uid}/approve">
                        <button type="submit" class="btn btn--primary vendor-btn-sm">{grant_label} {arrow}</button>
                    </form>
                    <form method="post" action="/admin/users/{uid}/reject">
                        <button type="submit" class="btn btn--secondary vendor-btn-sm">Reject</button>
                    </form>
                </div>
            </article>"##,
            name = escape_html(&app.name),
            email = escape_html(&app.email),
            phone = escape_html(&app.phone),
            applied = format_davao_datetime(app.created_at),
        );
    }

    format!(
        r##"<section class="vendor-panel" aria-labelledby="approvals-h">
            <div class="vendor-panel__head">
                <div>
                    <span class="t-label muted">Market onboarding · Oldest first</span>
                    <h2 id="approvals-h">Pending applications ({count})</h2>
                </div>
                <a class="btn btn--secondary vendor-btn-sm" href="/admin?tab=approvals">Refresh queue</a>
            </div>
            <div class="admin-grid">{cards}</div>
        </section>"##,
        count = pending.len(),
    )
}

fn render_payments_tab(pending: &[Payment], arrow: &str) -> String {
    if pending.is_empty() {
        return r##"<section class="vendor-panel" aria-labelledby="payments-h">
            <div class="vendor-panel__head">
                <div>
                    <span class="t-label muted">Manual GCash control</span>
                    <h2 id="payments-h">GCash reference audit</h2>
                </div>
                <a class="btn btn--secondary vendor-btn-sm" href="/admin?tab=payments">Refresh references</a>
            </div>
            <div class="vendor-empty">
                <h3 class="t-card">No GCash references waiting for verification.</h3>
                <p class="t-body">Customer payment references awaiting confirmation will appear here.</p>
            </div>
        </section>"##
            .to_string();
    }

    let mut cards = String::new();
    for p in pending {
        let pid = escape_html(&p.id);
        let oid = escape_html(&p.order_id);
        let oid_short = escape_html(&short_id(&p.order_id));
        let reference = escape_html(&p.reference);
        let claimed = escape_html(&peso(p.claimed_amount_centavos));
        let claimed_dec = format_centavos_input(p.claimed_amount_centavos);
        let hash_ok = p.reference_hash.as_deref() == Some(&gcash_reference_hash(&p.reference));
        let badge = if hash_ok {
            r##"<span class="vendor-status vendor-status--ok">Hash verified</span>"##
        } else {
            r##"<span class="vendor-status vendor-status--warn">Hash mismatch</span>"##
        };
        let disabled = if hash_ok { "" } else { " disabled" };

        let _ = write!(
            cards,
            r##"<article class="admin-card">
                <div class="admin-card__head">
                    <div>
                        <span class="t-label muted">Order #{oid_short}</span>
                        <h3 class="t-card">Ref {reference}</h3>
                    </div>
                    {badge}
                </div>
                <dl class="admin-dl">
                    <div><dt>Claimed amount</dt><dd>{claimed}</dd></div>
                    <div><dt>Submitted</dt><dd>{submitted}</dd></div>
                </dl>
                <form class="auth-form" method="post" action="/admin/payments/{pid}/verify">
                    <input type="hidden" name="approved" value="true">
                    <div class="auth-field">
                        <label class="auth-label" for="recv-{pid}">Actual received (₱ PHP)</label>
                        <div class="vendor-inline-row">
                            <input class="auth-input" id="recv-{pid}" name="received_pesos" type="text" inputmode="decimal" required value="{claimed_dec}">
                            <button type="submit" class="btn btn--primary vendor-btn-sm"{disabled}>Verify payment {arrow}</button>
                        </div>
                    </div>
                </form>
                <div class="admin-actions">
                    <form method="post" action="/admin/payments/{pid}/verify">
                        <input type="hidden" name="approved" value="false">
                        <input type="hidden" name="received_pesos" value="0">
                        <button type="submit" class="btn btn--secondary vendor-btn-sm"{disabled}>Reject reference</button>
                    </form>
                    <a class="btn btn--secondary vendor-btn-sm" href="/admin?tab=orders&order={oid}#order-inspector">Inspect order</a>
                </div>
            </article>"##,
            submitted = format_davao_datetime(p.created_at),
        );
    }

    format!(
        r##"<section class="vendor-panel" aria-labelledby="payments-h">
            <div class="vendor-panel__head">
                <div>
                    <span class="t-label muted">Manual GCash control</span>
                    <h2 id="payments-h">Pending payment references ({count})</h2>
                </div>
                <a class="btn btn--secondary vendor-btn-sm" href="/admin?tab=payments">Refresh references</a>
            </div>
            <div class="admin-grid">{cards}</div>
        </section>"##,
        count = pending.len(),
    )
}

fn render_orders_tab(
    orders: &[Order],
    selected: Option<&OrderDetail>,
    integrity: Option<&IntegrityReport>,
    users: &[Account],
    arrow: &str,
) -> String {
    let mut list_html = String::new();
    if orders.is_empty() {
        list_html.push_str(
            r##"<div class="vendor-empty">
                <h3 class="t-card">No orders placed yet.</h3>
                <p class="t-body">Customer orders will appear here for courier assignment, refunds, and integrity inspection.</p>
            </div>"##,
        );
    } else {
        let sel_id = selected.map(|d| d.order.id.as_str()).unwrap_or("");
        for o in orders.iter().take(40) {
            let oid = escape_html(&o.id);
            let short = escape_html(&short_id(&o.id));
            let status = escape_html(&status_badge_label(&o.status));
            let pay = escape_html(&status_badge_label(&o.payment_status));
            let total = escape_html(&peso(
                o.final_goods_centavos.unwrap_or(o.goods_subtotal_centavos)
                    + o.delivery_fee_centavos,
            ));
            let sel_cls = if o.id == sel_id { " is-selected" } else { "" };
            let _ = write!(
                list_html,
                r##"<a class="rider-order-card{sel_cls}" href="/admin?tab=orders&order={oid}#order-inspector">
                    <div class="rider-order-card__top">
                        <strong>Order #{short}</strong>
                        <span class="vendor-status">{status}</span>
                    </div>
                    <div class="rider-order-card__meta">
                        <span>{pay}</span>
                        <span>{total}</span>
                        <span>{created}</span>
                    </div>
                </a>"##,
                created = format_davao_datetime(o.created_at),
            );
        }
    }

    let detail_html = if let Some(d) = selected {
        let o = &d.order;
        let oid = escape_html(&o.id);
        let short = escape_html(&short_id(&o.id));
        let status = escape_html(&status_badge_label(&o.status));
        let can_assign = matches!(
            o.status.as_str(),
            "paid" | "confirmed" | "shopping" | "ready_for_delivery" | "price_adjustment"
        ) || (o.vendor_id.is_some()
            && matches!(
                o.status.as_str(),
                "awaiting_payment" | "payment_verification"
            ));

        let mut courier_opts = String::new();
        for u in users
            .iter()
            .filter(|u| u.status == "active" && matches!(u.role.as_str(), "courier" | "admin"))
        {
            let selected_attr = if o.courier_id.as_deref() == Some(u.id.as_str()) {
                " selected"
            } else {
                ""
            };
            let _ = write!(
                courier_opts,
                r##"<option value="{uid}"{selected_attr}>{name} ({role})</option>"##,
                uid = escape_html(&u.id),
                name = escape_html(&u.name),
                role = escape_html(&u.role),
            );
        }

        let assign_block = if can_assign && !courier_opts.is_empty() {
            format!(
                r##"<form class="auth-form" method="post" action="/admin/orders/{oid}/assign">
                    <div class="auth-field">
                        <label class="auth-label" for="assign-courier">Assign courier</label>
                        <div class="vendor-inline-row">
                            <select class="auth-input" id="assign-courier" name="courier_id" required>{courier_opts}</select>
                            <button type="submit" class="btn btn--primary vendor-btn-sm">Assign rider {arrow}</button>
                        </div>
                    </div>
                </form>"##
            )
        } else if can_assign {
            r##"<p class="t-small muted">No active couriers available yet. Approve a rider in Approvals first.</p>"##.to_string()
        } else {
            String::new()
        };

        let mut refunds_html = String::new();
        for (rf_id, rf_amount, _) in d
            .refunds
            .iter()
            .filter(|(_, _, status)| status == "pending")
        {
            let rid = escape_html(rf_id);
            let amt = escape_html(&peso(*rf_amount));
            let _ = write!(
                refunds_html,
                r##"<form class="auth-form" method="post" action="/admin/refunds/{rid}/process">
                    <input type="hidden" name="order_id" value="{oid}">
                    <div class="auth-field">
                        <label class="auth-label" for="ref-{rid}">Process pending refund ({amt})</label>
                        <div class="vendor-inline-row">
                            <input class="auth-input" id="ref-{rid}" name="reference" type="text" minlength="6" maxlength="100" required placeholder="GCash payout reference #">
                            <button type="submit" class="btn btn--primary vendor-btn-sm">Record refund</button>
                        </div>
                    </div>
                </form>"##,
            );
        }

        let integrity_html = match integrity {
            Some(rep) => {
                let snap_label = match rep.snapshot {
                    SnapshotVerification::Verified => "Snapshot verified",
                    SnapshotVerification::Legacy => "Legacy (pre-snapshot)",
                    SnapshotVerification::Invalid => "Snapshot INVALID",
                };
                format!(
                    r##"<div class="admin-card">
                        <div class="admin-card__head">
                            <div>
                                <span class="t-label muted">HMAC chain check</span>
                                <h3 class="t-card">{snap_label}</h3>
                            </div>
                        </div>
                        <dl class="admin-dl">
                            <div><dt>Transactions verified</dt><dd>{tx}</dd></div>
                            <div><dt>Signed chat messages</dt><dd>{msgs} ({legacy} legacy)</dd></div>
                        </dl>
                    </div>"##,
                    tx = rep.transactions_verified,
                    msgs = rep.messages_verified,
                    legacy = rep.legacy_messages,
                )
            }
            None => String::new(),
        };

        format!(
            r##"<div class="admin-card" id="order-inspector">
                <div class="admin-card__head">
                    <div>
                        <span class="t-label muted">Order ID {oid}</span>
                        <h3 class="t-card">Order #{short}</h3>
                    </div>
                    <span class="vendor-status">{status}</span>
                </div>
                <dl class="admin-dl">
                    <div><dt>Payment</dt><dd>{pay_method} ({pay_status})</dd></div>
                    <div><dt>Goods subtotal</dt><dd>{goods}</dd></div>
                    <div><dt>Delivery fee</dt><dd>{fee}</dd></div>
                    <div><dt>Estimated total</dt><dd>{total}</dd></div>
                </dl>
                {assign_block}
                {refunds_html}
                {integrity_html}
            </div>"##,
            pay_method = escape_html(&o.payment_method),
            pay_status = escape_html(&status_badge_label(&o.payment_status)),
            goods = escape_html(&peso(
                o.final_goods_centavos.unwrap_or(o.goods_subtotal_centavos)
            )),
            fee = escape_html(&peso(o.delivery_fee_centavos)),
            total = escape_html(&peso(
                o.final_goods_centavos.unwrap_or(o.goods_subtotal_centavos)
                    + o.delivery_fee_centavos
            )),
        )
    } else {
        r##"<div class="vendor-empty" id="order-inspector">
            <h3 class="t-card">Select an order to inspect.</h3>
            <p class="t-body">Choose any order on the left to assign a courier, process refunds, or verify its HMAC integrity log.</p>
        </div>"##
            .to_string()
    };

    format!(
        r##"<section class="vendor-panel" aria-labelledby="orders-h">
            <div class="vendor-panel__head">
                <div>
                    <span class="t-label muted">Dispatch, refunds &amp; HMAC verification</span>
                    <h2 id="orders-h">Order management ({count})</h2>
                </div>
                <a class="btn btn--secondary vendor-btn-sm" href="/admin?tab=orders">Refresh orders</a>
            </div>
            <div class="admin-split">
                <div class="rider-queue__list">{list_html}</div>
                <div>{detail_html}</div>
            </div>
        </section>"##,
        count = orders.len(),
    )
}

fn render_users_tab(
    admin_id: &str,
    users: &[Account],
    categories: &[String],
    query: &str,
    arrow: &str,
) -> String {
    let q_lower = query.trim().to_lowercase();
    let filtered: Vec<&Account> = users
        .iter()
        .filter(|u| {
            u.status != "pending_approval"
                && (q_lower.is_empty()
                    || u.name.to_lowercase().contains(&q_lower)
                    || u.email.to_lowercase().contains(&q_lower)
                    || u.role.to_lowercase().contains(&q_lower))
        })
        .collect();

    let mut rows_html = String::new();
    for u in filtered.iter().take(60) {
        let uid = escape_html(&u.id);
        let is_self = u.id == admin_id;
        let is_rejected = u.status == "rejected";
        let controls = if is_self {
            r##"<span class="t-label muted">Current admin session</span>"##.to_string()
        } else if is_rejected {
            r##"<span class="t-label muted">Application rejected</span>"##.to_string()
        } else {
            let mut role_opts = String::new();
            for (val, label) in [
                ("customer", "Customer"),
                ("vendor", "Vendor"),
                ("courier", "Rider"),
                ("admin", "Admin"),
            ] {
                let sel = if u.role == val { " selected" } else { "" };
                let _ = write!(
                    role_opts,
                    r##"<option value="{val}"{sel}>{label}</option>"##
                );
            }
            let mut status_opts = String::new();
            for val in ["active", "suspended", "deactivated", "pending"] {
                let sel = if u.status == val { " selected" } else { "" };
                let _ = write!(
                    status_opts,
                    r##"<option value="{val}"{sel}>{val}</option>"##
                );
            }
            format!(
                r##"<form class="vendor-inline-row" method="post" action="/admin/users/{uid}/update">
                    <select class="auth-input" name="role" aria-label="Role for {email}">{role_opts}</select>
                    <select class="auth-input" name="status" aria-label="Status for {email}">{status_opts}</select>
                    <button type="submit" class="btn btn--secondary vendor-btn-sm">Save</button>
                </form>"##,
                email = escape_html(&u.email),
            )
        };
        let _ = write!(
            rows_html,
            r##"<tr>
                <td><strong>{name}</strong><br><span class="t-label muted">{email}</span></td>
                <td>{phone}</td>
                <td><span class="vendor-status">{role} · {status}</span></td>
                <td>{controls}</td>
            </tr>"##,
            name = escape_html(&u.name),
            email = escape_html(&u.email),
            phone = escape_html(&u.phone),
            role = escape_html(&u.role),
            status = escape_html(&u.status),
        );
    }

    let mut cat_pills = String::new();
    for c in categories {
        let _ = write!(
            cat_pills,
            r##"<span class="vendor-status">{c}</span>"##,
            c = escape_html(c)
        );
    }

    format!(
        r##"<div class="vendor-main">
            <section class="vendor-panel" aria-labelledby="users-h">
                <div class="vendor-panel__head">
                    <div>
                        <span class="t-label muted">Account directory</span>
                        <h2 id="users-h">Users &amp; roles ({count})</h2>
                    </div>
                    <form class="vendor-search" method="get" action="/admin">
                        <input type="hidden" name="tab" value="users">
                        <label class="sr-only" for="admin-user-q">Search accounts</label>
                        <input class="auth-input" id="admin-user-q" name="uq" type="search" value="{query_esc}" placeholder="Search name, email, role…">
                        <button type="submit" class="btn btn--secondary vendor-btn-sm">Filter</button>
                    </form>
                </div>
                <div class="admin-table-wrap">
                    <table class="admin-table">
                        <thead>
                            <tr><th>Account</th><th>Phone</th><th>Current</th><th>Update access</th></tr>
                        </thead>
                        <tbody>{rows_html}</tbody>
                    </table>
                </div>
            </section>

            <section class="vendor-panel" aria-labelledby="cats-h">
                <div class="vendor-panel__head">
                    <div>
                        <span class="t-label muted">Catalog taxonomy</span>
                        <h2 id="cats-h">Marketplace categories</h2>
                    </div>
                </div>
                <div class="vendor-filters">{cat_pills}</div>
                <form class="auth-form" method="post" action="/admin/categories">
                    <div class="auth-field">
                        <label class="auth-label" for="new-cat">Add category</label>
                        <div class="vendor-inline-row">
                            <input class="auth-input" id="new-cat" name="name" type="text" minlength="2" maxlength="80" required placeholder="e.g. Dry Goods &amp; Rice">
                            <button type="submit" class="btn btn--primary vendor-btn-sm">Create category {arrow}</button>
                        </div>
                    </div>
                </form>
            </section>
        </div>"##,
        count = filtered.len(),
        query_esc = escape_html(query),
    )
}

fn render_reports_tab(reports: Option<&Reports>, audit_logs: &[AuditEntry]) -> String {
    let mut status_badges = String::new();
    let mut order_rows = String::new();
    if let Some(rep) = reports {
        for (st, cnt) in &rep.counts {
            let _ = write!(
                status_badges,
                r##"<span class="vendor-status">{st}: {cnt}</span>"##,
                st = escape_html(&status_badge_label(st)),
            );
        }
        for o in rep.orders.iter().take(40) {
            let margin = o
                .margin_centavos
                .map(|m| escape_html(&peso(m)))
                .unwrap_or_else(|| "Pending".into());
            let _ = write!(
                order_rows,
                r##"<tr>
                    <td><a class="link" href="/admin?tab=orders&order={oid}#order-inspector">#{short}</a></td>
                    <td>{est}</td>
                    <td>{recv}</td>
                    <td>{fee}</td>
                    <td>{ref_amt}</td>
                    <td><strong>{margin}</strong></td>
                </tr>"##,
                oid = escape_html(&o.order_id),
                short = escape_html(&short_id(&o.order_id)),
                est = escape_html(&peso(o.estimated_total_centavos)),
                recv = escape_html(&peso(o.received_centavos)),
                fee = escape_html(&peso(o.delivery_fee_centavos)),
                ref_amt = escape_html(&peso(o.refunds_centavos)),
            );
        }
    }

    let mut audit_rows = String::new();
    for entry in audit_logs.iter().take(40) {
        let _ = write!(
            audit_rows,
            r##"<tr>
                <td>{when}</td>
                <td><strong>{action}</strong></td>
                <td>{entity}</td>
                <td>{actor}</td>
            </tr>"##,
            when = format_davao_datetime(entry.created_at),
            action = escape_html(&entry.action),
            entity = escape_html(&entry.entity_id),
            actor = escape_html(&short_id(&entry.actor_id)),
        );
    }

    format!(
        r##"<div class="vendor-main">
            <section class="vendor-panel" aria-labelledby="reports-h">
                <div class="vendor-panel__head">
                    <div>
                        <span class="t-label muted">Financial &amp; status ledger</span>
                        <h2 id="reports-h">Platform reports</h2>
                    </div>
                    <a class="btn btn--secondary vendor-btn-sm" href="/admin?tab=reports">Refresh reports</a>
                </div>
                <div class="vendor-filters">{status_badges}</div>
                <div class="admin-table-wrap">
                    <table class="admin-table">
                        <thead>
                            <tr><th>Order</th><th>Estimated</th><th>Collected</th><th>Delivery fee</th><th>Refunded</th><th>Margin</th></tr>
                        </thead>
                        <tbody>{order_rows}</tbody>
                    </table>
                </div>
            </section>

            <section class="vendor-panel" aria-labelledby="audit-h">
                <div class="vendor-panel__head">
                    <div>
                        <span class="t-label muted">Security &amp; domain trail</span>
                        <h2 id="audit-h">Recent audit logs</h2>
                    </div>
                </div>
                <div class="admin-table-wrap">
                    <table class="admin-table">
                        <thead>
                            <tr><th>Time</th><th>Action</th><th>Entity</th><th>Actor</th></tr>
                        </thead>
                        <tbody>{audit_rows}</tbody>
                    </table>
                </div>
            </section>
        </div>"##
    )
}

fn render_settings_tab(settings: Option<&Settings>, arrow: &str) -> String {
    let Some(cfg) = settings else {
        return r##"<section class="vendor-panel">
            <h2 class="t-card">Platform settings unavailable.</h2>
            <p class="t-body">Could not load settings from Suki API.</p>
        </section>"##
            .to_string();
    };

    format!(
        r##"<section class="vendor-panel" aria-labelledby="settings-h">
            <div class="vendor-panel__head">
                <div>
                    <span class="t-label muted">Bankerohan dispatch &amp; bounds</span>
                    <h2 id="settings-h">Platform settings</h2>
                </div>
            </div>
            <form class="auth-form" method="post" action="/admin/settings">
                <div class="admin-settings-grid">
                    <div class="auth-field">
                        <label class="auth-label" for="set-base">Base fee (centavos)</label>
                        <input class="auth-input" id="set-base" name="base_fee_centavos" type="number" min="0" max="100000" required value="{base}">
                    </div>
                    <div class="auth-field">
                        <label class="auth-label" for="set-km">Per-km fee (centavos)</label>
                        <input class="auth-input" id="set-km" name="per_km_centavos" type="number" min="0" max="10000" required value="{km}">
                    </div>
                    <div class="auth-field">
                        <label class="auth-label" for="set-min">Minimum order (centavos)</label>
                        <input class="auth-input" id="set-min" name="minimum_centavos" type="number" min="1" max="1000000" required value="{min}">
                    </div>
                    <div class="auth-field">
                        <label class="auth-label" for="set-lat">Pickup latitude</label>
                        <input class="auth-input" id="set-lat" name="pickup_lat" type="text" required value="{lat}">
                    </div>
                    <div class="auth-field">
                        <label class="auth-label" for="set-lng">Pickup longitude</label>
                        <input class="auth-input" id="set-lng" name="pickup_lng" type="text" required value="{lng}">
                    </div>
                    <div class="auth-field">
                        <label class="auth-label" for="set-dist">Max distance (meters)</label>
                        <input class="auth-input" id="set-dist" name="max_distance_meters" type="number" min="100" max="100000" required value="{dist}">
                    </div>
                    <div class="auth-field">
                        <label class="auth-label" for="set-south">South bound</label>
                        <input class="auth-input" id="set-south" name="south" type="text" required value="{south}">
                    </div>
                    <div class="auth-field">
                        <label class="auth-label" for="set-north">North bound</label>
                        <input class="auth-input" id="set-north" name="north" type="text" required value="{north}">
                    </div>
                    <div class="auth-field">
                        <label class="auth-label" for="set-west">West bound</label>
                        <input class="auth-input" id="set-west" name="west" type="text" required value="{west}">
                    </div>
                    <div class="auth-field">
                        <label class="auth-label" for="set-east">East bound</label>
                        <input class="auth-input" id="set-east" name="east" type="text" required value="{east}">
                    </div>
                    <div class="auth-field">
                        <label class="auth-label" for="set-ret">Chat retention (days)</label>
                        <input class="auth-input" id="set-ret" name="chat_retention_days" type="number" min="1" max="365" required value="{ret}">
                    </div>
                    <div class="auth-field">
                        <label class="auth-label" for="set-qr">GCash QR (/images/...)</label>
                        <input class="auth-input" id="set-qr" name="gcash_qr_url" type="text" maxlength="500" value="{qr}">
                    </div>
                </div>
                <div>
                    <button type="submit" class="btn btn--primary">Save platform settings {arrow}</button>
                </div>
            </form>
        </section>"##,
        base = cfg.base_fee_centavos,
        km = cfg.per_km_centavos,
        min = cfg.minimum_centavos,
        lat = cfg.pickup_lat,
        lng = cfg.pickup_lng,
        dist = cfg.max_distance_meters,
        south = cfg.south,
        north = cfg.north,
        west = cfg.west,
        east = cfg.east,
        ret = cfg.chat_retention_days,
        qr = escape_html(&cfg.gcash_qr_url),
    )
}

pub fn render_admin_portal(view: &AdminPortalView<'_>) -> String {
    let acc = &view.session.account;
    let arrow = render_arrow_svg();

    let pending_app_count = view.pending_approvals.len();
    let pending_pay_count = view.pending_payments.len();
    let order_count = view.orders.len();
    let collected_centavos: i64 = view
        .reports
        .map(|r| r.orders.iter().map(|o| o.received_centavos).sum())
        .unwrap_or(0);

    let notice_html = match view.notice {
        Some(msg) if !msg.trim().is_empty() => {
            let cls = if view.is_error {
                "form__status is-error"
            } else {
                "form__status is-ok"
            };
            let role = if view.is_error { "alert" } else { "status" };
            format!(
                r##"<p class="{cls}" role="{role}">{}</p>"##,
                escape_html(msg)
            )
        }
        _ => String::new(),
    };

    let tabs = [
        ("approvals", format!("Approvals ({pending_app_count})")),
        ("payments", format!("Payments ({pending_pay_count})")),
        ("orders", format!("Orders ({order_count})")),
        ("users", format!("Users ({})", view.users.len())),
        ("reports", "Reports & audit".to_string()),
        ("settings", "Settings".to_string()),
    ];
    let mut tab_nav = String::new();
    for (key, label) in &tabs {
        let cls = if view.tab == *key {
            "vendor-pill is-active"
        } else {
            "vendor-pill"
        };
        let _ = write!(
            tab_nav,
            r##"<a class="{cls}" href="/admin?tab={key}">{label}</a>"##,
            label = escape_html(label),
        );
    }

    let body_html = match view.tab {
        "payments" => render_payments_tab(view.pending_payments, arrow),
        "orders" => render_orders_tab(
            view.orders,
            view.selected_order,
            view.integrity_report,
            view.users,
            arrow,
        ),
        "users" => render_users_tab(&acc.id, view.users, view.categories, view.user_query, arrow),
        "reports" => render_reports_tab(view.reports, view.audit_logs),
        "settings" => render_settings_tab(view.settings, arrow),
        _ => render_approvals_tab(view.pending_approvals, arrow),
    };

    let header = render_admin_header(pending_app_count, &acc.name, &acc.email);
    let main_html = format!(
        r##"<section class="vendor-shell" data-enter aria-labelledby="admin-h">
    <div class="wrap">
        <div class="vendor-topbar">
            <div class="vendor-topbar__head">
                <div class="vendor-eyebrow">
                    <span class="vendor-status vendor-status--ok">Allowlisted Administrator</span>
                    <span class="t-label muted">Bankerohan Operations</span>
                </div>
                <h1 id="admin-h">Suki Admin Console</h1>
                <p class="t-body vendor-lead">Review vendor and rider onboarding, audit GCash references, assign dispatch riders, and verify order integrity.</p>
            </div>
            <div class="vendor-topbar__actions">
                <a class="btn btn--secondary" href="/admin?tab={tab}">Refresh console</a>
                <a class="btn btn--primary" href="/admin?tab=payments">Review GCash ({pending_pay_count}) {arrow}</a>
            </div>
        </div>

        {notice_html}

        <div class="vendor-kpis">
            <div class="vendor-kpi">
                <span class="t-label muted">Pending approvals</span>
                <strong>{pending_app_count}</strong>
                <span>Vendors &amp; riders waiting</span>
            </div>
            <div class="vendor-kpi">
                <span class="t-label muted">GCash audits</span>
                <strong>{pending_pay_count}</strong>
                <span>References under verification</span>
            </div>
            <div class="vendor-kpi">
                <span class="t-label muted">Orders tracked</span>
                <strong>{order_count}</strong>
                <span>Active &amp; completed runs</span>
            </div>
            <div class="vendor-kpi">
                <span class="t-label muted">Verified collections</span>
                <strong>{collected}</strong>
                <span>Confirmed order receipts</span>
            </div>
        </div>

        <nav class="admin-tabs" aria-label="Admin workspace sections">
            {tab_nav}
        </nav>

        {body_html}
    </div>
</section>"##,
        tab = escape_html(view.tab),
        collected = escape_html(&peso(collected_centavos)),
    );

    let footer = r##"<footer class="auth-footer">
    <div class="wrap auth-footer__inner">
        <span>Bankerohan Public Market · Davao City</span>
        <span>Suki Davao Admin Console · 100% Pure Rust</span>
    </div>
</footer>"##;

    render_document(
        "Admin Console: Approvals, Payments & Dispatch — Suki Davao",
        "Manage Suki Davao vendor and rider approvals, GCash payment verification, courier assignment, reports, and platform settings.",
        "vendor-page",
        &header,
        &main_html,
        footer,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn admin_session() -> SessionAccount {
        SessionAccount {
            account: Account {
                id: "adm-1".into(),
                name: "Suki Administrator".into(),
                email: "admin@suki.davao".into(),
                phone: "+639170000001".into(),
                role: "admin".into(),
                status: "active".into(),
            },
            admin_access: true,
            approved_at: None,
        }
    }

    #[test]
    fn pending_vendor_and_rider_applications_show_explicit_access_controls() {
        let vendor = PendingApplicant {
            id: "vendor-pending-1".into(),
            name: "Vendor Applicant".into(),
            email: "vendor@example.com".into(),
            phone: "09171110001".into(),
            role: "vendor".into(),
            stall_name: Some("Fresh Market Stall".into()),
            created_at: 1_700_000_000,
        };
        let rider = PendingApplicant {
            id: "rider-pending-1".into(),
            name: "Rider Applicant".into(),
            email: "rider@example.com".into(),
            phone: "09171110002".into(),
            role: "courier".into(),
            stall_name: None,
            created_at: 1_700_000_001,
        };
        let session = admin_session();
        let html = render_admin_portal(&AdminPortalView {
            session: &session,
            tab: "approvals",
            pending_approvals: &[vendor, rider],
            pending_payments: &[],
            orders: &[],
            selected_order: None,
            integrity_report: None,
            users: &[],
            categories: &[],
            reports: None,
            audit_logs: &[],
            settings: None,
            user_query: "",
            notice: None,
            is_error: false,
        });

        assert!(html.contains("Pending applications (2)"));
        assert!(html.contains("Vendor Applicant"));
        assert!(html.contains("Fresh Market Stall"));
        assert!(html.contains("Grant vendor access"));
        assert!(html.contains("/admin/users/vendor-pending-1/approve"));
        assert!(html.contains("Rider Applicant"));
        assert!(html.contains("Grant rider access"));
        assert!(html.contains("/admin/users/rider-pending-1/approve"));
        assert!(html.contains("/admin/users/vendor-pending-1/reject"));
        assert!(html.contains("/admin/users/rider-pending-1/reject"));
    }

    #[test]
    fn admin_portal_renders_all_tabs_with_zero_js() {
        let session = admin_session();
        let applicant = PendingApplicant {
            id: "vend-pending".into(),
            name: "Pedro Stall".into(),
            email: "pedro@suki.example".into(),
            phone: "09171112222".into(),
            role: "vendor".into(),
            stall_name: Some("Pedro Greens".into()),
            created_at: 1_700_000_000,
        };
        let payment = Payment {
            id: "pay-1".into(),
            order_id: "ord-12345678".into(),
            reference: "GCASH998877".into(),
            reference_hash: Some(gcash_reference_hash("GCASH998877")),
            claimed_amount_centavos: 53_500,
            received_amount_centavos: None,
            status: "under_verification".into(),
            verified_by: None,
            created_at: 1_700_000_000,
            verified_at: None,
        };
        let cfg = Settings {
            base_fee_centavos: 8500,
            per_km_centavos: 700,
            minimum_centavos: 45_000,
            pickup_lat: 7.0644,
            pickup_lng: 125.6027,
            south: 6.9,
            north: 7.3,
            west: 125.3,
            east: 125.75,
            max_distance_meters: 30_000,
            gcash_qr_url: String::new(),
            chat_retention_days: 30,
        };

        for tab in [
            "approvals",
            "payments",
            "orders",
            "users",
            "reports",
            "settings",
        ] {
            let html = render_admin_portal(&AdminPortalView {
                session: &session,
                tab,
                pending_approvals: std::slice::from_ref(&applicant),
                pending_payments: std::slice::from_ref(&payment),
                orders: &[],
                selected_order: None,
                integrity_report: None,
                users: std::slice::from_ref(&session.account),
                categories: &["Vegetables".into()],
                reports: None,
                audit_logs: &[],
                settings: Some(&cfg),
                user_query: "",
                notice: None,
                is_error: false,
            });
            assert!(!html.contains("<script"));
            assert!(!html.contains(".js"));
            assert!(html.contains("Suki Admin Console"));
            if tab == "approvals" && std::env::var_os("SUKI_DUMP_ADMIN_HTML").is_some() {
                let _ = std::fs::write("../.taste-skill/admin-approvals.html", &html);
            }
            if tab == "payments" && std::env::var_os("SUKI_DUMP_ADMIN_HTML").is_some() {
                let _ = std::fs::write("../.taste-skill/admin-payments.html", &html);
            }
        }
    }
}
