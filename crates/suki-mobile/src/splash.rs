use dioxus::prelude::*;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};

/// Process-lifetime guard ensuring the startup splash plays strictly once per cold app launch.
static SPLASH_PLAYED: AtomicBool = AtomicBool::new(false);

#[cfg(target_arch = "wasm32")]
const SPLASH_SESSION_KEY: &str = "suki.splash.shown.v1";

/// Cosine of 30 degrees for true 2:sqrt(3) isometric projection.
pub(crate) const COS_30: f64 = 0.866_025_403_784_438_6;
/// Sine of 30 degrees for true isometric projection.
pub(crate) const SIN_30: f64 = 0.5;

/// Golden-hour directional sun projection factors along `(u, v)` per 1 unit of elevation `z`.
/// Sun shines from upper-left-back (`-u, -v, +z`), casting dramatic 3D shadows across the
/// sidewalks and dark asphalt road toward `(+u, +v)`.
pub(crate) const SUN_CAST_U: f64 = 0.36;
pub(crate) const SUN_CAST_V: f64 = 0.54;

/// World-space spacing between consecutive lots along the isometric street axis (`+u`).
pub(crate) const STALL_PITCH_U: f64 = 136.0;
/// Number of distinct Davao market stalls before reaching the residential street.
pub(crate) const STALL_COUNT: usize = 4;
/// Lot index of the hero market pickup stall (`PRODUCE`).
pub(crate) const PICKUP_SLOT: i32 = 0;
/// Lot index of the customer's Davao home along `+u` (slot 0 = PRODUCE, 1 = FRUITS, 2 = SEAFOOD, 3 = HOME).
pub(crate) const HOME_SLOT: i32 = 3;
/// World-space approach distance the rider drives before pulling over at the `PRODUCE` market stall.
pub(crate) const ARRIVE_TRAVEL_U: f64 = 116.0;
/// Starting horizontal SVG offset (px) before the scooter rides up to `PRODUCE`.
pub(crate) const ARRIVE_TRAVEL_DX: f64 = ARRIVE_TRAVEL_U * COS_30;
/// Starting vertical SVG offset (px) before the scooter rides up to `PRODUCE`.
pub(crate) const ARRIVE_TRAVEL_DY: f64 = ARRIVE_TRAVEL_U * SIN_30;
/// Total world-space travel distance from the starting market stall (slot 0) to the customer's home (slot 3).
pub(crate) const DELIVERY_TRAVEL_U: f64 = STALL_PITCH_U * (HOME_SLOT as f64);
/// Exact horizontal SVG translation (px) that brings the customer's home right beside the scooter.
pub(crate) const DELIVERY_TRAVEL_DX: f64 = -DELIVERY_TRAVEL_U * COS_30;
/// Exact vertical SVG translation (px) that brings the customer's home right beside the scooter.
pub(crate) const DELIVERY_TRAVEL_DY: f64 = -DELIVERY_TRAVEL_U * SIN_30;

/// Timing schedule (milliseconds) for the pure-Rust ride-in → market pickup → home delivery choreography.
pub(crate) const ZOOM_TO_REVEAL_MS: u32 = 1_150;
pub(crate) const REVEAL_TO_CRUISE_MS: u32 = 3_250;
pub(crate) const CRUISE_TO_DELIVERED_MS: u32 = 5_350;
pub(crate) const MIN_HOLD_MS: u32 = 7_850;
pub(crate) const SLOW_NETWORK_HINT_MS: u32 = 8_150;
pub(crate) const EXIT_FADE_MS: u32 = 420;
pub(crate) const PHASE_TICK_MS: u32 = 50;

/// Viewport anchor (`u = 0, v = 0, z = 0`) centered on the hero scooter above the brand veil.
const WORLD_ORIGIN: Point2D = Point2D { x: 196.0, y: 378.0 };

/// Elevation of raised sidewalks above the dark asphalt road surface (`z = 0`).
const SIDEWALK_Z: f64 = 5.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Point2D {
    pub x: f64,
    pub y: f64,
}

/// Lifecycle phases for the startup splash delivery story.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplashPhase {
    /// Phase 1: High-altitude 3D Davao neighborhood diving into street level.
    AerialZoom,
    /// Phase 2: Rider mounts the scooter outside the market stall and the brand veil rises.
    MountAndReveal,
    /// Phase 3: Headlight beam & route guide ignite as the scooter cruises toward the customer's home.
    Cruising,
    /// Phase 4: Scooter brakes at the house, drops off the Suki bag on the porch, and pops a Delivered pin.
    Delivered,
    /// Phase 5: Smooth fade/scale dissolve into the live Suki shell.
    Exiting,
    /// Splash unmounted; normal app shell is active.
    Done,
}

impl SplashPhase {
    pub fn is_visible(self) -> bool {
        self != Self::Done
    }

    pub fn css_modifier(self) -> &'static str {
        match self {
            Self::AerialZoom => "splash--zoom",
            Self::MountAndReveal => "splash--reveal",
            Self::Cruising => "splash--cruise",
            Self::Delivered => "splash--delivered",
            Self::Exiting => "splash--exit",
            Self::Done => "splash--done",
        }
    }
}

/// Keeps the underlying app shell out of keyboard focus and assistive tech while the splash covers it.
pub(crate) fn shell_should_be_inert(phase: SplashPhase) -> bool {
    phase.is_visible()
}

/// Pure deterministic rule mapping whether the splash already ran in this app session to its initial phase.
pub(crate) fn initial_phase_for_launch(already_shown: bool) -> SplashPhase {
    if already_shown {
        SplashPhase::Done
    } else {
        SplashPhase::AerialZoom
    }
}

/// Atomically claims a one-shot launch flag, returning `true` only for the very first caller.
pub(crate) fn claim_once_flag(flag: &AtomicBool) -> bool {
    !flag.swap(true, Ordering::AcqRel)
}

/// Claims the initial splash phase for this app mount.
///
/// - On native Android/iOS, plays once per OS process launch (replays only after the app is
///   closed/removed from recents and reopened fresh).
/// - On Web (`wasm32`), uses both the in-memory atomic flag and `window.sessionStorage` so page
///   refreshes (`F5`/`Ctrl+R`) skip the splash while closing and reopening the tab/app plays it once.
pub(crate) fn claim_initial_phase() -> SplashPhase {
    let first_in_process = claim_once_flag(&SPLASH_PLAYED);
    if !first_in_process {
        return SplashPhase::Done;
    }

    #[cfg(target_arch = "wasm32")]
    {
        if let Some(storage) = web_sys::window().and_then(|w| w.session_storage().ok().flatten()) {
            let already_shown = matches!(storage.get_item(SPLASH_SESSION_KEY), Ok(Some(_)));
            if !already_shown {
                let _ = storage.set_item(SPLASH_SESSION_KEY, "1");
            }
            return initial_phase_for_launch(already_shown);
        }
    }

    initial_phase_for_launch(false)
}

/// Pure deterministic transition rule for the splash phase state machine.
pub(crate) fn phase_for_elapsed(
    elapsed_ms: u32,
    restoring: bool,
    skipped: bool,
    min_hold_ms: u32,
) -> SplashPhase {
    if !restoring && (skipped || elapsed_ms >= min_hold_ms) {
        return SplashPhase::Exiting;
    }
    if elapsed_ms < ZOOM_TO_REVEAL_MS {
        SplashPhase::AerialZoom
    } else if elapsed_ms < REVEAL_TO_CRUISE_MS {
        SplashPhase::MountAndReveal
    } else if elapsed_ms < CRUISE_TO_DELIVERED_MS {
        SplashPhase::Cruising
    } else {
        SplashPhase::Delivered
    }
}

/// Returns `true` when session restore has exceeded the normal choreography window.
pub(crate) fn show_slow_network_hint(elapsed_ms: u32, restoring: bool) -> bool {
    restoring && elapsed_ms >= SLOW_NETWORK_HINT_MS
}

/// Projects 3D isometric world coordinates into 2D SVG viewport pixels.
///
/// - `+u`: forward along the street (down-right at 30°)
/// - `+v`: across the street toward the viewer (down-left at 30°); `v < 0` is the stall/house side
/// - `+z`: vertical elevation (straight up)
pub(crate) fn iso_project(origin: Point2D, u: f64, v: f64, z: f64) -> Point2D {
    Point2D {
        x: origin.x + (u - v) * COS_30,
        y: origin.y + (u + v) * SIN_30 - z,
    }
}

/// Ray-casts a 3D point `(u, v, z)` along the golden-hour sun vector onto horizontal plane `z = ground_z`.
pub(crate) fn cast_shadow_point(u: f64, v: f64, z: f64, ground_z: f64) -> Point2D {
    let dz = (z - ground_z).max(0.0);
    iso_project(
        WORLD_ORIGIN,
        u + dz * SUN_CAST_U,
        v + dz * SUN_CAST_V,
        ground_z,
    )
}

/// Computes the exact convex 3D directional shadow footprint cast by an axis-aligned box onto `z = ground_z`.
pub(crate) fn cast_box_shadow(
    u0: f64,
    u1: f64,
    v0: f64,
    v1: f64,
    z_top: f64,
    ground_z: f64,
) -> String {
    let dz = (z_top - ground_z).max(0.0);
    let du = dz * SUN_CAST_U;
    let dv = dz * SUN_CAST_V;
    let p = |u, v| iso_project(WORLD_ORIGIN, u, v, ground_z);
    polygon_points(&[
        p(u0, v0),
        p(u0, v1),
        p(u0 + du, v1 + dv),
        p(u1 + du, v1 + dv),
        p(u1 + du, v0 + dv),
        p(u1, v0),
    ])
}

pub(crate) fn polygon_points(points: &[Point2D]) -> String {
    let mut out = String::with_capacity(points.len() * 14);
    for (idx, p) in points.iter().enumerate() {
        if idx > 0 {
            out.push(' ');
        }
        let _ = write!(out, "{:.2},{:.2}", p.x, p.y);
    }
    out
}

/// Builds the three visible 3D isometric faces (top, front `+v`, right `+u`) of an axis-aligned box.
#[derive(Clone, Debug)]
struct IsoBoxFaces {
    top: String,
    front: String,
    side: String,
}

fn iso_box(u0: f64, u1: f64, v0: f64, v1: f64, z0: f64, z1: f64) -> IsoBoxFaces {
    let p = |u, v, z| iso_project(WORLD_ORIGIN, u, v, z);
    let top = polygon_points(&[p(u0, v0, z1), p(u1, v0, z1), p(u1, v1, z1), p(u0, v1, z1)]);
    // Front face sits at `v = v1`, facing the street (`+v`)
    let front = polygon_points(&[p(u0, v1, z1), p(u1, v1, z1), p(u1, v1, z0), p(u0, v1, z0)]);
    // Right/end face sits at `u = u1`, facing `+u` (cool shadow side)
    let side = polygon_points(&[p(u1, v0, z1), p(u1, v1, z1), p(u1, v1, z0), p(u1, v0, z0)]);
    IsoBoxFaces { top, front, side }
}

fn iso_quad_v(u0: f64, u1: f64, v: f64, z0: f64, z1: f64) -> String {
    let p = |u, z| iso_project(WORLD_ORIGIN, u, v, z);
    polygon_points(&[p(u0, z1), p(u1, z1), p(u1, z0), p(u0, z0)])
}

fn iso_quad_z(u0: f64, u1: f64, v0: f64, v1: f64, z: f64) -> String {
    let p = |u, v| iso_project(WORLD_ORIGIN, u, v, z);
    polygon_points(&[p(u0, v0), p(u1, v0), p(u1, v1), p(u0, v1)])
}

#[derive(Clone, Copy)]
struct StallSpec {
    label: &'static str,
    awning_primary: &'static str,
    awning_shadow: &'static str,
    awning_stripe: &'static str,
    sign_bg: &'static str,
    sign_glow: &'static str,
    sign_accent: &'static str,
    crate_color: &'static str,
    produce_accent: &'static str,
    emblem: StallEmblem,
}

#[derive(Clone, Copy)]
enum StallEmblem {
    Produce,
    Fruits,
    Seafood,
    Palengke,
}

const STALLS: [StallSpec; STALL_COUNT] = [
    StallSpec {
        label: "PRODUCE",
        awning_primary: "#1a6a4d",
        awning_shadow: "#0e402e",
        awning_stripe: "#f3eadb",
        sign_bg: "#175e45",
        sign_glow: "#38c48b",
        sign_accent: "#8ee0be",
        crate_color: "#227a56",
        produce_accent: "#6bd47f",
        emblem: StallEmblem::Produce,
    },
    StallSpec {
        label: "FRUITS",
        awning_primary: "#cf5b3f",
        awning_shadow: "#8c3521",
        awning_stripe: "#f9efe4",
        sign_bg: "#c24c32",
        sign_glow: "#ff9b54",
        sign_accent: "#ffd29d",
        crate_color: "#e89c28",
        produce_accent: "#ffd24c",
        emblem: StallEmblem::Fruits,
    },
    StallSpec {
        label: "SEAFOOD",
        awning_primary: "#693146",
        awning_shadow: "#3f1b29",
        awning_stripe: "#f4eaee",
        sign_bg: "#5c273b",
        sign_glow: "#f08ca8",
        sign_accent: "#f5b8ca",
        crate_color: "#3f7d8c",
        produce_accent: "#9be0ec",
        emblem: StallEmblem::Seafood,
    },
    StallSpec {
        label: "PALENGKE",
        awning_primary: "#cc831b",
        awning_shadow: "#8a530a",
        awning_stripe: "#f9f1e2",
        sign_bg: "#b87111",
        sign_glow: "#ffd166",
        sign_accent: "#ffe7a8",
        crate_color: "#a84c3d",
        produce_accent: "#f4a24e",
        emblem: StallEmblem::Palengke,
    },
];

/// Precomputed 3D geometry + shadows + light spills for one Davao market stall.
#[derive(Clone)]
struct StallGeometry {
    key: String,
    is_pickup_stall: bool,
    label: &'static str,
    spec: StallSpec,
    cast_shadow: String,
    contact_ao: String,
    plinth: IsoBoxFaces,
    body: IsoBoxFaces,
    roof_trim: IsoBoxFaces,
    roof_recess: String,
    ac_unit: IsoBoxFaces,
    ac_shadow: String,
    window_recess: String,
    window_glass: String,
    window_shelf: String,
    window_lamp: Point2D,
    window_glint: String,
    window_spill: String,
    door_frame: String,
    door_inner: String,
    door_warm_slit: String,
    door_open_glow: String,
    door_step: IsoBoxFaces,
    pickup_door_anchor: Point2D,
    awning_wall_shadow: String,
    awning_stripes: Vec<(String, String, &'static str, &'static str)>,
    sign_board: IsoBoxFaces,
    sign_glow_halo: String,
    sign_text_transform: String,
    emblem_center: Point2D,
    crate_shadow: String,
    crate_box: IsoBoxFaces,
    crate_mound_a: Point2D,
    crate_mound_b: Point2D,
    planter_shadow: String,
    planter: IsoBoxFaces,
    leaf_center: Point2D,
}

fn build_stall_geometry(slot: i32) -> StallGeometry {
    let spec = STALLS[slot.rem_euclid(STALL_COUNT as i32) as usize];
    let base_u = (slot as f64) * STALL_PITCH_U - 58.0;
    let u0 = base_u;
    let u1 = base_u + 114.0;
    let v_back = -132.0;
    let v_front = -54.0;
    let h = 104.0;
    let p = |u, v, z| iso_project(WORLD_ORIGIN, u, v, z);

    // True ray-cast building shadow falling across sidewalk onto dark asphalt road
    let cast_shadow = cast_box_shadow(u0, u1, v_back, v_front, h + 7.0, 0.25);
    // Crisp dark ambient occlusion contact strip where facade meets sidewalk
    let contact_ao = iso_quad_z(
        u0 - 1.0,
        u1 + 6.0,
        v_front - 0.5,
        v_front + 6.5,
        SIDEWALK_Z + 0.15,
    );

    let plinth = iso_box(
        u0 - 0.6,
        u1 + 0.6,
        v_back,
        v_front + 0.8,
        SIDEWALK_Z,
        SIDEWALK_Z + 10.5,
    );
    let body = iso_box(u0, u1, v_back, v_front, SIDEWALK_Z + 10.0, h);
    let roof_trim = iso_box(u0 - 2.2, u1 + 2.2, v_back - 2.2, v_front + 2.2, h, h + 7.5);
    let roof_recess = iso_quad_z(u0 + 6.0, u1 - 6.0, v_back + 6.0, v_front - 6.0, h + 7.6);
    let ac_unit = iso_box(
        u0 + 18.0,
        u0 + 44.0,
        v_back + 16.0,
        v_back + 38.0,
        h + 7.5,
        h + 21.0,
    );
    let ac_shadow = cast_box_shadow(
        u0 + 18.0,
        u0 + 44.0,
        v_back + 16.0,
        v_back + 38.0,
        h + 21.0,
        h + 7.7,
    );

    // Recessed warm-lit display window with hanging interior lamp & glass glint
    let window_recess = iso_quad_v(u0 + 9.0, u0 + 63.0, v_front + 0.4, 21.0, 64.0);
    let window_glass = iso_quad_v(u0 + 12.5, u0 + 59.5, v_front + 0.6, 24.0, 61.0);
    let window_shelf = iso_quad_v(u0 + 13.5, u0 + 58.5, v_front + 0.7, 25.0, 35.0);
    let window_lamp = p(u0 + 36.0, v_front + 0.8, 54.5);
    let wp = |u, z| iso_project(WORLD_ORIGIN, u, v_front + 0.9, z);
    let window_glint = polygon_points(&[
        wp(u0 + 17.0, 60.0),
        wp(u0 + 29.0, 60.0),
        wp(u0 + 20.0, 26.0),
        wp(u0 + 13.5, 26.0),
    ]);
    // Warm amber interior light spilling across the sidewalk in front of the storefront
    let window_spill = iso_quad_z(
        u0 + 8.0,
        u0 + 102.0,
        v_front + 1.0,
        v_front + 20.0,
        SIDEWALK_Z + 0.25,
    );

    // Recessed storefront doorway + step + golden open glow for the hero pickup stall
    let door_frame = iso_quad_v(u0 + 71.0, u0 + 104.0, v_front + 0.4, SIDEWALK_Z + 1.0, 62.0);
    let door_inner = iso_quad_v(u0 + 74.5, u0 + 100.5, v_front + 0.6, SIDEWALK_Z + 1.0, 58.5);
    let door_warm_slit = iso_quad_v(u0 + 77.0, u0 + 98.0, v_front + 0.8, 30.0, 55.0);
    let door_open_glow = iso_quad_v(u0 + 74.5, u0 + 100.5, v_front + 0.9, SIDEWALK_Z + 1.0, 58.5);
    let door_step = iso_box(
        u0 + 70.0,
        u0 + 105.0,
        v_front,
        v_front + 8.5,
        SIDEWALK_Z,
        SIDEWALK_Z + 3.2,
    );
    let pickup_door_anchor = p(u0 + 87.5, v_front + 7.5, SIDEWALK_Z + 3.2);

    // Deep cast shadow of the projecting awning on the wall below
    let awning_wall_shadow = iso_quad_v(u0 + 3.0, u1 - 1.0, v_front + 0.55, 49.0, 69.0);
    let stripe_count = 8;
    let aw_u0 = u0 + 4.0;
    let aw_u1 = u1 - 2.0;
    let aw_step = (aw_u1 - aw_u0) / (stripe_count as f64);
    let mut awning_stripes = Vec::with_capacity(stripe_count);
    for idx in 0..stripe_count {
        let su0 = aw_u0 + (idx as f64) * aw_step;
        let su1 = su0 + aw_step;
        let slope = polygon_points(&[
            p(su0, v_front + 0.5, 82.0),
            p(su1, v_front + 0.5, 82.0),
            p(su1, v_front + 22.0, 67.5),
            p(su0, v_front + 22.0, 67.5),
        ]);
        let valance = polygon_points(&[
            p(su0, v_front + 22.0, 67.5),
            p(su1, v_front + 22.0, 67.5),
            p(su1, v_front + 22.0, 60.0),
            p(su0, v_front + 22.0, 60.0),
        ]);
        let (top_col, lip_col) = if idx % 2 == 0 {
            (spec.awning_primary, spec.awning_shadow)
        } else {
            (spec.awning_stripe, "#c7bfb4")
        };
        awning_stripes.push((slope, valance, top_col, lip_col));
    }

    // Backlit 3D illuminated signboard mounted above the awning
    let sign_u0 = u0 + 38.0;
    let sign_u1 = u0 + 106.0;
    let sign_z0 = 86.0;
    let sign_z1 = 109.5;
    let sign_board = iso_box(
        sign_u0,
        sign_u1,
        v_front - 5.5,
        v_front + 3.5,
        sign_z0,
        sign_z1,
    );
    let sign_glow_halo = iso_quad_v(
        sign_u0 - 3.0,
        sign_u1 + 3.0,
        v_front + 3.8,
        sign_z0 - 2.5,
        sign_z1 + 2.5,
    );
    let text_anchor = iso_project(
        WORLD_ORIGIN,
        (sign_u0 + sign_u1) * 0.5,
        v_front + 4.0,
        (sign_z0 + sign_z1) * 0.5 - 3.4,
    );
    let sign_text_transform = format!(
        "matrix({COS_30:.5},{SIN_30:.5},0,1,{:.2},{:.2})",
        text_anchor.x, text_anchor.y
    );
    let emblem_center = iso_project(WORLD_ORIGIN, u0 + 18.0, v_front + 3.5, 97.5);

    // 3D wooden produce crate & shaded tropical planter with their own ray-cast shadows
    let crate_u0 = u0 + 13.0;
    let crate_u1 = u0 + 34.0;
    let crate_v0 = v_front + 1.5;
    let crate_v1 = v_front + 14.0;
    let crate_shadow = cast_box_shadow(
        crate_u0,
        crate_u1,
        crate_v0,
        crate_v1,
        SIDEWALK_Z + 13.0,
        SIDEWALK_Z + 0.2,
    );
    let crate_box = iso_box(
        crate_u0,
        crate_u1,
        crate_v0,
        crate_v1,
        SIDEWALK_Z,
        SIDEWALK_Z + 13.0,
    );
    let crate_mound_a = p(crate_u0 + 7.0, crate_v0 + 6.0, SIDEWALK_Z + 14.5);
    let crate_mound_b = p(crate_u0 + 15.0, crate_v0 + 7.5, SIDEWALK_Z + 15.0);

    let pl_u0 = u1 + 5.0;
    let pl_u1 = u1 + 17.5;
    let pl_v0 = v_front + 2.0;
    let pl_v1 = v_front + 14.5;
    let planter_shadow = cast_box_shadow(
        pl_u0,
        pl_u1,
        pl_v0,
        pl_v1,
        SIDEWALK_Z + 18.0,
        SIDEWALK_Z + 0.2,
    );
    let planter = iso_box(pl_u0, pl_u1, pl_v0, pl_v1, SIDEWALK_Z, SIDEWALK_Z + 12.5);
    let leaf_center = p(pl_u0 + 6.2, pl_v0 + 6.2, SIDEWALK_Z + 19.5);

    StallGeometry {
        key: format!("stall-{slot}"),
        is_pickup_stall: slot == PICKUP_SLOT,
        label: spec.label,
        spec,
        cast_shadow,
        contact_ao,
        plinth,
        body,
        roof_trim,
        roof_recess,
        ac_unit,
        ac_shadow,
        window_recess,
        window_glass,
        window_shelf,
        window_lamp,
        window_glint,
        window_spill,
        door_frame,
        door_inner,
        door_warm_slit,
        door_open_glow,
        door_step,
        pickup_door_anchor,
        awning_wall_shadow,
        awning_stripes,
        sign_board,
        sign_glow_halo,
        sign_text_transform,
        emblem_center,
        crate_shadow,
        crate_box,
        crate_mound_a,
        crate_mound_b,
        planter_shadow,
        planter,
        leaf_center,
    }
}

