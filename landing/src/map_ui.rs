use std::f64::consts::PI;
use std::fmt::Write;

const TILE_PX: f64 = 256.0;
const MIN_ZOOM: i32 = 11;
const MAX_ZOOM: i32 = 16;

fn lng_to_tile_x(lng: f64, zoom: i32) -> f64 {
    let scale = (1_u32 << zoom) as f64;
    (lng + 180.0) / 360.0 * scale
}

fn lat_to_tile_y(lat: f64, zoom: i32) -> f64 {
    let scale = (1_u32 << zoom) as f64;
    let rad = lat.clamp(-85.051_128_78, 85.051_128_78).to_radians();
    (1.0 - (rad.tan() + 1.0 / rad.cos()).ln() / PI) * 0.5 * scale
}

fn css_offset(px: f64) -> String {
    if px >= 0.0 {
        format!("calc(50% + {px:.2}px)")
    } else {
        format!("calc(50% - {:.2}px)", px.abs())
    }
}

pub fn fit_view(points: &[(f64, f64)]) -> ((f64, f64), i32) {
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
    for zoom in (MIN_ZOOM..=MAX_ZOOM).rev() {
        let dx = (lng_to_tile_x(max_lng, zoom) - lng_to_tile_x(min_lng, zoom)).abs() * TILE_PX;
        let dy = (lat_to_tile_y(min_lat, zoom) - lat_to_tile_y(max_lat, zoom)).abs() * TILE_PX;
        if dx <= 320.0 && dy <= 210.0 {
            return (center, zoom);
        }
    }
    (center, MIN_ZOOM)
}

fn render_tile_grid(center: (f64, f64), zoom: i32) -> String {
    let max_tile = (1_i64) << zoom;
    let cx_tile = lng_to_tile_x(center.1, zoom);
    let cy_tile = lat_to_tile_y(center.0, zoom);
    let center_tx = cx_tile.floor() as i64;
    let center_ty = cy_tile.floor() as i64;
    let cx_px = cx_tile * TILE_PX;
    let cy_px = cy_tile * TILE_PX;

    let mut tiles_html = String::new();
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
            let left = css_offset(left_px);
            let top = css_offset(top_px);
            let _ = write!(
                tiles_html,
                r##"<img class="osm-tile" src="https://tile.openstreetmap.org/{zoom}/{tx}/{ty}.png" alt="" loading="lazy" style="left:{left};top:{top}">"##,
            );
        }
    }
    tiles_html
}

fn point_offset(center: (f64, f64), point: (f64, f64), zoom: i32) -> (f64, f64) {
    (
        (lng_to_tile_x(point.1, zoom) - lng_to_tile_x(center.1, zoom)) * TILE_PX,
        (lat_to_tile_y(point.0, zoom) - lat_to_tile_y(center.0, zoom)) * TILE_PX,
    )
}

pub fn render_osm_route_map(
    pickup: (f64, f64),
    destination: (f64, f64),
    rider: Option<(f64, f64)>,
    _live_order_id: Option<&str>,
) -> String {
    let points = match rider {
        Some(position) => vec![pickup, destination, position],
        None => vec![pickup, destination],
    };
    let (center, zoom) = fit_view(&points);
    let tiles_html = render_tile_grid(center, zoom);

    let (pickup_dx, pickup_dy) = point_offset(center, pickup, zoom);
    let (destination_dx, destination_dy) = point_offset(center, destination, zoom);
    let pickup_left = css_offset(pickup_dx);
    let pickup_top = css_offset(pickup_dy);
    let destination_left = css_offset(destination_dx);
    let destination_top = css_offset(destination_dy);
    let route_path = format!(
        "M {:.2} {:.2} L {:.2} {:.2}",
        640.0 + pickup_dx,
        384.0 + pickup_dy,
        640.0 + destination_dx,
        384.0 + destination_dy,
    );
    let rider_marker = rider
        .map(|position| {
            let (dx, dy) = point_offset(center, position, zoom);
            format!(
                r##"<span class="osm-pin" style="left:{left};top:{top};background:#18785d" title="Rider last reported position"></span>"##,
                left = css_offset(dx),
                top = css_offset(dy),
            )
        })
        .unwrap_or_default();
    let rider_legend = if rider.is_some() {
        r##"<span><i style="background:#18785d"></i> Rider (last reported position)</span>"##
    } else {
        r##"<span>Rider location unavailable</span>"##
    };

    format!(
        r##"<div class="osm-map-wrap">
    <div class="osm-status-bar">
        <span class="t-small">Approximate direct route; this map does not provide turn-by-turn navigation.</span>
    </div>
    <div id="osm-live-route" class="osm-map osm-map--live" role="img" aria-label="Approximate route from Bankerohan Public Market to customer delivery address">
        <div class="osm-tiles" aria-hidden="true">{tiles_html}</div>
        <svg class="osm-route-svg" viewBox="0 0 1280 768" aria-hidden="true">
            <path d="{route_path}" fill="none" stroke="#0d7480" stroke-width="5" stroke-linecap="round" stroke-dasharray="8 6"></path>
        </svg>
        <span class="osm-pin" style="left:{pickup_left};top:{pickup_top};background:#c78028" title="Bankerohan Public Market pickup"></span>
        <span class="osm-pin" style="left:{destination_left};top:{destination_top};background:#d44750" title="Customer delivery address"></span>
        {rider_marker}
    </div>
    <div class="osm-legend">
        <span><i style="background:#c78028"></i> Pickup (Bankerohan)</span>
        <span><i style="background:#d44750"></i> Customer</span>
        {rider_legend}
        <a class="osm-attr" href="https://www.openstreetmap.org/copyright" target="_blank" rel="noopener noreferrer">© OpenStreetMap contributors</a>
    </div>
</div>"##,
    )
}

