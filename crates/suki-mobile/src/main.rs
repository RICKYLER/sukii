mod account;
mod api;
mod checkout;
mod gps;
mod icons;
mod map;
mod market;
mod orders;
mod resilience;
mod rider;
mod splash;
mod staff;
mod styles;
mod tracking;
mod vault;
mod vendor;

use api::Api;
use dioxus::prelude::*;
use resilience::{CatalogLoadState, RetryPanel};
use suki_shared::{
    admin::Settings,
    auth::{Account, Role, SessionAccount},
    catalog::{BasketLine, Favorites, Product},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Market,
    Favorites,
    Basket,
    Orders,
    Messages,
    Account,
    Dashboard,
}

fn normalize_path(path: &str) -> &str {
    let without_query = path.split(['?', '#']).next().unwrap_or(path);
    let trimmed = without_query.trim_end_matches('/');
    if trimmed.is_empty() { "/" } else { trimmed }
}

fn parse_path(path: &str) -> (Page, Option<String>) {
    match normalize_path(path) {
        "/" | "/market" => (Page::Market, None),
        "/favorites" => (Page::Favorites, None),
        "/basket" => (Page::Basket, None),
        "/orders" => (Page::Orders, None),
        "/messages" => (Page::Messages, None),
        "/account" => (Page::Account, None),
        "/dashboard" => (Page::Dashboard, None),
        other => {
            if let Some(id) = other.strip_prefix("/orders/")
                && !id.is_empty()
                && !id.contains('/')
            {
                return (Page::Orders, Some(id.to_string()));
            }
            if let Some(id) = other.strip_prefix("/messages/")
                && !id.is_empty()
                && !id.contains('/')
            {
                return (Page::Messages, Some(id.to_string()));
            }
            (Page::Market, None)
        }
    }
}

fn route_path(page: Page, active_order: Option<&str>) -> String {
    match page {
        Page::Market => "/market".into(),
        Page::Favorites => "/favorites".into(),
        Page::Basket => "/basket".into(),
        Page::Orders => match active_order {
            Some(id) if !id.is_empty() => format!("/orders/{id}"),
            _ => "/orders".into(),
        },
        Page::Messages => match active_order {
            Some(id) if !id.is_empty() => format!("/messages/{id}"),
            _ => "/messages".into(),
        },
        Page::Account => "/account".into(),
        Page::Dashboard => "/dashboard".into(),
    }
}

fn guard_route(
    page: Page,
    active_order: Option<String>,
    account: Option<&Account>,
    admin_access: bool,
) -> (Page, Option<String>) {
    let scoped_order = matches!(page, Page::Orders | Page::Messages)
        .then_some(active_order)
        .flatten();
    match account {
        None => {
            if page == Page::Dashboard {
                (Page::Account, None)
            } else {
                (page, scoped_order)
            }
        }
        Some(account) => {
            let fallback = (home_for(account, admin_access), None);
            let is_customer = account.has_role(Role::Customer);
            let is_vendor = account.has_role(Role::Vendor);
            match page {
                Page::Dashboard => {
                    if can_open_dashboard(account, admin_access) {
                        (Page::Dashboard, None)
                    } else {
                        fallback
                    }
                }
                Page::Market | Page::Favorites | Page::Basket => {
                    if is_customer {
                        (page, None)
                    } else {
                        fallback
                    }
                }
                Page::Orders | Page::Messages => {
                    if !is_vendor || is_customer {
                        (page, scoped_order)
                    } else {
                        fallback
                    }
                }
                Page::Account => (Page::Account, None),
            }
        }
    }
}

fn page_title(page: Page, active_order: Option<&str>) -> &'static str {
    match page {
        Page::Market => "Market · Suki Davao",
        Page::Favorites => "Favorites · Suki Davao",
        Page::Basket => "Basket · Suki Davao",
        Page::Orders if active_order.is_some() => "Order details · Suki Davao",
        Page::Orders => "Orders · Suki Davao",
        Page::Messages if active_order.is_some() => "Conversation · Suki Davao",
        Page::Messages => "Messages · Suki Davao",
        Page::Account => "Account · Suki Davao",
        Page::Dashboard => "Dashboard · Suki Davao",
    }
}