/// 3D streetlamp pole with volumetric light cone, road light pool, and ray-cast pole shadow.
#[derive(Clone)]
struct StreetLampGeometry {
    key: String,
    pole_shadow: String,
    base_plinth: IsoBoxFaces,
    pole_bottom: Point2D,
    pole_top: Point2D,
    arm_tip: Point2D,
    bulb_pos: Point2D,
    light_cone: String,
    road_pool_center: Point2D,
}

fn build_street_lamps(slot_start: i32, slot_end: i32) -> Vec<StreetLampGeometry> {
    let mut lamps = Vec::new();
    for slot in slot_start..=slot_end {
        // Place one graceful golden-hour lamp along the far curb at every lot boundary
        let u = (slot as f64) * STALL_PITCH_U + 60.0;
        let v = -43.5;
        let h = 76.0;
        let arm_v = v + 19.0;
        let p = |uu, vv, zz| iso_project(WORLD_ORIGIN, uu, vv, zz);

        let pole_bottom = p(u, v, SIDEWALK_Z + 5.0);
        let pole_top = p(u, v, SIDEWALK_Z + h);
        let arm_tip = p(u, arm_v, SIDEWALK_Z + h + 2.0);
        let bulb_pos = p(u, arm_v, SIDEWALK_Z + h - 0.5);

        // Exact ray-cast shadow of the tall lamp pole across the road
        let s0 = p(u - 1.2, v, 0.35);
        let s1 = p(u + 1.2, v, 0.35);
        let s2 = cast_shadow_point(u + 1.2, arm_v, SIDEWALK_Z + h, 0.35);
        let s3 = cast_shadow_point(u - 1.2, arm_v, SIDEWALK_Z + h, 0.35);
        let pole_shadow = polygon_points(&[s0, s1, s2, s3]);

        let base_plinth = iso_box(
            u - 2.6,
            u + 2.6,
            v - 2.6,
            v + 2.6,
            SIDEWALK_Z,
            SIDEWALK_Z + 6.0,
        );

        // Volumetric translucent downward light cone reaching the dark asphalt surface
        let road_pool_center = p(u, arm_v + 7.0, 0.5);
        let cone_l = p(u - 30.0, arm_v + 16.0, 0.5);
        let cone_r = p(u + 34.0, arm_v - 4.0, 0.5);
        let light_cone = polygon_points(&[bulb_pos, cone_l, cone_r]);

        lamps.push(StreetLampGeometry {
            key: format!("lamp-{slot}"),
            pole_shadow,
            base_plinth,
            pole_bottom,
            pole_top,
            arm_tip,
            bulb_pos,
            light_cone,
            road_pool_center,
        });
    }
    lamps
}

/// Shaded 3D tropical tree along the residential & market street with cast ground shadow.
#[derive(Clone)]
struct StreetTreeGeometry {
    key: String,
    shadow_center: Point2D,
    trunk_base: Point2D,
    trunk_top: Point2D,
    canopy_center: Point2D,
}

fn build_street_trees(slot_start: i32, slot_end: i32) -> Vec<StreetTreeGeometry> {
    let mut trees = Vec::new();
    for slot in slot_start..=slot_end {
        // Plant lush tropical trees on residential yards and across the near boulevard
        let u = (slot as f64) * STALL_PITCH_U + 4.0;
        let v = if slot >= HOME_SLOT { 82.0 } else { 84.0 };
        let p = |uu, vv, zz| iso_project(WORLD_ORIGIN, uu, vv, zz);
        trees.push(StreetTreeGeometry {
            key: format!("tree-near-{slot}"),
            shadow_center: cast_shadow_point(u, v, SIDEWALK_Z + 32.0, SIDEWALK_Z + 0.3),
            trunk_base: p(u, v, SIDEWALK_Z + 1.0),
            trunk_top: p(u, v, SIDEWALK_Z + 22.0),
            canopy_center: p(u, v, SIDEWALK_Z + 32.0),
        });
    }
    trees
}

/// Realistic 3D golden-hour Davao residential home where the rider completes the delivery.
#[derive(Clone)]
struct CustomerHomeGeometry {
    key: String,
    is_destination: bool,
    yard: String,
    walkway: String,
    paver_joints: Vec<(String, String)>,
    cast_shadow: String,
    contact_ao: String,
    foundation: IsoBoxFaces,
    body: IsoBoxFaces,
    eaves_wall_shadow: String,
    roof_front_slope: String,
    roof_tile_ribs: Vec<(String, Point2D, Point2D)>,
    roof_back_trim: String,
    roof_gable: String,
    roof_ridge: String,
    roof_front_grad: &'static str,
    roof_gable_color: &'static str,
    window_l_frame: String,
    window_l_glass: String,
    window_l_glint: String,
    window_r_frame: String,
    window_r_glass: String,
    window_r_glint: String,
    porch_deck: IsoBoxFaces,
    porch_step: IsoBoxFaces,
    porch_canopy: String,
    porch_canopy_lip: String,
    door_frame: String,
    door_panel: String,
    door_open_glow: String,
    door_spill_glow: String,
    lantern_pos: Point2D,
    fence_left: IsoBoxFaces,
    fence_right: IsoBoxFaces,
    fence_shadow_l: String,
    fence_shadow_r: String,
    gate_pillar_l: IsoBoxFaces,
    gate_pillar_r: IsoBoxFaces,
    gate_lamp_l: Point2D,
    gate_lamp_r: Point2D,
    bush_l: Point2D,
    bush_r: Point2D,
    customer_anchor: Point2D,
    rider_handoff_anchor: Point2D,
    bag_anchor: Point2D,
    delivered_pin_anchor: Point2D,
    home_plaque: IsoBoxFaces,
    home_plaque_text_transform: String,
}

fn build_home_geometry(slot: i32, is_destination: bool) -> CustomerHomeGeometry {
    let base_u = (slot as f64) * STALL_PITCH_U - 58.0;
    let u0 = base_u + 4.0;
    let u1 = base_u + 114.0;
    let v_back = -134.0;
    let v_front = -62.0;
    let h = 78.0;
    let peak_z = h + 38.0;
    let ridge_v = (v_back + v_front) * 0.5;
    let p = |u, v, z| iso_project(WORLD_ORIGIN, u, v, z);

    let yard = iso_quad_z(u0 - 8.0, u1 + 10.0, v_back - 4.0, -41.0, SIDEWALK_Z + 0.15);
    let walkway = iso_quad_z(u0 + 40.0, u0 + 74.0, v_front, -40.5, SIDEWALK_Z + 0.35);

    let mut paver_joints = Vec::new();
    for idx in 0..4 {
        let pv = v_front + 4.0 + (idx as f64) * 4.5;
        paver_joints.push((
            format!("pv-{slot}-{idx}"),
            iso_quad_z(u0 + 42.0, u0 + 72.0, pv, pv + 3.2, SIDEWALK_Z + 0.45),
        ));
    }

    // Ray-cast 3D house shadow stretching across the yard & road
    let cast_shadow = cast_box_shadow(u0 - 4.0, u1 + 4.0, v_back, v_front, h + 18.0, 0.25);
    let contact_ao = iso_quad_z(u0 - 2.0, u1 + 5.0, v_front, v_front + 6.0, SIDEWALK_Z + 0.3);

    let foundation = iso_box(
        u0 - 2.0,
        u1 + 2.0,
        v_back - 2.0,
        v_front + 2.0,
        SIDEWALK_Z,
        SIDEWALK_Z + 7.5,
    );
    let body = iso_box(u0, u1, v_back, v_front, SIDEWALK_Z + 7.0, h);
    // Deep shadow band cast by overhanging roof eaves onto the stucco wall below
    let eaves_wall_shadow = iso_quad_v(u0, u1, v_front + 0.45, h - 12.0, h);

    // Pitched Filipino bungalow terracotta roof with 3D corrugated tile ribs
    let roof_front_slope = polygon_points(&[
        p(u0 - 7.5, ridge_v, peak_z),
        p(u1 + 7.5, ridge_v, peak_z),
        p(u1 + 7.5, v_front + 10.0, h - 3.5),
        p(u0 - 7.5, v_front + 10.0, h - 3.5),
    ]);
    let mut roof_tile_ribs = Vec::new();
    let rib_count = 9;
    for r in 1..rib_count {
        let frac = (r as f64) / (rib_count as f64);
        let ru = (u0 - 6.0) + frac * ((u1 + 6.0) - (u0 - 6.0));
        roof_tile_ribs.push((
            format!("rib-{slot}-{r}"),
            p(ru, ridge_v + 1.0, peak_z - 0.5),
            p(ru, v_front + 9.5, h - 3.0),
        ));
    }
    let roof_back_trim = polygon_points(&[
        p(u0 - 7.5, ridge_v, peak_z),
        p(u1 + 7.5, ridge_v, peak_z),
        p(u1 + 7.5, ridge_v - 4.0, peak_z - 2.0),
        p(u0 - 7.5, ridge_v - 4.0, peak_z - 2.0),
    ]);
    let roof_gable = polygon_points(&[
        p(u1 + 7.5, ridge_v, peak_z),
        p(u1 + 7.5, v_front + 10.0, h - 3.5),
        p(u1 + 7.5, v_back - 7.0, h - 3.5),
    ]);
    let roof_ridge = polygon_points(&[
        p(u0 - 7.5, ridge_v, peak_z + 2.8),
        p(u1 + 7.5, ridge_v, peak_z + 2.8),
        p(u1 + 7.5, ridge_v, peak_z - 1.5),
        p(u0 - 7.5, ridge_v, peak_z - 1.5),
    ]);

    let (roof_front_grad, roof_gable_color) = if is_destination {
        ("url(#suki-roof-terracotta)", "#7a3021")
    } else if slot % 2 == 0 {
        ("url(#suki-roof-forest)", "#154534")
    } else {
        ("url(#suki-roof-plum)", "#432230")
    };

    // Twin warm glowing home windows with glass glints
    let window_l_frame = iso_quad_v(u0 + 10.0, u0 + 34.0, v_front + 0.5, 29.0, 57.0);
    let window_l_glass = iso_quad_v(u0 + 13.0, u0 + 31.0, v_front + 0.7, 32.0, 54.0);
    let window_l_glint = polygon_points(&[
        p(u0 + 14.5, v_front + 0.9, 53.0),
        p(u0 + 21.0, v_front + 0.9, 53.0),
        p(u0 + 16.5, v_front + 0.9, 34.0),
        p(u0 + 13.5, v_front + 0.9, 34.0),
    ]);
    let window_r_frame = iso_quad_v(u0 + 78.0, u0 + 102.0, v_front + 0.5, 29.0, 57.0);
    let window_r_glass = iso_quad_v(u0 + 81.0, u0 + 99.0, v_front + 0.7, 32.0, 54.0);
    let window_r_glint = polygon_points(&[
        p(u0 + 82.5, v_front + 0.9, 53.0),
        p(u0 + 89.0, v_front + 0.9, 53.0),
        p(u0 + 84.5, v_front + 0.9, 34.0),
        p(u0 + 81.5, v_front + 0.9, 34.0),
    ]);

    // Front porch deck, entry step, and overhanging porch canopy
    let porch_deck = iso_box(
        u0 + 37.0,
        u0 + 76.0,
        v_front,
        v_front + 14.0,
        SIDEWALK_Z,
        SIDEWALK_Z + 7.5,
    );
    let porch_step = iso_box(
        u0 + 42.0,
        u0 + 71.0,
        v_front + 14.0,
        v_front + 21.0,
        SIDEWALK_Z,
        SIDEWALK_Z + 4.0,
    );
    let porch_canopy = polygon_points(&[
        p(u0 + 37.0, v_front + 0.5, 66.0),
        p(u0 + 76.0, v_front + 0.5, 66.0),
        p(u0 + 76.0, v_front + 16.5, 58.5),
        p(u0 + 37.0, v_front + 16.5, 58.5),
    ]);
    let porch_canopy_lip = polygon_points(&[
        p(u0 + 37.0, v_front + 16.5, 58.5),
        p(u0 + 76.0, v_front + 16.5, 58.5),
        p(u0 + 76.0, v_front + 16.5, 54.0),
        p(u0 + 37.0, v_front + 16.5, 54.0),
    ]);

    // Central timber front door + warm welcoming light when the delivery arrives
    let door_frame = iso_quad_v(u0 + 44.0, u0 + 69.0, v_front + 0.5, SIDEWALK_Z + 7.5, 59.0);
    let door_panel = iso_quad_v(u0 + 47.0, u0 + 66.0, v_front + 0.7, SIDEWALK_Z + 7.5, 56.0);
    let door_open_glow = iso_quad_v(u0 + 47.0, u0 + 66.0, v_front + 0.9, SIDEWALK_Z + 7.5, 56.0);
    let door_spill_glow = iso_quad_z(
        u0 + 39.0,
        u0 + 75.0,
        v_front + 1.0,
        v_front + 24.0,
        SIDEWALK_Z + 7.8,
    );
    let lantern_pos = p(u0 + 72.5, v_front + 1.5, 49.0);

    // Concrete garden fence & glowing gatepost pillars flanking the open driveway gate
    let fence_left = iso_box(
        u0 - 4.0,
        u0 + 33.0,
        -45.0,
        -41.5,
        SIDEWALK_Z,
        SIDEWALK_Z + 14.5,
    );
    let fence_right = iso_box(
        u0 + 80.0,
        u1 + 6.0,
        -45.0,
        -41.5,
        SIDEWALK_Z,
        SIDEWALK_Z + 14.5,
    );
    let fence_shadow_l = cast_box_shadow(u0 - 4.0, u0 + 33.0, -45.0, -41.5, SIDEWALK_Z + 14.5, 0.3);
    let fence_shadow_r = cast_box_shadow(u0 + 80.0, u1 + 6.0, -45.0, -41.5, SIDEWALK_Z + 14.5, 0.3);
    let gate_pillar_l = iso_box(
        u0 + 33.0,
        u0 + 40.0,
        -46.0,
        -40.5,
        SIDEWALK_Z,
        SIDEWALK_Z + 19.5,
    );
    let gate_pillar_r = iso_box(
        u0 + 73.0,
        u0 + 80.0,
        -46.0,
        -40.5,
        SIDEWALK_Z,
        SIDEWALK_Z + 19.5,
    );
    let gate_lamp_l = p(u0 + 36.5, -43.2, SIDEWALK_Z + 22.0);
    let gate_lamp_r = p(u0 + 76.5, -43.2, SIDEWALK_Z + 22.0);

    let bush_l = p(u0 + 16.0, -49.0, SIDEWALK_Z + 12.5);
    let bush_r = p(u0 + 96.0, -49.0, SIDEWALK_Z + 12.5);

    // Customer stepping out of the glowing open front doorway onto the porch
    let customer_anchor = p(u0 + 57.5, v_front + 6.5, SIDEWALK_Z + 7.5);

    // Dismounted 3D Suki rider stepping up to the open gate / porch steps facing the customer
    let rider_handoff_anchor = p(u0 + 53.5, v_front + 22.0, SIDEWALK_Z + 1.5);

    // Suki fresh market bag passed hand-to-hand right between the rider and customer
    let bag_anchor = Point2D {
        x: (customer_anchor.x + rider_handoff_anchor.x) * 0.5 + 1.0,
        y: (customer_anchor.y + rider_handoff_anchor.y) * 0.5 - 12.5,
    };

    // Floating glossy 3D emerald checkmark pin above the home roof peak
    let delivered_pin_anchor = p((u0 + u1) * 0.5, ridge_v, peak_z + 24.0);

    // Backlit "HOME" house plaque on the porch canopy beam
    let plaque_u0 = u0 + 43.0;
    let plaque_u1 = u0 + 70.0;
    let home_plaque = iso_box(
        plaque_u0,
        plaque_u1,
        v_front + 12.5,
        v_front + 17.0,
        60.0,
        71.0,
    );
    let plaque_center = p((plaque_u0 + plaque_u1) * 0.5, v_front + 17.5, 63.5);
    let home_plaque_text_transform = format!(
        "matrix({COS_30:.5},{SIN_30:.5},0,1,{:.2},{:.2})",
        plaque_center.x, plaque_center.y
    );

    CustomerHomeGeometry {
        key: format!("home-{slot}"),
        is_destination,
        yard,
        walkway,
        paver_joints,
        cast_shadow,
        contact_ao,
        foundation,
        body,
        eaves_wall_shadow,
        roof_front_slope,
        roof_tile_ribs,
        roof_back_trim,
        roof_gable,
        roof_ridge,
        roof_front_grad,
        roof_gable_color,
        window_l_frame,
        window_l_glass,
        window_l_glint,
        window_r_frame,
        window_r_glass,
        window_r_glint,
        porch_deck,
        porch_step,
        porch_canopy,
        porch_canopy_lip,
        door_frame,
        door_panel,
        door_open_glow,
        door_spill_glow,
        lantern_pos,
        fence_left,
        fence_right,
        fence_shadow_l,
        fence_shadow_r,
        gate_pillar_l,
        gate_pillar_r,
        gate_lamp_l,
        gate_lamp_r,
        bush_l,
        bush_r,
        customer_anchor,
        rider_handoff_anchor,
        bag_anchor,
        delivered_pin_anchor,
        home_plaque,
        home_plaque_text_transform,
    }
}

#[derive(Clone)]
struct NeighborhoodBlock {
    key: String,
    shadow: String,
    body: IsoBoxFaces,
    roof_recess: String,
    roof_slope_l: Option<String>,
    roof_slope_r: Option<String>,
    roof_color_l: &'static str,
    roof_color_r: &'static str,
    windows: Vec<(String, bool)>,
}