fn tile_x_to_lng(x: f64, zoom: i32) -> f64 {
    let scale = (1_u32 << zoom) as f64;
    x / scale * 360.0 - 180.0
}

fn tile_y_to_lat(y: f64, zoom: i32) -> f64 {
    let scale = (1_u32 << zoom) as f64;
    let n = PI - 2.0 * PI * y / scale;
    (0.5 * (n.exp() - (-n).exp())).atan().to_degrees()
}

pub fn render_osm_address_picker(center: (f64, f64), zoom: i32) -> String {
    let zoom = zoom.clamp(MIN_ZOOM, 17);
    let tiles_html = render_tile_grid(center, zoom);
    let cx = lng_to_tile_x(center.1, zoom);
    let cy = lat_to_tile_y(center.0, zoom);

    let mut cells_html = String::new();
    for row in 0..3 {
        let dy_px = (row as f64 - 1.0) * 72.0;
        for col in 0..5 {
            let dx_px = (col as f64 - 2.0) * 68.0;
            let cell_lat = tile_y_to_lat(cy + dy_px / TILE_PX, zoom);
            let cell_lng = tile_x_to_lng(cx + dx_px / TILE_PX, zoom);
            let _ = write!(
                cells_html,
                r##"<a class="osm-click-cell" href="/customer?map_lat={cell_lat:.5}&amp;map_lng={cell_lng:.5}&amp;map_z={zoom}#addr-picker" title="Pin ({cell_lat:.5}, {cell_lng:.5})" aria-label="Pin street at {cell_lat:.4}, {cell_lng:.4}"></a>"##,
            );
        }
    }

    let zoom_in = (zoom + 1).min(17);
    let zoom_out = (zoom - 1).max(MIN_ZOOM);
    let lat = center.0;
    let lng = center.1;

    format!(
        r##"<div id="addr-picker" class="osm-picker">
    <div id="osm-addr-map" class="osm-map osm-map--picker" role="region" aria-label="Davao City OpenStreetMap address picker">
        <div class="osm-tiles" aria-hidden="true">{tiles_html}</div>
        <div class="osm-click-grid">{cells_html}</div>
        <span class="osm-pin" style="left:50%;top:50%;background:#d44750" title="Selected delivery pin ({lat:.5}, {lng:.5})"></span>
        <div class="osm-controls">
            <a class="osm-ctrl-btn" href="/customer?map_lat={lat:.5}&amp;map_lng={lng:.5}&amp;map_z={zoom_in}#addr-picker" aria-label="Zoom in">+</a>
            <a class="osm-ctrl-btn" href="/customer?map_lat={lat:.5}&amp;map_lng={lng:.5}&amp;map_z={zoom_out}#addr-picker" aria-label="Zoom out">−</a>
        </div>
    </div>
    <p class="t-small muted">Tap any section of the OpenStreetMap to move the red delivery pin. <a class="osm-attr" href="https://www.openstreetmap.org/copyright" target="_blank" rel="noopener noreferrer">© OpenStreetMap contributors</a></p>
</div>"##,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_map_renders_osm_tiles_and_pins() {
        let html = render_osm_route_map(
            (7.0644, 125.6027),
            (7.0566, 125.5880),
            Some((7.0610, 125.5950)),
            Some("ord-123"),
        );
        assert!(html.contains("osm-route-svg"));
        assert!(html.contains("osm-pin"));
        assert!(html.contains("M "));
        assert!(html.contains("Rider last reported position"));
        assert!(html.contains("href=\"https://www.openstreetmap.org/copyright\""));
        assert!(html.contains("© OpenStreetMap contributors"));
        assert!(!html.contains("<script"));
        assert!(!html.contains("leaflet"));
        assert!(!html.contains("router.project-osrm.org"));
    }

    #[test]
    fn address_picker_renders_osm_tiles_and_controls() {
        let html = render_osm_address_picker((7.0731, 125.6128), 14);
        assert!(html.contains("https://tile.openstreetmap.org/14/"));
        assert!(html.contains("osm-addr-map"));
        assert!(html.contains("osm-click-grid"));
        assert!(html.contains("href=\"https://www.openstreetmap.org/copyright\""));
        assert!(html.contains("© OpenStreetMap contributors"));
        assert!(!html.contains("<script"));
    }
}
