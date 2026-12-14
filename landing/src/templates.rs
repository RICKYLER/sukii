use std::fmt::Write;

use suki_shared::{pricing::peso, realtime::ChatMessage};

use crate::data::{
    ComputedQuote, DavaoDistrict, MarketHub, PriceItem, get_davao_districts, get_market_hubs,
    get_price_index,
};

pub(crate) fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn encode_query_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            b' ' => out.push('+'),
            _ => {
                let _ = write!(out, "%{:02X}", byte);
            }
        }
    }
    out
}

fn short_unit(unit: &str) -> &str {
    unit.strip_prefix("per ").unwrap_or(unit)
}

fn format_qty(qty_milli: i64, unit: &str) -> String {
    let unit = short_unit(unit);
    if qty_milli % 1000 == 0 {
        format!("{} {}", qty_milli / 1000, unit)
    } else {
        let whole = qty_milli / 1000;
        let tenths = (qty_milli % 1000) / 100;
        format!("{whole}.{tenths} {unit}")
    }
}

fn preset_href(preset: &str, district: &str) -> String {
    format!(
        "/?preset={}&district={}#calculator",
        encode_query_component(preset),
        encode_query_component(district)
    )
}

fn hub_image(hub_id: &str) -> &'static str {
    match hub_id {
        "bankerohan-produce" => "/assets/images/hero.jpg",
        "bankerohan-seafood" => "/assets/images/fish.jpg",
        "bankerohan-poultry" => "/assets/images/chicken.jpg",
        _ => "/assets/images/tomatoes.jpg",
    }
}

pub(crate) fn render_arrow_svg() -> &'static str {
    r##"<svg class="m-arrow" viewBox="0 0 12 12" aria-hidden="true"><line class="m-arrow__stem" x1="1" y1="6" x2="10" y2="6"/><polyline class="m-arrow__head" points="6,2 10,6 6,10"/></svg>"##
}

pub(crate) fn render_header(hubs: &[MarketHub]) -> String {
    let mut menu_cards = String::new();
    for hub in hubs {
        let img = hub_image(hub.id);
        let _ = write!(
            menu_cards,
            r##"<a class="menu-card span-4" href="/#hub-{id}">
                <div class="panel">
                    <img class="frame__img" src="{img}" alt="{name} wholesale market hub" width="640" height="420">
                </div>
                <span class="t-label muted">{tag}</span>
                <span class="t-card">{name} ({vendors} stalls)</span>
            </a>"##,
            id = escape_html(hub.id),
            img = img,
            tag = escape_html(hub.tag),
            name = escape_html(hub.name),
            vendors = hub.active_vendors,
        );
    }

    format!(
        r##"<header class="nav">
    <a class="skip-link" href="#top">Skip to content</a>
    <div class="wrap nav__bar">
        <a class="nav__logo" href="/" aria-label="Suki Davao home">
            <span class="mark" aria-hidden="true"></span>
            <span>Suki Davao</span>
        </a>
        <nav class="nav__links" aria-label="Primary navigation">
            <div class="nav__item">
                <a class="nav__link" href="/#hubs">
                    <span>Bankerohan</span>
                    <svg class="chev" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><polyline points="2,4 6,8 10,4"/></svg>
                </a>
                <div class="nav__menu" role="region" aria-label="Bankerohan Public Market sections">
                    <div class="wrap grid">
                        {menu_cards}
                    </div>
                </div>
            </div>
            <a class="nav__link" href="/#price-index">Prices</a>
            <a class="nav__link" href="/#calculator">Quote</a>
            <a class="nav__link" href="/#delivery">Delivery</a>
            <a class="nav__link" href="/#app">App</a>
        </nav>
        <div class="nav__actions">
            <a class="btn btn--secondary" href="/login">Sign in</a>
            <a class="btn btn--primary" href="/#calculator">Estimate basket {arrow}</a>
        </div>
        <input type="checkbox" id="nav-drawer" class="nav-check" aria-label="Toggle navigation menu">
        <label for="nav-drawer" class="nav__toggle" aria-label="Menu">
            <svg width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><line x1="3" y1="6" x2="17" y2="6"/><line x1="3" y1="14" x2="17" y2="14"/></svg>
        </label>
        <div class="nav__drawer" role="dialog" aria-label="Mobile menu">
            <a href="/#hubs">Bankerohan hub</a>
            <a href="/#price-index">Morning price index</a>
            <a href="/#calculator">Delivery calculator</a>
            <a href="/#delivery">Route coverage</a>
            <a href="/#app">Suki Mobile</a>
            <a href="/login">Sign in / Register</a>
            <a class="btn btn--primary" href="/#calculator">Estimate basket</a>
        </div>
    </div>
</header>"##,
        menu_cards = menu_cards,
        arrow = render_arrow_svg(),
    )
}

