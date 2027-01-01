use dioxus::prelude::*;

#[component]
pub fn SearchIcon() -> Element {
    rsx! {
        svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
            circle { cx: "11", cy: "11", r: "7" }
            path { d: "M20 20l-3.6-3.6" }
        }
    }
}

#[component]
pub fn SlidersIcon() -> Element {
    rsx! {
        svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
            path { d: "M4 6h16M7 12h10M10 18h4" }
        }
    }
}

#[component]
pub fn CloseIcon() -> Element {
    rsx! {
        svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
            path { d: "M18 6L6 18M6 6l12 12" }
        }
    }
}

#[component]
pub fn HeartIcon(filled: bool) -> Element {
    let cls = if filled {
        "ui-ico ui-ico--filled"
    } else {
        "ui-ico"
    };
    rsx! {
        svg { class: "{cls}", view_box: "0 0 24 24", "aria-hidden": "true",
            path {
                d: "M12 20.4s-7.2-4.45-7.2-10.15a4.2 4.2 0 0 1 7.2-2.95 4.2 4.2 0 0 1 7.2 2.95c0 5.7-7.2 10.15-7.2 10.15z",
                fill: if filled { "currentColor" } else { "none" },
            }
        }
    }
}

#[component]
pub fn PlusIcon() -> Element {
    rsx! {
        svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
            path { d: "M12 5v14M5 12h14" }
        }
    }
}

#[component]
pub fn MinusIcon() -> Element {
    rsx! {
        svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
            path { d: "M5 12h14" }
        }
    }
}

#[component]
pub fn TrashIcon() -> Element {
    rsx! {
        svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
            path { d: "M4 7h16M9 7V5a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2M7 7l1 12a1 1 0 0 0 1 1h6a1 1 0 0 0 1-1l1-12M10 11v5M14 11v5" }
        }
    }
}

#[component]
pub fn RefreshIcon() -> Element {
    rsx! {
        svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
            path { d: "M20 12a8 8 0 1 1-2.34-5.66M20 4v5h-5" }
        }
    }
}

#[component]
pub fn SendIcon() -> Element {
    rsx! {
        svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
            path { d: "M21 3L10 14M21 3l-6.5 18-4.5-7L3 9.5 21 3z" }
        }
    }
}

#[component]
pub fn ChevronRightIcon() -> Element {
    rsx! {
        svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
            path { d: "M9 6l6 6-6 6" }
        }
    }
}

#[component]
pub fn ArrowRightIcon() -> Element {
    rsx! {
        svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
            path { d: "M5 12h14M13 6l6 6-6 6" }
        }
    }
}

#[component]
pub fn ArrowLeftIcon() -> Element {
    rsx! {
        svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
            path { d: "M19 12H5M11 6l-6 6 6 6" }
        }
    }
}

#[component]
pub fn CheckIcon() -> Element {
    rsx! {
        svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
            path { d: "M5 12.5l4.2 4.2L19 7" }
        }
    }
}

#[component]
pub fn UploadIcon() -> Element {
    rsx! {
        svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
            path { d: "M12 16V5M7.5 9.5L12 5l4.5 4.5M4 17v2a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-2" }
        }
    }
}

#[component]
pub fn BasketIcon() -> Element {
    rsx! {
        svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
            path { d: "M4 9h16l-1.3 10.2a1.2 1.2 0 0 1-1.2 1.05H6.5a1.2 1.2 0 0 1-1.2-1.05L4 9zM8 9V7a4 4 0 0 1 8 0v2" }
        }
    }
}

#[component]
pub fn StorefrontIcon() -> Element {
    rsx! {
        svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
            path { d: "M3 10h18M5 10v10h14V10M4 10l2-6h12l2 6M9 20v-6h6v6" }
        }
    }
}

#[component]
pub fn ReceiptIcon() -> Element {
    rsx! {
        svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
            path { d: "M6 3h12v18l-2.5-1.6L13 21l-2-1.6L8.5 21 6 19.4V3zM9 8h6M9 12h6M9 16h4" }
        }
    }
}

#[component]
pub fn ChatBubbleIcon() -> Element {
    rsx! {
        svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
            path { d: "M20 11.5a8 8 0 0 1-8 8 8.5 8.5 0 0 1-3.5-.7L4 20l1.2-4A8 8 0 1 1 20 11.5zM8.5 11.5h.01M12 11.5h.01M15.5 11.5h.01" }
        }
    }
}

