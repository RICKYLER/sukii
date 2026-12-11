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

pub fn render_osm_route_map(
    pickup: (f64, f64),
    destination: (f64, f64),
    rider: Option<(f64, f64)>,
    live_order_id: Option<&str>,
) -> String {
    let points: Vec<(f64, f64)> = match rider {
        Some(pos) => vec![pickup, destination, pos],
        None => vec![pickup, destination],
    };
    let (center, zoom) = fit_view(&points);
    let tiles_html = render_tile_grid(center, zoom);

    let rider_js = match rider {
        Some((rlat, rlng)) => format!("[{rlat:.5},{rlng:.5}]"),
        None => "null".to_string(),
    };
    let poll_url_js = match live_order_id {
        Some(id) => format!("\"/rider/orders/{id}/location\""),
        None => "null".to_string(),
    };

    format!(
        r##"<link rel="stylesheet" href="https://unpkg.com/leaflet@1.9.4/dist/leaflet.css" crossorigin="">
<div class="osm-map-wrap">
    <div class="osm-status-bar">
        <span id="osm-route-summary" class="t-small">Calculating Davao street route…</span>
        <button type="button" id="osm-recenter-btn" class="btn btn--secondary osm-recenter-btn">Recenter route</button>
    </div>
    <div id="osm-live-route" class="osm-map osm-map--live" role="application" aria-label="Live OpenStreetMap street route from Bankerohan Public Market">
        <div class="osm-tiles" aria-hidden="true">{tiles_html}</div>
    </div>
    <div class="osm-legend">
        <span><i style="background:#c78028"></i> Pickup (Bankerohan)</span>
        <span><i style="background:#d44750"></i> Customer</span>
        <span><i style="background:#18785d"></i> Rider (Live)</span>
        <span class="osm-attr">Map tiles by OpenStreetMap · Routing by OSRM</span>
    </div>
</div>
<script src="https://unpkg.com/leaflet@1.9.4/dist/leaflet.js" crossorigin=""></script>
<script>
(function(){{
  var el = document.getElementById('osm-live-route');
  var summary = document.getElementById('osm-route-summary');
  var recenterBtn = document.getElementById('osm-recenter-btn');
  if(!el || typeof L === 'undefined') return;
  el.innerHTML = '';

  var pickup = [{plat:.5}, {plng:.5}];
  var dest = [{dlat:.5}, {dlng:.5}];
  var rider = {rider_js};
  var pollUrl = {poll_url_js};

  var map = L.map(el, {{ zoomControl: true, scrollWheelZoom: true }}).setView([{clat:.5}, {clng:.5}], {zoom});
  L.tileLayer('https://{{s}}.tile.openstreetmap.org/{{z}}/{{x}}/{{y}}.png', {{
    maxZoom: 19,
    attribution: '&copy; OpenStreetMap contributors'
  }}).addTo(map);

  function pinIcon(color){{
    return L.divIcon({{
      className: 'osm-leaflet-pin',
      html: '<span style="display:block;width:16px;height:16px;border-radius:50%;background:' + color + ';border:3px solid #fff;box-shadow:0 2px 8px rgba(31,48,56,0.4)"></span>',
      iconSize: [16, 16],
      iconAnchor: [8, 8]
    }});
  }}

  var pMarker = L.marker(pickup, {{ icon: pinIcon('#c78028') }}).addTo(map).bindPopup('<strong>Bankerohan Public Market</strong><br>Pickup Hub');
  var dMarker = L.marker(dest, {{ icon: pinIcon('#d44750') }}).addTo(map).bindPopup('<strong>Customer Delivery</strong><br>' + dest[0].toFixed(5) + ', ' + dest[1].toFixed(5));
  var rMarker = rider ? L.marker(rider, {{ icon: pinIcon('#18785d') }}).addTo(map).bindPopup('<strong>Rider Live Position</strong>') : null;

  var boundsPts = rider ? [pickup, dest, rider] : [pickup, dest];
  var bounds = L.latLngBounds(boundsPts);
  map.fitBounds(bounds, {{ padding: [36, 36] }});

  if(recenterBtn){{
    recenterBtn.addEventListener('click', function(){{
      var pts = rMarker ? [pickup, dest, rMarker.getLatLng()] : [pickup, dest];
      map.fitBounds(L.latLngBounds(pts), {{ padding: [36, 36] }});
    }});
  }}

  var routeLayer = null;
  var osrmUrl = 'https://router.project-osrm.org/route/v1/driving/'
    + pickup[1] + ',' + pickup[0] + ';' + dest[1] + ',' + dest[0]
    + '?overview=full&geometries=geojson';

  fetch(osrmUrl)
    .then(function(r){{ return r.json(); }})
    .then(function(data){{
      if(data && data.routes && data.routes.length > 0){{
        var rt = data.routes[0];
        var coords = rt.geometry.coordinates.map(function(c){{ return [c[1], c[0]]; }});
        routeLayer = L.polyline(coords, {{ color: '#0d7480', weight: 5, opacity: 0.9 }}).addTo(map);
        if(summary){{
          var km = (rt.distance / 1000).toFixed(1);
          var mins = Math.max(1, Math.round(rt.duration / 60));
          summary.textContent = 'Street route: ' + km + ' km · ~' + mins + ' min drive';
        }}
      }} else {{
        throw new Error('no route');
      }}
    }})
    .catch(function(){{
      routeLayer = L.polyline([pickup, dest], {{ color: '#0d7480', weight: 4, dashArray: '8 6' }}).addTo(map);
      if(summary) summary.textContent = 'Direct route shown (street routing unavailable offline)';
    }});

  if(pollUrl){{
    setInterval(function(){{
      fetch(pollUrl, {{ credentials: 'same-origin' }})
        .then(function(r){{ return r.ok ? r.json() : null; }})
        .then(function(snap){{
          if(snap && typeof snap.lat === 'number' && typeof snap.lng === 'number'){{
            var pos = [snap.lat, snap.lng];
            if(rMarker){{ rMarker.setLatLng(pos); }}
            else {{ rMarker = L.marker(pos, {{ icon: pinIcon('#18785d') }}).addTo(map).bindPopup('<strong>Rider Live Position</strong>'); }}
          }}
        }})
        .catch(function(){{}});
    }}, 5000);
  }}
}})();
</script>"##,
        clat = center.0,
        clng = center.1,
        zoom = zoom,
        plat = pickup.0,
        plng = pickup.1,
        dlat = destination.0,
        dlng = destination.1,
        rider_js = rider_js,
        poll_url_js = poll_url_js,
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
    <p class="t-small muted">Tap any section of the OpenStreetMap to move the red delivery pin. <span class="osm-attr">Map tiles by OpenStreetMap</span></p>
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
        assert!(html.contains("leaflet.js"));
        assert!(html.contains("router.project-osrm.org"));
        assert!(html.contains("[7.06100,125.59500]"));
        assert!(html.contains("/rider/orders/ord-123/location"));
        assert!(html.contains("Map tiles by OpenStreetMap"));
    }

    #[test]
    fn address_picker_renders_osm_tiles_and_controls() {
        let html = render_osm_address_picker((7.0731, 125.6128), 14);
        assert!(html.contains("https://tile.openstreetmap.org/14/"));
        assert!(html.contains("osm-addr-map"));
        assert!(html.contains("osm-click-grid"));
        assert!(!html.contains("<script"));
    }
}