pub(crate) fn render_customer_header(
    basket_count: usize,
    order_count: usize,
    customer_name: &str,
    customer_email: &str,
) -> String {
    let trimmed_name = customer_name.trim();
    let initials: String = trimmed_name
        .split_whitespace()
        .filter_map(|part| part.chars().next())
        .take(2)
        .flat_map(|c| c.to_uppercase())
        .collect();
    let initials = if initials.is_empty() {
        "S".to_string()
    } else {
        initials
    };
    let short_name = trimmed_name.split_whitespace().next().unwrap_or("Account");

    format!(
        r##"<header class="nav">
    <a class="skip-link" href="#cust-h">Skip to content</a>
    <div class="wrap nav__bar">
        <a class="nav__logo" href="/customer" aria-label="Suki Davao Customer Portal">
            <span class="mark" aria-hidden="true"></span>
            <span>Suki Davao</span>
        </a>
        <nav class="nav__links" aria-label="Customer navigation">
            <a class="nav__link" href="#market">Market</a>
            <a class="nav__link" href="#orders">Orders ({order_count})</a>
            <a class="nav__link" href="#basket">Checkout</a>
        </nav>
        <div class="nav__actions">
            <a class="nav-basket" href="#basket" aria-label="Your Basket ({basket_count})" title="Your Basket ({basket_count})">
                <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <path d="M5 10h14l-1.5 9h-11z"/>
                    <path d="M9 10l2.5-5"/>
                    <path d="M15 10l-2.5-5"/>
                </svg>
                <span class="nav-basket__badge">{basket_count}</span>
            </a>
            <details class="nav-profile">
                <summary class="nav-profile__trigger" aria-label="Customer profile menu">
                    <span class="nav-profile__avatar" aria-hidden="true">{initials}</span>
                    <span class="nav-profile__name">{short_name}</span>
                    <svg class="chev" width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><polyline points="2.5 4.5 6 8 9.5 4.5"/></svg>
                </summary>
                <div class="nav-profile__menu" role="menu">
                    <div class="nav-profile__head">
                        <strong>{full_name}</strong>
                        <span>{email}</span>
                    </div>
                    <a class="nav-profile__item" href="/account?view=profile" role="menuitem">Account profile</a>
                    <a class="nav-profile__item" href="#basket" role="menuitem">Delivery addresses</a>
                    <a class="nav-profile__item" href="#orders" role="menuitem">My orders ({order_count})</a>
                    <form method="post" action="/logout" class="nav-profile__logout-form">
                        <button type="submit" class="nav-profile__logout" role="menuitem">Sign out</button>
                    </form>
                </div>
            </details>
        </div>
        <input type="checkbox" id="nav-drawer" class="nav-check" aria-label="Toggle customer menu">
        <label for="nav-drawer" class="nav__toggle" aria-label="Menu">
            <svg width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><line x1="3" y1="6" x2="17" y2="6"/><line x1="3" y1="14" x2="17" y2="14"/></svg>
        </label>
        <div class="nav__drawer" role="dialog" aria-label="Customer mobile menu">
            <a href="#market">Bankerohan Market</a>
            <a href="#orders">My Orders ({order_count})</a>
            <a href="#basket">Your Basket ({basket_count})</a>
            <a href="/account?view=profile">Account profile</a>
            <form method="post" action="/logout">
                <button type="submit" class="btn btn--secondary cust-drawer-out">Sign out</button>
            </form>
        </div>
    </div>
</header>"##,
        order_count = order_count,
        basket_count = basket_count,
        initials = escape_html(&initials),
        short_name = escape_html(short_name),
        full_name = escape_html(trimmed_name),
        email = escape_html(customer_email.trim()),
    )
}

pub(crate) fn render_rider_header(
    active_count: usize,
    rider_name: &str,
    rider_email: &str,
) -> String {
    let trimmed_name = rider_name.trim();
    let initials: String = trimmed_name
        .split_whitespace()
        .filter_map(|part| part.chars().next())
        .take(2)
        .flat_map(|c| c.to_uppercase())
        .collect();
    let initials = if initials.is_empty() {
        "R".to_string()
    } else {
        initials
    };
    let short_name = trimmed_name.split_whitespace().next().unwrap_or("Rider");

    format!(
        r##"<header class="nav">
    <a class="skip-link" href="#rider-h">Skip to content</a>
    <div class="wrap nav__bar">
        <a class="nav__logo" href="/rider" aria-label="Suki Davao Rider Dispatch">
            <span class="mark" aria-hidden="true"></span>
            <span>Suki Davao</span>
        </a>
        <nav class="nav__links" aria-label="Rider navigation">
            <a class="nav__link" href="/rider" aria-current="page">Dispatch ({active_count})</a>
            <a class="nav__link" href="#queue">Deliveries</a>
            <a class="nav__link" href="#workspace">Workspace</a>
            <a class="nav__link" href="/account?view=profile">Account</a>
        </nav>
        <div class="nav__actions">
            <details class="nav-profile">
                <summary class="nav-profile__trigger" aria-label="Rider profile menu">
                    <span class="nav-profile__avatar" aria-hidden="true">{initials}</span>
                    <span class="nav-profile__name">{short_name}</span>
                    <svg class="chev" width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><polyline points="2.5 4.5 6 8 9.5 4.5"/></svg>
                </summary>
                <div class="nav-profile__menu" role="menu">
                    <div class="nav-profile__head">
                        <strong>{full_name}</strong>
                        <span>{email}</span>
                    </div>
                    <a class="nav-profile__item" href="/rider" role="menuitem">Rider dispatch ({active_count})</a>
                    <a class="nav-profile__item" href="/account?view=profile" role="menuitem">Account profile</a>
                    <form method="post" action="/logout" class="nav-profile__logout-form">
                        <button type="submit" class="nav-profile__logout" role="menuitem">Sign out</button>
                    </form>
                </div>
            </details>
        </div>
        <input type="checkbox" id="nav-drawer" class="nav-check" aria-label="Toggle rider menu">
        <label for="nav-drawer" class="nav__toggle" aria-label="Menu">
            <svg width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><line x1="3" y1="6" x2="17" y2="6"/><line x1="3" y1="14" x2="17" y2="14"/></svg>
        </label>
        <div class="nav__drawer" role="dialog" aria-label="Rider mobile menu">
            <a href="/rider">Rider Dispatch ({active_count})</a>
            <a href="#queue">Delivery queue</a>
            <a href="#workspace">Active workspace</a>
            <a href="/account?view=profile">Account profile</a>
            <form method="post" action="/logout">
                <button type="submit" class="btn btn--secondary cust-drawer-out">Sign out</button>
            </form>
        </div>
    </div>
</header>"##,
        active_count = active_count,
        initials = escape_html(&initials),
        short_name = escape_html(short_name),
        full_name = escape_html(trimmed_name),
        email = escape_html(rider_email.trim()),
    )
}

