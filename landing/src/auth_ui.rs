use std::collections::BTreeMap;
use std::fmt::Write;
use suki_shared::auth::SessionAccount;

use crate::data::get_market_hubs;
use crate::templates::{escape_html, render_arrow_svg, render_document, render_header};

#[derive(Debug, Clone, Default)]
pub struct AuthFormState {
    pub name: String,
    pub email: String,
    pub phone: String,
    pub role: String,
    pub shop_name: String,
    pub token: String,
    pub status_message: Option<String>,
    pub status_is_error: bool,
    pub field_errors: BTreeMap<&'static str, String>,
}

fn render_google_icon_svg() -> &'static str {
    r##"<svg class="google-g" width="18" height="18" viewBox="0 0 24 24" aria-hidden="true"><path fill="#4285F4" d="M23.745 12.27c0-.7-.06-1.4-.19-2.07H12v4.51h6.6c-.29 1.52-1.14 2.82-2.4 3.68v3.05h3.88c2.27-2.09 3.665-5.17 3.665-9.17Z"/><path fill="#34A853" d="M12 24c3.24 0 5.95-1.08 7.93-2.91l-3.88-3.05c-1.08.72-2.45 1.16-4.05 1.16-3.12 0-5.77-2.11-6.72-4.96H1.29v3.14C3.26 21.3 7.31 24 12 24Z"/><path fill="#FBBC05" d="M5.28 14.24c-.24-.72-.38-1.49-.38-2.24s.14-1.52.38-2.24V6.62H1.29C.47 8.24 0 10.06 0 12s.47 3.76 1.29 5.38l3.99-3.14Z"/><path fill="#EA4335" d="M12 4.75c1.77 0 3.35.61 4.6 1.8l3.42-3.42C17.95 1.19 15.24 0 12 0 7.31 0 3.26 2.7 1.29 6.62l3.99 3.14c.95-2.85 3.6-4.96 6.72-4.96Z"/></svg>"##
}