#[component]
pub fn MapPinIcon() -> Element {
    rsx! {
        svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
            path { d: "M12 21s-6.5-5.6-6.5-11a6.5 6.5 0 1 1 13 0c0 5.4-6.5 11-6.5 11z" }
            circle { cx: "12", cy: "10", r: "2.3" }
        }
    }
}

#[component]
pub fn CashIcon() -> Element {
    rsx! {
        svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
            rect { x: "3", y: "6", width: "18", height: "12", rx: "2.2" }
            circle { cx: "12", cy: "12", r: "2.6" }
            path { d: "M6.5 9.5h.01M17.5 14.5h.01" }
        }
    }
}

#[component]
pub fn PhonePayIcon() -> Element {
    rsx! {
        svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
            rect { x: "6", y: "3", width: "12", height: "18", rx: "2.4" }
            path { d: "M10 17.5h4M9.5 9.5h5M9.5 12.5h3.5" }
        }
    }
}

#[component]
pub fn ShieldCheckIcon() -> Element {
    rsx! {
        svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
            path { d: "M12 3l7 3v5.5c0 4.5-3 7.8-7 9.5-4-1.7-7-5-7-9.5V6l7-3z" }
            path { d: "M9 12.2l2 2 4-4.2" }
        }
    }
}

#[component]
pub fn UserIcon() -> Element {
    rsx! {
        svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
            circle { cx: "12", cy: "8", r: "3.8" }
            path { d: "M4.5 20a7.5 7.5 0 0 1 15 0" }
        }
    }
}

#[component]
pub fn GridIcon() -> Element {
    rsx! {
        svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
            rect { x: "4", y: "4", width: "6.5", height: "6.5", rx: "1.6" }
            rect { x: "13.5", y: "4", width: "6.5", height: "6.5", rx: "1.6" }
            rect { x: "4", y: "13.5", width: "6.5", height: "6.5", rx: "1.6" }
            rect { x: "13.5", y: "13.5", width: "6.5", height: "6.5", rx: "1.6" }
        }
    }
}

#[component]
pub fn StarIcon(filled: bool) -> Element {
    rsx! {
        svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
            path {
                d: "M12 3.4l2.55 5.16 5.7.83-4.12 4.02.97 5.68L12 16.4l-5.1 2.69.97-5.68L3.75 9.4l5.7-.83L12 3.4z",
                fill: if filled { "currentColor" } else { "none" },
            }
        }
    }
}

/// Bespoke crisp SVG icon for each Davao market category.
#[component]
pub fn CategoryIcon(category: Option<String>) -> Element {
    match category.as_deref() {
        None => rsx! { GridIcon {} },
        Some("Vegetables") => rsx! {
            svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
                path { d: "M19 5c-6.5 0-12 3.5-13 11 5.5 0 11-2.5 13-11z" }
                path { d: "M5 19c2-2.5 5-5 9-7" }
            }
        },
        Some("Fruits") => rsx! {
            svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
                circle { cx: "12", cy: "13.5", r: "6.5" }
                path { d: "M12 7V4.5M12 6.5c1.8-2 4.2-2.2 5.5-1.2-1.2 1.8-3 2.5-5.5 1.2z" }
            }
        },
        Some("Meat & Poultry") => rsx! {
            svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
                path { d: "M14.5 5.5a5 5 0 0 1 4 8l-3 3a4.5 4.5 0 0 1-5.8.4l-2.2 2.2a1.6 1.6 0 1 1-2.2-2.2l2.2-2.2a4.5 4.5 0 0 1 .4-5.8l3-3a5 5 0 0 1 3.6-.4z" }
            }
        },
        Some("Fish & Seafood") => rsx! {
            svg { class: "ui-ico", view_box: "0 0 24 24", "aria-hidden": "true",
                path { d: "M3.5 12c2.8-4 7-5.5 11.2-4.2l3.8-2.8v14l-3.8-2.8C10.5 17.5 6.3 16 3.5 12z" }
                circle { cx: "8.2", cy: "11.2", r: "0.9", fill: "currentColor" }
            }
        },
        Some(_) => rsx! { BasketIcon {} },
    }
}