pub(crate) fn render_vendor_header(
    incoming_count: usize,
    vendor_name: &str,
    vendor_email: &str,
) -> String {
    let trimmed_name = vendor_name.trim();
    let initials: String = trimmed_name
        .split_whitespace()
        .filter_map(|part| part.chars().next())
        .take(2)
        .flat_map(|c| c.to_uppercase())
        .collect();
    let initials = if initials.is_empty() {
        "V".to_string()
    } else {
        initials
    };
    let short_name = trimmed_name.split_whitespace().next().unwrap_or("Vendor");

    format!(
        r##"<header class="nav">
    <a class="skip-link" href="#top">Skip to content</a>
    <div class="wrap nav__bar">
        <a class="nav__logo" href="/vendor" aria-label="Suki Davao Vendor Stall">
            <span class="mark" aria-hidden="true"></span>
            <span>Suki Davao</span>
        </a>
        <nav class="nav__links" aria-label="Vendor navigation">
            <a class="nav__link" href="/vendor" aria-current="page">Stall</a>
            <a class="nav__link" href="#inventory">Inventory</a>
            <a class="nav__link" href="#incoming">Orders ({incoming_count})</a>
            <a class="nav__link" href="/account?view=profile">Account</a>
        </nav>
        <div class="nav__actions">
            <details class="nav-profile">
                <summary class="nav-profile__trigger" aria-label="Vendor profile menu">
                    <span class="nav-profile__avatar" aria-hidden="true">{initials}</span>
                    <span class="nav-profile__name">{short_name}</span>
                    <svg class="chev" width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><polyline points="2.5 4.5 6 8 9.5 4.5"/></svg>
                </summary>
                <div class="nav-profile__menu" role="menu">
                    <div class="nav-profile__head">
                        <strong>{full_name}</strong>
                        <span>{email}</span>
                    </div>
                    <a class="nav-profile__item" href="/vendor" role="menuitem">Vendor stall ({incoming_count})</a>
                    <a class="nav-profile__item" href="/account?view=profile" role="menuitem">Account profile</a>
                    <form method="post" action="/logout" class="nav-profile__logout-form">
                        <button type="submit" class="nav-profile__logout" role="menuitem">Sign out</button>
                    </form>
                </div>
            </details>
        </div>
        <input type="checkbox" id="nav-drawer" class="nav-check" aria-label="Toggle vendor menu">
        <label for="nav-drawer" class="nav__toggle" aria-label="Menu">
            <svg width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><line x1="3" y1="6" x2="17" y2="6"/><line x1="3" y1="14" x2="17" y2="14"/></svg>
        </label>
        <div class="nav__drawer" role="dialog" aria-label="Vendor mobile menu">
            <a href="/vendor" aria-current="page">Vendor Stall</a>
            <a href="#incoming">Incoming Orders ({incoming_count})</a>
            <a href="#inventory">Inventory</a>
            <a href="#product-editor">Add stall product</a>
            <a href="/account?view=profile">Account profile</a>
            <form method="post" action="/logout">
                <button type="submit" class="btn btn--secondary cust-drawer-out">Sign out</button>
            </form>
        </div>
    </div>
</header>"##,
        incoming_count = incoming_count,
        initials = escape_html(&initials),
        short_name = escape_html(short_name),
        full_name = escape_html(trimmed_name),
        email = escape_html(vendor_email.trim()),
    )
}

pub(crate) fn render_admin_header(
    pending_count: usize,
    admin_name: &str,
    admin_email: &str,
) -> String {
    let trimmed_name = admin_name.trim();
    let initials: String = trimmed_name
        .split_whitespace()
        .filter_map(|part| part.chars().next())
        .take(2)
        .flat_map(|c| c.to_uppercase())
        .collect();
    let initials = if initials.is_empty() {
        "AD".to_string()
    } else {
        initials
    };
    let short_name = trimmed_name.split_whitespace().next().unwrap_or("Admin");

    format!(
        r##"<header class="nav">
    <a class="skip-link" href="#top">Skip to content</a>
    <div class="wrap nav__bar">
        <a class="nav__logo" href="/admin" aria-label="Suki Davao Admin Console">
            <span class="mark" aria-hidden="true"></span>
            <span>Suki Davao</span>
        </a>
        <nav class="nav__links" aria-label="Admin navigation">
            <a class="nav__link" href="/admin?tab=approvals">Approvals ({pending_count})</a>
            <a class="nav__link" href="/admin?tab=payments">Payments</a>
            <a class="nav__link" href="/admin?tab=orders">Orders</a>
            <a class="nav__link" href="/admin?tab=reports">Reports</a>
            <a class="nav__link" href="/account?view=profile">Account</a>
        </nav>
        <div class="nav__actions">
            <details class="nav-profile">
                <summary class="nav-profile__trigger" aria-label="Admin profile menu">
                    <span class="nav-profile__avatar" aria-hidden="true">{initials}</span>
                    <span class="nav-profile__name">{short_name}</span>
                    <svg class="chev" width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><polyline points="2.5 4.5 6 8 9.5 4.5"/></svg>
                </summary>
                <div class="nav-profile__menu" role="menu">
                    <div class="nav-profile__head">
                        <strong>{full_name}</strong>
                        <span>{email}</span>
                    </div>
                    <a class="nav-profile__item" href="/admin?tab=approvals" role="menuitem">Admin console ({pending_count})</a>
                    <a class="nav-profile__item" href="/admin?tab=settings" role="menuitem">Platform settings</a>
                    <a class="nav-profile__item" href="/account?view=profile" role="menuitem">Account profile</a>
                    <form method="post" action="/logout" class="nav-profile__logout-form">
                        <button type="submit" class="nav-profile__logout" role="menuitem">Sign out</button>
                    </form>
                </div>
            </details>
        </div>
        <input type="checkbox" id="nav-drawer" class="nav-check" aria-label="Toggle admin menu">
        <label for="nav-drawer" class="nav__toggle" aria-label="Menu">
            <svg width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><line x1="3" y1="6" x2="17" y2="6"/><line x1="3" y1="14" x2="17" y2="14"/></svg>
        </label>
        <div class="nav__drawer" role="dialog" aria-label="Admin mobile menu">
            <a href="/admin?tab=approvals">Approvals ({pending_count})</a>
            <a href="/admin?tab=payments">Payments</a>
            <a href="/admin?tab=orders">Orders &amp; dispatch</a>
            <a href="/admin?tab=users">Users &amp; categories</a>
            <a href="/admin?tab=reports">Reports &amp; audit</a>
            <a href="/admin?tab=settings">Settings</a>
            <a href="/account?view=profile">Account profile</a>
            <form method="post" action="/logout">
                <button type="submit" class="btn btn--secondary cust-drawer-out">Sign out</button>
            </form>
        </div>
    </div>
</header>"##,
        pending_count = pending_count,
        initials = escape_html(&initials),
        short_name = escape_html(short_name),
        full_name = escape_html(trimmed_name),
        email = escape_html(admin_email.trim()),
    )
}