fn initial_browser_path() -> String {
    #[cfg(target_arch = "wasm32")]
    if let Some(pathname) = web_sys::window().and_then(|w| w.location().pathname().ok())
        && !pathname.is_empty()
    {
        return pathname;
    }
    "/".into()
}

fn sync_browser_path(path: &str, replace: bool) {
    #[cfg(target_arch = "wasm32")]
    {
        let Ok(path_json) = serde_json::to_string(path) else {
            return;
        };
        let method = if replace { "replaceState" } else { "pushState" };
        let script = format!(
            "if (window.location.pathname !== {path_json}) {{ window.history.{method}(null, '', {path_json}); }}"
        );
        let _ = dioxus::document::eval(&script);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (path, replace);
}

fn apply_route(mut state: State, page: Page, active_order: Option<String>, replace: bool) {
    let (next_page, next_order) = {
        let account = state.account.peek();
        let admin_access = *state.admin_access.peek();
        guard_route(page, active_order, account.as_ref(), admin_access)
    };
    if *state.active_order.peek() != next_order {
        state.active_order.set(next_order.clone());
    }
    if *state.page.peek() != next_page {
        state.page.set(next_page);
    }
    sync_browser_path(&route_path(next_page, next_order.as_deref()), replace);
}

pub(crate) fn navigate(state: State, page: Page, active_order: Option<String>) {
    apply_route(state, page, active_order, false);
}

fn navigate_home(state: State) {
    let dest = {
        let account = state.account.peek();
        let admin_access = *state.admin_access.peek();
        account
            .as_ref()
            .map_or(Page::Market, |a| home_for(a, admin_access))
    };
    navigate(state, dest, None);
}

#[cfg(target_arch = "wasm32")]
fn apply_browser_path(state: State, path: &str) {
    let (page, active_order) = parse_path(path);
    apply_route(state, page, active_order, true);
}

#[derive(Clone, Copy)]
struct State {
    page: Signal<Page>,
    account: Signal<Option<Account>>,
    admin_access: Signal<bool>,
    signing_out: Signal<bool>,
    biometric_offer: Signal<bool>,
    catalog: Signal<Vec<Product>>,
    categories: Signal<Vec<String>>,
    settings: Signal<Option<Settings>>,
    basket: Signal<Vec<BasketLine>>,
    pending: Signal<Option<suki_shared::orders::Checkout>>,
    favorites: Signal<Favorites>,
    active_order: Signal<Option<String>>,
    notice: Signal<String>,
    catalog_epoch: Signal<u64>,
    orders_epoch: Signal<u64>,
    vendor_epoch: Signal<u64>,
    admin_epoch: Signal<u64>,
    live_connected: Signal<bool>,
    live_ever_connected: Signal<bool>,
    catalog_status: Signal<CatalogLoadState>,
    catalog_error: Signal<String>,
    restore_error: Signal<Option<String>>,
}

fn can_open_dashboard(account: &Account, admin_access: bool) -> bool {
    account.status == suki_shared::auth::AccountStatus::Active.as_str()
        && (account.has_role(Role::Vendor)
            || account.has_role(Role::Rider)
            || (account.has_role(Role::Admin) && admin_access))
}

fn home_for(account: &Account, admin_access: bool) -> Page {
    if can_open_dashboard(account, admin_access) {
        Page::Dashboard
    } else if account.has_role(Role::Customer) {
        Page::Market
    } else {
        Page::Account
    }
}

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let api = use_hook(Api::new);
    let mut restoring = use_signal(|| true);
    let initial_splash = use_hook(splash::claim_initial_phase);
    let mut splash_phase = use_signal(move || initial_splash);
    let mut splash_skipped = use_signal(|| false);
    let mut splash_slow = use_signal(|| false);
    let initial_path = use_hook(initial_browser_path);
    let (initial_page, initial_order) = parse_path(&initial_path);
    let mut state = State {
        page: use_signal(move || initial_page),
        account: use_signal(|| None),
        admin_access: use_signal(|| false),
        signing_out: use_signal(|| false),
        biometric_offer: use_signal(|| false),
        catalog: use_signal(Vec::new),
        categories: use_signal(Vec::new),
        settings: use_signal(|| None),
        basket: use_signal(Vec::new),
        pending: use_signal(|| None),
        favorites: use_signal(Favorites::new),
        active_order: use_signal(move || initial_order),
        notice: use_signal(String::new),
        catalog_epoch: use_signal(|| 0),
        orders_epoch: use_signal(|| 0),
        vendor_epoch: use_signal(|| 0),
        admin_epoch: use_signal(|| 0),
        live_connected: use_signal(|| false),
        live_ever_connected: use_signal(|| false),
        catalog_status: use_signal(|| CatalogLoadState::Loading),
        catalog_error: use_signal(String::new),
        restore_error: use_signal(|| None),
    };
    let api = match api {
        Ok(api) => api,
        Err(error) => return rsx! { main { role: "alert", "Suki could not start: {error}" } },
    };
    use_context_provider(|| api.clone());
    use_context_provider(|| state);
    let restore_api = api.clone();
    let restore_initial_path = initial_path;
    use_future(move || {
        let api = restore_api.clone();
        let restore_initial_path = restore_initial_path.clone();
        async move {
            match api.restore().await {
                Ok(SessionAccount {
                    account,
                    admin_access,
                    ..
                }) => {
                    let (requested_page, requested_order) =
                        if normalize_path(&restore_initial_path) == "/" {
                            (home_for(&account, admin_access), None)
                        } else {
                            parse_path(&restore_initial_path)
                        };
                    state.admin_access.set(admin_access);
                    state.account.set(Some(account));
                    apply_route(state, requested_page, requested_order, true);
                }
                Err(reason) if crate::vault::NATIVE && reason.status != Some(401) => {
                    state.restore_error.set(Some(reason.to_string()));
                    state.notice.set(reason.to_string());
                    apply_route(state, Page::Account, None, true);
                }
                Err(_) => {
                    let (requested_page, requested_order) = parse_path(&restore_initial_path);
                    apply_route(state, requested_page, requested_order, true);
                }
            }
            restoring.set(false);
            refresh_catalog(&api, state).await;
        }
    });
    use_future(move || async move {
        if initial_splash == splash::SplashPhase::Done {
            return;
        }
        let mut elapsed_ms: u32 = 0;
        loop {
            let is_restoring = *restoring.peek();
            let skipped = *splash_skipped.peek();
            let next =
                splash::phase_for_elapsed(elapsed_ms, is_restoring, skipped, splash::MIN_HOLD_MS);
            if *splash_phase.peek() != next {
                splash_phase.set(next);
            }
            let slow = splash::show_slow_network_hint(elapsed_ms, is_restoring);
            if *splash_slow.peek() != slow {
                splash_slow.set(slow);
            }
            if next == splash::SplashPhase::Exiting {
                api::delay(splash::EXIT_FADE_MS).await;
                splash_phase.set(splash::SplashPhase::Done);
                break;
            }
            api::delay(splash::PHASE_TICK_MS).await;
            elapsed_ms = elapsed_ms.saturating_add(splash::PHASE_TICK_MS);
        }
    });
    #[cfg(target_arch = "wasm32")]
    use_future(move || async move {
        let mut eval = dioxus::document::eval(
            "window.addEventListener('popstate', () => dioxus.send(window.location.pathname));",
        );
        while let Ok(path) = eval.recv::<String>().await {
            apply_browser_path(state, &path);
        }
    });
    let sync_api = api.clone();
    let mut app_sync = use_future(move || {
        use crate::api::{LiveApp, delay};
        use futures_util::{FutureExt, StreamExt};
        use suki_shared::realtime::AppEvent;
        let api = sync_api.clone();
        async move {
            while restoring() {
                delay(100).await;
            }
            let mut backoff = 1000;
            let mut first_connect = true;
            loop {
                if state.account.peek().is_some() {
                    let _ = api.ensure_fresh_session().await;
                }
                let mut stream = api.app_events();
                let mut tick = Box::pin(delay(45_000).fuse());
                loop {
                    let next = stream.next().fuse();
                    futures_util::pin_mut!(next);
                    let event = futures_util::select! {
                        item = next => item,
                        () = tick => Some(LiveApp::Event(AppEvent::Resync)),
                    };
                    let Some(event) = event else {
                        break;
                    };
                    match event {
                        LiveApp::Connected => {
                            state.live_connected.set(true);
                            state.live_ever_connected.set(true);
                            backoff = 1000;
                            if first_connect {
                                first_connect = false;
                            } else {
                                bump_all_sync(state);
                            }
                        }
                        LiveApp::Event(ev) => match ev {
                            AppEvent::CatalogUpdated => bump_signal(state.catalog_epoch),
                            AppEvent::OrderUpdated { .. } | AppEvent::MessageReceived { .. } => {
                                bump_signal(state.orders_epoch);
                            }
                            AppEvent::VendorQueueUpdated => bump_signal(state.vendor_epoch),
                            AppEvent::AdminQueueUpdated => bump_signal(state.admin_epoch),
                            AppEvent::Resync => {
                                bump_all_sync(state);
                                tick = Box::pin(delay(45_000).fuse());
                            }
                        },
                    }
                }
                state.live_connected.set(false);
                delay(backoff).await;
                backoff = (backoff * 2).min(15_000);
            }
        }
    });
    let mut last_account_id = use_signal(|| None::<String>);
    use_effect(move || {
        let current = state.account.read().as_ref().map(|a| a.id.clone());
        if *last_account_id.peek() != current {
            last_account_id.set(current);
            if !restoring() {
                app_sync.restart();
            }
        }
    });
    let catalog_api = api.clone();
    let mut last_catalog_epoch = use_signal(|| 0_u64);
    use_effect(move || {
        let epoch = (state.catalog_epoch)();
        if epoch > *last_catalog_epoch.peek() {
            last_catalog_epoch.set(epoch);
            let api = catalog_api.clone();
            spawn(async move {
                refresh_catalog(&api, state).await;
            });
        }
    });
    let is_restoring = restoring();
    let current_splash = splash_phase();
    let splash_blocks_shell = splash::shell_should_be_inert(current_splash);
    let page = (state.page)();
    let active = (state.active_order)();
    let title = if is_restoring {
        "Suki Davao"
    } else {
        page_title(page, active.as_deref())
    };
    let basket_lines = state.basket.read();
    let basket_count = basket_lines.len();
    let basket_subtotal = basket_lines.iter().try_fold(0_i64, |acc, line| {
        acc.checked_add(suki_shared::pricing::cost(
            line.price_centavos,
            line.quantity_milli,
        )?)
    });
    drop(basket_lines);
    let favorites_count = state.favorites.read().len();
    let account = (state.account)();
    let customer = account.as_ref().is_none_or(|a| a.has_role(Role::Customer));
    let admin_access = (state.admin_access)();
    let dashboard = account
        .as_ref()
        .is_some_and(|a| can_open_dashboard(a, admin_access));
    let vendor = account.as_ref().is_some_and(|a| a.has_role(Role::Vendor));
    let is_rider_session = account
        .as_ref()
        .is_some_and(|a| a.has_role(Role::Rider) && !a.has_role(Role::Admin));
    let is_vendor_session = account
        .as_ref()
        .is_some_and(|a| a.has_role(Role::Vendor) && !a.has_role(Role::Admin));
    let shell_cls = if is_rider_session {
        "app-shell app-shell--rider"
    } else if is_vendor_session {
        "app-shell app-shell--vendor"
    } else {
        "app-shell"
    };
    rsx! {
        document::Title { "{title}" }
        document::Link { rel: "icon", r#type: "image/png", href: asset!("/assets/suki-icon.png") }
        style { {styles::STYLESHEET} }
        if current_splash.is_visible() {
            splash::SplashScreen {
                phase: current_splash,
                restoring: is_restoring,
                slow_network: is_restoring && splash_slow(),
                onskip: move |_| {
                    if !*restoring.peek() {
                        splash_skipped.set(true);
                    }
                },
            }
        }
        if is_restoring && !current_splash.is_visible() {
            main { class: "restore-quiet", role: "status", "Loading Suki…" }
        }
        if !is_restoring {
        div {
            class: "{shell_cls}",
            inert: splash_blocks_shell.then_some(""),
            aria_hidden: splash_blocks_shell.then_some("true"),
        header {
            button {
                r#type: "button",
                class: "brand brand-home",
                aria_label: "Go to home",
                onclick: move |_| navigate_home(state),
                img { class: "brand-logo", src: asset!("/assets/suki-logo.png"), alt: "Suki" }
                if is_rider_session {
                    span { class: "brand-copy",
                        strong { "Suki" }
                        small { "SUKI DISPATCH · RIDER" }
                    }
                } else if is_vendor_session {
                    span { class: "brand-copy",
                        strong { "Suki" }
                        small { "SUKI STALL · VENDOR" }
                    }
                } else {
                    span { class: "brand-copy",
                        strong { "Suki" span { class: "brand-dot", "." } }
                        small { "BANKEROHAN · DAVAO" }
                    }
                }
            }
            div { class: "header-actions",
                if account.is_some() && (state.live_connected)() {
                    span { class: "live-pill", title: "Live updates connected",
                        span { class: "live-dot" }
                        "Live"
                    }
                }
                if customer {
                    button {
                        r#type: "button",
                        class: if basket_count > 0 { "basket-shortcut has-items" } else { "basket-shortcut" },
                        aria_label: "Open basket, {basket_count} items",
                        aria_current: (page == Page::Basket).then_some("page"),
                        onclick: move |_| navigate(state, Page::Basket, None),
                        icons::BasketIcon {}
                        if let Some(sub) = basket_subtotal.filter(|_| basket_count > 0) {
                            span { class: "tnum", "{suki_shared::pricing::peso(sub)}" }
                        } else {
                            span { "Basket" }
                        }
                        if basket_count > 0 { b { "{basket_count}" } }
                    }
                } else {
                    button { r#type: "button", class: "quiet", onclick: move |_| navigate(state, Page::Account, None), "Account" }
                }
            }
        }
        main {
            if crate::vault::NATIVE && (state.biometric_offer)() && account.is_some() {
                account::BiometricOffer {}
            }
            if account.is_some() && !(state.live_connected)() && (state.live_ever_connected)() {
                div { class: "connection-banner", role: "status",
                    span { "Connection interrupted—reconnecting live updates…" }
                    button {
                        r#type: "button",
                        class: "quiet",
                        onclick: move |_| bump_all_sync(state),
                        "Sync now"
                    }
                }
            }
            if let Some(restore_msg) = (state.restore_error)() {
                RetryPanel {
                    message: restore_msg,
                    action_label: "Retry session".to_string(),
                    onretry: {
                        let api = api.clone();
                        move |_| {
                            let api = api.clone();
                            spawn(async move {
                                match api.restore().await {
                                    Ok(SessionAccount { account, admin_access, .. }) => {
                                        state.restore_error.set(None);
                                        state.notice.set(String::new());
                                        state.admin_access.set(admin_access);
                                        let home = home_for(&account, admin_access);
                                        state.account.set(Some(account));
                                        apply_route(state, home, None, true);
                                        refresh_catalog(&api, state).await;
                                    }
                                    Err(err) if err.status == Some(401) => {
                                        state.restore_error.set(None);
                                        state.notice.set(err.to_string());
                                    }
                                    Err(err) => {
                                        state.restore_error.set(Some(err.to_string()));
                                    }
                                }
                            });
                        }
                    }
                }
            }
            if !(state.notice)().is_empty() {
                div { class: "notice global", role: "status",
                    span { "{state.notice}" }
                    button { class: "quiet", aria_label: "Dismiss notice", onclick: move |_| state.notice.set(String::new()), "×" }
                }
            }
            match page {
                Page::Market => rsx! { market::Market { favorites_only: false } },
                Page::Favorites => rsx! { market::Market { favorites_only: true } },
                Page::Basket => rsx! { checkout::Basket {} },
                Page::Orders => if let Some(id) = active {
                    rsx! { orders::OrderScreen { key: "{id}", id } }
                } else {
                    rsx! { orders::OrderList { messages_only: false } }
                },
                Page::Messages => if let Some(id) = active {
                    rsx! { orders::OrderScreen { key: "{id}", id } }
                } else {
                    rsx! { orders::OrderList { messages_only: true } }
                },
                Page::Account => rsx! { account::AccountScreen {} },
                Page::Dashboard => match &account {
                    Some(a) if dashboard && a.has_role(Role::Vendor) => rsx! { vendor::VendorDashboard { vendor_id: a.id.clone() } },
                    Some(a) if dashboard && a.has_role(Role::Admin) => rsx! { staff::AdminDashboard {} },
                    Some(a) if dashboard && a.has_role(Role::Rider) => rsx! { rider::RiderDashboard { rider_id: a.id.clone() } },
                    _ => rsx! { account::AccountScreen {} },
                },
            }
        }
        nav { aria_label: "Main navigation",
            if customer {
                button { aria_current: if page == Page::Market { "page" }, onclick: move |_| navigate(state, Page::Market, None),
                    svg { view_box: "0 0 24 24", path { d: "M3 10h18M5 10v10h14V10M4 10l2-6h12l2 6M9 20v-6h6v6" } } span { "Market" }
                }
                button { aria_current: if page == Page::Favorites { "page" }, onclick: move |_| navigate(state, Page::Favorites, None),
                    span { class: "nav-icon-wrap",
                        svg { view_box: "0 0 24 24", path { d: "M12 20s-7-4.35-7-10a4 4 0 0 1 7-2.6A4 4 0 0 1 19 10c0 5.65-7 10-7 10z" } }
                        if favorites_count > 0 { span { class: "nav-dot", aria_hidden: "true" } }
                    }
                    span { "Favorites" }
                }
            } else if dashboard {
                button { aria_current: if page == Page::Dashboard { "page" }, onclick: move |_| navigate(state, Page::Dashboard, None),
                    svg { view_box: "0 0 24 24", path { d: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z" } } span { "Dashboard" }
                }
            }
            if !vendor {
                button { aria_current: if page == Page::Messages { "page" }, onclick: move |_| navigate(state, Page::Messages, None),
                    svg { view_box: "0 0 24 24", path { d: "M20 11.5a8 8 0 0 1-8 8 8.5 8.5 0 0 1-3.5-.7L4 20l1.2-4A8 8 0 1 1 20 11.5zM8 11.5h.01M12 11.5h.01M16 11.5h.01" } } span { "Messages" }
                }
                button { aria_current: if page == Page::Orders { "page" }, onclick: move |_| navigate(state, Page::Orders, None),
                    svg { view_box: "0 0 24 24", path { d: "M6 4h12v16H6zM9 8h6M9 12h6M9 16h4" } } span { "Orders" }
                }
            }
            button { aria_current: if page == Page::Account { "page" }, onclick: move |_| navigate(state, Page::Account, None),
                svg { view_box: "0 0 24 24", path { d: "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4.5 20a7.5 7.5 0 0 1 15 0" } } span { "Account" }
            }
        }
        }
        }
    }
}

async fn refresh_catalog(api: &Api, mut state: State) {
    if state.catalog.peek().is_empty() {
        state.catalog_status.set(CatalogLoadState::Loading);
    }
    let mut first_error: Option<String> = None;
    match api.get("/products").await {
        Ok(products) => {
            state.catalog.set(products);
            state.catalog_status.set(CatalogLoadState::Ready);
        }
        Err(error) => {
            first_error.get_or_insert_with(|| error.to_string());
            if state.catalog.peek().is_empty() {
                state.catalog_status.set(CatalogLoadState::Failed);
            }
        }
    }
    match api.get("/categories").await {
        Ok(categories) => state.categories.set(categories),
        Err(error) => {
            first_error.get_or_insert_with(|| error.to_string());
        }
    }
    match api.get("/settings").await {
        Ok(settings) => state.settings.set(Some(settings)),
        Err(error) => {
            first_error.get_or_insert_with(|| error.to_string());
        }
    }
    if let Some(message) = first_error {
        state.catalog_error.set(message.clone());
        state.notice.set(message);
    } else {
        state.catalog_error.set(String::new());
    }
}

fn bump_signal(mut sig: Signal<u64>) {
    let next = sig.peek().wrapping_add(1);
    sig.set(next);
}

fn bump_all_sync(state: State) {
    bump_signal(state.catalog_epoch);
    bump_signal(state.orders_epoch);
    bump_signal(state.vendor_epoch);
    bump_signal(state.admin_epoch);
}

fn now() -> i64 {
    #[cfg(target_arch = "wasm32")]
    return (js_now() / 1000.0) as i64;
    #[cfg(not(target_arch = "wasm32"))]
    return std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
}

#[cfg(target_arch = "wasm32")]
fn js_now() -> f64 {
    js_sys::Date::now()
}

#[cfg(test)]
mod route_tests {
    use super::{Page, guard_route, parse_path, route_path};
    use suki_shared::auth::Account;

    fn account(role: &str) -> Account {
        Account {
            id: "u1".into(),
            name: "User".into(),
            email: "u@example.com".into(),
            phone: "+639170000000".into(),
            role: role.into(),
            status: "active".into(),
        }
    }

    #[test]
    fn parse_path_maps_known_and_order_routes() {
        assert_eq!(parse_path("/"), (Page::Market, None));
        assert_eq!(parse_path("/market/"), (Page::Market, None));
        assert_eq!(parse_path("/favorites?x=1"), (Page::Favorites, None));
        assert_eq!(parse_path("/basket"), (Page::Basket, None));
        assert_eq!(parse_path("/orders"), (Page::Orders, None));
        assert_eq!(
            parse_path("/orders/ord-123"),
            (Page::Orders, Some("ord-123".into()))
        );
        assert_eq!(
            parse_path("/messages/ord-456"),
            (Page::Messages, Some("ord-456".into()))
        );
        assert_eq!(parse_path("/account"), (Page::Account, None));
        assert_eq!(parse_path("/dashboard"), (Page::Dashboard, None));
        assert_eq!(parse_path("/unknown/path"), (Page::Market, None));
    }

    #[test]
    fn route_path_round_trips_pages_and_orders() {
        assert_eq!(route_path(Page::Market, None), "/market");
        assert_eq!(route_path(Page::Favorites, None), "/favorites");
        assert_eq!(route_path(Page::Basket, None), "/basket");
        assert_eq!(route_path(Page::Orders, None), "/orders");
        assert_eq!(route_path(Page::Orders, Some("ord-1")), "/orders/ord-1");
        assert_eq!(route_path(Page::Messages, Some("ord-2")), "/messages/ord-2");
        assert_eq!(route_path(Page::Account, None), "/account");
        assert_eq!(route_path(Page::Dashboard, None), "/dashboard");
    }

    #[test]
    fn guard_route_enforces_exclusive_dashboard_role_matrix() {
        let roles = ["admin", "vendor", "customer", "courier"];
        for role in roles {
            let user = account(role);
            let admin_access = role == "admin";
            let expected = if role == "customer" {
                Page::Market
            } else {
                Page::Dashboard
            };
            assert_eq!(
                guard_route(Page::Dashboard, None, Some(&user), admin_access),
                (expected, None),
                "unexpected dashboard routing for role {role}"
            );
            for page in [Page::Market, Page::Favorites, Page::Basket] {
                let expected_page = if role == "customer" {
                    page
                } else {
                    Page::Dashboard
                };
                assert_eq!(
                    guard_route(page, None, Some(&user), admin_access),
                    (expected_page, None),
                    "role {role} must not access customer page {page:?}"
                );
            }
        }

        let customer = account("customer");
        let vendor = account("vendor");
        let admin = account("admin");
        let rider = account("courier");
        assert_eq!(
            guard_route(Page::Dashboard, None, None, false),
            (Page::Account, None)
        );
        assert_eq!(
            guard_route(Page::Account, None, Some(&customer), false),
            (Page::Account, None)
        );
        assert_eq!(
            guard_route(Page::Orders, Some("ord-1".into()), Some(&vendor), false),
            (Page::Dashboard, None)
        );
        assert_eq!(
            guard_route(Page::Orders, Some("ord-1".into()), Some(&admin), true),
            (Page::Orders, Some("ord-1".into()))
        );
        assert_eq!(
            guard_route(Page::Orders, Some("ord-2".into()), Some(&rider), false),
            (Page::Orders, Some("ord-2".into()))
        );
        assert_eq!(
            guard_route(Page::Orders, Some("ord-3".into()), Some(&customer), false),
            (Page::Orders, Some("ord-3".into()))
        );
        assert_eq!(
            guard_route(Page::Dashboard, None, Some(&admin), false),
            (Page::Account, None)
        );
    }

    #[test]
    fn inactive_and_pending_accounts_cannot_open_role_dashboards() {
        for status in ["inactive", "pending", "pending_approval", "suspended"] {
            for role in ["admin", "vendor", "courier"] {
                let mut user = account(role);
                user.status = status.into();
                assert_eq!(
                    guard_route(Page::Dashboard, None, Some(&user), role == "admin"),
                    (Page::Account, None),
                    "status {status} role {role} must not open dashboard"
                );
            }
        }
    }
}