/// Subtle layered warm-botanical SVG art for the Market hero backdrop so it always looks rich
/// even before or without a remote `/images/hero.jpg` photograph.
#[component]
pub fn HeroMarketIllustration() -> Element {
    rsx! {
        svg {
            class: "hero-art",
            view_box: "0 0 360 220",
            preserve_aspect_ratio: "xMaxYMid slice",
            "aria-hidden": "true",
            defs {
                radialGradient { id: "hero-glow-gold", cx: "82%", cy: "22%", r: "65%",
                    stop { offset: "0%", stop_color: "#f5b85c", stop_opacity: "0.42" }
                    stop { offset: "55%", stop_color: "#d96b52", stop_opacity: "0.14" }
                    stop { offset: "100%", stop_color: "#3b1d2f", stop_opacity: "0" }
                }
                radialGradient { id: "hero-glow-sage", cx: "90%", cy: "88%", r: "55%",
                    stop { offset: "0%", stop_color: "#2c9970", stop_opacity: "0.38" }
                    stop { offset: "100%", stop_color: "#3b1d2f", stop_opacity: "0" }
                }
            }
            rect { width: "360", height: "220", fill: "url(#hero-glow-gold)" }
            rect { width: "360", height: "220", fill: "url(#hero-glow-sage)" }
            // Stylized Bankerohan market awning arcs & tropical botanical silhouettes
            g { opacity: "0.22", stroke: "#ffe5c2", stroke_width: "1.4", fill: "none",
                path { d: "M215 18h130M215 18v18a16 16 0 0 0 32 0 16 16 0 0 0 32 0 16 16 0 0 0 32 0 16 16 0 0 0 34 0V18" }
            }
            g { opacity: "0.18", fill: "#ffdfa8",
                path { d: "M342 198c-26-44-68-66-114-58 24 38 62 60 114 58z" }
                path { d: "M356 150c-28-24-66-28-96-10 24 22 58 26 96 10z" }
            }
            g { opacity: "0.14", fill: "#7ee0b4",
                circle { cx: "296", cy: "126", r: "26" }
                circle { cx: "330", cy: "104", r: "18" }
                circle { cx: "256", cy: "156", r: "16" }
            }
        }
    }
}

/// Clean warm woven-basket placeholder when a product has no vendor photo yet.
#[component]
pub fn ProductPlaceholderArt() -> Element {
    rsx! {
        svg { class: "placeholder-svg", view_box: "0 0 48 48", "aria-hidden": "true",
            path { d: "M10 20h28l-2.4 17a3 3 0 0 1-3 2.5H15.4a3 3 0 0 1-3-2.5L10 20z", fill: "none", stroke: "currentColor", stroke_width: "2.1", stroke_linejoin: "round" }
            path { d: "M17 20v-4a7 7 0 0 1 14 0v4", fill: "none", stroke: "currentColor", stroke_width: "2.1", stroke_linecap: "round" }
            path { d: "M18 26l4 8M30 26l-4 8M24 25v10", fill: "none", stroke: "currentColor", stroke_width: "1.8", stroke_linecap: "round", opacity: "0.55" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_icons_and_categories_render_cleanly() {
        fn app() -> Element {
            rsx! {
                div {
                    SearchIcon {}
                    SlidersIcon {}
                    CloseIcon {}
                    HeartIcon { filled: false }
                    HeartIcon { filled: true }
                    PlusIcon {}
                    MinusIcon {}
                    TrashIcon {}
                    RefreshIcon {}
                    SendIcon {}
                    ChevronRightIcon {}
                    ArrowRightIcon {}
                    ArrowLeftIcon {}
                    CheckIcon {}
                    UploadIcon {}
                    BasketIcon {}
                    StorefrontIcon {}
                    ReceiptIcon {}
                    ChatBubbleIcon {}
                    MapPinIcon {}
                    CashIcon {}
                    PhonePayIcon {}
                    ShieldCheckIcon {}
                    UserIcon {}
                    GridIcon {}
                    StarIcon { filled: false }
                    StarIcon { filled: true }
                    CategoryIcon { category: None }
                    CategoryIcon { category: Some("Vegetables".into()) }
                    CategoryIcon { category: Some("Fruits".into()) }
                    CategoryIcon { category: Some("Meat & Poultry".into()) }
                    CategoryIcon { category: Some("Fish & Seafood".into()) }
                    CategoryIcon { category: Some("Pantry".into()) }
                    HeroMarketIllustration {}
                    ProductPlaceholderArt {}
                }
            }
        }

        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
    }
}
