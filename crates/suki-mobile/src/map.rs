use dioxus::prelude::*;
use std::f64::consts::PI;

const TILE_PX: f64 = 256.0;
const MIN_ZOOM: i32 = 11;
const MAX_ZOOM: i32 = 17;

#[derive(Clone, Copy, PartialEq)]
struct PinSpec {
    label: &'static str,
    color: &'static str,
    lat: f64,
    lng: f64,
}

fn lng_to_tile_x(lng: f64, zoom: i32) -> f64 {
    let scale = (1_u32 << zoom) as f64;
    (lng + 180.0) / 360.0 * scale
}

fn lat_to_tile_y(lat: f64, zoom: i32) -> f64 {
    let scale = (1_u32 << zoom) as f64;
    let rad = lat.clamp(-85.051_128_78, 85.051_128_78).to_radians();
    (1.0 - (rad.tan() + 1.0 / rad.cos()).ln() / PI) * 0.5 * scale
}

fn pixel_offset(center: (f64, f64), point: (f64, f64), zoom: i32) -> (f64, f64) {
    let cx = lng_to_tile_x(center.1, zoom) * TILE_PX;
    let cy = lat_to_tile_y(center.0, zoom) * TILE_PX;
    let px = lng_to_tile_x(point.1, zoom) * TILE_PX;
    let py = lat_to_tile_y(point.0, zoom) * TILE_PX;
    (px - cx, py - cy)
}

fn css_offset(px: f64) -> String {
    if px >= 0.0 {
        format!("calc(50% + {px:.2}px)")
    } else {
        format!("calc(50% - {:.2}px)", px.abs())
    }
}

fn fit_view(points: &[(f64, f64)]) -> ((f64, f64), i32) {
    let mut min_lat = f64::INFINITY;
    let mut max_lat = f64::NEG_INFINITY;
    let mut min_lng = f64::INFINITY;
    let mut max_lng = f64::NEG_INFINITY;
    for &(lat, lng) in points {
        min_lat = min_lat.min(lat);
        max_lat = max_lat.max(lat);
        min_lng = min_lng.min(lng);
        max_lng = max_lng.max(lng);
    }
    let center = ((min_lat + max_lat) * 0.5, (min_lng + max_lng) * 0.5);
    for zoom in (MIN_ZOOM..=16).rev() {
        let dx = (lng_to_tile_x(max_lng, zoom) - lng_to_tile_x(min_lng, zoom)).abs() * TILE_PX;
        let dy = (lat_to_tile_y(min_lat, zoom) - lat_to_tile_y(max_lat, zoom)).abs() * TILE_PX;
        if dx <= 240.0 && dy <= 200.0 {
            return (center, zoom);
        }
    }
    (center, MIN_ZOOM)
}