fn render_hero(quote: &ComputedQuote) -> String {
    let mut first_line = String::from("2 kg Yellowfin Tuna");
    if let Some(line) = quote.lines.first() {
        first_line = format!(
            "{} {}",
            format_qty(line.qty_milli, &line.item.unit),
            line.item.name
        );
    }

    format!(
        r##"<section class="hero hero--centred" data-enter aria-labelledby="hero-h">
    <div class="wrap">
        <div class="hero-text">
            <div class="hero__c">
                <a class="pill" href="#price-index">Bankerohan Public Market · Live Dawn Index</a>
                <h1 id="hero-h">Wholesale Bankerohan prices at dawn.</h1>
                <p class="hero__lead">Order direct from verified Bankerohan Public Market stallholders. Exact centavo pricing shared with Suki Mobile, with weighted Davao delivery from ₱85.</p>
                <div class="btn-row">
                    <a class="btn btn--primary" href="#calculator">Build morning basket {arrow}</a>
                    <a class="btn btn--secondary" href="#price-index">Compare market rates</a>
                </div>
            </div>
            <div class="hero__window">
                <div class="ly-piece d-win d-win--dark">
                    <div class="d-win__bar">
                        <span class="d-win__dots" aria-hidden="true"><i></i><i></i><i></i></span>
                        <b>suki-ledger · live dispatch</b>
                        <span class="sp"></span>
                        <span>{district} · {total}</span>
                    </div>
                    <div class="d-win__body">
                        <div class="inbox">
                            <div class="q">Search Bankerohan crates...</div>
                            <div class="t is-on">
                                <i style="background:#99f6e4">BP</i>
                                <b>Produce Bagsakan Wing</b>
                                <time>05:40</time>
                                <span>{total} · Save {savings}</span>
                            </div>
                            <div class="t">
                                <i style="background:#bae6fd">BS</i>
                                <b>Bankerohan Seafood Row</b>
                                <time>05:55</time>
                                <span>Yellowfin tuna weighed at dawn</span>
                            </div>
                            <div class="t">
                                <i style="background:#fde68a">BF</i>
                                <b>Bankerohan Fruit Arcade</b>
                                <time>06:10</time>
                                <span>Puyat durian &amp; sweet mangoes</span>
                            </div>
                            <div class="t">
                                <i style="background:#cbd5e1">DR</i>
                                <b>Dispatch · {district}</b>
                                <time>~{mins}m</time>
                                <span>From Bankerohan · Base ₱85</span>
                            </div>
                        </div>
                        <div class="convo">
                            <div class="d-chat">
                                <div class="d-msg d-msg--me">Quote {first_line} delivered to {district}</div>
                                <div class="d-tool">suki_shared::delivery::weighted_fee({km:.1} km) -> {delivery} · {us} µs</div>
                                <div class="d-msg d-msg--bot">
                                    Crate weighed at bagsakan cost: <b>{total} delivered</b> ({pct} below mall retail).
                                    <small>{savings} saved</small>
                                </div>
                                <div class="acts">
                                    <span>Centavo-exact</span>
                                    <span>Zero JS SSR</span>
                                </div>
                            </div>
                        </div>
                    </div>
                </div>
            </div>
        </div>
    </div>
</section>"##,
        arrow = render_arrow_svg(),
        district = escape_html(&quote.district.name),
        total = escape_html(&quote.total_peso()),
        savings = escape_html(&quote.savings_peso()),
        mins = quote.district.est_minutes,
        first_line = escape_html(&first_line),
        km = quote.district.distance_km,
        delivery = escape_html(&quote.delivery_peso()),
        us = quote.calculated_in_microseconds,
        pct = escape_html(&quote.savings_percent_label()),
    )
}

fn render_hubs(hubs: &[MarketHub]) -> String {
    let mut cards = String::new();
    for hub in hubs {
        let img = hub_image(hub.id);
        let _ = write!(
            cards,
            r##"<article class="card card--open span-4" id="hub-{id}">
    <span class="t-label muted">{tag}</span>
    <h3>{name}</h3>
    <p class="t-small muted">{vendors} verified suki stalls · {location}</p>
    <div class="panel">
        <span class="m-zoom">
            <img class="frame__img" src="{img}" alt="{name} wholesale market hub in Davao City" loading="lazy" width="640" height="420">
        </span>
    </div>
</article>"##,
            id = escape_html(hub.id),
            tag = escape_html(hub.tag),
            name = escape_html(hub.name),
            vendors = hub.active_vendors,
            location = escape_html(hub.location),
            img = img,
        );
    }

    format!(
        r##"<section class="bg-mist" id="hubs" aria-labelledby="hubs-h">
    <div class="wrap">
        <div class="section-head">
            <span class="t-label muted">Bankerohan Launch Hub</span>
            <h2 id="hubs-h">Bankerohan Public Market, one consolidated dawn dispatch.</h2>
            <p class="t-lead">Focused 100% on Davao City's flagship trading post: produce, wet catch, and poultry weighed at Bankerohan before dispatch to your barangay.</p>
        </div>
        <div class="grid hub-cards">
            {cards}
        </div>
    </div>
</section>"##
    )
}

