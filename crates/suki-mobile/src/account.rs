use crate::{
    Api, Page, State, icons,
    resilience::{BusyLease, user_error_hint},
};
use dioxus::core::spawn_forever;
use dioxus::prelude::*;
use reqwest::Method;
use suki_shared::{
    Acknowledged,
    auth::{
        AccountStatus, DeviceSession, Login, Registration, RegistrationResult, Role, SessionAccount,
    },
};

// Password-bearing wire data stays serializable only inside the mobile client.
#[derive(serde::Serialize)]
struct RegistrationRequest<'a> {
    name: &'a str,
    email: &'a str,
    phone: &'a str,
    password: &'a str,
    role: &'a str,
    shop_name: Option<&'a str>,
}

#[component]
pub fn AccountScreen() -> Element {
    let api = use_context::<Api>();
    let mut state = use_context::<State>();
    let busy = use_signal(|| false);
    let mut register = use_signal(|| false);
    let mut signup_role = use_signal(|| Role::Customer);
    let mut email = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut name = use_signal(String::new);
    let mut phone = use_signal(String::new);
    let mut shop = use_signal(String::new);
    let mut error = use_signal(String::new);
    let mut avatar = use_signal(|| None::<String>);
    use_effect({
        let api = api.clone();
        move || {
            let api = api.clone();
            if (state.account)().is_some() {
                spawn(async move {
                    if let Ok(image) = api
                        .get::<suki_shared::catalog::AvatarImage>("/upload/avatar")
                        .await
                    {
                        avatar.set(image.image);
                    }
                });
            } else {
                avatar.set(None);
            }
        }
    });
    if let Some(account) = (state.account)() {
        let avatar_api = api.clone();
        let role_label = match account.role.as_str() {
            "courier" | "rider" => "Rider",
            "vendor" => "Vendor",
            "admin" => "Admin",
            _ => "Customer",
        };
        let is_customer = account.has_role(Role::Customer);
        let can_dashboard = crate::can_open_dashboard(&account, (state.admin_access)());
        let shortcuts: Vec<(&'static str, &'static str, &'static str, Page)> = if is_customer {
            vec![
                (
                    "market",
                    "Browse market",
                    "Explore fresh local finds",
                    Page::Market,
                ),
                (
                    "orders",
                    "My orders",
                    "Follow your market finds",
                    Page::Orders,
                ),
                (
                    "favorites",
                    "Saved favorites",
                    "Find the things you love",
                    Page::Favorites,
                ),
                (
                    "basket",
                    "Your basket",
                    "Review your fresh picks",
                    Page::Basket,
                ),
            ]
        } else if can_dashboard {
            let mut list = vec![(
                "dashboard",
                "Open dashboard",
                "Manage your live workspace",
                Page::Dashboard,
            )];
            if !account.has_role(Role::Vendor) {
                list.push((
                    "orders",
                    "Orders",
                    "Track assigned deliveries",
                    Page::Orders,
                ));
            }
            list
        } else {
            Vec::new()
        };
        return rsx! {
            section { class: "account-page",
                div { class: "page-title",
                    div {
                        p { class: "eyebrow", "GOOD TO SEE YOU" }
                        h1 { "Your account" }
                    }
                }
                div { class: "account-grid",
                    aside { class: "profile-card",
                        div { class: "profile-banner" }
                        div { class: "profile-body",
                            span { class: "profile-avatar",
                                if let Some(image) = (avatar)().as_deref().and_then(|path| api.image(path)) {
                                    img { src: "{image}", alt: "Profile photo" }
                                } else {
                                    icons::UserIcon {}
                                }
                            }
                            div { class: "profile-meta",
                                h2 { "{account.name}" }
                                p { "{account.email}" }
                                span { class: "pill-tag ok", "{role_label}" }
                            }
                            label { class: "file-trigger",
                                span { class: "inline-icon-text",
                                    icons::UploadIcon {}
                                    if busy() { "Uploading photo…" } else { "Change profile photo" }
                                }
                                input {
                                    class: "sr-file-input",
                                    r#type: "file",
                                    accept: "image/jpeg,image/png,image/webp",
                                    disabled: busy(),
                                    onchange: move |e| {
                                        let Some(file) = e.files().into_iter().next() else { return; };
                                        if file.size() > suki_shared::catalog::MAX_PHOTO_BYTES as u64 { error.set("Photo exceeds 5 MiB.".into()); return; }
                                        let Some(lease) = BusyLease::try_enter(busy) else { return; };
                                        let api = avatar_api.clone();
                                        error.set(String::new());
                                        spawn(async move {
                                            let _lease = lease;
                                            match file.read_bytes().await {
                                                Ok(bytes) => match api.upload_avatar(bytes.to_vec()).await {
                                                    Ok(image) => avatar.set(image.image),
                                                    Err(failure) => error.set(user_error_hint(&failure).to_owned()),
                                                },
                                                Err(_) => error.set("Unable to read photo.".into()),
                                            }
                                        });
                                    },
                                }
                            }
                            small { class: "muted", "JPEG, PNG, or WebP · max 5 MiB" }
                            if !(error)().is_empty() { p { role: "alert", "{error}" } }
                            button { class: "signout", disabled: (state.signing_out)(), onclick: move |_| {
                                let Some(lease) = BusyLease::try_enter(state.signing_out) else { return; };
                                let api = api.clone();
                                spawn_forever(async move {
                                    let _lease = lease;
                                    match api.logout().await {
                                        Ok(warning) => {
                                            state.admin_access.set(false);
                                            state.account.set(None);
                                            state.biometric_offer.set(false);
                                            state.restore_error.set(None);
                                            state.basket.write().clear();
                                            state.favorites.write().clear();
                                            state.pending.set(None);
                                            state.notice.set(warning.unwrap_or_else(|| "Signed out.".into()));
                                            crate::navigate(state, Page::Market, None);
                                        }
                                        Err(failure) => state.notice.set(user_error_hint(&failure).to_owned()),
                                    }
                                });
                            }, if (state.signing_out)() { "Signing out…" } else { "Sign out" } }
                        }
                    }
                    div { class: "account-stack",
                        if !shortcuts.is_empty() {
                            div { class: "shortcut-grid",
                                for (icon, title, subtitle, dest) in shortcuts {
                                    button {
                                        r#type: "button",
                                        class: "shortcut-card",
                                        onclick: move |_| crate::navigate(state, dest, None),
                                        span { class: "menu-icon",
                                            match icon {
                                                "market" => rsx! { icons::StorefrontIcon {} },
                                                "orders" => rsx! { icons::ReceiptIcon {} },
                                                "favorites" => rsx! { icons::HeartIcon { filled: false } },
                                                "basket" => rsx! { icons::BasketIcon {} },
                                                _ => rsx! { icons::GridIcon {} },
                                            }
                                        }
                                        span { strong { "{title}" } small { "{subtitle}" } }
                                        span { class: "order-chevron", aria_hidden: "true", icons::ChevronRightIcon {} }
                                    }
                                }
                            }
                        }
                        SessionSettings {}
                    }
                }
            }
        };
    }
    rsx! {
        section { class: "panel auth-panel",
            div { class: "auth-brand-mark",
                img { src: asset!("/assets/suki-logo.png"), alt: "" }
            }
            p { class: "eyebrow", "WELCOME TO SUKI" }
            h1 { if register() { "Create a Suki account" } else { "Sign in to Suki" } }
            p { class: "muted", if register() { "Join local stalls, riders, and Davao shoppers." } else { "Sign in to track orders, saved favorites, and live delivery." } }
            div { class: "segmented-tabs", role: "tablist", aria_label: "Authentication mode", style: "margin-top: 1rem;",
                button {
                    r#type: "button",
                    aria_pressed: !register(),
                    onclick: move |_| { register.set(false); error.set(String::new()); },
                    "Sign in"
                }
                button {
                    r#type: "button",
                    aria_pressed: register(),
                    onclick: move |_| { register.set(true); error.set(String::new()); },
                    "Create account"
                }
            }
            form { style: "margin-top: 1rem;",
                onsubmit: move |event| {
                    event.prevent_default();
                    let Some(lease) = BusyLease::try_enter(busy) else { return; };
                    let api = api.clone();
                    let login = Login { email: email(), password: password() };
                    let registration = register().then(|| Registration {
                        name: name(), email: login.email.clone(), phone: phone(),
                        password: login.password.clone(),
                        role: signup_role().as_str().into(),
                        shop_name: (signup_role() == Role::Vendor).then(&*shop),
                    });
                    error.set(String::new());
                    spawn(async move {
                        let _lease = lease;
                        let mut registered_active = false;
                        let result = async {
                            if let Some(registration) = registration {
                                let body = RegistrationRequest {
                                    name: &registration.name,
                                    email: &registration.email,
                                    phone: &registration.phone,
                                    password: &registration.password,
                                    role: &registration.role,
                                    shop_name: registration.shop_name.as_deref(),
                                };
                                let result: RegistrationResult = api.send(Method::POST, "/auth/register", &body).await?;
                                if result.status == AccountStatus::PendingApproval.as_str() {
                                    register.set(false);
                                    password.set(String::new());
                                    state.notice.set("Your application is awaiting administrator approval.".into());
                                    return Ok::<_, crate::api::Failure>(());
                                }
                                register.set(false);
                                registered_active = true;
                            }
                            let (SessionAccount { account, admin_access, approved_at }, storage_warning) = api.login(&login).await?;
                            if crate::vault::NATIVE && storage_warning.is_none() && matches!(api.biometric_enabled().await, Ok(false)) {
                                state.biometric_offer.set(true);
                            }
                            state.restore_error.set(None);
                            state.admin_access.set(admin_access);
                            state.notice.set(if let Some(warning) = storage_warning { warning } else if approved_at.is_some() && matches!(account.role.as_str(), "vendor" | "courier") {
                                "Your application has been approved. Your dashboard is ready.".into()
                            } else {
                                format!("Welcome, {}.", account.name)
                            });
                            let home = crate::home_for(&account, admin_access);
                            state.account.set(Some(account));
                            crate::navigate(state, home, None);
                            password.set(String::new());
                            Ok(())
                        }.await;
                        if let Err(failure) = result {
                            if registered_active {
                                error.set(format!("Account created, but sign-in failed: {}", user_error_hint(&failure)));
                            } else {
                                error.set(user_error_hint(&failure).to_owned());
                            }
                        }
                    });
                },
                fieldset { disabled: busy(),
                    if register() {
                        div { class: "field-pair",
                            label { "Name" input { required: true, autocomplete: "name", placeholder: "Your full name", value: "{name}", oninput: move |e| name.set(e.value()) } }
                            label { "Phone" input { required: true, r#type: "tel", autocomplete: "tel", placeholder: "+63 917 000 0000", value: "{phone}", oninput: move |e| phone.set(e.value()) } }
                        }
                        label { "Account type"
                            div { class: "segmented-tabs", role: "group", aria_label: "Account type",
                                for (role_opt, role_text) in [(Role::Customer, "Customer"), (Role::Vendor, "Vendor"), (Role::Rider, "Rider")] {
                                    button {
                                        r#type: "button",
                                        aria_pressed: signup_role() == role_opt,
                                        onclick: move |_| signup_role.set(role_opt),
                                        "{role_text}"
                                    }
                                }
                            }
                        }
                        if signup_role() == Role::Vendor {
                            label { "Shop name" input { required: true, placeholder: "e.g., Bankerohan Fresh Stall", value: "{shop}", oninput: move |e| shop.set(e.value()) } }
                        }
                    }
                    label { "Email" input { required: true, r#type: "email", autocomplete: "email", placeholder: "you@example.com", value: "{email}", oninput: move |e| email.set(e.value()) } }
                    label { "Password" input {
                        required: true, r#type: "password",
                        autocomplete: if register() { "new-password" } else { "current-password" },
                        minlength: if register() { "12" }, maxlength: "128",
                        placeholder: if register() { "At least 12 characters" } else { "Enter your password" },
                        value: "{password}", oninput: move |e| password.set(e.value())
                    } }
                    if !(error)().is_empty() { p { role: "alert", "{error}" } }
                    button { class: "primary", style: "width: 100%;", r#type: "submit",
                        if busy() { "Please wait…" } else if register() { "Create account" } else { "Sign in" }
                    }
                }
            }
        }
    }
}

#[component]
fn SessionSettings() -> Element {
    let api = use_context::<Api>();
    let mut sessions = use_signal(|| None::<Vec<DeviceSession>>);
    let busy = use_signal(|| false);
    let mut biometric = use_signal(|| false);
    let mut error = use_signal(String::new);
    let probe = api.clone();
    use_future(move || {
        let api = probe.clone();
        async move {
            if crate::vault::NATIVE {
                match api.biometric_enabled().await {
                    Ok(enabled) => biometric.set(enabled),
                    Err(failure) => error.set(failure.to_string()),
                }
            }
        }
    });
    let toggle = api.clone();
    let refresh = api.clone();
    rsx! {
        section { class: "panel",
            div { class: "line", style: "border: 0; padding: 0; margin-bottom: .5rem;",
                div {
                    p { class: "eyebrow", "SECURITY" }
                    h2 { "Sign-in and devices" }
                }
                button { r#type: "button", disabled: busy(), onclick: move |_| {
                    let Some(lease) = BusyLease::try_enter(busy) else { return; };
                    let api = refresh.clone();
                    error.set(String::new());
                    spawn(async move {
                        let _lease = lease;
                        match api.get("/auth/sessions").await {
                            Ok(data) => sessions.set(Some(data)),
                            Err(failure) => error.set(user_error_hint(&failure).to_owned()),
                        }
                    });
                }, if sessions().is_some() { "Refresh devices" } else { "View active devices" } }
            }
            p { class: "muted", style: "font-size: .86rem;", "Inspect active browser or mobile sessions linked to your account." }
            if crate::vault::NATIVE {
                p { "Use your device’s fingerprint, Face ID, or screen lock to unlock Suki and confirm checkout or payment changes." }
                button { r#type: "button", disabled: busy(), onclick: move |_| {
                    let Some(lease) = BusyLease::try_enter(busy) else { return; };
                    let enable = !biometric();
                    let api = toggle.clone();
                    error.set(String::new());
                    spawn(async move {
                        let _lease = lease;
                        match api.set_biometrics(enable).await {
                            Ok(()) => biometric.set(enable),
                            Err(failure) => error.set(failure.to_string()),
                        }
                    });
                }, if biometric() { "Disable biometric login" } else { "Enable biometric login" } }
            }
            if let Some(rows) = sessions() {
                if rows.is_empty() { p { class: "muted", "No active device sessions." } }
                for session in rows {
                    div { class: "line", key: "{session.id}",
                        div { style: "display: flex; align-items: center; gap: .5rem; flex-wrap: wrap;",
                            strong { "{session.device_name}" }
                            if session.current { span { class: "pill-tag ok", "This device" } }
                        }
                        if !session.current {
                            button { r#type: "button", disabled: busy(), onclick: {
                                let api = api.clone();
                                let id = session.id.clone();
                                move |_| {
                                    let Some(lease) = BusyLease::try_enter(busy) else { return; };
                                    let api = api.clone();
                                    let id = id.clone();
                                    error.set(String::new());
                                    spawn(async move {
                                        let _lease = lease;
                                        match api.send::<Acknowledged, _>(Method::DELETE, &format!("/auth/sessions/{id}"), &()).await {
                                            Ok(_) => if let Some(entries) = sessions.write().as_mut() { entries.retain(|s| s.id != id); },
                                            Err(failure) => error.set(user_error_hint(&failure).to_owned()),
                                        }
                                    });
                                }
                            }, "Sign out device" }
                        }
                    }
                }
            }
            if !error().is_empty() { p { role: "alert", "{error}" } }
        }
    }
}

#[component]
pub fn BiometricOffer() -> Element {
    let api = use_context::<Api>();
    let mut state = use_context::<State>();
    let busy = use_signal(|| false);
    rsx! {
        section { class: "notice", aria_label: "Biometric login",
            p { "Use fingerprint or Face ID to unlock Suki next time?" }
            button { r#type: "button", disabled: busy(), onclick: move |_| {
                let Some(lease) = BusyLease::try_enter(busy) else { return; };
                let api = api.clone();
                spawn(async move {
                    let _lease = lease;
                    match api.set_biometrics(true).await {
                        Ok(()) => {
                            state.biometric_offer.set(false);
                            state.notice.set("Biometric login enabled.".into());
                        }
                        Err(error) => state.notice.set(error.to_string()),
                    }
                });
            }, "Enable biometric login" }
            button { r#type: "button", disabled: busy(), onclick: move |_| state.biometric_offer.set(false), "Not now" }
        }
    }
}