#[component]
pub fn PureRustMap(
    pickup: (f64, f64),
    destination: (f64, f64),
    rider: Option<(f64, f64)>,
) -> Element {
    let initial_points: Vec<(f64, f64)> = match rider {
        Some(pos) => vec![pickup, destination, pos],
        None => vec![pickup, destination],
    };
    let (init_center, init_zoom) = fit_view(&initial_points);
    let mut center = use_signal(|| init_center);
    let mut zoom = use_signal(|| init_zoom);

    let active_center = center();
    let active_zoom = zoom();
    let max_tile = (1_i64) << active_zoom;
    let cx_tile = lng_to_tile_x(active_center.1, active_zoom);
    let cy_tile = lat_to_tile_y(active_center.0, active_zoom);
    let center_tx = cx_tile.floor() as i64;
    let center_ty = cy_tile.floor() as i64;
    let cx_px = cx_tile * TILE_PX;
    let cy_px = cy_tile * TILE_PX;

    let mut tiles = Vec::with_capacity(15);
    for oy in -1_i64..=1 {
        let ty = center_ty + oy;
        if ty < 0 || ty >= max_tile {
            continue;
        }
        let top_px = (ty as f64) * TILE_PX - cy_px;
        for ox in -2_i64..=2 {
            let raw_tx = center_tx + ox;
            let tx = raw_tx.rem_euclid(max_tile);
            let left_px = (raw_tx as f64) * TILE_PX - cx_px;
            tiles.push((
                format!("{active_zoom}/{raw_tx}/{ty}"),
                format!("https://tile.openstreetmap.org/{active_zoom}/{tx}/{ty}.png"),
                left_px,
                top_px,
            ));
        }
    }

    let p_xy = pixel_offset(active_center, pickup, active_zoom);
    let d_xy = pixel_offset(active_center, destination, active_zoom);
    let r_xy = rider.map(|pos| pixel_offset(active_center, pos, active_zoom));

    let mut pins = vec![
        PinSpec {
            label: "Pickup",
            color: "#c78028",
            lat: pickup.0,
            lng: pickup.1,
        },
        PinSpec {
            label: "Delivery",
            color: "#d44750",
            lat: destination.0,
            lng: destination.1,
        },
    ];
    if let Some((lat, lng)) = rider {
        pins.push(PinSpec {
            label: "Rider",
            color: "#18785d",
            lat,
            lng,
        });
    }

    rsx! {
        div {
            id: "suki-live-map",
            class: "live-map map-viewport",
            role: "application",
            aria_label: "Interactive delivery map",
            div { class: "map-tiles", aria_hidden: "true",
                for (key, url, left_px, top_px) in tiles {
                    img {
                        key: "{key}",
                        class: "map-tile",
                        src: "{url}",
                        alt: "",
                        loading: "eager",
                        draggable: "false",
                        style: "left:{css_offset(left_px)};top:{css_offset(top_px)};",
                    }
                }
            }
            svg {
                class: "map-route-svg",
                width: "1280",
                height: "768",
                view_box: "-640 -384 1280 768",
                "aria-hidden": "true",
                line {
                    x1: "{p_xy.0:.2}",
                    y1: "{p_xy.1:.2}",
                    x2: "{d_xy.0:.2}",
                    y2: "{d_xy.1:.2}",
                    stroke: "#713f51",
                    stroke_width: "3",
                    stroke_dasharray: "6 5",
                    stroke_opacity: "0.75",
                    stroke_linecap: "round",
                }
                if let Some((rx, ry)) = r_xy {
                    line {
                        x1: "{rx:.2}",
                        y1: "{ry:.2}",
                        x2: "{d_xy.0:.2}",
                        y2: "{d_xy.1:.2}",
                        stroke: "#18785d",
                        stroke_width: "3.5",
                        stroke_linecap: "round",
                    }
                }
            }
            for pin in pins {
                {
                    let (px, py) = pixel_offset(active_center, (pin.lat, pin.lng), active_zoom);
                    rsx! {
                        div {
                            key: "{pin.label}",
                            class: "map-pin",
                            title: "{pin.label}",
                            aria_label: "{pin.label}",
                            style: "left:{css_offset(px)};top:{css_offset(py)};background:{pin.color};",
                        }
                    }
                }
            }
            a {
                class: "map-attribution",
                href: "https://www.openstreetmap.org/copyright",
                target: "_blank",
                rel: "noopener noreferrer",
                "© OpenStreetMap contributors"
            }
            div { class: "map-controls",
                button {
                    r#type: "button",
                    class: "map-ctrl-btn",
                    aria_label: "Zoom in map",
                    disabled: active_zoom >= MAX_ZOOM,
                    onclick: move |_| zoom.set((zoom() + 1).min(MAX_ZOOM)),
                    "+"
                }
                button {
                    r#type: "button",
                    class: "map-ctrl-btn",
                    aria_label: "Zoom out map",
                    disabled: active_zoom <= MIN_ZOOM,
                    onclick: move |_| zoom.set((zoom() - 1).max(MIN_ZOOM)),
                    "−"
                }
                button {
                    r#type: "button",
                    class: "map-ctrl-btn map-recenter",
                    aria_label: "Recenter map",
                    onclick: move |_| {
                        let pts: Vec<(f64, f64)> = match rider {
                            Some(pos) => vec![pickup, destination, pos],
                            None => vec![pickup, destination],
                        };
                        let (next_center, next_zoom) = fit_view(&pts);
                        center.set(next_center);
                        zoom.set(next_zoom);
                    },
                    "Fit"
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mercator_projection_centers_davao_tiles() {
        let tx = lng_to_tile_x(125.608, 14);
        let ty = lat_to_tile_y(7.067, 14);
        assert!((tx - 13908.0).abs() < 5.0, "unexpected tile_x: {tx}");
        assert!((ty - 7870.0).abs() < 5.0, "unexpected tile_y: {ty}");
    }

    #[test]
    fn fit_view_returns_bounded_zoom_and_midpoint() {
        let pickup = (7.067_22, 125.599_72);
        let dest = (7.073_10, 125.612_78);
        let (center, zoom) = fit_view(&[pickup, dest]);
        assert!((MIN_ZOOM..=16).contains(&zoom));
        assert!((center.0 - (pickup.0 + dest.0) * 0.5).abs() < 1e-6);
        assert!((center.1 - (pickup.1 + dest.1) * 0.5).abs() < 1e-6);
    }

    #[test]
    fn css_offset_formats_positive_and_negative_values() {
        assert_eq!(css_offset(12.5), "calc(50% + 12.50px)");
        assert_eq!(css_offset(-8.25), "calc(50% - 8.25px)");
    }
}