fn render_price_index(items: &[PriceItem], quote: &ComputedQuote) -> String {
    let mut rows = String::new();
    for item in items {
        let palengke = peso(item.palengke_centavos);
        let supermarket = peso(item.supermarket_centavos);
        let _ = write!(
            rows,
            r##"<article class="price-row">
    <div class="price-row__item">
        <img class="price-row__thumb" src="{img}" alt="{name}" loading="lazy" width="48" height="48">
        <div>
            <span class="price-row__name">{name}</span>
            <span class="price-row__origin">{origin}</span>
        </div>
    </div>
    <div class="price-row__palengke">{palengke} <span>/ {unit}</span></div>
    <div class="price-row__compare">
        <span class="price-row__retail">{supermarket}</span>
        <span class="price-row__save">Save {savings}%</span>
    </div>
    <form method="get" action="/#calculator">
        <input type="hidden" name="district" value="{district}">
        <input type="hidden" name="basket" value="{basket}">
        <input type="hidden" name="action" value="add:{slug}">
        <button type="submit" class="btn btn--secondary">Add to quote</button>
    </form>
</article>"##,
            img = escape_html(&item.image_path),
            name = escape_html(&item.name),
            origin = escape_html(&item.origin_market),
            palengke = escape_html(&palengke),
            unit = escape_html(short_unit(&item.unit)),
            supermarket = escape_html(&supermarket),
            savings = item.savings_percent,
            district = escape_html(&quote.district.name),
            basket = escape_html(&quote.basket_param),
            slug = escape_html(&item.slug),
        );
    }

    format!(
        r##"<section id="price-index" aria-labelledby="price-index-h">
    <div class="wrap">
        <div class="section-head section-head--split">
            <div>
                <span class="t-label muted">Morning Price Ledger</span>
                <h2 id="price-index-h">Verified dawn stall rates versus Davao mall retail.</h2>
            </div>
            <p class="t-small muted">Centavo-exact integers via <code>suki-shared</code>. Add items directly into the Rust quote engine.</p>
        </div>
        <div class="price-ledger">
            {rows}
        </div>
    </div>
</section>"##
    )
}