fn render_status_banner(state: &AuthFormState) -> String {
    match &state.status_message {
        Some(msg) if !msg.is_empty() => {
            let cls = if state.status_is_error {
                "form__status is-error"
            } else {
                "form__status is-ok"
            };
            format!(r#"<p class="{cls}" role="status">{}</p>"#, escape_html(msg))
        }
        _ => String::new(),
    }
}

fn field_attrs_and_error(state: &AuthFormState, key: &str) -> (String, String) {
    match state.field_errors.get(key) {
        Some(err) if !err.is_empty() => {
            let id = format!("{key}-err");
            (
                format!(r#" aria-invalid="true" aria-describedby="{id}""#),
                format!(
                    r#"<p id="{id}" class="field__error">{}</p>"#,
                    escape_html(err)
                ),
            )
        }
        _ => (String::new(), String::new()),
    }
}

fn render_auth_shell(
    page_title: &str,
    description: &str,
    eyebrow: &str,
    heading: &str,
    lead: &str,
    card_html: &str,
) -> String {
    let hubs = get_market_hubs();
    let header = render_header(&hubs);
    let main_html = format!(
        r##"<section class="auth-section bg-mist" data-enter aria-labelledby="auth-h">
    <div class="wrap">
        <div class="grid auth-split">
            <div class="span-5 auth-intro">
                <a class="pill" href="/">{eyebrow}</a>
                <h1 id="auth-h">{heading}</h1>
                <p class="auth-lead">{lead}</p>
            </div>
            <div class="span-6 start-7">
                <div class="auth-card">
                    {card_html}
                </div>
            </div>
        </div>
    </div>
</section>"##,
        eyebrow = escape_html(eyebrow),
        heading = escape_html(heading),
        lead = escape_html(lead),
        card_html = card_html,
    );

    let footer_html = r##"<footer class="auth-footer">
    <div class="wrap grid">
        <span class="span-5">Bankerohan Public Market · Davao City</span>
        <span class="span-6 start-7">Suki Davao · Pure Rust + suki-shared</span>
    </div>
</footer>"##;

    render_document(
        page_title,
        description,
        "auth-page",
        &header,
        &main_html,
        footer_html,
    )
}

pub fn render_login_page(state: &AuthFormState) -> String {
    let status = render_status_banner(state);
    let (email_aria, email_err) = field_attrs_and_error(state, "email");
    let (pass_aria, pass_err) = field_attrs_and_error(state, "password");

    let card = format!(
        r##"{status}
<form class="auth-form" method="post" action="/login">
    <div class="auth-field">
        <label class="auth-label" for="login-email">Email address</label>
        <input id="login-email" class="auth-input" type="email" name="email" autocomplete="email" required value="{email}"{email_aria}>
        {email_err}
    </div>
    <div class="auth-field">
        <div class="auth-label-row">
            <label class="auth-label" for="login-password">Password</label>
            <a class="auth-forgot" href="/forgot-password">Forgot password?</a>
        </div>
        <input id="login-password" class="auth-input" type="password" name="password" autocomplete="current-password" required maxlength="128"{pass_aria}>
        {pass_err}
    </div>
    <button type="submit" class="btn btn--primary auth-submit">Sign in {arrow}</button>
</form>
<div class="auth-divider"><span>or continue with</span></div>
<div class="auth-oauth-row">
    <a class="btn-oauth-circle" href="/auth/google" aria-label="Continue with Google" title="Continue with Google">
        {google}
    </a>
</div>
<p class="auth-switch">New to Suki Davao? <a class="link" href="/register">Create an account</a></p>"##,
        google = render_google_icon_svg(),
        status = status,
        email = escape_html(&state.email),
        email_aria = email_aria,
        email_err = email_err,
        pass_aria = pass_aria,
        pass_err = pass_err,
        arrow = render_arrow_svg(),
    );

    render_auth_shell(
        "Sign in — Suki Davao",
        "Sign in to your Suki Davao customer, vendor, or rider account for Bankerohan dawn delivery.",
        "Bankerohan Account Access",
        "Sign in to your Suki basket.",
        "Access saved Davao delivery addresses, live Bankerohan order tracking, and verified stall pricing.",
        &card,
    )
}

pub fn render_register_page(state: &AuthFormState) -> String {
    let status = render_status_banner(state);
    let (name_aria, name_err) = field_attrs_and_error(state, "name");
    let (phone_aria, phone_err) = field_attrs_and_error(state, "phone");
    let (email_aria, email_err) = field_attrs_and_error(state, "email");
    let (role_aria, role_err) = field_attrs_and_error(state, "role");
    let (shop_aria, shop_err) = field_attrs_and_error(state, "shop_name");
    let (pass_aria, pass_err) = field_attrs_and_error(state, "password");

    let current_role = if state.role.is_empty() {
        "customer"
    } else {
        state.role.as_str()
    };
    let mut role_options = String::new();
    for (val, label) in [
        ("customer", "Customer (immediate access)"),
        ("vendor", "Bankerohan Vendor (approval)"),
        ("courier", "Delivery Rider (approval)"),
    ] {
        let sel = if current_role == val { " selected" } else { "" };
        let _ = write!(
            role_options,
            r#"<option value="{val}"{sel}>{label}</option>"#
        );
    }

    let card = format!(
        r##"{status}
<form class="auth-form" method="post" action="/register">
    <div class="auth-row-2">
        <div class="auth-field">
            <label class="auth-label" for="reg-name">Full name</label>
            <input id="reg-name" class="auth-input" type="text" name="name" autocomplete="name" required minlength="2" maxlength="100" value="{name}"{name_aria}>
            {name_err}
        </div>
        <div class="auth-field">
            <label class="auth-label" for="reg-phone">Mobile number</label>
            <input id="reg-phone" class="auth-input" type="tel" name="phone" autocomplete="tel" required minlength="7" maxlength="30" value="{phone}"{phone_aria}>
            {phone_err}
        </div>
    </div>
    <div class="auth-field">
        <label class="auth-label" for="reg-email">Email address</label>
        <input id="reg-email" class="auth-input" type="email" name="email" autocomplete="email" required value="{email}"{email_aria}>
        {email_err}
    </div>
    <div class="auth-row-2">
        <div class="auth-field">
            <label class="auth-label" for="reg-role">Account type</label>
            <select id="reg-role" class="auth-input" name="role"{role_aria}>
                {role_options}
            </select>
            {role_err}
        </div>
        <div class="auth-field auth-field--shop">
            <label class="auth-label" for="reg-shop">Stall name (vendors only)</label>
            <input id="reg-shop" class="auth-input" type="text" name="shop_name" maxlength="120" value="{shop}"{shop_aria}>
            {shop_err}
        </div>
    </div>
    <div class="auth-field">
        <label class="auth-label" for="reg-password">Password (12+ characters)</label>
        <input id="reg-password" class="auth-input" type="password" name="password" autocomplete="new-password" required minlength="12" maxlength="128"{pass_aria}>
        {pass_err}
    </div>
    <button type="submit" class="btn btn--primary auth-submit">Create account {arrow}</button>
</form>
<div class="auth-divider"><span>or continue with</span></div>
<div class="auth-oauth-row">
    <a class="btn-oauth-circle" href="/auth/google" aria-label="Continue with Google" title="Continue with Google">
        {google}
    </a>
</div>
<p class="auth-switch">Already have a Suki account? <a class="link" href="/login">Sign in</a></p>"##,
        google = render_google_icon_svg(),
        status = status,
        name = escape_html(&state.name),
        name_aria = name_aria,
        name_err = name_err,
        phone = escape_html(&state.phone),
        phone_aria = phone_aria,
        phone_err = phone_err,
        email = escape_html(&state.email),
        email_aria = email_aria,
        email_err = email_err,
        role_aria = role_aria,
        role_options = role_options,
        role_err = role_err,
        shop = escape_html(&state.shop_name),
        shop_aria = shop_aria,
        shop_err = shop_err,
        pass_aria = pass_aria,
        pass_err = pass_err,
        arrow = render_arrow_svg(),
    );

    render_auth_shell(
        "Create Account — Suki Davao",
        "Register as a Suki Davao customer, Bankerohan Public Market vendor, or delivery rider.",
        "Join Suki Davao",
        "Create a Bankerohan account.",
        "Customers get instant dawn basket checkout. Bankerohan stallholders and riders enter quick admin verification.",
        &card,
    )
}

pub fn render_forgot_password_page(state: &AuthFormState) -> String {
    let status = render_status_banner(state);
    let (email_aria, email_err) = field_attrs_and_error(state, "email");

    let card = format!(
        r##"{status}
<form class="auth-form" method="post" action="/forgot-password">
    <div class="auth-field">
        <label class="auth-label" for="forgot-email">Account email address</label>
        <input id="forgot-email" class="auth-input" type="email" name="email" autocomplete="email" required value="{email}"{email_aria}>
        {email_err}
    </div>
    <button type="submit" class="btn btn--primary auth-submit">Send reset link {arrow}</button>
</form>
<p class="auth-switch">Remembered your password? <a class="link" href="/login">Back to sign in</a></p>"##,
        status = status,
        email = escape_html(&state.email),
        email_aria = email_aria,
        email_err = email_err,
        arrow = render_arrow_svg(),
    );

    render_auth_shell(
        "Forgot Password — Suki Davao",
        "Request a single-use password reset link for your Suki Davao account.",
        "Account Recovery",
        "Reset your Suki password.",
        "Enter the email registered with your Suki account and we will issue a 30-minute single-use recovery link.",
        &card,
    )
}

pub fn render_reset_password_page(state: &AuthFormState) -> String {
    let status = render_status_banner(state);
    let (pass_aria, pass_err) = field_attrs_and_error(state, "password");
    let (confirm_aria, confirm_err) = field_attrs_and_error(state, "confirm_password");

    let card = format!(
        r##"{status}
<form class="auth-form" method="post" action="/reset-password">
    <input type="hidden" name="token" value="{token}">
    <div class="auth-field">
        <label class="auth-label" for="reset-password">New password (12+ characters)</label>
        <input id="reset-password" class="auth-input" type="password" name="password" autocomplete="new-password" required minlength="12" maxlength="128"{pass_aria}>
        {pass_err}
    </div>
    <div class="auth-field">
        <label class="auth-label" for="reset-confirm">Confirm new password</label>
        <input id="reset-confirm" class="auth-input" type="password" name="confirm_password" autocomplete="new-password" required minlength="12" maxlength="128"{confirm_aria}>
        {confirm_err}
    </div>
    <button type="submit" class="btn btn--primary auth-submit">Update password {arrow}</button>
</form>
<p class="auth-switch"><a class="link" href="/login">Return to sign in</a></p>"##,
        status = status,
        token = escape_html(&state.token),
        pass_aria = pass_aria,
        pass_err = pass_err,
        confirm_aria = confirm_aria,
        confirm_err = confirm_err,
        arrow = render_arrow_svg(),
    );

    render_auth_shell(
        "Set New Password — Suki Davao",
        "Choose a new 12+ character password for your Suki Davao account.",
        "Account Recovery",
        "Choose a new password.",
        "Updating your password automatically signs out all older sessions across web and mobile for safety.",
        &card,
    )
}

pub fn render_account_page(session: &SessionAccount) -> String {
    let acc = &session.account;
    let admin_note = if session.admin_access {
        "Administrator access active"
    } else {
        "Standard Bankerohan access"
    };

    let arrow = render_arrow_svg();
    let primary_cta = if session.admin_access || (acc.role == "admin" && acc.status == "active") {
        format!(r##"<a class="btn btn--primary" href="/admin">Open Admin Console {arrow}</a>"##)
    } else if acc.role == "customer" {
        format!(
            r##"<a class="btn btn--primary" href="/customer">Open Customer Portal {arrow}</a>"##
        )
    } else if acc.role == "vendor" && acc.status == "active" {
        format!(r##"<a class="btn btn--primary" href="/vendor">Open Vendor Stall {arrow}</a>"##)
    } else if acc.role == "courier" && acc.status == "active" {
        format!(r##"<a class="btn btn--primary" href="/rider">Open Rider Dispatch {arrow}</a>"##)
    } else {
        format!(
            r##"<a class="btn btn--primary" href="/#calculator">Open morning calculator {arrow}</a>"##
        )
    };

    let pending_vendor_note = if acc.role == "vendor" && acc.status != "active" {
        r##"<p class="form__status is-ok" role="status">Your Bankerohan vendor stall application is pending administrator approval. Once activated, you can open your Vendor Stall portal here.</p>"##
    } else {
        ""
    };

    let card = format!(
        r##"<div class="account-summary">
    <span class="t-label muted">Signed in account</span>
    <h2>{name}</h2>
    {pending_vendor_note}
    <dl class="account-dl">
        <div><dt>Email</dt><dd>{email}</dd></div>
        <div><dt>Role</dt><dd>{role}</dd></div>
        <div><dt>Status</dt><dd>{status}</dd></div>
        <div><dt>Access</dt><dd>{admin_note}</dd></div>
    </dl>
    <div class="btn-row">
        {primary_cta}
        <form method="post" action="/logout">
            <button type="submit" class="btn btn--secondary">Sign out</button>
        </form>
    </div>
</div>"##,
        name = escape_html(&acc.name),
        email = escape_html(&acc.email),
        role = escape_html(&acc.role),
        status = escape_html(&acc.status),
        admin_note = admin_note,
        primary_cta = primary_cta,
    );

    render_auth_shell(
        "Your Account — Suki Davao",
        "Signed-in Suki Davao account overview.",
        "Active Session",
        "Welcome back to Suki Davao.",
        "Your session cookies are verified against Suki API and synced across your Bankerohan orders.",
        &card,
    )
}