fn build_neighborhood_blocks(
    slot_start: i32,
    slot_end: i32,
) -> (Vec<NeighborhoodBlock>, Vec<NeighborhoodBlock>) {
    let mut far_blocks = Vec::new();
    let mut near_blocks = Vec::new();

    for slot in slot_start..=slot_end {
        let base_u = (slot as f64) * STALL_PITCH_U - 70.0;
        let variant = slot.rem_euclid(STALL_COUNT as i32);

        // Far backdrop buildings behind the market & residential row
        let far_h = match variant {
            0 => 126.0,
            1 => 96.0,
            2 => 138.0,
            _ => 104.0,
        };
        let far_u0 = base_u + 10.0;
        let far_u1 = base_u + 116.0;
        let far_v0 = -256.0;
        let far_v1 = -162.0;
        let far_body = iso_box(far_u0, far_u1, far_v0, far_v1, SIDEWALK_Z, far_h);
        let far_roof_recess = iso_quad_z(
            far_u0 + 8.0,
            far_u1 - 8.0,
            far_v0 + 8.0,
            far_v1 - 8.0,
            far_h + 0.4,
        );
        let far_shadow = cast_box_shadow(far_u0, far_u1, far_v0, far_v1, far_h, SIDEWALK_Z + 0.15);
        let (roof_l, roof_r, rc_l, rc_r) = if variant == 1 || variant == 3 {
            let ridge_v = (far_v0 + far_v1) * 0.5;
            let peak_z = far_h + 24.0;
            let p = |u, v, z| iso_project(WORLD_ORIGIN, u, v, z);
            let front_slope = polygon_points(&[
                p(far_u0 - 3.0, ridge_v, peak_z),
                p(far_u1 + 3.0, ridge_v, peak_z),
                p(far_u1 + 3.0, far_v1 + 3.0, far_h),
                p(far_u0 - 3.0, far_v1 + 3.0, far_h),
            ]);
            let gable = polygon_points(&[
                p(far_u1 + 3.0, ridge_v, peak_z),
                p(far_u1 + 3.0, far_v1 + 3.0, far_h),
                p(far_u1 + 3.0, far_v0 - 3.0, far_h),
            ]);
            if variant == 1 {
                (
                    Some(front_slope),
                    Some(gable),
                    "url(#suki-roof-forest)",
                    "#123b2c",
                )
            } else {
                (
                    Some(front_slope),
                    Some(gable),
                    "url(#suki-roof-terracotta)",
                    "#702c1e",
                )
            }
        } else {
            (None, None, "", "")
        };
        let mut far_windows = Vec::new();
        for row in 0..3 {
            let wz = 30.0 + (row as f64) * 28.0;
            if wz + 16.0 < far_h {
                for col in 0..3 {
                    let wu = far_u0 + 16.0 + (col as f64) * 28.0;
                    // Alternate softly illuminated golden-hour apartment windows
                    let lit = ((slot + row + col).rem_euclid(3)) != 0;
                    far_windows.push((iso_quad_v(wu, wu + 15.0, far_v1 + 0.5, wz, wz + 16.0), lit));
                }
            }
        }
        far_blocks.push(NeighborhoodBlock {
            key: format!("far-{slot}"),
            shadow: far_shadow,
            body: far_body,
            roof_recess: far_roof_recess,
            roof_slope_l: roof_l,
            roof_slope_r: roof_r,
            roof_color_l: rc_l,
            roof_color_r: rc_r,
            windows: far_windows,
        });

        // Foreground low-rise neighborhood blocks across the dark asphalt avenue (`v > +96`)
        let near_h = match variant {
            0 => 48.0,
            1 => 60.0,
            2 => 44.0,
            _ => 54.0,
        };
        let near_u0 = base_u + 16.0;
        let near_u1 = base_u + 118.0;
        let near_v0 = 98.0;
        let near_v1 = 178.0;
        let near_body = iso_box(near_u0, near_u1, near_v0, near_v1, SIDEWALK_Z, near_h);
        let near_roof_recess = iso_quad_z(
            near_u0 + 8.0,
            near_u1 - 8.0,
            near_v0 + 8.0,
            near_v1 - 8.0,
            near_h + 0.4,
        );
        let near_shadow = cast_box_shadow(
            near_u0,
            near_u1,
            near_v0,
            near_v1,
            near_h,
            SIDEWALK_Z + 0.15,
        );
        let (n_roof_l, n_roof_r, nrc_l, nrc_r) = if variant == 0 {
            let ridge_v = (near_v0 + near_v1) * 0.5;
            let peak_z = near_h + 20.0;
            let p = |u, v, z| iso_project(WORLD_ORIGIN, u, v, z);
            let front_slope = polygon_points(&[
                p(near_u0 - 2.0, ridge_v, peak_z),
                p(near_u1 + 2.0, ridge_v, peak_z),
                p(near_u1 + 2.0, near_v1 + 2.0, near_h),
                p(near_u0 - 2.0, near_v1 + 2.0, near_h),
            ]);
            let gable = polygon_points(&[
                p(near_u1 + 2.0, ridge_v, peak_z),
                p(near_u1 + 2.0, near_v1 + 2.0, near_h),
                p(near_u1 + 2.0, near_v0 - 2.0, near_h),
            ]);
            (
                Some(front_slope),
                Some(gable),
                "url(#suki-roof-forest)",
                "#123b2c",
            )
        } else {
            (None, None, "", "")
        };
        let mut near_windows = Vec::new();
        for col in 0..3 {
            let wu = near_u0 + 14.0 + (col as f64) * 28.0;
            let lit = ((slot + col).rem_euclid(2)) == 0;
            near_windows.push((iso_quad_v(wu, wu + 15.0, near_v1 + 0.5, 16.0, 32.0), lit));
        }
        near_blocks.push(NeighborhoodBlock {
            key: format!("near-{slot}"),
            shadow: near_shadow,
            body: near_body,
            roof_recess: near_roof_recess,
            roof_slope_l: n_roof_l,
            roof_slope_r: n_roof_r,
            roof_color_l: nrc_l,
            roof_color_r: nrc_r,
            windows: near_windows,
        });

        // Outer foreground row (`v = 210..296`) so AerialZoom stays rich edge-to-edge
        let outer_h = match variant {
            0 => 58.0,
            1 => 44.0,
            2 => 66.0,
            _ => 50.0,
        };
        let outer_u0 = base_u + 8.0;
        let outer_u1 = base_u + 114.0;
        let outer_v0 = 210.0;
        let outer_v1 = 296.0;
        let outer_body = iso_box(outer_u0, outer_u1, outer_v0, outer_v1, SIDEWALK_Z, outer_h);
        let outer_roof_recess = iso_quad_z(
            outer_u0 + 8.0,
            outer_u1 - 8.0,
            outer_v0 + 8.0,
            outer_v1 - 8.0,
            outer_h + 0.4,
        );
        let outer_shadow = cast_box_shadow(
            outer_u0,
            outer_u1,
            outer_v0,
            outer_v1,
            outer_h,
            SIDEWALK_Z + 0.15,
        );
        let (o_roof_l, o_roof_r, orc_l, orc_r) = if variant == 2 {
            let ridge_v = (outer_v0 + outer_v1) * 0.5;
            let peak_z = outer_h + 18.0;
            let p = |u, v, z| iso_project(WORLD_ORIGIN, u, v, z);
            let front_slope = polygon_points(&[
                p(outer_u0 - 2.0, ridge_v, peak_z),
                p(outer_u1 + 2.0, ridge_v, peak_z),
                p(outer_u1 + 2.0, outer_v1 + 2.0, outer_h),
                p(outer_u0 - 2.0, outer_v1 + 2.0, outer_h),
            ]);
            let gable = polygon_points(&[
                p(outer_u1 + 2.0, ridge_v, peak_z),
                p(outer_u1 + 2.0, outer_v1 + 2.0, outer_h),
                p(outer_u1 + 2.0, outer_v0 - 2.0, outer_h),
            ]);
            (
                Some(front_slope),
                Some(gable),
                "url(#suki-roof-terracotta)",
                "#702c1e",
            )
        } else {
            (None, None, "", "")
        };
        near_blocks.push(NeighborhoodBlock {
            key: format!("outer-{slot}"),
            shadow: outer_shadow,
            body: outer_body,
            roof_recess: outer_roof_recess,
            roof_slope_l: o_roof_l,
            roof_slope_r: o_roof_r,
            roof_color_l: orc_l,
            roof_color_r: orc_r,
            windows: Vec::new(),
        });
    }

    (far_blocks, near_blocks)
}