fn render_calculator(quote: &ComputedQuote, districts: &[DavaoDistrict]) -> String {
    let presets = [
        ("seafood", "Seafood & Kinilaw"),
        ("fruit", "Davao Fruit Crate"),
        ("greens", "Highland Greens"),
    ];
    let mut tabs_html = String::new();
    for (slug, label) in presets {
        let selected = if quote.active_preset == slug {
            "true"
        } else {
            "false"
        };
        let _ = write!(
            tabs_html,
            r##"<a class="tab" href="{href}" aria-selected="{selected}">{label}</a>"##,
            href = escape_html(&preset_href(slug, &quote.district.name)),
        );
    }

    let mut district_options = String::new();
    for d in districts {
        let selected = if d.name == quote.district.name {
            " selected"
        } else {
            ""
        };
        let _ = write!(
            district_options,
            r#"<option value="{name}"{selected}>{name} ({km:.1} km · ~{mins} min)</option>"#,
            name = escape_html(&d.name),
            km = d.distance_km,
            mins = d.est_minutes,
        );
    }

    let mut basket_rows = String::new();
    if quote.lines.is_empty() {
        basket_rows.push_str(r##"<div class="basket-empty">No items selected yet. Choose a preset or add items from the morning price ledger.</div>"##);
    } else {
        for line in &quote.lines {
            let _ = write!(
                basket_rows,
                r##"<div class="basket-item">
    <div class="basket-item__left">
        <img class="basket-item__thumb" src="{img}" alt="{name}" width="36" height="36">
        <div class="basket-item__info">
            <strong>{name}</strong>
            <span class="basket-item__meta">{qty} · {unit_price}/{unit}</span>
        </div>
    </div>
    <div class="basket-item__controls">
        <form method="get" action="/#calculator">
            <input type="hidden" name="district" value="{district}">
            <input type="hidden" name="basket" value="{basket}">
            <input type="hidden" name="action" value="dec:{slug}">
            <button type="submit" class="qty-btn" aria-label="Decrease {name} quantity">−</button>
        </form>
        <span class="qty-val">{line_total}</span>
        <form method="get" action="/#calculator">
            <input type="hidden" name="district" value="{district}">
            <input type="hidden" name="basket" value="{basket}">
            <input type="hidden" name="action" value="inc:{slug}">
            <button type="submit" class="qty-btn" aria-label="Increase {name} quantity">+</button>
        </form>
    </div>
</div>"##,
                img = escape_html(&line.item.image_path),
                name = escape_html(&line.item.name),
                qty = escape_html(&format_qty(line.qty_milli, &line.item.unit)),
                unit_price = escape_html(&peso(line.item.palengke_centavos)),
                unit = escape_html(short_unit(&line.item.unit)),
                district = escape_html(&quote.district.name),
                basket = escape_html(&quote.basket_param),
                slug = escape_html(&line.item.slug),
                line_total = escape_html(&peso(line.line_centavos)),
            );
        }
    }

    format!(
        r##"<section class="ground-inverse" id="calculator" aria-labelledby="calc-h">
    <div class="wrap">
        <div class="grid quote-split">
            <div class="span-5">
                <div class="section-head">
                    <span class="t-label muted">Pure-Rust Quote Engine</span>
                    <h2 id="calc-h">Exact district freight, zero client scripts.</h2>
                    <p>Switch crate presets, choose your Davao barangay, or adjust item quantities. Every quote runs server-side in Rust via <code>weighted_fee</code>.</p>
                </div>
                <nav class="tabs" aria-label="Basket presets">
                    {tabs_html}
                </nav>
                <dl class="quote-facts">
                    <div>
                        <dt>Selected route</dt>
                        <dd id="quote-eta">{district} · {km:.1} km (~{mins} min)</dd>
                    </div>
                    <div>
                        <dt>Server compute</dt>
                        <dd id="quote-timing">{us} µs in Rust</dd>
                    </div>
                </dl>
            </div>
            <div class="span-6 start-7">
                <div class="quote-panel">
                    <form class="district-form" method="get" action="/#calculator">
                        <label for="district-select">Davao delivery district</label>
                        <div class="district-row">
                            <select id="district-select" class="sim-select" name="district">
                                {district_options}
                            </select>
                            <input type="hidden" name="basket" value="{basket}">
                            <input type="hidden" name="preset" value="{preset}">
                            <button type="submit" class="btn btn--primary">Update quote</button>
                        </div>
                    </form>
                    <div class="basket-list">
                        {basket_rows}
                    </div>
                    <div class="quote-summary">
                        <div class="quote-line">
                            <span>Bagsakan subtotal</span>
                            <span>{subtotal}</span>
                        </div>
                        <div class="quote-line">
                            <span>Weighted delivery fee (min ₱85)</span>
                            <span>{delivery}</span>
                        </div>
                        <div class="quote-line">
                            <span>Supermarket equivalent</span>
                            <span>{retail}</span>
                        </div>
                        <div class="quote-line quote-line--total">
                            <span>Delivered total</span>
                            <span>{total}</span>
                        </div>
                        <div class="quote-line quote-line--save">
                            <span>Net household savings</span>
                            <span>{savings} ({savings_pct} cheaper)</span>
                        </div>
                    </div>
                </div>
            </div>
        </div>
    </div>
</section>"##,
        tabs_html = tabs_html,
        district = escape_html(&quote.district.name),
        km = quote.district.distance_km,
        mins = quote.district.est_minutes,
        us = quote.calculated_in_microseconds,
        district_options = district_options,
        basket = escape_html(&quote.basket_param),
        preset = escape_html(&quote.active_preset),
        basket_rows = basket_rows,
        subtotal = escape_html(&quote.subtotal_peso()),
        delivery = escape_html(&quote.delivery_peso()),
        retail = escape_html(&quote.retail_total_peso()),
        total = escape_html(&quote.total_peso()),
        savings = escape_html(&quote.savings_peso()),
        savings_pct = escape_html(&quote.savings_percent_label()),
    )
}

fn render_statement() -> String {
    r##"<section id="statement" aria-labelledby="statement-h">
    <div class="wrap">
        <h2 id="statement-h" class="t-label">Why Suki Exists</h2>
        <p class="statement-text">Every peso stays transparent between <strong>Mindanao farmers</strong>, wet-market vendors, and neighborhood kitchens — no inflated markups, no surge multipliers, and zero browser bloat.</p>
        <dl class="statement-stats">
            <div>
                <dt>Dedicated launch hub</dt>
                <dd>Bankerohan Public Market</dd>
                <p class="t-small muted">Single-origin quality control across produce, fish, and meat stalls.</p>
            </div>
            <div>
                <dt>Delivery fairness</dt>
                <dd>₱85 base + ₱7/km + ₱5/kg</dd>
                <p class="t-small muted">Single consolidated trip fee calculated once per basket.</p>
            </div>
            <div>
                <dt>Frontend footprint</dt>
                <dd>100% Pure Rust · 0 JS bytes</dd>
                <p class="t-small muted">Zero client scripts, zero trackers, instant form round-trips.</p>
            </div>
        </dl>
    </div>
</section>"##
        .to_string()
}

fn render_delivery() -> String {
    r##"<section class="ground-surface" id="delivery" aria-labelledby="delivery-h">
    <div class="wrap">
        <div class="grid">
            <div class="span-5">
                <div class="section-head">
                    <span class="t-label muted">Bankerohan Dispatch</span>
                    <h2 id="delivery-h">Direct morning runs straight from Bankerohan Public Market.</h2>
                    <p>Every order starts at Bankerohan: weighed at dawn, packed into food-grade insulated totes, and routed turn-by-turn across central and south Davao City.</p>
                </div>
                <dl class="delivery-points">
                    <div>
                        <dt>Minimum trip floor</dt>
                        <dd>₱85.00 central zone</dd>
                    </div>
                    <div>
                        <dt>Route distance step</dt>
                        <dd>₱7.00 per road kilometer</dd>
                    </div>
                    <div>
                        <dt>Load fairness factor</dt>
                        <dd>₱5.00 per weighed kilogram</dd>
                    </div>
                </dl>
            </div>
            <div class="delivery-frame span-6 start-7">
                <img class="hub-map-img" src="/assets/images/davao-dispatch-map.jpg" alt="Bankerohan Public Market street dispatch map showing directional routes to Poblacion, Bajada, Matina, Maa, and Ecoland" loading="lazy" decoding="async" width="1280" height="960">
            </div>
        </div>
    </div>
</section>"##
        .to_string()
}

fn render_app_section(quote: &ComputedQuote) -> String {
    let mut cards_html = String::new();
    for line in quote.lines.iter().take(2) {
        let _ = write!(
            cards_html,
            r##"<div class="device__card">
    <img src="{img}" alt="{name}" width="140" height="76" loading="lazy" decoding="async">
    <div>
        <strong>{name}</strong>
        <span>{price}</span>
    </div>
</div>"##,
            img = escape_html(&line.item.image_path),
            name = escape_html(&line.item.name),
            price = escape_html(&peso(line.line_centavos)),
        );
    }

    format!(
        r##"<section id="app" aria-labelledby="app-h">
    <div class="wrap">
        <div class="grid">
            <div class="span-5">
                <div class="section-head">
                    <span class="t-label muted">Suki Mobile · Built in Rust</span>
                    <h2 id="app-h">One shared pricing core across web and Android.</h2>
                    <p>Both this Axum landing server and the Suki Android app import <code>suki-shared</code> directly, guaranteeing identical centavo totals from price preview to rider handoff.</p>
                </div>
                <div class="btn-row">
                    <a class="btn btn--primary" href="#calculator">Test live calculator {arrow}</a>
                </div>
                <dl class="app-facts">
                    <div>
                        <dt>Shared domain crate</dt>
                        <dd>suki_shared::pricing</dd>
                    </div>
                    <div>
                        <dt>Selected district</dt>
                        <dd>{district}</dd>
                    </div>
                    <div>
                        <dt>Current total</dt>
                        <dd>{total}</dd>
                    </div>
                </dl>
            </div>
            <div class="phone-frame span-6 start-7">
                <div class="device" role="region" aria-label="Suki Android checkout preview">
                    <div class="device__bar">
                        <strong>Suki Davao</strong>
                        <span>Dawn Wave · ~{mins}m</span>
                    </div>
                    <div class="device__chips">
                        <span class="is-on">{district}</span>
                        <span>Cash / GCash</span>
                        <span>Weighted</span>
                    </div>
                    <div class="device__grid">
                        {cards_html}
                    </div>
                    <div class="device__card">
                        <div>
                            <strong>Weighted Freight ({district})</strong>
                            <span>{delivery} · Saved {savings}</span>
                        </div>
                    </div>
                    <div class="device__foot">
                        <span>Delivered Total</span>
                        <strong>{total}</strong>
                    </div>
                </div>
            </div>
        </div>
    </div>
</section>"##,
        arrow = render_arrow_svg(),
        district = escape_html(&quote.district.name),
        total = escape_html(&quote.total_peso()),
        mins = quote.district.est_minutes,
        cards_html = cards_html,
        delivery = escape_html(&quote.delivery_peso()),
        savings = escape_html(&quote.savings_peso()),
    )
}

fn render_footer(quote: &ComputedQuote) -> String {
    format!(
        r##"<footer class="closing" id="contact">
    <div class="wrap">
        <div class="closing__cta">
            <span class="t-label muted">Ready for tomorrow’s dawn run?</span>
            <h2>Skip the 5 AM palengke traffic without paying mall markups.</h2>
            <div class="btn-row">
                <a class="btn btn--primary btn--xl" href="#calculator">Estimate your crate {arrow}</a>
                <a class="btn btn--secondary btn--xl" href="#price-index">Morning rates</a>
            </div>
        </div>
        <div class="closing__links">
            <div class="grid">
                <div class="span-4">
                    <a class="nav__logo" href="#top"><span class="mark" aria-hidden="true"></span><span>Suki Davao</span></a>
                    <p class="footer__lede">Direct-from-bagsakan fresh food dispatch across Davao City, built in 100% pure Rust.</p>
                </div>
                <div class="span-2 footer__col">
                    <h3>Bankerohan</h3>
                    <ul>
                        <li><a href="#hub-bankerohan-produce">Produce Bagsakan</a></li>
                        <li><a href="#hub-bankerohan-seafood">Seafood Wing</a></li>
                        <li><a href="#hub-bankerohan-poultry">Fruit &amp; Meat Hall</a></li>
                    </ul>
                </div>
                <div class="span-2 footer__col">
                    <h3>Tools</h3>
                    <ul>
                        <li><a href="#price-index">Morning Ledger</a></li>
                        <li><a href="#calculator">Quote Engine</a></li>
                        <li><a href="/health">Health JSON</a></li>
                    </ul>
                </div>
                <div class="span-2 footer__col">
                    <h3>Platform</h3>
                    <ul>
                        <li><a href="#delivery">Route Formula</a></li>
                        <li><a href="#app">Suki Android</a></li>
                        <li><a href="/api/prices">Prices API</a></li>
                    </ul>
                </div>
            </div>
            <div class="footer__legal">
                <span>Sample {district} basket: {total} delivered (saved {savings})</span>
                <span>Suki Davao · Pure Rust + Axum + suki-shared</span>
            </div>
        </div>
    </div>
</footer>
<nav class="actionbar" aria-label="Quick mobile actions">
    <a class="btn btn--primary" href="#calculator">Quote · {total}</a>
</nav>"##,
        district = escape_html(&quote.district.name),
        arrow = render_arrow_svg(),
        total = escape_html(&quote.total_peso()),
        savings = escape_html(&quote.savings_peso()),
    )
}

pub(crate) struct OrderChatProps<'a> {
    pub section_id: &'a str,
    pub heading_id: &'a str,
    pub eyebrow: &'a str,
    pub title: &'a str,
    pub viewer_role: &'a str,
    pub messages: &'a [ChatMessage],
    pub post_action: &'a str,
    pub refresh_href: &'a str,
    pub close_href: Option<&'a str>,
    pub input_id: &'a str,
    pub placeholder: &'a str,
    pub empty_text: &'a str,
    pub quick_replies: &'a [&'a str],
    pub hidden_fields: &'a [(&'a str, &'a str)],
    pub use_js_fill_chips: bool,
}

