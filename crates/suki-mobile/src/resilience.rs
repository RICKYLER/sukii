use crate::api::{Failure, FailureKind};
use dioxus::prelude::*;

/// Signal-backed duplicate-tap guard that always releases `busy` when dropped.
pub struct BusyLease(Signal<bool>);

impl BusyLease {
    pub fn try_enter(mut busy: Signal<bool>) -> Option<Self> {
        if *busy.peek() {
            return None;
        }
        busy.set(true);
        Some(Self(busy))
    }
}

impl Drop for BusyLease {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.0.try_write() {
            *guard = false;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogLoadState {
    Loading,
    Ready,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckoutFailureAction {
    /// Keep `state.pending` (with its idempotency key) and current quote so the user can confirm/retry safely.
    KeepPending,
    /// Clear `state.pending` and `quote` because the server rejected the submission terminally.
    ClearPendingAndQuote,
}

pub fn classify_checkout_failure(failure: &Failure) -> CheckoutFailureAction {
    match failure.kind {
        FailureKind::Unauthorized
        | FailureKind::RateLimited
        | FailureKind::Server
        | FailureKind::Timeout
        | FailureKind::OfflineOrConnect => CheckoutFailureAction::KeepPending,
        #[cfg(not(target_arch = "wasm32"))]
        FailureKind::Cancelled => CheckoutFailureAction::KeepPending,
        FailureKind::Forbidden
        | FailureKind::NotFound
        | FailureKind::Conflict
        | FailureKind::Validation
        | FailureKind::Decode
        | FailureKind::Storage => CheckoutFailureAction::ClearPendingAndQuote,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaymentFailureAction {
    /// Refresh `OrderDetail` first to confirm whether the server already recorded the payment.
    RefreshOrderAndKeepReference,
    /// Keep the user's reference input intact without refreshing.
    KeepReferenceForRetry,
}

pub fn classify_payment_failure(failure: &Failure) -> PaymentFailureAction {
    if failure.is_ambiguous_submission() {
        PaymentFailureAction::RefreshOrderAndKeepReference
    } else {
        PaymentFailureAction::KeepReferenceForRetry
    }
}

pub fn user_error_hint(failure: &Failure) -> &str {
    match failure.kind {
        FailureKind::OfflineOrConnect => {
            "Offline or unreachable. Your entered details were kept—retry once signal returns."
        }
        FailureKind::Timeout => {
            "The server took too long to respond. Your entered details were kept."
        }
        FailureKind::RateLimited => "Too many requests. Wait a few seconds before trying again.",
        FailureKind::Unauthorized => "Your session needs to be refreshed or signed in again.",
        _ => &failure.message,
    }
}

#[component]
pub fn RetryPanel(
    message: String,
    #[props(default = "Retry".to_string())] action_label: String,
    #[props(default = false)] busy: bool,
    onretry: EventHandler<()>,
) -> Element {
    rsx! {
        div { class: "notice retry-row", role: "alert",
            span { "{message}" }
            button {
                r#type: "button",
                disabled: busy,
                onclick: move |_| onretry.call(()),
                if busy { "Retrying…" } else { "{action_label}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn busy_lease_blocks_duplicate_taps_and_releases_on_drop() {
        fn app() -> Element {
            let busy = use_signal(|| false);
            assert!(!*busy.peek());

            let first = BusyLease::try_enter(busy).expect("first tap acquires lease");
            assert!(*busy.peek());
            assert!(
                BusyLease::try_enter(busy).is_none(),
                "duplicate tap while in-flight must be rejected"
            );

            drop(first);
            assert!(!*busy.peek());
            let second = BusyLease::try_enter(busy).expect("lease must be reusable after drop");
            drop(second);
            assert!(!*busy.peek());

            rsx! {}
        }

        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
    }

    #[test]
    fn checkout_failure_preserves_idempotent_pending_state_for_transient_errors() {
        for (status, kind) in [
            (Some(401), FailureKind::Unauthorized),
            (Some(429), FailureKind::RateLimited),
            (Some(503), FailureKind::Server),
            (None, FailureKind::Timeout),
            (None, FailureKind::OfflineOrConnect),
        ] {
            let failure = Failure {
                status,
                kind,
                message: "transient".into(),
            };
            assert_eq!(
                classify_checkout_failure(&failure),
                CheckoutFailureAction::KeepPending,
                "expected KeepPending for {kind:?}"
            );
        }

        for (status, kind) in [
            (Some(400), FailureKind::Validation),
            (Some(403), FailureKind::Forbidden),
            (Some(404), FailureKind::NotFound),
            (Some(409), FailureKind::Conflict),
        ] {
            let failure = Failure {
                status,
                kind,
                message: "terminal".into(),
            };
            assert_eq!(
                classify_checkout_failure(&failure),
                CheckoutFailureAction::ClearPendingAndQuote,
                "expected ClearPendingAndQuote for {kind:?}"
            );
        }
    }

    #[test]
    fn payment_failure_triggers_status_refresh_on_ambiguous_outcomes() {
        for (status, kind) in [
            (Some(409), FailureKind::Conflict),
            (None, FailureKind::Timeout),
            (None, FailureKind::OfflineOrConnect),
        ] {
            let failure = Failure {
                status,
                kind,
                message: "ambiguous".into(),
            };
            assert_eq!(
                classify_payment_failure(&failure),
                PaymentFailureAction::RefreshOrderAndKeepReference
            );
        }

        for (status, kind) in [
            (Some(400), FailureKind::Validation),
            (Some(429), FailureKind::RateLimited),
            (Some(500), FailureKind::Server),
        ] {
            let failure = Failure {
                status,
                kind,
                message: "non-ambiguous".into(),
            };
            assert_eq!(
                classify_payment_failure(&failure),
                PaymentFailureAction::KeepReferenceForRetry
            );
        }
    }
}