#[derive(Clone)]
struct RealisticRoadDetails {
    tire_tracks: Vec<String>,
    center_yellow_1: String,
    center_yellow_2: String,
    lane_dashes: Vec<(String, String)>,
    crosswalk_bars: Vec<(String, String)>,
    curb_blocks_far: Vec<(String, String, &'static str)>,
    sidewalk_joints_far: Vec<(String, Point2D, Point2D)>,
    sidewalk_joints_near: Vec<(String, Point2D, Point2D)>,
    storm_drains: Vec<(String, String)>,
    manholes: Vec<(String, Point2D)>,
    painted_arrows: Vec<(String, String)>,
}

fn build_road_details(
    slot_start: i32,
    slot_end: i32,
    u_min: f64,
    u_max: f64,
) -> RealisticRoadDetails {
    let p = |u, v, z| iso_project(WORLD_ORIGIN, u, v, z);

    // Subtle darkened rubber tire-wear paths running continuously along both traffic lanes
    let tire_tracks = vec![
        iso_quad_z(u_min, u_max, -21.0, -13.0, 0.12),
        iso_quad_z(u_min, u_max, -4.0, 4.0, 0.12),
        iso_quad_z(u_min, u_max, 34.0, 42.0, 0.12),
        iso_quad_z(u_min, u_max, 52.0, 60.0, 0.12),
    ];

    // Continuous double-yellow Philippine highway/avenue centerline between opposing lanes
    let center_yellow_1 = iso_quad_z(u_min, u_max, 15.6, 17.5, 0.25);
    let center_yellow_2 = iso_quad_z(u_min, u_max, 19.3, 21.2, 0.25);

    let mut lane_dashes = Vec::new();
    let mut crosswalk_bars = Vec::new();
    let mut curb_blocks_far = Vec::new();
    let mut sidewalk_joints_far = Vec::new();
    let mut sidewalk_joints_near = Vec::new();
    let mut storm_drains = Vec::new();
    let mut manholes = Vec::new();
    let mut painted_arrows = Vec::new();

    for slot in slot_start..=slot_end {
        let base_u = (slot as f64) * STALL_PITCH_U - 58.0;

        // Subtle worn white lane edge guide ticks in the scooter lane & oncoming lane
        for step in 0..3 {
            let du = base_u + (step as f64) * 45.0;
            lane_dashes.push((
                format!("dash-f-{slot}-{step}"),
                iso_quad_z(du, du + 20.0, -34.0, -32.6, 0.25),
            ));
            lane_dashes.push((
                format!("dash-n-{slot}-{step}"),
                iso_quad_z(du, du + 20.0, 66.5, 67.9, 0.25),
            ));
        }

        // Sidewalk concrete slab expansion joints + subtle curbstone blocks
        for seg in 0..5 {
            let ju = base_u + (seg as f64) * 27.2;
            sidewalk_joints_far.push((
                format!("sj-f-{slot}-{seg}"),
                p(ju, -54.0, SIDEWALK_Z + 0.1),
                p(ju, -40.0, SIDEWALK_Z + 0.1),
            ));
            sidewalk_joints_near.push((
                format!("sj-n-{slot}-{seg}"),
                p(ju, 74.0, SIDEWALK_Z + 0.1),
                p(ju, 98.0, SIDEWALK_Z + 0.1),
            ));
            // Alternating painted yellow/charcoal curb accent near crosswalk & market bays
            let is_accent = (slot == HOME_SLOT - 1 || slot == 0) && seg % 2 == 0;
            let curb_col = if is_accent { "#d8a432" } else { "#5e626e" };
            curb_blocks_far.push((
                format!("curb-{slot}-{seg}"),
                iso_quad_v(ju, ju + 26.5, -40.0, 0.0, SIDEWALK_Z),
                curb_col,
            ));
        }

        // Cast-iron storm drain grate recessed into the far curb gutter
        let drain_u = base_u + 116.0;
        storm_drains.push((
            format!("drain-{slot}"),
            iso_quad_z(drain_u, drain_u + 14.0, -39.2, -33.2, 0.22),
        ));

        // Round cast-iron manhole cover in alternating lots
        if slot.rem_euclid(2) == 0 {
            manholes.push((format!("mh-{slot}"), p(base_u + 42.0, 32.0, 0.25)));
        }

        // Painted forward road arrow on the dark asphalt in the delivery lane
        if slot == 0 || slot == 2 {
            let au = base_u + 68.0;
            let av = -8.0;
            let arrow = polygon_points(&[
                p(au, av - 2.6, 0.28),
                p(au + 22.0, av - 2.6, 0.28),
                p(au + 22.0, av - 7.5, 0.28),
                p(au + 36.0, av, 0.28),
                p(au + 22.0, av + 7.5, 0.28),
                p(au + 22.0, av + 2.6, 0.28),
                p(au, av + 2.6, 0.28),
            ]);
            painted_arrows.push((format!("road-arr-{slot}"), arrow));
        }

        // Crisp painted zebra crosswalk dividing the market district from the residential block
        if slot == HOME_SLOT - 1 {
            let cw_u = base_u + 108.0;
            for bar in 0..7 {
                let bv = -33.0 + (bar as f64) * 15.0;
                crosswalk_bars.push((
                    format!("cw-{slot}-{bar}"),
                    iso_quad_z(cw_u, cw_u + 24.0, bv, bv + 7.5, 0.32),
                ));
            }
        }
    }

    RealisticRoadDetails {
        tire_tracks,
        center_yellow_1,
        center_yellow_2,
        lane_dashes,
        crosswalk_bars,
        curb_blocks_far,
        sidewalk_joints_far,
        sidewalk_joints_near,
        storm_drains,
        manholes,
        painted_arrows,
    }
}

/// Pure-Rust 3D isometric geometry + lighting bundle built once per splash mount.
#[derive(Clone)]
struct SplashSceneGeometry {
    road_surface: String,
    road_gutter_far: String,
    road_gutter_near: String,
    far_sidewalk: IsoBoxFaces,
    near_sidewalk: IsoBoxFaces,
    road_details: RealisticRoadDetails,
    far_blocks: Vec<NeighborhoodBlock>,
    stalls: Vec<StallGeometry>,
    homes: Vec<CustomerHomeGeometry>,
    street_lamps: Vec<StreetLampGeometry>,
    street_trees: Vec<StreetTreeGeometry>,
    near_blocks: Vec<NeighborhoodBlock>,
    headlight_outer: String,
    headlight_inner: String,
    route_arrow_glow: String,
    route_arrow_main: String,
    route_arrow_core: String,
    route_trail_1: String,
    route_trail_2: String,
    delivery_box: IsoBoxFaces,
    delivery_box_lid: IsoBoxFaces,
    delivery_reflector: String,
    delivery_badge_center: Point2D,
}

impl SplashSceneGeometry {
    fn build() -> Self {
        // Slots -4..=2 are Davao market stalls; slots 3..=7 are residential homes (slot 3 = destination).
        let slot_start = -4;
        let slot_end = 7;

        let u_min = (slot_start as f64) * STALL_PITCH_U - 320.0;
        let u_max = (slot_end as f64) * STALL_PITCH_U + 440.0;

        let road_surface = iso_quad_z(u_min, u_max, -40.0, 74.0, 0.0);
        let road_gutter_far = iso_quad_z(u_min, u_max, -40.0, -34.0, 0.14);
        let road_gutter_near = iso_quad_z(u_min, u_max, 68.0, 74.0, 0.14);
        let far_sidewalk = iso_box(u_min, u_max, -320.0, -40.0, 0.0, SIDEWALK_Z);
        let near_sidewalk = iso_box(u_min, u_max, 74.0, 640.0, 0.0, SIDEWALK_Z);

        let road_details = build_road_details(slot_start, slot_end, u_min, u_max);
        let (far_blocks, near_blocks) = build_neighborhood_blocks(slot_start, slot_end);

        let stalls = (slot_start..HOME_SLOT).map(build_stall_geometry).collect();
        let homes = (HOME_SLOT..=slot_end)
            .map(|slot| build_home_geometry(slot, slot == HOME_SLOT))
            .collect();
        let street_lamps = build_street_lamps(slot_start, slot_end);
        let street_trees = build_street_trees(slot_start, slot_end);

        let p = |u, v, z| iso_project(WORLD_ORIGIN, u, v, z);

        // Volumetric LED headlight beam projected forward along the dark asphalt road (`+u`)
        let headlight_outer = polygon_points(&[
            p(28.0, -2.5, 22.0),
            p(168.0, -30.0, 1.0),
            p(182.0, 4.0, 1.0),
            p(144.0, 32.0, 1.0),
            p(28.0, 3.5, 22.0),
        ]);
        let headlight_inner = polygon_points(&[
            p(29.0, -1.2, 22.0),
            p(132.0, -14.0, 1.4),
            p(144.0, 2.0, 1.4),
            p(122.0, 16.0, 1.4),
            p(29.0, 1.8, 22.0),
        ]);

        // Glowing holographic GPS navigation chevron on the dark asphalt ahead of the scooter
        let route_arrow_glow = polygon_points(&[
            p(54.0, -19.0, 1.2),
            p(104.0, 0.0, 1.2),
            p(54.0, 19.0, 1.2),
            p(64.0, 0.0, 1.2),
        ]);
        let route_arrow_main = polygon_points(&[
            p(58.0, -14.5, 2.2),
            p(98.0, 0.0, 2.2),
            p(58.0, 14.5, 2.2),
            p(67.0, 0.0, 2.2),
        ]);
        let route_arrow_core = polygon_points(&[
            p(66.0, -7.2, 2.8),
            p(89.0, 0.0, 2.8),
            p(66.0, 7.2, 2.8),
            p(72.0, 0.0, 2.8),
        ]);
        let route_trail_1 = iso_quad_z(37.0, 52.0, -4.5, 4.5, 1.6);
        let route_trail_2 = iso_quad_z(22.0, 33.0, -3.8, 3.8, 1.6);

        // Rear insulated Suki 3D delivery box mounted on scooter tail
        let delivery_box = iso_box(-34.0, -13.0, -10.5, 10.5, 22.0, 44.5);
        let delivery_box_lid = iso_box(-35.0, -12.0, -11.5, 11.5, 43.5, 48.0);
        let delivery_reflector = iso_quad_v(-33.5, -13.5, 10.8, 24.5, 27.5);
        let delivery_badge_center = iso_project(WORLD_ORIGIN, -23.5, 11.0, 34.5);

        Self {
            road_surface,
            road_gutter_far,
            road_gutter_near,
            far_sidewalk,
            near_sidewalk,
            road_details,
            far_blocks,
            stalls,
            homes,
            street_lamps,
            street_trees,
            near_blocks,
            headlight_outer,
            headlight_inner,
            route_arrow_glow,
            route_arrow_main,
            route_arrow_core,
            route_trail_1,
            route_trail_2,
            delivery_box,
            delivery_box_lid,
            delivery_reflector,
            delivery_badge_center,
        }
    }
}

/// Pure-Rust 3D startup splash screen: Bankerohan market pickup → cruise → doorstep home delivery.
#[component]
pub fn SplashScreen(
    phase: SplashPhase,
    restoring: bool,
    slow_network: bool,
    onskip: EventHandler<()>,
) -> Element {
    let scene = use_hook(SplashSceneGeometry::build);
    let can_skip = !restoring && phase != SplashPhase::Exiting;
    let phase_cls = phase.css_modifier();
    let status_text = if slow_network {
        "Delivered · Restoring your Suki session…"
    } else {
        match phase {
            SplashPhase::AerialZoom => {
                if can_skip {
                    "Heading to Davao market · Tap to skip"
                } else {
                    "Heading to Davao market…"
                }
            }
            SplashPhase::MountAndReveal => {
                if can_skip {
                    "Picking up your fresh finds · Tap to skip"
                } else {
                    "Picking up your fresh finds…"
                }
            }
            SplashPhase::Cruising => {
                if can_skip {
                    "On the way to your home · Tap to skip"
                } else {
                    "On the way to your home…"
                }
            }
            SplashPhase::Delivered | SplashPhase::Exiting | SplashPhase::Done => {
                "Delivered to your doorstep!"
            }
        }
    };

    // Exact approach & delivery travel vectors exported as CSS custom properties from pure-Rust trig constants.
    let stage_style = format!(
        "--splash-arrive-dx:{ARRIVE_TRAVEL_DX:.3}px;--splash-arrive-dy:{ARRIVE_TRAVEL_DY:.3}px;--splash-travel-dx:{DELIVERY_TRAVEL_DX:.3}px;--splash-travel-dy:{DELIVERY_TRAVEL_DY:.3}px;"
    );

    rsx! {
        div {
            class: "splash-overlay {phase_cls}",
            role: "status",
            aria_live: "polite",
            aria_label: "Opening Suki Davao",
            tabindex: can_skip.then_some("0"),
            style: "{stage_style}",
            onclick: move |_| {
                if can_skip {
                    onskip.call(());
                }
            },
            onkeydown: move |evt| {
                if can_skip
                    && (evt.key() == Key::Enter || evt.key() == Key::Character(" ".to_string()))
                {
                    onskip.call(());
                }
            },
            svg {
                class: "splash-svg",
                view_box: "0 0 390 844",
                preserve_aspect_ratio: "xMidYMid slice",
                "aria-hidden": "true",
                defs {
                    // Lightweight soft blur for cast shadows & volumetric lighting
                    filter { id: "suki-soft-shadow", x: "-20%", y: "-20%", width: "140%", height: "140%",
                        feGaussianBlur { std_deviation: "2.4" }
                    }
                    filter { id: "suki-glow-blur", x: "-40%", y: "-40%", width: "180%", height: "180%",
                        feGaussianBlur { std_deviation: "4.5" }
                    }

                    // Procedural realistic asphalt aggregate grain pattern (GPU-friendly, zero JS)
                    pattern {
                        id: "suki-asphalt-grain",
                        width: "24",
                        height: "24",
                        pattern_units: "userSpaceOnUse",
                        rect { width: "24", height: "24", fill: "transparent" }
                        circle { cx: "3", cy: "5", r: "0.75", fill: "#4a5160", opacity: "0.35" }
                        circle { cx: "11", cy: "2", r: "0.6", fill: "#13161d", opacity: "0.45" }
                        circle { cx: "19", cy: "7", r: "0.8", fill: "#5a6273", opacity: "0.28" }
                        circle { cx: "7", cy: "13", r: "0.65", fill: "#101218", opacity: "0.4" }
                        circle { cx: "16", cy: "15", r: "0.7", fill: "#4d5566", opacity: "0.32" }
                        circle { cx: "22", cy: "19", r: "0.6", fill: "#0f1117", opacity: "0.42" }
                        circle { cx: "4", cy: "21", r: "0.75", fill: "#5e6575", opacity: "0.26" }
                        circle { cx: "13", cy: "22", r: "0.55", fill: "#3e4554", opacity: "0.34" }
                    }

                    // Realistic textured dark asphalt road gradient (golden-hour sheen across crown)
                    linearGradient { id: "suki-asphalt-grad", x1: "0%", y1: "0%", x2: "100%", y2: "100%",
                        stop { offset: "0%", stop_color: "#323845" }
                        stop { offset: "45%", stop_color: "#272c36" }
                        stop { offset: "100%", stop_color: "#1e222b" }
                    }
                    // Sunlit warm concrete sidewalk gradient
                    linearGradient { id: "suki-sidewalk-top", x1: "0%", y1: "0%", x2: "100%", y2: "100%",
                        stop { offset: "0%", stop_color: "#c7beb2" }
                        stop { offset: "55%", stop_color: "#b7aea2" }
                        stop { offset: "100%", stop_color: "#a2988d" }
                    }
                    // 3D vertical wall shading: sunlit top -> warm midtone -> ground AO shadow at base
                    linearGradient { id: "suki-wall-front", x1: "0%", y1: "0%", x2: "0%", y2: "100%",
                        stop { offset: "0%", stop_color: "#fff4e4" }
                        stop { offset: "58%", stop_color: "#efe1ce" }
                        stop { offset: "100%", stop_color: "#c9b8a5" }
                    }
                    // Cool twilight-slate shadow wall (+u side facing away from golden-hour sun)
                    linearGradient { id: "suki-wall-side", x1: "0%", y1: "0%", x2: "0%", y2: "100%",
                        stop { offset: "0%", stop_color: "#9893a2" }
                        stop { offset: "65%", stop_color: "#777485" }
                        stop { offset: "100%", stop_color: "#575567" }
                    }
                    // Neighboring city block 3D gradients
                    linearGradient { id: "suki-block-front", x1: "0%", y1: "0%", x2: "0%", y2: "100%",
                        stop { offset: "0%", stop_color: "#e6d8c8" }
                        stop { offset: "100%", stop_color: "#b5a699" }
                    }
                    linearGradient { id: "suki-block-side", x1: "0%", y1: "0%", x2: "0%", y2: "100%",
                        stop { offset: "0%", stop_color: "#807f91" }
                        stop { offset: "100%", stop_color: "#565669" }
                    }
                    linearGradient { id: "suki-block-top", x1: "0%", y1: "0%", x2: "100%", y2: "100%",
                        stop { offset: "0%", stop_color: "#f5eadb" }
                        stop { offset: "100%", stop_color: "#d6c8b9" }
                    }

                    // Rich 3D pitched roof material gradients (terracotta, forest emerald, dusk plum)
                    linearGradient { id: "suki-roof-terracotta", x1: "0%", y1: "0%", x2: "0%", y2: "100%",
                        stop { offset: "0%", stop_color: "#e87854" }
                        stop { offset: "55%", stop_color: "#c65438" }
                        stop { offset: "100%", stop_color: "#963924" }
                    }
                    linearGradient { id: "suki-roof-forest", x1: "0%", y1: "0%", x2: "0%", y2: "100%",
                        stop { offset: "0%", stop_color: "#31916d" }
                        stop { offset: "60%", stop_color: "#1e6b4f" }
                        stop { offset: "100%", stop_color: "#134a36" }
                    }
                    linearGradient { id: "suki-roof-plum", x1: "0%", y1: "0%", x2: "0%", y2: "100%",
                        stop { offset: "0%", stop_color: "#8c5368" }
                        stop { offset: "60%", stop_color: "#69394b" }
                        stop { offset: "100%", stop_color: "#4a2433" }
                    }

                    // Warm glowing interior window gradient
                    linearGradient { id: "suki-window-warm", x1: "0%", y1: "0%", x2: "0%", y2: "100%",
                        stop { offset: "0%", stop_color: "#fff5cf" }
                        stop { offset: "45%", stop_color: "#ffc96b" }
                        stop { offset: "100%", stop_color: "#d98236" }
                    }
                    // Warm sidewalk light spill from illuminated storefronts
                    linearGradient { id: "suki-store-spill", x1: "0%", y1: "0%", x2: "0%", y2: "100%",
                        stop { offset: "0%", stop_color: "#ffcf70", stop_opacity: "0.42" }
                        stop { offset: "100%", stop_color: "#ffcf70", stop_opacity: "0" }
                    }

                    // Volumetric golden streetlamp cone & asphalt reflection pool
                    linearGradient { id: "suki-lamp-cone", x1: "50%", y1: "0%", x2: "50%", y2: "100%",
                        stop { offset: "0%", stop_color: "#ffe8a3", stop_opacity: "0.34" }
                        stop { offset: "42%", stop_color: "#ffd166", stop_opacity: "0.11" }
                        stop { offset: "100%", stop_color: "#ffd166", stop_opacity: "0" }
                    }
                    radialGradient { id: "suki-lamp-pool", cx: "50%", cy: "50%", r: "50%",
                        stop { offset: "0%", stop_color: "#ffe699", stop_opacity: "0.52" }
                        stop { offset: "38%", stop_color: "#ffbe47", stop_opacity: "0.22" }
                        stop { offset: "100%", stop_color: "#ffbc42", stop_opacity: "0" }
                    }

                    // Volumetric scooter LED headlight beam on dark asphalt
                    linearGradient { id: "suki-headlight-outer", x1: "0%", y1: "25%", x2: "100%", y2: "75%",
                        stop { offset: "0%", stop_color: "#fff9db", stop_opacity: "0.62" }
                        stop { offset: "45%", stop_color: "#ffe594", stop_opacity: "0.26" }
                        stop { offset: "100%", stop_color: "#ffd166", stop_opacity: "0" }
                    }
                    linearGradient { id: "suki-headlight-inner", x1: "0%", y1: "25%", x2: "100%", y2: "75%",
                        stop { offset: "0%", stop_color: "#ffffff", stop_opacity: "0.78" }
                        stop { offset: "55%", stop_color: "#fff3c4", stop_opacity: "0.24" }
                        stop { offset: "100%", stop_color: "#ffe594", stop_opacity: "0" }
                    }
                    // Ruby LED taillight / brake reflection on asphalt
                    radialGradient { id: "suki-taillight-glow", cx: "50%", cy: "50%", r: "50%",
                        stop { offset: "0%", stop_color: "#ff3b3b", stop_opacity: "0.9" }
                        stop { offset: "45%", stop_color: "#e62424", stop_opacity: "0.35" }
                        stop { offset: "100%", stop_color: "#c41212", stop_opacity: "0" }
                    }
                    // Warm golden porch doorway & lantern glow
                    radialGradient { id: "suki-porch-glow", cx: "50%", cy: "50%", r: "50%",
                        stop { offset: "0%", stop_color: "#fff0b3", stop_opacity: "0.95" }
                        stop { offset: "45%", stop_color: "#ffca5c", stop_opacity: "0.45" }
                        stop { offset: "100%", stop_color: "#ffae34", stop_opacity: "0" }
                    }

                    // 3D glossy metallic scooter bodywork & anatomically shaded rider gradients
                    linearGradient { id: "suki-scooter-gold", x1: "0%", y1: "0%", x2: "100%", y2: "100%",
                        stop { offset: "0%", stop_color: "#ffe57a" }
                        stop { offset: "38%", stop_color: "#f5b828" }
                        stop { offset: "78%", stop_color: "#cc7f0e" }
                        stop { offset: "100%", stop_color: "#8f5106" }
                    }
                    linearGradient { id: "suki-scooter-fairing", x1: "0%", y1: "0%", x2: "100%", y2: "100%",
                        stop { offset: "0%", stop_color: "#ffeb99" }
                        stop { offset: "42%", stop_color: "#f2ae24" }
                        stop { offset: "100%", stop_color: "#a86108" }
                    }
                    radialGradient { id: "suki-helmet-3d", cx: "32%", cy: "24%", r: "70%",
                        stop { offset: "0%", stop_color: "#fff7c2" }
                        stop { offset: "34%", stop_color: "#f7be32" }
                        stop { offset: "72%", stop_color: "#c97b0c" }
                        stop { offset: "100%", stop_color: "#733e06" }
                    }
                    linearGradient { id: "suki-visor-3d", x1: "0%", y1: "0%", x2: "100%", y2: "100%",
                        stop { offset: "0%", stop_color: "#4d6785" }
                        stop { offset: "35%", stop_color: "#1b2636" }
                        stop { offset: "75%", stop_color: "#0e141f" }
                        stop { offset: "100%", stop_color: "#2b394d" }
                    }
                    linearGradient { id: "suki-skin-3d", x1: "0%", y1: "0%", x2: "100%", y2: "100%",
                        stop { offset: "0%", stop_color: "#f0bfa0" }
                        stop { offset: "55%", stop_color: "#d49874" }
                        stop { offset: "100%", stop_color: "#965f42" }
                    }
                    linearGradient { id: "suki-jacket-3d", x1: "15%", y1: "0%", x2: "85%", y2: "100%",
                        stop { offset: "0%", stop_color: "#45bf8a" }
                        stop { offset: "42%", stop_color: "#1e7a57" }
                        stop { offset: "80%", stop_color: "#114d37" }
                        stop { offset: "100%", stop_color: "#092b1e" }
                    }
                    linearGradient { id: "suki-sleeve-3d", x1: "0%", y1: "0%", x2: "100%", y2: "100%",
                        stop { offset: "0%", stop_color: "#4ac791" }
                        stop { offset: "48%", stop_color: "#1e7855" }
                        stop { offset: "100%", stop_color: "#0e3d2b" }
                    }
                    linearGradient { id: "suki-pants-3d", x1: "0%", y1: "0%", x2: "100%", y2: "100%",
                        stop { offset: "0%", stop_color: "#46586b" }
                        stop { offset: "48%", stop_color: "#283545" }
                        stop { offset: "100%", stop_color: "#141c26" }
                    }
                    linearGradient { id: "suki-shoe-3d", x1: "0%", y1: "0%", x2: "100%", y2: "100%",
                        stop { offset: "0%", stop_color: "#52464f" }
                        stop { offset: "55%", stop_color: "#2b2329" }
                        stop { offset: "100%", stop_color: "#161115" }
                    }
                    linearGradient { id: "suki-customer-shirt", x1: "0%", y1: "0%", x2: "100%", y2: "100%",
                        stop { offset: "0%", stop_color: "#a84f6e" }
                        stop { offset: "52%", stop_color: "#732f48" }
                        stop { offset: "100%", stop_color: "#45192a" }
                    }
                    linearGradient { id: "suki-customer-pants", x1: "0%", y1: "0%", x2: "100%", y2: "100%",
                        stop { offset: "0%", stop_color: "#6982a3" }
                        stop { offset: "55%", stop_color: "#435978" }
                        stop { offset: "100%", stop_color: "#26364d" }
                    }
                    radialGradient { id: "suki-tire-3d", cx: "38%", cy: "35%", r: "65%",
                        stop { offset: "0%", stop_color: "#434854" }
                        stop { offset: "60%", stop_color: "#22252d" }
                        stop { offset: "100%", stop_color: "#111318" }
                    }
                    radialGradient { id: "suki-canopy-3d", cx: "35%", cy: "28%", r: "70%",
                        stop { offset: "0%", stop_color: "#5cb377" }
                        stop { offset: "52%", stop_color: "#24734d" }
                        stop { offset: "100%", stop_color: "#113d2a" }
                    }
                    linearGradient { id: "suki-bag-3d", x1: "0%", y1: "0%", x2: "100%", y2: "100%",
                        stop { offset: "0%", stop_color: "#ffb454" }
                        stop { offset: "55%", stop_color: "#e07d22" }
                        stop { offset: "100%", stop_color: "#9e4d0e" }
                    }
                    radialGradient { id: "suki-pin-3d", cx: "35%", cy: "28%", r: "70%",
                        stop { offset: "0%", stop_color: "#42c78d" }
                        stop { offset: "55%", stop_color: "#1d7a56" }
                        stop { offset: "100%", stop_color: "#0f4732" }
                    }
                    // Warm golden-hour atmospheric sunlight glow from upper-left
                    radialGradient { id: "suki-sun-atmosphere", cx: "12%", cy: "8%", r: "70%",
                        stop { offset: "0%", stop_color: "#ffcf7d", stop_opacity: "0.28" }
                        stop { offset: "48%", stop_color: "#ffb35c", stop_opacity: "0.08" }
                        stop { offset: "100%", stop_color: "#1c1520", stop_opacity: "0" }
                    }
                }

                // Deep dusk-warm atmospheric backdrop (generously oversized for any aspect ratio)
                rect { x: "-600", y: "-600", width: "1600", height: "2200", fill: "#2b2a35" }

                // Camera group: dives smoothly from aerial 3D city view into street-level hero framing
                g { class: "splash-camera",

                    // Realistic dark textured asphalt avenue + raised concrete sidewalks
                    polygon { points: "{scene.road_surface}", fill: "url(#suki-asphalt-grad)" }
                    polygon { points: "{scene.road_surface}", fill: "url(#suki-asphalt-grain)" }
                    // Dark wet/ambient-occlusion gutter channels along both curbs
                    polygon { points: "{scene.road_gutter_far}", fill: "#12151c", opacity: "0.52" }
                    polygon { points: "{scene.road_gutter_near}", fill: "#12151c", opacity: "0.38" }

                    // Subtle tire wear tracks along both lanes
                    for (t_idx, pts) in scene.road_details.tire_tracks.iter().enumerate() {
                        polygon { key: "tire-{t_idx}", points: "{pts}", fill: "#151820", opacity: "0.32" }
                    }

                    // Double-yellow Philippine centerline
                    polygon { points: "{scene.road_details.center_yellow_1}", fill: "#e8b339", opacity: "0.86" }
                    polygon { points: "{scene.road_details.center_yellow_2}", fill: "#e8b339", opacity: "0.86" }

                    // Raised 3D concrete sidewalks with sunlit tops & shadowed curb faces
                    polygon { points: "{scene.far_sidewalk.top}", fill: "url(#suki-sidewalk-top)" }
                    polygon { points: "{scene.far_sidewalk.front}", fill: "#696b78" }
                    polygon { points: "{scene.near_sidewalk.top}", fill: "url(#suki-sidewalk-top)" }
                    polygon { points: "{scene.near_sidewalk.front}", fill: "#595b68" }

                    // Scrolling 3D street world: market district -> customer home
                    g { class: "splash-world-scroll",

                        // Painted curb blocks, sidewalk expansion joints, storm drains, manholes & lane markings
                        for (key, pts, col) in scene.road_details.curb_blocks_far.iter() {
                            polygon { key: "{key}", points: "{pts}", fill: "{col}", opacity: "0.88" }
                        }
                        for (key, a, b) in scene.road_details.sidewalk_joints_far.iter() {
                            line {
                                key: "{key}",
                                x1: "{a.x:.2}",
                                y1: "{a.y:.2}",
                                x2: "{b.x:.2}",
                                y2: "{b.y:.2}",
                                stroke: "#8a8278",
                                stroke_width: "0.9",
                                opacity: "0.55",
                            }
                        }
                        for (key, a, b) in scene.road_details.sidewalk_joints_near.iter() {
                            line {
                                key: "{key}",
                                x1: "{a.x:.2}",
                                y1: "{a.y:.2}",
                                x2: "{b.x:.2}",
                                y2: "{b.y:.2}",
                                stroke: "#827a71",
                                stroke_width: "0.9",
                                opacity: "0.48",
                            }
                        }
                        for (key, pts) in scene.road_details.lane_dashes.iter() {
                            polygon { key: "{key}", points: "{pts}", fill: "#ebe5dc", opacity: "0.42" }
                        }
                        for (key, pts) in scene.road_details.painted_arrows.iter() {
                            polygon { key: "{key}", points: "{pts}", fill: "#ebe5dc", opacity: "0.46" }
                        }
                        for (key, pts) in scene.road_details.crosswalk_bars.iter() {
                            polygon { key: "{key}", points: "{pts}", fill: "#f2ece4", opacity: "0.86" }
                        }
                        for (key, pts) in scene.road_details.storm_drains.iter() {
                            polygon {
                                key: "{key}",
                                points: "{pts}",
                                fill: "#181c24",
                                stroke: "#484f5e",
                                stroke_width: "0.8",
                            }
                        }
                        for (key, pt) in scene.road_details.manholes.iter() {
                            g { key: "{key}",
                                ellipse {
                                    cx: "{pt.x:.2}",
                                    cy: "{pt.y:.2}",
                                    rx: "7.5",
                                    ry: "4.3",
                                    fill: "#3a404d",
                                    stroke: "#181c24",
                                    stroke_width: "1",
                                }
                                ellipse {
                                    cx: "{pt.x:.2}",
                                    cy: "{pt.y:.2}",
                                    rx: "4.5",
                                    ry: "2.6",
                                    fill: "none",
                                    stroke: "#525969",
                                    stroke_width: "0.7",
                                }
                            }
                        }

                        // Soft directional cast shadows from buildings, stalls, homes & streetlamps across the road
                        g { filter: "url(#suki-soft-shadow)", opacity: "0.44",
                            for stall in scene.stalls.iter() {
                                polygon { key: "{stall.key}-sh", points: "{stall.cast_shadow}", fill: "#0e1018" }
                            }
                            for home in scene.homes.iter() {
                                g { key: "{home.key}-sh",
                                    polygon { points: "{home.cast_shadow}", fill: "#0e1018" }
                                    polygon { points: "{home.fence_shadow_l}", fill: "#0e1018" }
                                    polygon { points: "{home.fence_shadow_r}", fill: "#0e1018" }
                                }
                            }
                            for lamp in scene.street_lamps.iter() {
                                polygon { key: "{lamp.key}-sh", points: "{lamp.pole_shadow}", fill: "#0e1018" }
                            }
                        }

                        // Warm golden elliptical light pools cast by streetlamps onto the dark asphalt road
                        for lamp in scene.street_lamps.iter() {
                            ellipse {
                                key: "{lamp.key}-pool",
                                cx: "{lamp.road_pool_center.x:.2}",
                                cy: "{lamp.road_pool_center.y:.2}",
                                rx: "44",
                                ry: "23",
                                fill: "url(#suki-lamp-pool)",
                            }
                        }

                        // Far background 3D city blocks with softly lit golden-hour windows
                        for block in scene.far_blocks.iter() {
                            g { key: "{block.key}",
                                polygon { points: "{block.shadow}", fill: "#181a24", opacity: "0.34" }
                                polygon { points: "{block.body.side}", fill: "url(#suki-block-side)" }
                                polygon { points: "{block.body.front}", fill: "url(#suki-block-front)" }
                                polygon { points: "{block.body.top}", fill: "url(#suki-block-top)" }
                                polygon { points: "{block.roof_recess}", fill: "#aba098", opacity: "0.6" }
                                for (w_idx, (w_pts, lit)) in block.windows.iter().enumerate() {
                                    polygon {
                                        key: "{block.key}-w-{w_idx}",
                                        points: "{w_pts}",
                                        fill: if *lit { "url(#suki-window-warm)" } else { "#575c6e" },
                                        opacity: if *lit { "0.88" } else { "0.75" },
                                    }
                                }
                                if let (Some(rl), Some(rr)) = (&block.roof_slope_l, &block.roof_slope_r) {
                                    polygon { points: "{rr}", fill: "{block.roof_color_r}" }
                                    polygon { points: "{rl}", fill: "{block.roof_color_l}" }
                                }
                            }
                        }

                        // 3D Davao Market Storefront Row (PALENGKE, PRODUCE, FRUITS, SEAFOOD)
                        for stall in scene.stalls.iter() {
                            g { key: "{stall.key}",
                                // Warm storefront interior light spill onto sidewalk + base contact AO
                                polygon { points: "{stall.window_spill}", fill: "url(#suki-store-spill)" }
                                polygon { points: "{stall.contact_ao}", fill: "#161822", opacity: "0.34" }

                                // Stone masonry plinth & 3D shaded stucco body
                                polygon { points: "{stall.plinth.side}", fill: "#4b4c5c" }
                                polygon { points: "{stall.plinth.front}", fill: "#857d75" }
                                polygon { points: "{stall.body.side}", fill: "url(#suki-wall-side)" }
                                polygon { points: "{stall.body.front}", fill: "url(#suki-wall-front)" }
                                polygon { points: "{stall.body.top}", fill: "#dfd4c6" }

                                // Parapet roof trim, recessed roof slab, and 3D rooftop AC unit
                                polygon { points: "{stall.roof_trim.side}", fill: "#6e6b7c" }
                                polygon { points: "{stall.roof_trim.front}", fill: "#e6d8c8" }
                                polygon { points: "{stall.roof_trim.top}", fill: "#fff7ec" }
                                polygon { points: "{stall.roof_recess}", fill: "#aba196" }
                                polygon { points: "{stall.ac_shadow}", fill: "#1b1d26", opacity: "0.35" }
                                polygon { points: "{stall.ac_unit.side}", fill: "#5a606e" }
                                polygon { points: "{stall.ac_unit.front}", fill: "#a6acb8" }
                                polygon { points: "{stall.ac_unit.top}", fill: "#d8dde6" }

                                // Warm illuminated recessed storefront display window
                                polygon { points: "{stall.window_recess}", fill: "#544741" }
                                polygon { points: "{stall.window_glass}", fill: "url(#suki-window-warm)" }
                                polygon { points: "{stall.window_shelf}", fill: "{stall.spec.awning_shadow}", opacity: "0.55" }
                                circle {
                                    cx: "{stall.window_lamp.x:.2}",
                                    cy: "{stall.window_lamp.y:.2}",
                                    r: "4.5",
                                    fill: "#fffbe6",
                                    opacity: "0.88",
                                }
                                polygon { points: "{stall.window_glint}", fill: "#ffffff", opacity: "0.34" }

                                // Storefront recessed doorway & warm interior glow
                                polygon { points: "{stall.door_frame}", fill: "#5c4a42" }
                                polygon { points: "{stall.door_inner}", fill: "#382824" }
                                polygon { points: "{stall.door_warm_slit}", fill: "url(#suki-window-warm)", opacity: "0.75" }
                                if stall.is_pickup_stall {
                                    polygon {
                                        class: "splash-market-glow",
                                        points: "{stall.door_open_glow}",
                                        fill: "#ffebad",
                                    }
                                }
                                polygon { points: "{stall.door_step.side}", fill: "#6c6875" }
                                polygon { points: "{stall.door_step.front}", fill: "#b0a69b" }
                                polygon { points: "{stall.door_step.top}", fill: "#e6dcd0" }

                                if stall.is_pickup_stall {
                                    // 3D Standing Rider walking IN through the PRODUCE doorway (empty-handed)
                                    g { class: "splash-market-rider-in",
                                        ellipse {
                                            cx: "{stall.pickup_door_anchor.x - 1.0:.2}",
                                            cy: "{stall.pickup_door_anchor.y + 1.0:.2}",
                                            rx: "8.0",
                                            ry: "3.4",
                                            fill: "#12141c",
                                            opacity: "0.45",
                                        }
                                        path {
                                            d: "M {stall.pickup_door_anchor.x + 0.4:.2} {stall.pickup_door_anchor.y - 12.0:.2} L {stall.pickup_door_anchor.x + 3.2:.2} {stall.pickup_door_anchor.y - 2.4:.2} L {stall.pickup_door_anchor.x + 0.2:.2} {stall.pickup_door_anchor.y - 1.8:.2} L {stall.pickup_door_anchor.x - 1.5:.2} {stall.pickup_door_anchor.y - 11.8:.2} Z",
                                            fill: "#1d2734",
                                        }
                                        path {
                                            d: "M {stall.pickup_door_anchor.x - 4.0:.2} {stall.pickup_door_anchor.y - 12.0:.2} L {stall.pickup_door_anchor.x - 4.6:.2} {stall.pickup_door_anchor.y - 0.8:.2} L {stall.pickup_door_anchor.x - 1.4:.2} {stall.pickup_door_anchor.y - 0.4:.2} L {stall.pickup_door_anchor.x - 0.6:.2} {stall.pickup_door_anchor.y - 11.6:.2} Z",
                                            fill: "url(#suki-pants-3d)",
                                        }
                                        ellipse { cx: "{stall.pickup_door_anchor.x + 2.2:.2}", cy: "{stall.pickup_door_anchor.y - 1.6:.2}", rx: "3.0", ry: "1.3", fill: "#282127" }
                                        ellipse { cx: "{stall.pickup_door_anchor.x - 2.8:.2}", cy: "{stall.pickup_door_anchor.y - 0.2:.2}", rx: "3.2", ry: "1.4", fill: "url(#suki-shoe-3d)" }
                                        path {
                                            d: "M {stall.pickup_door_anchor.x - 5.4:.2} {stall.pickup_door_anchor.y - 21.0:.2} C {stall.pickup_door_anchor.x - 2.8:.2} {stall.pickup_door_anchor.y - 24.0:.2}, {stall.pickup_door_anchor.x + 2.8:.2} {stall.pickup_door_anchor.y - 23.8:.2}, {stall.pickup_door_anchor.x + 4.6:.2} {stall.pickup_door_anchor.y - 20.6:.2} L {stall.pickup_door_anchor.x + 3.4:.2} {stall.pickup_door_anchor.y - 11.2:.2} C {stall.pickup_door_anchor.x + 0.4:.2} {stall.pickup_door_anchor.y - 10.2:.2}, {stall.pickup_door_anchor.x - 3.0:.2} {stall.pickup_door_anchor.y - 10.4:.2}, {stall.pickup_door_anchor.x - 4.8:.2} {stall.pickup_door_anchor.y - 11.8:.2} Z",
                                            fill: "url(#suki-jacket-3d)",
                                        }
                                        path {
                                            d: "M {stall.pickup_door_anchor.x - 4.8:.2} {stall.pickup_door_anchor.y - 16.4:.2} C {stall.pickup_door_anchor.x - 1.8:.2} {stall.pickup_door_anchor.y - 15.6:.2}, {stall.pickup_door_anchor.x + 1.4:.2} {stall.pickup_door_anchor.y - 15.8:.2}, {stall.pickup_door_anchor.x + 3.8:.2} {stall.pickup_door_anchor.y - 16.8:.2}",
                                            fill: "none",
                                            stroke: "#e3faed",
                                            stroke_width: "1.5",
                                            stroke_linecap: "round",
                                            opacity: "0.88",
                                        }
                                        path {
                                            d: "M {stall.pickup_door_anchor.x - 6.0:.2} {stall.pickup_door_anchor.y - 27.4:.2} C {stall.pickup_door_anchor.x - 6.2:.2} {stall.pickup_door_anchor.y - 33.0:.2}, {stall.pickup_door_anchor.x - 1.8:.2} {stall.pickup_door_anchor.y - 35.2:.2}, {stall.pickup_door_anchor.x + 2.4:.2} {stall.pickup_door_anchor.y - 34.0:.2} C {stall.pickup_door_anchor.x + 5.2:.2} {stall.pickup_door_anchor.y - 32.6:.2}, {stall.pickup_door_anchor.x + 5.4:.2} {stall.pickup_door_anchor.y - 28.2:.2}, {stall.pickup_door_anchor.x + 3.0:.2} {stall.pickup_door_anchor.y - 26.0:.2} C {stall.pickup_door_anchor.x - 0.4:.2} {stall.pickup_door_anchor.y - 24.8:.2}, {stall.pickup_door_anchor.x - 4.2:.2} {stall.pickup_door_anchor.y - 25.4:.2}, {stall.pickup_door_anchor.x - 6.0:.2} {stall.pickup_door_anchor.y - 27.4:.2} Z",
                                            fill: "url(#suki-helmet-3d)",
                                        }
                                        ellipse {
                                            cx: "{stall.pickup_door_anchor.x - 2.2:.2}",
                                            cy: "{stall.pickup_door_anchor.y - 31.8:.2}",
                                            rx: "2.6",
                                            ry: "1.3",
                                            fill: "#ffffff",
                                            opacity: "0.7",
                                        }
                                    }

                                    // 3D Standing Rider walking back OUT of PRODUCE carrying the fresh Suki bag to the scooter!
                                    g { class: "splash-market-rider-out",
                                        ellipse {
                                            cx: "{stall.pickup_door_anchor.x - 1.0:.2}",
                                            cy: "{stall.pickup_door_anchor.y + 1.2:.2}",
                                            rx: "8.4",
                                            ry: "3.5",
                                            fill: "#12141c",
                                            opacity: "0.46",
                                        }
                                        path {
                                            d: "M {stall.pickup_door_anchor.x - 4.2:.2} {stall.pickup_door_anchor.y - 12.2:.2} L {stall.pickup_door_anchor.x - 5.0:.2} {stall.pickup_door_anchor.y - 1.0:.2} L {stall.pickup_door_anchor.x - 1.8:.2} {stall.pickup_door_anchor.y - 0.6:.2} L {stall.pickup_door_anchor.x - 0.8:.2} {stall.pickup_door_anchor.y - 11.8:.2} Z",
                                            fill: "url(#suki-pants-3d)",
                                        }
                                        path {
                                            d: "M {stall.pickup_door_anchor.x + 0.4:.2} {stall.pickup_door_anchor.y - 12.2:.2} L {stall.pickup_door_anchor.x + 1.2:.2} {stall.pickup_door_anchor.y - 2.2:.2} L {stall.pickup_door_anchor.x + 4.2:.2} {stall.pickup_door_anchor.y - 2.0:.2} L {stall.pickup_door_anchor.x + 3.6:.2} {stall.pickup_door_anchor.y - 12.2:.2} Z",
                                            fill: "#1d2734",
                                        }
                                        ellipse { cx: "{stall.pickup_door_anchor.x - 3.6:.2}", cy: "{stall.pickup_door_anchor.y - 0.2:.2}", rx: "3.2", ry: "1.4", fill: "url(#suki-shoe-3d)" }
                                        ellipse { cx: "{stall.pickup_door_anchor.x + 2.4:.2}", cy: "{stall.pickup_door_anchor.y - 1.6:.2}", rx: "3.0", ry: "1.3", fill: "#282127" }
                                        // Contoured emerald Suki jacket facing down-left toward the parked scooter
                                        path {
                                            d: "M {stall.pickup_door_anchor.x - 5.2:.2} {stall.pickup_door_anchor.y - 21.4:.2} C {stall.pickup_door_anchor.x - 2.4:.2} {stall.pickup_door_anchor.y - 24.2:.2}, {stall.pickup_door_anchor.x + 3.2:.2} {stall.pickup_door_anchor.y - 24.0:.2}, {stall.pickup_door_anchor.x + 5.0:.2} {stall.pickup_door_anchor.y - 20.8:.2} L {stall.pickup_door_anchor.x + 4.2:.2} {stall.pickup_door_anchor.y - 11.6:.2} C {stall.pickup_door_anchor.x + 0.8:.2} {stall.pickup_door_anchor.y - 10.4:.2}, {stall.pickup_door_anchor.x - 3.0:.2} {stall.pickup_door_anchor.y - 10.6:.2}, {stall.pickup_door_anchor.x - 4.8:.2} {stall.pickup_door_anchor.y - 12.0:.2} Z",
                                            fill: "url(#suki-jacket-3d)",
                                        }
                                        // 3D golden helmet + smoked visor facing down-left toward scooter
                                        rect {
                                            x: "{stall.pickup_door_anchor.x - 1.6:.2}",
                                            y: "{stall.pickup_door_anchor.y - 25.8:.2}",
                                            width: "3.2",
                                            height: "3.0",
                                            rx: "1",
                                            fill: "url(#suki-skin-3d)",
                                        }
                                        path {
                                            d: "M {stall.pickup_door_anchor.x - 5.8:.2} {stall.pickup_door_anchor.y - 28.0:.2} C {stall.pickup_door_anchor.x - 6.0:.2} {stall.pickup_door_anchor.y - 33.4:.2}, {stall.pickup_door_anchor.x - 1.6:.2} {stall.pickup_door_anchor.y - 35.4:.2}, {stall.pickup_door_anchor.x + 2.6:.2} {stall.pickup_door_anchor.y - 34.4:.2} C {stall.pickup_door_anchor.x + 5.4:.2} {stall.pickup_door_anchor.y - 33.0:.2}, {stall.pickup_door_anchor.x + 5.6:.2} {stall.pickup_door_anchor.y - 28.2:.2}, {stall.pickup_door_anchor.x + 3.2:.2} {stall.pickup_door_anchor.y - 26.0:.2} C {stall.pickup_door_anchor.x - 0.6:.2} {stall.pickup_door_anchor.y - 25.0:.2}, {stall.pickup_door_anchor.x - 4.2:.2} {stall.pickup_door_anchor.y - 25.8:.2}, {stall.pickup_door_anchor.x - 5.8:.2} {stall.pickup_door_anchor.y - 28.0:.2} Z",
                                            fill: "url(#suki-helmet-3d)",
                                        }
                                        // Smoked visor facing down-left
                                        path {
                                            d: "M {stall.pickup_door_anchor.x - 5.8:.2} {stall.pickup_door_anchor.y - 30.8:.2} C {stall.pickup_door_anchor.x - 4.6:.2} {stall.pickup_door_anchor.y - 32.2:.2}, {stall.pickup_door_anchor.x - 1.2:.2} {stall.pickup_door_anchor.y - 32.2:.2}, {stall.pickup_door_anchor.x - 0.4:.2} {stall.pickup_door_anchor.y - 29.8:.2} C {stall.pickup_door_anchor.x - 0.8:.2} {stall.pickup_door_anchor.y - 27.4:.2}, {stall.pickup_door_anchor.x - 4.2:.2} {stall.pickup_door_anchor.y - 27.0:.2}, {stall.pickup_door_anchor.x - 5.8:.2} {stall.pickup_door_anchor.y - 28.6:.2} Z",
                                            fill: "url(#suki-visor-3d)",
                                        }
                                        // Fresh orange Suki market bag carried in front of the rider on the way out!
                                        ellipse {
                                            cx: "{stall.pickup_door_anchor.x - 9.0:.2}",
                                            cy: "{stall.pickup_door_anchor.y - 18.8:.2}",
                                            rx: "2.8",
                                            ry: "3.6",
                                            fill: "url(#suki-canopy-3d)",
                                        }
                                        circle {
                                            cx: "{stall.pickup_door_anchor.x - 6.8:.2}",
                                            cy: "{stall.pickup_door_anchor.y - 18.2:.2}",
                                            r: "2.3",
                                            fill: "#ffca3a",
                                        }
                                        rect {
                                            x: "{stall.pickup_door_anchor.x - 13.0:.2}",
                                            y: "{stall.pickup_door_anchor.y - 17.5:.2}",
                                            width: "11.2",
                                            height: "9.4",
                                            rx: "1.8",
                                            fill: "url(#suki-bag-3d)",
                                        }
                                        circle {
                                            cx: "{stall.pickup_door_anchor.x - 7.4:.2}",
                                            cy: "{stall.pickup_door_anchor.y - 12.8:.2}",
                                            r: "2.0",
                                            fill: "#fff9f0",
                                        }
                                        circle {
                                            cx: "{stall.pickup_door_anchor.x - 7.4:.2}",
                                            cy: "{stall.pickup_door_anchor.y - 12.8:.2}",
                                            r: "1.0",
                                            fill: "#1a6a4d",
                                        }
                                        // Outstretched arms holding the Suki market bag
                                        path {
                                            d: "M {stall.pickup_door_anchor.x + 2.2:.2} {stall.pickup_door_anchor.y - 19.6:.2} L {stall.pickup_door_anchor.x - 2.6:.2} {stall.pickup_door_anchor.y - 15.6:.2} L {stall.pickup_door_anchor.x - 6.4:.2} {stall.pickup_door_anchor.y - 15.4:.2}",
                                            fill: "none",
                                            stroke: "url(#suki-sleeve-3d)",
                                            stroke_width: "3.8",
                                            stroke_linecap: "round",
                                            stroke_linejoin: "round",
                                        }
                                        circle { cx: "{stall.pickup_door_anchor.x - 6.8:.2}", cy: "{stall.pickup_door_anchor.y - 15.4:.2}", r: "1.9", fill: "#1f232c" }
                                    }
                                }

                                // 3D wooden produce crate with shaded fresh Davao produce & cast shadow
                                polygon { points: "{stall.crate_shadow}", fill: "#14161f", opacity: "0.38" }
                                polygon { points: "{stall.crate_box.side}", fill: "#5e3d28" }
                                polygon { points: "{stall.crate_box.front}", fill: "#9c6b45" }
                                polygon { points: "{stall.crate_box.top}", fill: "{stall.spec.crate_color}" }
                                ellipse {
                                    cx: "{stall.crate_mound_a.x:.2}",
                                    cy: "{stall.crate_mound_a.y:.2}",
                                    rx: "5.2",
                                    ry: "3.5",
                                    fill: "{stall.spec.produce_accent}",
                                }
                                ellipse {
                                    cx: "{stall.crate_mound_b.x:.2}",
                                    cy: "{stall.crate_mound_b.y:.2}",
                                    rx: "4.6",
                                    ry: "3.2",
                                    fill: "{stall.spec.crate_color}",
                                }

                                // 3D terracotta planter & layered tropical foliage
                                polygon { points: "{stall.planter_shadow}", fill: "#14161f", opacity: "0.36" }
                                polygon { points: "{stall.planter.side}", fill: "#6e4735" }
                                polygon { points: "{stall.planter.front}", fill: "#b37352" }
                                polygon { points: "{stall.planter.top}", fill: "#422c22" }
                                ellipse {
                                    cx: "{stall.leaf_center.x - 4.0:.2}",
                                    cy: "{stall.leaf_center.y + 1.0:.2}",
                                    rx: "7.8",
                                    ry: "5.2",
                                    fill: "url(#suki-canopy-3d)",
                                }
                                ellipse {
                                    cx: "{stall.leaf_center.x + 4.5:.2}",
                                    cy: "{stall.leaf_center.y - 2.5:.2}",
                                    rx: "6.8",
                                    ry: "4.5",
                                    fill: "url(#suki-canopy-3d)",
                                }

                                // Awning cast shadow on facade + 3D striped fabric awning
                                polygon { points: "{stall.awning_wall_shadow}", fill: "#1b1c26", opacity: "0.42" }
                                for (s_idx, (slope, valance, top_col, lip_col)) in stall.awning_stripes.iter().enumerate() {
                                    g { key: "{stall.key}-a-{s_idx}",
                                        polygon { points: "{slope}", fill: "{top_col}" }
                                        polygon { points: "{valance}", fill: "{lip_col}" }
                                    }
                                }

                                // Illuminated 3D backlit signboard + soft LED glow halo
                                polygon {
                                    points: "{stall.sign_glow_halo}",
                                    fill: "{stall.spec.sign_glow}",
                                    opacity: "0.26",
                                    filter: "url(#suki-glow-blur)",
                                }
                                polygon { points: "{stall.sign_board.side}", fill: "{stall.spec.awning_shadow}" }
                                polygon { points: "{stall.sign_board.top}", fill: "{stall.spec.sign_accent}" }
                                polygon { points: "{stall.sign_board.front}", fill: "{stall.spec.sign_bg}" }
                                text {
                                    transform: "{stall.sign_text_transform}",
                                    text_anchor: "middle",
                                    fill: "#fffdf8",
                                    font_size: "9.5",
                                    font_weight: "800",
                                    letter_spacing: "0.7",
                                    "{stall.label}"
                                }
                                // 3D glossy emblem medallion with subtle drop shadow
                                circle {
                                    cx: "{stall.emblem_center.x + 1.2:.2}",
                                    cy: "{stall.emblem_center.y + 1.6:.2}",
                                    r: "11.2",
                                    fill: "#161822",
                                    opacity: "0.35",
                                }
                                circle {
                                    cx: "{stall.emblem_center.x:.2}",
                                    cy: "{stall.emblem_center.y:.2}",
                                    r: "11",
                                    fill: "#fffdf8",
                                    stroke: "{stall.spec.sign_bg}",
                                    stroke_width: "2",
                                }
                                match stall.spec.emblem {
                                    StallEmblem::Produce => rsx! {
                                        ellipse {
                                            cx: "{stall.emblem_center.x - 2.0:.2}",
                                            cy: "{stall.emblem_center.y + 1.0:.2}",
                                            rx: "4.5",
                                            ry: "6.0",
                                            fill: "#1f6e52",
                                        }
                                        ellipse {
                                            cx: "{stall.emblem_center.x + 3.0:.2}",
                                            cy: "{stall.emblem_center.y - 1.5:.2}",
                                            rx: "3.5",
                                            ry: "4.8",
                                            fill: "#4aa67e",
                                        }
                                    },
                                    StallEmblem::Fruits => rsx! {
                                        ellipse {
                                            cx: "{stall.emblem_center.x - 1.5:.2}",
                                            cy: "{stall.emblem_center.y + 1.5:.2}",
                                            rx: "5.2",
                                            ry: "4.2",
                                            fill: "#f5b82e",
                                        }
                                        circle {
                                            cx: "{stall.emblem_center.x + 3.2:.2}",
                                            cy: "{stall.emblem_center.y - 2.2:.2}",
                                            r: "3.2",
                                            fill: "#d96b52",
                                        }
                                    },
                                    StallEmblem::Seafood => rsx! {
                                        ellipse {
                                            cx: "{stall.emblem_center.x - 1.0:.2}",
                                            cy: "{stall.emblem_center.y:.2}",
                                            rx: "5.8",
                                            ry: "3.5",
                                            fill: "#6e384b",
                                        }
                                        polygon {
                                            points: "{stall.emblem_center.x + 4.0:.2},{stall.emblem_center.y:.2} {stall.emblem_center.x + 8.0:.2},{stall.emblem_center.y - 3.5:.2} {stall.emblem_center.x + 8.0:.2},{stall.emblem_center.y + 3.5:.2}",
                                            fill: "#6e384b",
                                        }
                                    },
                                    StallEmblem::Palengke => rsx! {
                                        rect {
                                            x: "{stall.emblem_center.x - 5.5:.2}",
                                            y: "{stall.emblem_center.y - 1.5:.2}",
                                            width: "11",
                                            height: "7.5",
                                            rx: "2",
                                            fill: "#de9528",
                                        }
                                        path {
                                            d: "M {stall.emblem_center.x - 3.5:.2} {stall.emblem_center.y - 1.5:.2} Q {stall.emblem_center.x:.2} {stall.emblem_center.y - 8.5:.2} {stall.emblem_center.x + 3.5:.2} {stall.emblem_center.y - 1.5:.2}",
                                            fill: "none",
                                            stroke: "#6e384b",
                                            stroke_width: "1.8",
                                        }
                                    },
                                }
                            }
                        }

                        // 3D Davao Residential Street & Customer Home Destination (slot 3 = HOME)
                        for home in scene.homes.iter() {
                            g { key: "{home.key}",
                                // Lush sunlit lawn, stone paver walkway & ground contact AO
                                polygon { points: "{home.yard}", fill: "#466e4e" }
                                polygon { points: "{home.walkway}", fill: "#b8aea2" }
                                for (pk, pv) in home.paver_joints.iter() {
                                    polygon { key: "{pk}", points: "{pv}", fill: "#d4cabd", opacity: "0.85" }
                                }
                                polygon { points: "{home.contact_ao}", fill: "#14181e", opacity: "0.42" }

                                // Concrete foundation & 3D shaded stucco walls + eaves overhang shadow
                                polygon { points: "{home.foundation.side}", fill: "#5a5c6b" }
                                polygon { points: "{home.foundation.front}", fill: "#9e968e" }
                                polygon { points: "{home.body.side}", fill: "url(#suki-wall-side)" }
                                polygon { points: "{home.body.front}", fill: "url(#suki-wall-front)" }
                                polygon { points: "{home.eaves_wall_shadow}", fill: "#1c1c28", opacity: "0.34" }

                                // Warm glowing flanking windows with glass glints
                                polygon { points: "{home.window_l_frame}", fill: "#5e4a3d" }
                                polygon { points: "{home.window_l_glass}", fill: "url(#suki-window-warm)" }
                                polygon { points: "{home.window_l_glint}", fill: "#ffffff", opacity: "0.32" }
                                polygon { points: "{home.window_r_frame}", fill: "#5e4a3d" }
                                polygon { points: "{home.window_r_glass}", fill: "url(#suki-window-warm)" }
                                polygon { points: "{home.window_r_glint}", fill: "#ffffff", opacity: "0.32" }

                                // Welcoming timber front doorway
                                polygon { points: "{home.door_frame}", fill: "#593f30" }
                                polygon { points: "{home.door_panel}", fill: "#3e281d" }
                                if home.is_destination {
                                    polygon {
                                        class: "splash-home-glow",
                                        points: "{home.door_open_glow}",
                                        fill: "#ffebad",
                                    }
                                }

                                // Front porch deck, entry step, golden light spill & porch canopy
                                polygon { points: "{home.porch_deck.side}", fill: "#696675" }
                                polygon { points: "{home.porch_deck.front}", fill: "#b0a498" }
                                polygon { points: "{home.porch_deck.top}", fill: "#e6dcd1" }
                                polygon { points: "{home.porch_step.side}", fill: "#5f5d6b" }
                                polygon { points: "{home.porch_step.front}", fill: "#a3978c" }
                                polygon { points: "{home.porch_step.top}", fill: "#ded3c7" }
                                if home.is_destination {
                                    polygon {
                                        class: "splash-home-glow",
                                        points: "{home.door_spill_glow}",
                                        fill: "#ffe494",
                                        opacity: "0.68",
                                    }
                                }
                                polygon { points: "{home.porch_canopy}", fill: "{home.roof_front_grad}" }
                                polygon { points: "{home.porch_canopy_lip}", fill: "{home.roof_gable_color}" }

                                // Warm glowing porch lantern
                                circle {
                                    cx: "{home.lantern_pos.x:.2}",
                                    cy: "{home.lantern_pos.y:.2}",
                                    r: "10",
                                    fill: "url(#suki-porch-glow)",
                                    opacity: "0.65",
                                }
                                circle {
                                    cx: "{home.lantern_pos.x:.2}",
                                    cy: "{home.lantern_pos.y:.2}",
                                    r: "3.0",
                                    fill: "#fff5cc",
                                }
                                if home.is_destination {
                                    circle {
                                        class: "splash-home-glow",
                                        cx: "{home.lantern_pos.x:.2}",
                                        cy: "{home.lantern_pos.y:.2}",
                                        r: "18",
                                        fill: "url(#suki-porch-glow)",
                                    }
                                }

                                // 3D Pitched Filipino terracotta bungalow roof with corrugated tile ribs
                                polygon { points: "{home.roof_back_trim}", fill: "{home.roof_gable_color}" }
                                polygon { points: "{home.roof_gable}", fill: "{home.roof_gable_color}" }
                                polygon { points: "{home.roof_front_slope}", fill: "{home.roof_front_grad}" }
                                for (rk, ra, rb) in home.roof_tile_ribs.iter() {
                                    line {
                                        key: "{rk}",
                                        x1: "{ra.x:.2}",
                                        y1: "{ra.y:.2}",
                                        x2: "{rb.x:.2}",
                                        y2: "{rb.y:.2}",
                                        stroke: "#36140d",
                                        stroke_width: "1.1",
                                        opacity: "0.24",
                                    }
                                }
                                polygon { points: "{home.roof_ridge}", fill: "#ffefe0", opacity: "0.65" }

                                // Concrete garden wall, gatepost pillars with glowing pillar lamps & shaded shrubs
                                polygon { points: "{home.fence_left.side}", fill: "#6e6d7d" }
                                polygon { points: "{home.fence_left.front}", fill: "#d9cfc4" }
                                polygon { points: "{home.fence_left.top}", fill: "#f7efe6" }
                                polygon { points: "{home.fence_right.side}", fill: "#6e6d7d" }
                                polygon { points: "{home.fence_right.front}", fill: "#d9cfc4" }
                                polygon { points: "{home.fence_right.top}", fill: "#f7efe6" }

                                polygon { points: "{home.gate_pillar_l.side}", fill: "#616070" }
                                polygon { points: "{home.gate_pillar_l.front}", fill: "#cfc4b8" }
                                polygon { points: "{home.gate_pillar_l.top}", fill: "#f2e8dd" }
                                polygon { points: "{home.gate_pillar_r.side}", fill: "#616070" }
                                polygon { points: "{home.gate_pillar_r.front}", fill: "#cfc4b8" }
                                polygon { points: "{home.gate_pillar_r.top}", fill: "#f2e8dd" }

                                // Warm glowing gatepost pillar lamps
                                circle { cx: "{home.gate_lamp_l.x:.2}", cy: "{home.gate_lamp_l.y:.2}", r: "9", fill: "url(#suki-porch-glow)", opacity: "0.7" }
                                circle { cx: "{home.gate_lamp_l.x:.2}", cy: "{home.gate_lamp_l.y:.2}", r: "2.4", fill: "#fff7d6" }
                                circle { cx: "{home.gate_lamp_r.x:.2}", cy: "{home.gate_lamp_r.y:.2}", r: "9", fill: "url(#suki-porch-glow)", opacity: "0.7" }
                                circle { cx: "{home.gate_lamp_r.x:.2}", cy: "{home.gate_lamp_r.y:.2}", r: "2.4", fill: "#fff7d6" }

                                // 3D shaded tropical garden shrubs
                                ellipse { cx: "{home.bush_l.x:.2}", cy: "{home.bush_l.y:.2}", rx: "9.5", ry: "6.4", fill: "url(#suki-canopy-3d)" }
                                ellipse { cx: "{home.bush_l.x + 6.0:.2}", cy: "{home.bush_l.y - 3.0:.2}", rx: "7.2", ry: "5.2", fill: "url(#suki-canopy-3d)" }
                                ellipse { cx: "{home.bush_r.x:.2}", cy: "{home.bush_r.y:.2}", rx: "9.5", ry: "6.4", fill: "url(#suki-canopy-3d)" }
                                ellipse { cx: "{home.bush_r.x - 6.0:.2}", cy: "{home.bush_r.y - 2.5:.2}", rx: "6.8", ry: "4.8", fill: "url(#suki-canopy-3d)" }

                                if home.is_destination {
                                    // Crisp backlit "HOME" porch plaque
                                    polygon { points: "{home.home_plaque.side}", fill: "#0e3b2b" }
                                    polygon { points: "{home.home_plaque.top}", fill: "#8ee0be" }
                                    polygon { points: "{home.home_plaque.front}", fill: "#1a6a4d" }
                                    text {
                                        transform: "{home.home_plaque_text_transform}",
                                        text_anchor: "middle",
                                        fill: "#ffffff",
                                        font_size: "6.8",
                                        font_weight: "800",
                                        letter_spacing: "0.7",
                                        "HOME"
                                    }

                                    // 3D Customer stepping out of the glowing open doorway to receive the order
                                    g { class: "splash-customer-out",
                                        // Contact & cast shadow on the warm porch deck
                                        ellipse {
                                            cx: "{home.customer_anchor.x + 1.5:.2}",
                                            cy: "{home.customer_anchor.y + 1.2:.2}",
                                            rx: "8.2",
                                            ry: "3.4",
                                            fill: "#1a141c",
                                            opacity: "0.42",
                                        }
                                        // Customer legs (3D shaded denim + home sandals)
                                        path {
                                            d: "M {home.customer_anchor.x - 3.8:.2} {home.customer_anchor.y - 12.5:.2} L {home.customer_anchor.x - 4.4:.2} {home.customer_anchor.y - 1.2:.2} L {home.customer_anchor.x - 1.2:.2} {home.customer_anchor.y - 0.8:.2} L {home.customer_anchor.x - 0.5:.2} {home.customer_anchor.y - 12.0:.2} Z",
                                            fill: "url(#suki-customer-pants)",
                                        }
                                        path {
                                            d: "M {home.customer_anchor.x + 0.4:.2} {home.customer_anchor.y - 12.5:.2} L {home.customer_anchor.x + 1.0:.2} {home.customer_anchor.y - 2.2:.2} L {home.customer_anchor.x + 4.0:.2} {home.customer_anchor.y - 2.0:.2} L {home.customer_anchor.x + 3.6:.2} {home.customer_anchor.y - 12.5:.2} Z",
                                            fill: "#344661",
                                        }
                                        ellipse { cx: "{home.customer_anchor.x - 3.2:.2}", cy: "{home.customer_anchor.y - 0.4:.2}", rx: "2.8", ry: "1.3", fill: "#3a2b28" }
                                        ellipse { cx: "{home.customer_anchor.x + 2.2:.2}", cy: "{home.customer_anchor.y - 1.6:.2}", rx: "2.6", ry: "1.2", fill: "#2e2220" }
                                        // Far right arm reaching down-left toward the Suki bag
                                        path {
                                            d: "M {home.customer_anchor.x - 3.5:.2} {home.customer_anchor.y - 21.5:.2} L {home.customer_anchor.x - 9.2:.2} {home.customer_anchor.y - 15.8:.2}",
                                            fill: "none",
                                            stroke: "#61253b",
                                            stroke_width: "3.4",
                                            stroke_linecap: "round",
                                        }
                                        circle { cx: "{home.customer_anchor.x - 9.6:.2}", cy: "{home.customer_anchor.y - 15.4:.2}", r: "1.7", fill: "url(#suki-skin-3d)" }
                                        // 3D Contoured casual plum polo torso
                                        path {
                                            d: "M {home.customer_anchor.x - 5.2:.2} {home.customer_anchor.y - 21.8:.2} C {home.customer_anchor.x - 2.0:.2} {home.customer_anchor.y - 24.0:.2}, {home.customer_anchor.x + 3.5:.2} {home.customer_anchor.y - 23.6:.2}, {home.customer_anchor.x + 5.2:.2} {home.customer_anchor.y - 20.8:.2} L {home.customer_anchor.x + 4.4:.2} {home.customer_anchor.y - 11.8:.2} C {home.customer_anchor.x + 1.2:.2} {home.customer_anchor.y - 10.6:.2}, {home.customer_anchor.x - 2.8:.2} {home.customer_anchor.y - 10.8:.2}, {home.customer_anchor.x - 4.6:.2} {home.customer_anchor.y - 12.2:.2} Z",
                                            fill: "url(#suki-customer-shirt)",
                                        }
                                        // Sunlit collar & shoulder highlight on customer shirt
                                        path {
                                            d: "M {home.customer_anchor.x - 3.2:.2} {home.customer_anchor.y - 22.4:.2} C {home.customer_anchor.x - 0.5:.2} {home.customer_anchor.y - 23.2:.2}, {home.customer_anchor.x + 2.4:.2} {home.customer_anchor.y - 22.8:.2}, {home.customer_anchor.x + 3.8:.2} {home.customer_anchor.y - 21.4:.2}",
                                            fill: "none",
                                            stroke: "#d98ca6",
                                            stroke_width: "1.1",
                                            stroke_linecap: "round",
                                            opacity: "0.65",
                                        }
                                        // Neck + warm 3D shaded head & sculpted dark hair looking toward the rider
                                        rect {
                                            x: "{home.customer_anchor.x - 1.6:.2}",
                                            y: "{home.customer_anchor.y - 25.2:.2}",
                                            width: "3.4",
                                            height: "3.2",
                                            rx: "1",
                                            fill: "url(#suki-skin-3d)",
                                        }
                                        circle {
                                            cx: "{home.customer_anchor.x - 0.4:.2}",
                                            cy: "{home.customer_anchor.y - 28.4:.2}",
                                            r: "4.6",
                                            fill: "url(#suki-skin-3d)",
                                        }
                                        // Sculpted dark hair dome with warm golden rim light
                                        path {
                                            d: "M {home.customer_anchor.x - 4.6:.2} {home.customer_anchor.y - 29.2:.2} C {home.customer_anchor.x - 4.2:.2} {home.customer_anchor.y - 33.8:.2}, {home.customer_anchor.x + 3.8:.2} {home.customer_anchor.y - 34.0:.2}, {home.customer_anchor.x + 4.6:.2} {home.customer_anchor.y - 28.8:.2} C {home.customer_anchor.x + 4.5:.2} {home.customer_anchor.y - 26.2:.2}, {home.customer_anchor.x + 2.4:.2} {home.customer_anchor.y - 25.6:.2}, {home.customer_anchor.x + 1.4:.2} {home.customer_anchor.y - 27.6:.2} C {home.customer_anchor.x - 0.5:.2} {home.customer_anchor.y - 28.8:.2}, {home.customer_anchor.x - 2.6:.2} {home.customer_anchor.y - 29.6:.2}, {home.customer_anchor.x - 4.6:.2} {home.customer_anchor.y - 29.2:.2} Z",
                                            fill: "#261c1a",
                                        }
                                        path {
                                            d: "M {home.customer_anchor.x - 2.4:.2} {home.customer_anchor.y - 32.0:.2} C {home.customer_anchor.x - 0.2:.2} {home.customer_anchor.y - 32.8:.2}, {home.customer_anchor.x + 2.0:.2} {home.customer_anchor.y - 32.2:.2}, {home.customer_anchor.x + 3.0:.2} {home.customer_anchor.y - 30.8:.2}",
                                            fill: "none",
                                            stroke: "#6b544c",
                                            stroke_width: "1.0",
                                            stroke_linecap: "round",
                                            opacity: "0.7",
                                        }
                                        // Near left arm reaching forward-down to accept the Suki bag
                                        path {
                                            d: "M {home.customer_anchor.x + 2.6:.2} {home.customer_anchor.y - 20.4:.2} L {home.customer_anchor.x - 1.5:.2} {home.customer_anchor.y - 16.0:.2} L {home.customer_anchor.x - 7.5:.2} {home.customer_anchor.y - 14.5:.2}",
                                            fill: "none",
                                            stroke: "url(#suki-customer-shirt)",
                                            stroke_width: "3.6",
                                            stroke_linecap: "round",
                                            stroke_linejoin: "round",
                                        }
                                        circle { cx: "{home.customer_anchor.x - 8.2:.2}", cy: "{home.customer_anchor.y - 14.4:.2}", r: "1.8", fill: "url(#suki-skin-3d)" }
                                    }

                                    // 3D shaded Suki fresh market bag handed directly from the rider to the customer
                                    g { class: "splash-delivery-bag",
                                        // Subtle warm handoff glow behind the Suki bag
                                        circle {
                                            cx: "{home.bag_anchor.x:.2}",
                                            cy: "{home.bag_anchor.y - 2.0:.2}",
                                            r: "12.5",
                                            fill: "url(#suki-porch-glow)",
                                            opacity: "0.55",
                                        }
                                        ellipse {
                                            cx: "{home.bag_anchor.x - 2.8:.2}",
                                            cy: "{home.bag_anchor.y - 7.8:.2}",
                                            rx: "3.4",
                                            ry: "4.4",
                                            fill: "url(#suki-canopy-3d)",
                                        }
                                        ellipse {
                                            cx: "{home.bag_anchor.x + 2.5:.2}",
                                            cy: "{home.bag_anchor.y - 7.2:.2}",
                                            rx: "3.0",
                                            ry: "3.8",
                                            fill: "url(#suki-canopy-3d)",
                                        }
                                        circle {
                                            cx: "{home.bag_anchor.x + 0.4:.2}",
                                            cy: "{home.bag_anchor.y - 6.8:.2}",
                                            r: "2.6",
                                            fill: "#ffca3a",
                                        }
                                        rect {
                                            x: "{home.bag_anchor.x - 6.4:.2}",
                                            y: "{home.bag_anchor.y - 6.6:.2}",
                                            width: "12.8",
                                            height: "10.6",
                                            rx: "2.0",
                                            fill: "url(#suki-bag-3d)",
                                        }
                                        path {
                                            d: "M {home.bag_anchor.x - 3.6:.2} {home.bag_anchor.y - 6.6:.2} Q {home.bag_anchor.x:.2} {home.bag_anchor.y - 12.6:.2} {home.bag_anchor.x + 3.6:.2} {home.bag_anchor.y - 6.6:.2}",
                                            fill: "none",
                                            stroke: "#5c2a3a",
                                            stroke_width: "1.6",
                                        }
                                        circle {
                                            cx: "{home.bag_anchor.x:.2}",
                                            cy: "{home.bag_anchor.y - 1.4:.2}",
                                            r: "2.4",
                                            fill: "#fff9f0",
                                        }
                                        circle {
                                            cx: "{home.bag_anchor.x:.2}",
                                            cy: "{home.bag_anchor.y - 1.4:.2}",
                                            r: "1.3",
                                            fill: "#1a6a4d",
                                        }
                                    }

                                    // Dismounted 3D Suki Rider stepping up to the porch steps to hand over the order
                                    g { class: "splash-rider-dismount",
                                        // Ground contact shadow on the stone walkway / step
                                        ellipse {
                                            cx: "{home.rider_handoff_anchor.x - 1.0:.2}",
                                            cy: "{home.rider_handoff_anchor.y + 1.2:.2}",
                                            rx: "8.5",
                                            ry: "3.6",
                                            fill: "#12141c",
                                            opacity: "0.48",
                                        }
                                        // Standing 3D rider legs stepping up toward the porch
                                        path {
                                            d: "M {home.rider_handoff_anchor.x + 0.5:.2} {home.rider_handoff_anchor.y - 12.0:.2} L {home.rider_handoff_anchor.x + 3.2:.2} {home.rider_handoff_anchor.y - 2.6:.2} L {home.rider_handoff_anchor.x + 0.2:.2} {home.rider_handoff_anchor.y - 2.0:.2} L {home.rider_handoff_anchor.x - 1.6:.2} {home.rider_handoff_anchor.y - 11.8:.2} Z",
                                            fill: "#1d2734",
                                        }
                                        path {
                                            d: "M {home.rider_handoff_anchor.x - 4.2:.2} {home.rider_handoff_anchor.y - 12.2:.2} L {home.rider_handoff_anchor.x - 4.8:.2} {home.rider_handoff_anchor.y - 0.8:.2} L {home.rider_handoff_anchor.x - 1.4:.2} {home.rider_handoff_anchor.y - 0.4:.2} L {home.rider_handoff_anchor.x - 0.6:.2} {home.rider_handoff_anchor.y - 11.8:.2} Z",
                                            fill: "url(#suki-pants-3d)",
                                        }
                                        // 3D Sneakers with crisp white midsole
                                        ellipse { cx: "{home.rider_handoff_anchor.x + 2.4:.2}", cy: "{home.rider_handoff_anchor.y - 1.8:.2}", rx: "3.2", ry: "1.4", fill: "#282127" }
                                        line {
                                            x1: "{home.rider_handoff_anchor.x - 0.2:.2}",
                                            y1: "{home.rider_handoff_anchor.y - 1.2:.2}",
                                            x2: "{home.rider_handoff_anchor.x + 4.8:.2}",
                                            y2: "{home.rider_handoff_anchor.y - 1.6:.2}",
                                            stroke: "#ebe5dc",
                                            stroke_width: "1.1",
                                            stroke_linecap: "round",
                                        }
                                        ellipse { cx: "{home.rider_handoff_anchor.x - 2.8:.2}", cy: "{home.rider_handoff_anchor.y - 0.2:.2}", rx: "3.4", ry: "1.5", fill: "url(#suki-shoe-3d)" }
                                        line {
                                            x1: "{home.rider_handoff_anchor.x - 5.6:.2}",
                                            y1: "{home.rider_handoff_anchor.y + 0.5:.2}",
                                            x2: "{home.rider_handoff_anchor.x - 0.2:.2}",
                                            y2: "{home.rider_handoff_anchor.y + 0.2:.2}",
                                            stroke: "#ebe5dc",
                                            stroke_width: "1.15",
                                            stroke_linecap: "round",
                                        }
                                        // Far right arm extending up-right holding the Suki bag
                                        path {
                                            d: "M {home.rider_handoff_anchor.x + 3.0:.2} {home.rider_handoff_anchor.y - 21.5:.2} L {home.rider_handoff_anchor.x + 10.2:.2} {home.rider_handoff_anchor.y - 21.2:.2}",
                                            fill: "none",
                                            stroke: "#114a35",
                                            stroke_width: "3.8",
                                            stroke_linecap: "round",
                                        }
                                        circle { cx: "{home.rider_handoff_anchor.x + 10.8:.2}", cy: "{home.rider_handoff_anchor.y - 21.2:.2}", r: "1.9", fill: "#1d2129" }
                                        // Standing 3D Suki emerald jacket torso (back-3/4 angle facing the customer)
                                        path {
                                            d: "M {home.rider_handoff_anchor.x - 5.6:.2} {home.rider_handoff_anchor.y - 21.2:.2} C {home.rider_handoff_anchor.x - 3.0:.2} {home.rider_handoff_anchor.y - 24.4:.2}, {home.rider_handoff_anchor.x + 2.8:.2} {home.rider_handoff_anchor.y - 24.2:.2}, {home.rider_handoff_anchor.x + 4.8:.2} {home.rider_handoff_anchor.y - 21.0:.2} L {home.rider_handoff_anchor.x + 3.6:.2} {home.rider_handoff_anchor.y - 11.4:.2} C {home.rider_handoff_anchor.x + 0.4:.2} {home.rider_handoff_anchor.y - 10.4:.2}, {home.rider_handoff_anchor.x - 3.2:.2} {home.rider_handoff_anchor.y - 10.6:.2}, {home.rider_handoff_anchor.x - 5.0:.2} {home.rider_handoff_anchor.y - 12.0:.2} Z",
                                            fill: "url(#suki-jacket-3d)",
                                        }
                                        // Curved reflective back stripe + dark jacket collar
                                        path {
                                            d: "M {home.rider_handoff_anchor.x - 5.0:.2} {home.rider_handoff_anchor.y - 16.5:.2} C {home.rider_handoff_anchor.x - 2.0:.2} {home.rider_handoff_anchor.y - 15.6:.2}, {home.rider_handoff_anchor.x + 1.5:.2} {home.rider_handoff_anchor.y - 15.8:.2}, {home.rider_handoff_anchor.x + 4.0:.2} {home.rider_handoff_anchor.y - 17.0:.2}",
                                            fill: "none",
                                            stroke: "#e3faed",
                                            stroke_width: "1.6",
                                            stroke_linecap: "round",
                                            opacity: "0.88",
                                        }
                                        ellipse {
                                            cx: "{home.rider_handoff_anchor.x - 0.2:.2}",
                                            cy: "{home.rider_handoff_anchor.y - 23.6:.2}",
                                            rx: "3.4",
                                            ry: "1.4",
                                            fill: "#11382a",
                                        }
                                        // Shaded neck + 3D golden aerodynamic motorcycle helmet facing up-right
                                        rect {
                                            x: "{home.rider_handoff_anchor.x - 1.8:.2}",
                                            y: "{home.rider_handoff_anchor.y - 26.2:.2}",
                                            width: "3.4",
                                            height: "3.0",
                                            rx: "1",
                                            fill: "url(#suki-skin-3d)",
                                        }
                                        path {
                                            d: "M {home.rider_handoff_anchor.x - 6.2:.2} {home.rider_handoff_anchor.y - 27.6:.2} C {home.rider_handoff_anchor.x - 6.4:.2} {home.rider_handoff_anchor.y - 33.4:.2}, {home.rider_handoff_anchor.x - 2.0:.2} {home.rider_handoff_anchor.y - 35.6:.2}, {home.rider_handoff_anchor.x + 2.4:.2} {home.rider_handoff_anchor.y - 34.4:.2} C {home.rider_handoff_anchor.x + 5.4:.2} {home.rider_handoff_anchor.y - 33.0:.2}, {home.rider_handoff_anchor.x + 5.6:.2} {home.rider_handoff_anchor.y - 28.4:.2}, {home.rider_handoff_anchor.x + 3.2:.2} {home.rider_handoff_anchor.y - 26.2:.2} C {home.rider_handoff_anchor.x - 0.4:.2} {home.rider_handoff_anchor.y - 25.0:.2}, {home.rider_handoff_anchor.x - 4.4:.2} {home.rider_handoff_anchor.y - 25.6:.2}, {home.rider_handoff_anchor.x - 6.2:.2} {home.rider_handoff_anchor.y - 27.6:.2} Z",
                                            fill: "url(#suki-helmet-3d)",
                                        }
                                        // Glossy specular dome glint & lower black helmet trim
                                        ellipse {
                                            cx: "{home.rider_handoff_anchor.x - 2.4:.2}",
                                            cy: "{home.rider_handoff_anchor.y - 32.0:.2}",
                                            rx: "2.8",
                                            ry: "1.4",
                                            fill: "#ffffff",
                                            opacity: "0.7",
                                        }
                                        path {
                                            d: "M {home.rider_handoff_anchor.x - 5.8:.2} {home.rider_handoff_anchor.y - 27.2:.2} C {home.rider_handoff_anchor.x - 3.0:.2} {home.rider_handoff_anchor.y - 25.6:.2}, {home.rider_handoff_anchor.x + 0.6:.2} {home.rider_handoff_anchor.y - 25.6:.2}, {home.rider_handoff_anchor.x + 3.2:.2} {home.rider_handoff_anchor.y - 26.8:.2}",
                                            fill: "none",
                                            stroke: "#1f222a",
                                            stroke_width: "1.25",
                                            stroke_linecap: "round",
                                        }
                                        // Edge of curved smoked visor peeking on the right side facing customer
                                        path {
                                            d: "M {home.rider_handoff_anchor.x + 2.6:.2} {home.rider_handoff_anchor.y - 32.0:.2} C {home.rider_handoff_anchor.x + 4.8:.2} {home.rider_handoff_anchor.y - 31.4:.2}, {home.rider_handoff_anchor.x + 5.2:.2} {home.rider_handoff_anchor.y - 28.6:.2}, {home.rider_handoff_anchor.x + 3.2:.2} {home.rider_handoff_anchor.y - 27.6:.2} Z",
                                            fill: "url(#suki-visor-3d)",
                                        }
                                        // Near left arm extending up-right to hand over the Suki bag
                                        path {
                                            d: "M {home.rider_handoff_anchor.x - 3.4:.2} {home.rider_handoff_anchor.y - 20.5:.2} L {home.rider_handoff_anchor.x + 1.2:.2} {home.rider_handoff_anchor.y - 17.4:.2} L {home.rider_handoff_anchor.x + 7.2:.2} {home.rider_handoff_anchor.y - 19.8:.2}",
                                            fill: "none",
                                            stroke: "url(#suki-sleeve-3d)",
                                            stroke_width: "4.0",
                                            stroke_linecap: "round",
                                            stroke_linejoin: "round",
                                        }
                                        circle { cx: "{home.rider_handoff_anchor.x - 2.6:.2}", cy: "{home.rider_handoff_anchor.y - 19.8:.2}", r: "1.2", fill: "#ffd166", opacity: "0.9" }
                                        circle { cx: "{home.rider_handoff_anchor.x + 7.8:.2}", cy: "{home.rider_handoff_anchor.y - 20.0:.2}", r: "2.1", fill: "#1f232c" }
                                    }

                                    // Glossy 3D emerald checkmark pin popping above the house roof on delivery
                                    g { class: "splash-delivered-pin",
                                        circle {
                                            class: "splash-delivered-halo",
                                            cx: "{home.delivered_pin_anchor.x:.2}",
                                            cy: "{home.delivered_pin_anchor.y:.2}",
                                            r: "24",
                                            fill: "#34d399",
                                            opacity: "0.24",
                                        }
                                        path {
                                            d: "M {home.delivered_pin_anchor.x:.2} {home.delivered_pin_anchor.y + 19.5:.2} L {home.delivered_pin_anchor.x - 6.0:.2} {home.delivered_pin_anchor.y + 9.0:.2} L {home.delivered_pin_anchor.x + 6.0:.2} {home.delivered_pin_anchor.y + 9.0:.2} Z",
                                            fill: "#14573e",
                                        }
                                        circle {
                                            cx: "{home.delivered_pin_anchor.x:.2}",
                                            cy: "{home.delivered_pin_anchor.y:.2}",
                                            r: "15",
                                            fill: "url(#suki-pin-3d)",
                                            stroke: "#ffffff",
                                            stroke_width: "2.4",
                                        }
                                        // 3D top specular highlight on the glossy badge
                                        ellipse {
                                            cx: "{home.delivered_pin_anchor.x - 3.5:.2}",
                                            cy: "{home.delivered_pin_anchor.y - 6.5:.2}",
                                            rx: "5.2",
                                            ry: "2.6",
                                            fill: "#ffffff",
                                            opacity: "0.35",
                                        }
                                        path {
                                            d: "M {home.delivered_pin_anchor.x - 6.0:.2} {home.delivered_pin_anchor.y + 0.5:.2} L {home.delivered_pin_anchor.x - 1.5:.2} {home.delivered_pin_anchor.y + 5.0:.2} L {home.delivered_pin_anchor.x + 6.8:.2} {home.delivered_pin_anchor.y - 4.8:.2}",
                                            fill: "none",
                                            stroke: "#ffffff",
                                            stroke_width: "2.8",
                                            stroke_linecap: "round",
                                            stroke_linejoin: "round",
                                        }
                                    }
                                }
                            }
                        }

                        // 3D Golden-hour streetlamps along the sidewalk with volumetric light cones
                        for lamp in scene.street_lamps.iter() {
                            g { key: "{lamp.key}",
                                polygon { points: "{lamp.base_plinth.side}", fill: "#343742" }
                                polygon { points: "{lamp.base_plinth.front}", fill: "#525766" }
                                polygon { points: "{lamp.base_plinth.top}", fill: "#707687" }
                                // Slender metallic 3D pole + cantilevered arm
                                line {
                                    x1: "{lamp.pole_bottom.x:.2}",
                                    y1: "{lamp.pole_bottom.y:.2}",
                                    x2: "{lamp.pole_top.x:.2}",
                                    y2: "{lamp.pole_top.y:.2}",
                                    stroke: "#363b47",
                                    stroke_width: "3.0",
                                    stroke_linecap: "round",
                                }
                                line {
                                    x1: "{lamp.pole_bottom.x - 0.6:.2}",
                                    y1: "{lamp.pole_bottom.y:.2}",
                                    x2: "{lamp.pole_top.x - 0.6:.2}",
                                    y2: "{lamp.pole_top.y:.2}",
                                    stroke: "#878fa3",
                                    stroke_width: "0.8",
                                    opacity: "0.7",
                                }
                                line {
                                    x1: "{lamp.pole_top.x:.2}",
                                    y1: "{lamp.pole_top.y:.2}",
                                    x2: "{lamp.arm_tip.x:.2}",
                                    y2: "{lamp.arm_tip.y:.2}",
                                    stroke: "#363b47",
                                    stroke_width: "2.4",
                                    stroke_linecap: "round",
                                }
                                // Soft volumetric downward amber light cone
                                polygon {
                                    points: "{lamp.light_cone}",
                                    fill: "url(#suki-lamp-cone)",
                                    filter: "url(#suki-soft-shadow)",
                                }
                                // Luminaire fixture + warm glowing bulb halo
                                circle {
                                    cx: "{lamp.bulb_pos.x:.2}",
                                    cy: "{lamp.bulb_pos.y:.2}",
                                    r: "10",
                                    fill: "url(#suki-porch-glow)",
                                    opacity: "0.75",
                                }
                                ellipse {
                                    cx: "{lamp.bulb_pos.x:.2}",
                                    cy: "{lamp.bulb_pos.y - 1.2:.2}",
                                    rx: "4.6",
                                    ry: "2.2",
                                    fill: "#282c36",
                                }
                                ellipse {
                                    cx: "{lamp.bulb_pos.x:.2}",
                                    cy: "{lamp.bulb_pos.y + 0.5:.2}",
                                    rx: "3.4",
                                    ry: "1.8",
                                    fill: "#fff9db",
                                }
                            }
                        }
                    }

                    // Volumetric LED scooter headlight beam sweeping over the dark asphalt road
                    g { class: "splash-headlight-beam",
                        polygon { points: "{scene.headlight_outer}", fill: "url(#suki-headlight-outer)" }
                        polygon { points: "{scene.headlight_inner}", fill: "url(#suki-headlight-inner)" }
                    }

                    // Glowing holographic route chevron ahead of scooter (active in Cruising, fades on arrival)
                    g { class: "splash-route-arrow",
                        polygon { points: "{scene.route_trail_2}", fill: "#ffc845", opacity: "0.35" }
                        polygon { points: "{scene.route_trail_1}", fill: "#ffc845", opacity: "0.62" }
                        polygon { points: "{scene.route_arrow_glow}", fill: "#ffe27a", opacity: "0.52", filter: "url(#suki-glow-blur)" }
                        polygon { points: "{scene.route_arrow_main}", fill: "#f7bc2f" }
                        polygon { points: "{scene.route_arrow_core}", fill: "#fff9de" }
                    }

                    // Hero 3D Sculpted Suki Delivery Scooter + Rider (centered on the dark asphalt lane)
                    g { class: "splash-scooter-unit",
                        // Long directional golden-hour cast shadow on the asphalt road
                        ellipse {
                            class: "splash-scooter-cast-shadow",
                            cx: "184",
                            cy: "397",
                            rx: "44",
                            ry: "17",
                            fill: "#0b0d14",
                            opacity: "0.48",
                            filter: "url(#suki-soft-shadow)",
                        }
                        // Crisp dark ambient-occlusion contact shadow directly under the scooter tires
                        ellipse {
                            class: "splash-scooter-shadow",
                            cx: "194",
                            cy: "389",
                            rx: "34",
                            ry: "12.5",
                            fill: "#0a0c12",
                            opacity: "0.72",
                        }
                        // Ruby LED taillight asphalt reflection (flares brightly when braking at HOME!)
                        ellipse {
                            class: "splash-brake-glow",
                            cx: "152",
                            cy: "374",
                            rx: "22",
                            ry: "11",
                            fill: "url(#suki-taillight-glow)",
                        }

                        g { class: "splash-scooter-bob",
                            // Chrome exhaust muffler tucked beside rear wheel
                            path {
                                d: "M 162 371 L 179 378 L 177 382 L 160 375 Z",
                                fill: "#7d8596",
                                stroke: "#282c36",
                                stroke_width: "0.8",
                            }
                            line {
                                x1: "163",
                                y1: "372",
                                x2: "177",
                                y2: "378",
                                stroke: "#d9e0ed",
                                stroke_width: "1",
                                opacity: "0.8",
                            }

                            // Rear 3D shaded rubber tire & metallic alloy rim
                            g { class: "splash-wheel",
                                ellipse { cx: "173", cy: "375", rx: "11", ry: "13.5", fill: "url(#suki-tire-3d)" }
                                ellipse { cx: "174.2", cy: "375", rx: "6.0", ry: "7.4", fill: "#9da5b5" }
                                ellipse { cx: "174.5", cy: "375", rx: "4.0", ry: "5.0", fill: "#383e4a" }
                                circle { cx: "174.5", cy: "375", r: "2.0", fill: "#dce2ee" }
                            }

                            // Rear rack + 3D insulated Suki delivery box with metallic latches & safety reflector
                            polygon { points: "{scene.delivery_box.side}", fill: "#1a0e14" }
                            polygon { points: "{scene.delivery_box.front}", fill: "#3a1d2b" }
                            polygon { points: "{scene.delivery_box.top}", fill: "#592f42" }
                            polygon { points: "{scene.delivery_box_lid.side}", fill: "#24131c" }
                            polygon { points: "{scene.delivery_box_lid.front}", fill: "#522b3d" }
                            polygon { points: "{scene.delivery_box_lid.top}", fill: "#754159" }
                            // Glowing safety reflector strip along lower side of box
                            polygon { points: "{scene.delivery_reflector}", fill: "#ffbe42", opacity: "0.88" }
                            circle {
                                cx: "{scene.delivery_badge_center.x:.2}",
                                cy: "{scene.delivery_badge_center.y:.2}",
                                r: "4.8",
                                fill: "#1a6a4d",
                                stroke: "#fff7e8",
                                stroke_width: "0.9",
                            }
                            circle {
                                cx: "{scene.delivery_badge_center.x:.2}",
                                cy: "{scene.delivery_badge_center.y:.2}",
                                r: "2.1",
                                fill: "#ffd166",
                            }

                            // Glowing ruby LED taillight lens on rear cowling
                            ellipse { cx: "163.5", cy: "362", rx: "3.2", ry: "2.2", fill: "#ff4747" }
                            circle { cx: "163.5", cy: "362", r: "1.4", fill: "#ffd6d6" }

                            // 3D sculpted metallic gold scooter rear body shell with specular highlight
                            path {
                                d: "M 164 364 C 166 349, 185 347, 199 358 L 211 367 C 214 372, 207 379, 198 378 L 176 373 C 167 372, 163 368, 164 364 Z",
                                fill: "url(#suki-scooter-gold)",
                            }
                            // Glossy clearcoat reflection ribbon along upper flank
                            path {
                                d: "M 169 358 C 175 352, 187 353, 196 360",
                                fill: "none",
                                stroke: "#fff6cc",
                                stroke_width: "2.1",
                                stroke_linecap: "round",
                                opacity: "0.75",
                            }
                            // Textured dark rubber footwell deck
                            polygon {
                                points: "184,368 206,379 214,374 192,363",
                                fill: "#282229",
                            }
                            // Contoured dark leather rider saddle with stitch highlight
                            path {
                                d: "M 176 352 C 181 344, 196 345, 202 354 C 198 359, 185 359, 176 352 Z",
                                fill: "#241d22",
                            }
                            path {
                                d: "M 181 349 C 187 346, 194 348, 198 352",
                                fill: "none",
                                stroke: "#5c5259",
                                stroke_width: "1.1",
                                stroke_linecap: "round",
                            }

                            // Anatomically sculpted 3D Delivery Rider
                            g { class: "splash-rider",
                                // Far leg & sneaker (depth layer behind front fairing/leg)
                                path {
                                    d: "M 193 349 C 200 350, 207 353, 209 358 L 208 369 L 202 368 L 202 359 L 193 355 Z",
                                    fill: "#17202b",
                                }
                                path {
                                    d: "M 201 367 L 211 367 C 213 368, 213 371, 210 372 L 201 371 Z",
                                    fill: "#262226",
                                }

                                // Far arm reaching across to the far handlebar grip (depth layer behind torso)
                                path {
                                    d: "M 201 334 C 206 335, 211 339, 215 342 L 222 340 L 222 344 L 213 346 C 209 346, 204 343, 200 340 Z",
                                    fill: "#104531",
                                }
                                // Far gloved hand gripping far right handlebar
                                ellipse { cx: "222.5", cy: "341.8", rx: "2.8", ry: "2.2", fill: "#1b1d24" }

                                // Rider contact shadow cast onto the leather scooter saddle
                                ellipse {
                                    cx: "189",
                                    cy: "354",
                                    rx: "10.5",
                                    ry: "3.6",
                                    fill: "#0d0a0d",
                                    opacity: "0.55",
                                }

                                // Near leg: anatomically contoured thigh, bent knee, tapered shin & trouser cuff
                                path {
                                    d: "M 183 348 C 187 346, 195 348, 202 353 C 205 355, 206 359, 204 363 L 199 372 L 192 371 L 196 361 C 191 359, 185 356, 182 352 Z",
                                    fill: "url(#suki-pants-3d)",
                                }
                                // Sunlit upper thigh ridge & knee crease highlight
                                path {
                                    d: "M 187 349 C 193 350, 199 353, 202 357",
                                    fill: "none",
                                    stroke: "#6a7e94",
                                    stroke_width: "1.6",
                                    stroke_linecap: "round",
                                    opacity: "0.65",
                                }
                                path {
                                    d: "M 196 361 L 201 359",
                                    fill: "none",
                                    stroke: "#111720",
                                    stroke_width: "1.0",
                                    stroke_linecap: "round",
                                    opacity: "0.75",
                                }
                                // Trouser hem cuff
                                path {
                                    d: "M 192 370.5 L 199.5 371.5",
                                    fill: "none",
                                    stroke: "#121821",
                                    stroke_width: "1.4",
                                    stroke_linecap: "round",
                                }
                                // 3D Sculpted sneaker / riding boot planted firmly on the scooter footboard
                                path {
                                    d: "M 191.5 371.5 C 192 370, 196 370, 199.5 371.2 L 204.2 373.4 C 206 374.4, 205.8 376.4, 203.2 376.8 L 193 375.8 C 191 375.4, 190.8 373, 191.5 371.5 Z",
                                    fill: "url(#suki-shoe-3d)",
                                }
                                // Cushioned white midsole rim & toe highlight
                                path {
                                    d: "M 191.8 374.8 L 203.8 375.8",
                                    fill: "none",
                                    stroke: "#ebe5dc",
                                    stroke_width: "1.45",
                                    stroke_linecap: "round",
                                }
                                path {
                                    d: "M 199.5 372.2 L 203.2 373.8",
                                    fill: "none",
                                    stroke: "#8f828c",
                                    stroke_width: "0.9",
                                    stroke_linecap: "round",
                                    opacity: "0.7",
                                }

                                // Anatomically contoured 3D Torso (forward-leaning Suki emerald delivery jacket)
                                path {
                                    d: "M 182.5 349 C 181 341, 184 333, 191 330.5 C 196.5 329, 202.5 331, 204.5 336 C 205.5 341, 202.5 348.5, 199 352.5 C 193 354.8, 186 353.5, 182.5 349 Z",
                                    fill: "url(#suki-jacket-3d)",
                                }
                                // Sunlit upper back & shoulder rim highlight
                                path {
                                    d: "M 185 337 C 187.5 332.5, 193.5 330.5, 199 332",
                                    fill: "none",
                                    stroke: "#80e5b6",
                                    stroke_width: "1.5",
                                    stroke_linecap: "round",
                                    opacity: "0.55",
                                }
                                // Jacket back panel seam & curved 3D reflective safety stripe wrapping the torso
                                path {
                                    d: "M 182.8 342.5 C 187.5 344.2, 194.5 345, 201 343.8",
                                    fill: "none",
                                    stroke: "#e3faed",
                                    stroke_width: "1.8",
                                    stroke_linecap: "round",
                                    opacity: "0.88",
                                }
                                // Subtle dark jacket waist hem & side fold shadow
                                path {
                                    d: "M 183 349.2 C 188 352.2, 194.5 352.8, 199 351.8",
                                    fill: "none",
                                    stroke: "#09261b",
                                    stroke_width: "1.5",
                                    stroke_linecap: "round",
                                }
                                // Structured dark stand-up jacket collar
                                path {
                                    d: "M 192.5 330.5 C 196 329, 200.5 329.8, 202.5 332 C 200 333.8, 194.5 333.4, 192.5 330.5 Z",
                                    fill: "#11382a",
                                }

                                // Neck + shaded jawline & cheek contour beneath the helmet
                                path {
                                    d: "M 194.5 327.5 L 200 327.5 L 200.8 331.5 C 198.5 332.5, 195.5 332, 194.5 330.5 Z",
                                    fill: "url(#suki-skin-3d)",
                                }
                                // Cast shadow from helmet jaw onto neck
                                path {
                                    d: "M 194.8 328.2 L 200.4 328.4 L 200.6 330 L 194.6 329.8 Z",
                                    fill: "#4a2a1c",
                                    opacity: "0.45",
                                }
                                // Realistic 3/4 human lower face, jawline, chin & ear contour
                                path {
                                    d: "M 196.5 322 C 200.5 321.5, 204.8 323, 205.4 326 C 205.6 328.2, 203.2 329.6, 199.8 329.2 C 197.4 328.8, 195.8 326.8, 196.5 322 Z",
                                    fill: "url(#suki-skin-3d)",
                                }
                                // Subtle jaw/chin strap holding the helmet
                                path {
                                    d: "M 197.5 325.2 L 200.2 329.2",
                                    fill: "none",
                                    stroke: "#23262e",
                                    stroke_width: "1.1",
                                    stroke_linecap: "round",
                                }

                                // Sculpted 3D Aerodynamic Motorcycle Helmet
                                path {
                                    d: "M 189.2 324.2 C 188.2 317.8, 192.2 312.5, 198.4 312.2 C 204.2 312, 207.8 315.8, 207.6 321.2 C 207.4 324.2, 205.5 326, 203 326.2 L 198.5 325.2 C 196.8 326.8, 192.2 327.2, 189.2 324.2 Z",
                                    fill: "url(#suki-helmet-3d)",
                                }
                                // Lower matte-black rubber helmet trim & neck roll
                                path {
                                    d: "M 189.4 324 C 192 326.8, 196.2 326.8, 198.5 325",
                                    fill: "none",
                                    stroke: "#1f222a",
                                    stroke_width: "1.35",
                                    stroke_linecap: "round",
                                }
                                // Subtle racing ridge vent along crown of helmet
                                path {
                                    d: "M 193.5 313.8 C 197 312.4, 201.5 313, 204.2 315.2",
                                    fill: "none",
                                    stroke: "#9e5c09",
                                    stroke_width: "1.0",
                                    stroke_linecap: "round",
                                    opacity: "0.55",
                                }
                                // Glossy 3D spherical clearcoat highlight on top-left dome
                                ellipse {
                                    cx: "194.5",
                                    cy: "316.5",
                                    rx: "3.8",
                                    ry: "1.8",
                                    transform: "rotate(-18 194.5 316.5)",
                                    fill: "#ffffff",
                                    opacity: "0.72",
                                }
                                // Panoramic curved smoked-glass visor wrapping the front 3D shell
                                path {
                                    d: "M 199.2 317.8 C 203.2 317.2, 206.8 318.2, 207.8 320.5 C 208 322.8, 207.2 325, 204.8 325.6 C 202.2 326, 199.8 325.2, 198.8 323.2 C 198.2 321.2, 198.4 319.2, 199.2 317.8 Z",
                                    fill: "url(#suki-visor-3d)",
                                    stroke: "#151921",
                                    stroke_width: "0.7",
                                }
                                // Glossy diagonal sky/sun reflection across curved visor glass
                                path {
                                    d: "M 200.5 319.2 C 202.8 318.8, 205.2 319.4, 206.4 320.8",
                                    fill: "none",
                                    stroke: "#bfe3ff",
                                    stroke_width: "1.2",
                                    stroke_linecap: "round",
                                    opacity: "0.78",
                                }
                                path {
                                    d: "M 200.2 322.6 C 202 323.4, 204 323.6, 205.6 323.2",
                                    fill: "none",
                                    stroke: "#ffe099",
                                    stroke_width: "0.75",
                                    stroke_linecap: "round",
                                    opacity: "0.45",
                                }

                                // Subtle cast shadow of near arm onto the rider's torso
                                path {
                                    d: "M 190 338 L 196 347 L 204 349",
                                    fill: "none",
                                    stroke: "#082419",
                                    stroke_width: "4.6",
                                    stroke_linecap: "round",
                                    stroke_linejoin: "round",
                                    opacity: "0.4",
                                }

                                // Near Arm (foreground 3D sculpted shoulder, upper arm, elbow bend & tapered forearm)
                                path {
                                    d: "M 189.2 334.5 C 191.5 332.2, 195.8 333.2, 196.8 336.5 L 199 343.2 L 207.2 345.2 C 208.2 346.2, 207.6 349.2, 206 349.6 L 196 348 C 193.5 347.5, 192 345.8, 191 343.2 L 188.5 338.2 C 187.8 336.5, 188.2 335.2, 189.2 334.5 Z",
                                    fill: "url(#suki-sleeve-3d)",
                                }
                                // Sunlit deltoid & forearm specular edge highlight
                                path {
                                    d: "M 190.5 334.8 C 193.2 334.5, 195.2 336.8, 196.5 341.8 L 205.5 345.6",
                                    fill: "none",
                                    stroke: "#85e8ba",
                                    stroke_width: "1.15",
                                    stroke_linecap: "round",
                                    opacity: "0.55",
                                }
                                // Subtle golden Suki rider shoulder patch
                                circle { cx: "192.6", cy: "338.2", r: "1.5", fill: "#ffd166", opacity: "0.9" }
                                // Elbow fabric crease
                                path {
                                    d: "M 195.2 344.2 L 198.2 343.6",
                                    fill: "none",
                                    stroke: "#0c3324",
                                    stroke_width: "0.9",
                                    stroke_linecap: "round",
                                }
                                // Dark armored riding glove wrapping the near left handlebar grip
                                path {
                                    d: "M 205.4 345.2 C 207.5 344.4, 210.5 345.4, 211 347.6 C 211.2 349.4, 209.2 350.6, 206.8 350.2 C 205.2 349.8, 204.5 347, 205.4 345.2 Z",
                                    fill: "#1f232c",
                                    stroke: "#0e1015",
                                    stroke_width: "0.6",
                                }
                                // Knuckle highlight on riding glove
                                line {
                                    x1: "207",
                                    y1: "346.4",
                                    x2: "209.6",
                                    y2: "347.2",
                                    stroke: "#6c768a",
                                    stroke_width: "0.9",
                                    stroke_linecap: "round",
                                }
                            }

                            // 3D Sculpted front fairing shield, chrome fork & bright LED headlight
                            path {
                                d: "M 205 369 L 210 346 C 213 341, 223 343, 224 350 L 222 374 C 217 377, 209 375, 205 369 Z",
                                fill: "url(#suki-scooter-fairing)",
                            }
                            path {
                                d: "M 213 347 L 220 350 L 218 370 L 211 367 Z",
                                fill: "#fff4c2",
                                opacity: "0.52",
                            }
                            // Front telescopic fork tube
                            line {
                                x1: "216",
                                y1: "373",
                                x2: "218",
                                y2: "385",
                                stroke: "#c4cbd9",
                                stroke_width: "2.4",
                                stroke_linecap: "round",
                            }
                            // Glowing LED headlight lens + warm bloom
                            circle {
                                cx: "224.5",
                                cy: "351",
                                r: "9",
                                fill: "url(#suki-porch-glow)",
                                opacity: "0.9",
                            }
                            ellipse { cx: "223.5", cy: "351", rx: "3.8", ry: "4.8", fill: "#ffffff" }
                            // True 3D isometric handlebars running across the steering stem (`-v` far to `+v` near)
                            path {
                                d: "M 207 347.8 L 216 344.2 L 223.5 341.4",
                                fill: "none",
                                stroke: "#23262e",
                                stroke_width: "3.2",
                                stroke_linecap: "round",
                                stroke_linejoin: "round",
                            }
                            // Chrome handlebar stem cap & twin rear-view mirrors
                            circle { cx: "216", cy: "344.2", r: "2.0", fill: "#5a6273" }
                            line { x1: "212", y1: "345.5", x2: "209.5", y2: "338.5", stroke: "#757e91", stroke_width: "1.1" }
                            ellipse { cx: "208.5", cy: "337.5", rx: "2.8", ry: "1.7", fill: "#282e3b", stroke: "#b8c2d4", stroke_width: "0.7" }
                            line { x1: "220.5", y1: "342.5", x2: "221.5", y2: "336.5", stroke: "#5e6778", stroke_width: "1.0" }
                            ellipse { cx: "222", cy: "335.5", rx: "2.4", ry: "1.5", fill: "#232833", stroke: "#9aa4b8", stroke_width: "0.6" }
                            // Front 3D shaded rubber tire & alloy rim
                            g { class: "splash-wheel",
                                ellipse { cx: "217", cy: "386", rx: "11", ry: "13.5", fill: "url(#suki-tire-3d)" }
                                ellipse { cx: "218.2", cy: "386", rx: "6.0", ry: "7.4", fill: "#9da5b5" }
                                ellipse { cx: "218.5", cy: "386", rx: "4.0", ry: "5.0", fill: "#383e4a" }
                                circle { cx: "218.5", cy: "386", r: "2.0", fill: "#dce2ee" }
                            }
                            // Sculpted metallic front fender
                            path {
                                d: "M 209 376 C 214 370, 225 372, 228 381 C 221 378, 213 378, 209 376 Z",
                                fill: "url(#suki-scooter-gold)",
                            }
                        }
                    }

                    // Foreground 3D tropical trees & neighborhood blocks across the dark asphalt avenue
                    g { class: "splash-world-scroll",
                        for tree in scene.street_trees.iter() {
                            g { key: "{tree.key}",
                                ellipse {
                                    cx: "{tree.shadow_center.x:.2}",
                                    cy: "{tree.shadow_center.y:.2}",
                                    rx: "19",
                                    ry: "10.5",
                                    fill: "#0e1018",
                                    opacity: "0.4",
                                }
                                line {
                                    x1: "{tree.trunk_base.x:.2}",
                                    y1: "{tree.trunk_base.y:.2}",
                                    x2: "{tree.trunk_top.x:.2}",
                                    y2: "{tree.trunk_top.y:.2}",
                                    stroke: "#5c4030",
                                    stroke_width: "4.4",
                                    stroke_linecap: "round",
                                }
                                ellipse {
                                    cx: "{tree.canopy_center.x - 6.0:.2}",
                                    cy: "{tree.canopy_center.y + 3.0:.2}",
                                    rx: "15",
                                    ry: "11",
                                    fill: "url(#suki-canopy-3d)",
                                }
                                ellipse {
                                    cx: "{tree.canopy_center.x + 7.0:.2}",
                                    cy: "{tree.canopy_center.y + 2.0:.2}",
                                    rx: "13.5",
                                    ry: "10",
                                    fill: "url(#suki-canopy-3d)",
                                }
                                ellipse {
                                    cx: "{tree.canopy_center.x:.2}",
                                    cy: "{tree.canopy_center.y - 6.0:.2}",
                                    rx: "13",
                                    ry: "9.5",
                                    fill: "url(#suki-canopy-3d)",
                                }
                            }
                        }

                        for block in scene.near_blocks.iter() {
                            g { key: "{block.key}",
                                polygon { points: "{block.shadow}", fill: "#131620", opacity: "0.4" }
                                polygon { points: "{block.body.side}", fill: "url(#suki-block-side)" }
                                polygon { points: "{block.body.front}", fill: "url(#suki-block-front)" }
                                polygon { points: "{block.body.top}", fill: "url(#suki-block-top)" }
                                polygon { points: "{block.roof_recess}", fill: "#9e948c", opacity: "0.55" }
                                for (w_idx, (w_pts, lit)) in block.windows.iter().enumerate() {
                                    polygon {
                                        key: "{block.key}-w-{w_idx}",
                                        points: "{w_pts}",
                                        fill: if *lit { "url(#suki-window-warm)" } else { "#575c6e" },
                                        opacity: if *lit { "0.82" } else { "0.7" },
                                    }
                                }
                                if let (Some(rl), Some(rr)) = (&block.roof_slope_l, &block.roof_slope_r) {
                                    polygon { points: "{rr}", fill: "{block.roof_color_r}" }
                                    polygon { points: "{rl}", fill: "{block.roof_color_l}" }
                                }
                            }
                        }
                    }
                }

                // Cinematic golden-hour upper-left atmospheric sunlight sheen
                rect {
                    x: "0",
                    y: "0",
                    width: "390",
                    height: "844",
                    fill: "url(#suki-sun-atmosphere)",
                    pointer_events: "none",
                }
            }

            // Deep twilight-plum atmospheric brand veil & luminous Suki Davao lockup
            div { class: "splash-brand-veil",
                div { class: "splash-brand-lockup",
                    div { class: "splash-brand-icon-wrap",
                        img {
                            class: "splash-brand-icon",
                            src: asset!("/assets/suki-logo.png"),
                            alt: "",
                        }
                    }
                    h1 { class: "splash-wordmark",
                        "Suki"
                        span { class: "splash-wordmark-dot", "." }
                    }
                    p { class: "splash-subtitle", "DAVAO MARKET" }
                }
                p { class: "splash-tagline", "{status_text}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_project_preserves_origin_and_30_degree_slope() {
        let origin = Point2D { x: 200.0, y: 400.0 };
        let zero = iso_project(origin, 0.0, 0.0, 0.0);
        assert!((zero.x - origin.x).abs() < 1e-9);
        assert!((zero.y - origin.y).abs() < 1e-9);

        let forward = iso_project(origin, 100.0, 0.0, 0.0);
        let dx = forward.x - origin.x;
        let dy = forward.y - origin.y;
        let expected_tan_30 = 1.0 / 3.0_f64.sqrt();
        assert!(
            ((dy / dx) - expected_tan_30).abs() < 1e-9,
            "street axis must follow exact 30-degree isometric slope"
        );

        let elevated = iso_project(origin, 0.0, 0.0, 50.0);
        assert!((elevated.x - origin.x).abs() < 1e-9);
        assert!((elevated.y - (origin.y - 50.0)).abs() < 1e-9);
    }

    #[test]
    fn ray_cast_shadow_projects_diagonally_down_right_onto_ground_plane() {
        let base = iso_project(WORLD_ORIGIN, 0.0, 0.0, 0.0);
        let tip = cast_shadow_point(0.0, 0.0, 100.0, 0.0);
        assert!(
            tip.y > base.y,
            "golden-hour sun from upper-left must cast shadows downward across the street"
        );
        let box_shadow = cast_box_shadow(0.0, 50.0, -50.0, 0.0, 80.0, 0.0);
        assert_eq!(
            box_shadow.split_whitespace().count(),
            6,
            "convex box shadow polygon must emit 6 vertices"
        );
    }

    #[test]
    fn delivery_travel_vector_parks_destination_home_at_scooter_origin() {
        let start_stall = iso_project(WORLD_ORIGIN, 0.0, -54.0, 0.0);
        let destination_home = iso_project(WORLD_ORIGIN, DELIVERY_TRAVEL_U, -54.0, 0.0);
        let arrived_x = destination_home.x + DELIVERY_TRAVEL_DX;
        let arrived_y = destination_home.y + DELIVERY_TRAVEL_DY;
        assert!((arrived_x - start_stall.x).abs() < 1e-9);
        assert!((arrived_y - start_stall.y).abs() < 1e-9);
    }

    #[test]
    fn splash_phase_state_machine_completes_home_delivery_and_respects_restore() {
        assert_eq!(
            phase_for_elapsed(0, true, false, MIN_HOLD_MS),
            SplashPhase::AerialZoom
        );
        assert_eq!(
            phase_for_elapsed(ZOOM_TO_REVEAL_MS, true, false, MIN_HOLD_MS),
            SplashPhase::MountAndReveal
        );
        assert_eq!(
            phase_for_elapsed(REVEAL_TO_CRUISE_MS, true, false, MIN_HOLD_MS),
            SplashPhase::Cruising
        );
        assert_eq!(
            phase_for_elapsed(CRUISE_TO_DELIVERED_MS, true, false, MIN_HOLD_MS),
            SplashPhase::Delivered
        );

        // Must stay on Delivered past min hold if session restore is still running
        assert_eq!(
            phase_for_elapsed(MIN_HOLD_MS + 5_000, true, false, MIN_HOLD_MS),
            SplashPhase::Delivered
        );
        // Must not skip while session restore is still active
        assert_eq!(
            phase_for_elapsed(400, true, true, MIN_HOLD_MS),
            SplashPhase::AerialZoom
        );

        // Once restore finishes, completes delivery story unless user taps skip
        assert_eq!(
            phase_for_elapsed(CRUISE_TO_DELIVERED_MS + 200, false, false, MIN_HOLD_MS),
            SplashPhase::Delivered
        );
        assert_eq!(
            phase_for_elapsed(1_200, false, true, MIN_HOLD_MS),
            SplashPhase::Exiting
        );
        assert_eq!(
            phase_for_elapsed(MIN_HOLD_MS, false, false, MIN_HOLD_MS),
            SplashPhase::Exiting
        );

        assert!(!show_slow_network_hint(2_000, true));
        assert!(show_slow_network_hint(SLOW_NETWORK_HINT_MS, true));
        assert!(!show_slow_network_hint(SLOW_NETWORK_HINT_MS + 1_000, false));

        for visible in [
            SplashPhase::AerialZoom,
            SplashPhase::MountAndReveal,
            SplashPhase::Cruising,
            SplashPhase::Delivered,
            SplashPhase::Exiting,
        ] {
            assert!(
                shell_should_be_inert(visible),
                "app shell must stay inert while splash phase {visible:?} covers the viewport"
            );
        }
        assert!(
            !shell_should_be_inert(SplashPhase::Done),
            "app shell must become interactive once splash reaches Done"
        );
    }

    #[test]
    fn cold_launch_guard_only_plays_splash_on_first_open() {
        assert_eq!(initial_phase_for_launch(false), SplashPhase::AerialZoom);
        assert_eq!(initial_phase_for_launch(true), SplashPhase::Done);

        let local_flag = AtomicBool::new(false);
        assert!(
            claim_once_flag(&local_flag),
            "first cold launch must claim the splash"
        );
        assert!(
            !claim_once_flag(&local_flag),
            "subsequent mounts in the same process must skip the splash"
        );
        assert!(
            !claim_once_flag(&local_flag),
            "repeated calls must continue skipping the splash"
        );
    }

    #[test]
    fn splash_scene_includes_3d_lighting_road_details_and_destination_home() {
        let scene = SplashSceneGeometry::build();
        for expected in ["PRODUCE", "FRUITS", "SEAFOOD", "PALENGKE"] {
            assert!(
                scene.stalls.iter().any(|s| s.label == expected),
                "missing expected Davao stall {expected}"
            );
        }
        assert!(
            scene
                .stalls
                .iter()
                .any(|s| s.is_pickup_stall && s.label == "PRODUCE"),
            "scene must designate the PRODUCE stall for market pickup"
        );
        assert!(
            scene.homes.iter().any(|h| h.is_destination),
            "scene must include the destination customer home"
        );
        assert!(
            !scene.street_lamps.is_empty(),
            "scene must include 3D streetlamps"
        );
        assert!(
            !scene.headlight_outer.is_empty(),
            "scene must include headlight beam"
        );
        assert!(
            !scene.road_details.crosswalk_bars.is_empty(),
            "scene must include crosswalk markings"
        );
        assert!(!scene.road_details.storm_drains.is_empty());
        assert!(!scene.road_details.manholes.is_empty());

        for phase in [
            SplashPhase::AerialZoom,
            SplashPhase::MountAndReveal,
            SplashPhase::Cruising,
            SplashPhase::Delivered,
            SplashPhase::Exiting,
        ] {
            let mut dom = VirtualDom::new_with_props(
                |props: (SplashPhase, bool)| {
                    rsx! {
                        SplashScreen {
                            phase: props.0,
                            restoring: props.1,
                            slow_network: false,
                            onskip: |_| {},
                        }
                    }
                },
                (phase, phase != SplashPhase::Exiting),
            );
            dom.rebuild_in_place();
        }
    }
}