fn chat_role_label(role: &str) -> &str {
    match role {
        "customer" => "Customer",
        "vendor" => "Vendor",
        "courier" => "Rider",
        "admin" => "Admin",
        _ => role,
    }
}

fn format_davao_hhmm(unix_secs: i64) -> String {
    let day_secs = (unix_secs.saturating_add(8 * 3600)).rem_euclid(86_400);
    let hours = day_secs / 3600;
    let minutes = (day_secs % 3600) / 60;
    format!("{hours:02}:{minutes:02}")
}

pub(crate) fn render_order_chat(props: &OrderChatProps<'_>) -> String {
    let msg_count = props.messages.len();
    let count_label = if msg_count == 1 {
        "1 message".to_string()
    } else {
        format!("{msg_count} messages")
    };

    let close_btn = match props.close_href {
        Some(href) => format!(
            r##"<a class="btn btn--secondary suki-chat__action" href="{href}">Close chat</a>"##,
            href = escape_html(href),
        ),
        None => String::new(),
    };

    let body_html = if props.messages.is_empty() {
        format!(
            r##"<p class="suki-chat__empty">{}</p>"##,
            escape_html(props.empty_text)
        )
    } else {
        let mut list =
            String::from(r##"<div class="suki-chat__list" role="log" aria-live="polite">"##);
        for msg in props.messages {
            let is_self = msg.sender_role == props.viewer_role;
            let bubble_cls = if is_self {
                "suki-chat__msg suki-chat__msg--self"
            } else {
                "suki-chat__msg"
            };
            let _ = write!(
                list,
                r##"<article class="{bubble_cls}">
                    <div class="suki-chat__meta">
                        <strong>{sender}</strong>
                        <span class="suki-chat__role">{role}</span>
                        <time class="suki-chat__time">{time}</time>
                    </div>
                    <p class="suki-chat__text">{content}</p>
                </article>"##,
                sender = escape_html(&msg.sender_name),
                role = escape_html(chat_role_label(&msg.sender_role)),
                time = format_davao_hhmm(msg.created_at),
                content = escape_html(&msg.content),
            );
        }
        list.push_str("</div>");
        list
    };

    let mut hidden_html = String::new();
    for (k, v) in props.hidden_fields {
        let _ = write!(
            hidden_html,
            r##"<input type="hidden" name="{k}" value="{v}">"##,
            k = escape_html(k),
            v = escape_html(v),
        );
    }

    let chips_html = if props.quick_replies.is_empty() {
        String::new()
    } else {
        let mut chips = String::from(
            r##"<div class="suki-chat__chips" role="group" aria-label="Quick replies">"##,
        );
        for reply in props.quick_replies {
            let reply_esc = escape_html(reply);
            if props.use_js_fill_chips {
                let _ = write!(
                    chips,
                    r##"<button type="button" class="suki-chat__chip rider-chip-btn" data-fill-target="{input_id}" data-fill-val="{reply_esc}">{reply_esc}</button>"##,
                    input_id = escape_html(props.input_id),
                );
            } else {
                let _ = write!(
                    chips,
                    r##"<form method="post" action="{action}" class="suki-chat__chip-form">
                        {hidden_html}
                        <input type="hidden" name="body" value="{reply_esc}">
                        <button type="submit" class="suki-chat__chip">{reply_esc}</button>
                    </form>"##,
                    action = escape_html(props.post_action),
                );
            }
        }
        chips.push_str("</div>");
        chips
    };

    format!(
        r##"<section class="suki-chat" id="{section_id}" aria-labelledby="{heading_id}">
            <div class="suki-chat__head">
                <div>
                    <span class="t-label muted">{eyebrow}</span>
                    <h3 id="{heading_id}">{title}</h3>
                </div>
                <div class="suki-chat__head-actions">
                    <span class="suki-chat__count">{count_label}</span>
                    <a class="btn btn--secondary suki-chat__action" href="{refresh_href}">Refresh chat</a>
                    {close_btn}
                </div>
            </div>
            {body_html}
            {chips_html}
            <form class="suki-chat__form" method="post" action="{post_action}">
                {hidden_html}
                <label class="auth-label" for="{input_id}">Send a message</label>
                <div class="suki-chat__row">
                    <input class="auth-input" id="{input_id}" name="body" type="text" maxlength="500" required placeholder="{placeholder}">
                    <button type="submit" class="btn btn--primary suki-chat__send">Send</button>
                </div>
            </form>
        </section>"##,
        section_id = escape_html(props.section_id),
        heading_id = escape_html(props.heading_id),
        eyebrow = escape_html(props.eyebrow),
        title = escape_html(props.title),
        refresh_href = escape_html(props.refresh_href),
        post_action = escape_html(props.post_action),
        input_id = escape_html(props.input_id),
        placeholder = escape_html(props.placeholder),
    )
}

pub(crate) fn render_document(
    title: &str,
    description: &str,
    body_class: &str,
    header: &str,
    main_html: &str,
    footer_html: &str,
) -> String {
    let css = crate::style::render_css();
    let title_esc = escape_html(title);
    let desc_esc = escape_html(description);
    let class_attr = if body_class.is_empty() {
        String::new()
    } else {
        format!(r#" class="{}""#, escape_html(body_class))
    };

    format!(
        r##"<!DOCTYPE html>
<html lang="en" data-type="software" data-radius="soft" data-buttons="pill" data-motion="quiet">
<head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <meta name="page-type" content="software">
    <meta name="site-kind" content="software">
    <title>{title_esc}</title>
    <meta name="description" content="{desc_esc}">
    <link rel="icon" type="image/svg+xml" href="/assets/favicon.svg">
    <meta property="og:title" content="{title_esc}">
    <meta property="og:description" content="{desc_esc}">
    <meta property="og:image" content="/assets/share.jpg">
    <link rel="preconnect" href="https://fonts.googleapis.com">
    <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
    <link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Host+Grotesk:wght@400;500;600;700&display=swap">
    <style>{css}</style>
</head>
<body{class_attr}>
{header}
<main id="top">
{main_html}
</main>
{footer_html}
</body>
</html>"##
    )
}

pub fn render_landing_page(quote: &ComputedQuote) -> String {
    let hubs = get_market_hubs();
    let prices = get_price_index();
    let districts = get_davao_districts();

    let header = render_header(&hubs);
    let hero = render_hero(quote);
    let hubs_section = render_hubs(&hubs);
    let price_section = render_price_index(&prices, quote);
    let calc_section = render_calculator(quote, &districts);
    let statement_section = render_statement();
    let delivery_section = render_delivery();
    let app_section = render_app_section(quote);
    let footer = render_footer(quote);

    let main_html = format!(
        "{hero}\n{hubs_section}\n{price_section}\n{calc_section}\n{statement_section}\n{delivery_section}\n{app_section}"
    );
    render_document(
        "Suki Davao — Wholesale Bankerohan Prices & Weighted Delivery",
        "Direct wholesale produce, fresh catch, and weighted delivery across Davao City from Bankerohan Public Market.",
        "",
        &header,
        &main_html,
        &footer,
    )
}
