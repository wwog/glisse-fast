//! Pure rubber physics for GLISSE's liquid glass.
//!
//! This crate deliberately has no GPUI dependency. Everything here is plain
//! math so that the feel of a control can be unit-tested without a window.
//!
//! The constants and formulas mirror GLISSE's press / anchor-stretch /
//! rubber-band specification:
//!
//! * 90 ms rise to a 1.04 scale, 260 ms critically damped release.
//! * 3 pt dead zone before a drag starts to pull.
//! * `d / (1 + d / 100) * 0.5`, i.e. a 50 pt asymptote.
//! * anchor stretch defaults 0.8 intensity, 0.15–0.3 squash,
//!   0.15 translation damping, 0.2 release bounciness.
//! * surfaces >= 160 dp stretch at one fifth strength, capped at 2 dp.

use std::f32::consts::PI;

pub const DEAD_ZONE: f32 = 3.0;
pub const RUBBER_ASYMPTOTE: f32 = 50.0;
pub const PRESS_SCALE: f32 = 1.04;
pub const PRESS_RISE_SECONDS: f32 = 0.090;
pub const PRESS_RELEASE_SECONDS: f32 = 0.260;
pub const LARGE_SURFACE: f32 = 160.0;

// ---------------------------------------------------------------------------
// Small vector type
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    pub fn length_squared(self) -> f32 {
        self.x * self.x + self.y * self.y
    }

    pub fn normalized(self) -> Self {
        let len = self.length();
        if len <= f32::EPSILON {
            Self::ZERO
        } else {
            self * (1.0 / len)
        }
    }

    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y
    }

    pub fn perp(self) -> Self {
        Self::new(-self.y, self.x)
    }

    pub fn abs(self) -> Self {
        Self::new(self.x.abs(), self.y.abs())
    }

    pub fn min(self, other: Self) -> Self {
        Self::new(self.x.min(other.x), self.y.min(other.y))
    }

    pub fn max(self, other: Self) -> Self {
        Self::new(self.x.max(other.x), self.y.max(other.y))
    }

    pub fn clamp_length(self, max: f32) -> Self {
        let len = self.length();
        if len > max && len > 0.0 {
            self * (max / len)
        } else {
            self
        }
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        self + (other - self) * t
    }
}

impl std::ops::Add for Vec2 {
    type Output = Vec2;
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y)
    }
}

impl std::ops::Sub for Vec2 {
    type Output = Vec2;
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y)
    }
}

impl std::ops::Mul<f32> for Vec2 {
    type Output = Vec2;
    fn mul(self, rhs: f32) -> Self {
        Self::new(self.x * rhs, self.y * rhs)
    }
}

impl std::ops::Div<f32> for Vec2 {
    type Output = Vec2;
    fn div(self, rhs: f32) -> Self {
        Self::new(self.x / rhs, self.y / rhs)
    }
}

impl std::ops::Neg for Vec2 {
    type Output = Vec2;
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y)
    }
}

// ---------------------------------------------------------------------------
// Springs
// ---------------------------------------------------------------------------

/// Damping ratio and undamped response of a unit-mass spring.
///
/// `damping` is the viscous coefficient `c`, `stiffness` is `k`, mass is 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringConfig {
    pub stiffness: f32,
    pub damping: f32,
}

impl SpringConfig {
    pub const fn new(stiffness: f32, damping: f32) -> Self {
        Self { stiffness, damping }
    }

    /// A spring that reaches its target in roughly `settle_seconds`, with the
    /// requested fractional overshoot (0.04 == 4%).
    pub fn from_overshoot(overshoot: f32, settle_seconds: f32) -> Self {
        let overshoot = overshoot.clamp(0.0, 0.95);
        let settle_seconds = settle_seconds.max(0.016);
        let zeta = if overshoot <= 0.0001 {
            1.0
        } else {
            let ln_o = overshoot.ln();
            -ln_o / (PI * PI + ln_o * ln_o).sqrt()
        };
        // 2% settling time of a second-order system is about 4 / (zeta * omega).
        let omega = 4.0 / (zeta * settle_seconds);
        Self::new(omega * omega, 2.0 * zeta * omega)
    }

    pub fn damping_ratio(self) -> f32 {
        if self.stiffness <= 0.0 {
            1.0
        } else {
            self.damping / (2.0 * self.stiffness.sqrt())
        }
    }

    pub fn natural_frequency(self) -> f32 {
        self.stiffness.max(0.0).sqrt()
    }

    /// Press rise: 90 ms, 4% overshoot past 1.04.
    pub const fn press_rise() -> Self {
        // k = omega^2, c = 2 zeta omega, with zeta solved for 4% overshoot.
        // Kept as a const so callers do not pay for the derivation each press.
        Self::new(3860.0, 88.8)
    }

    /// Release: 260 ms, critically damped, no visible bounce.
    pub const fn press_release() -> Self {
        Self::new(236.7, 30.8)
    }
}

/// A scalar damped harmonic oscillator.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub value: f32,
    pub target: f32,
    pub velocity: f32,
    pub config: SpringConfig,
}

impl Spring {
    pub fn new(value: f32, config: SpringConfig) -> Self {
        Self {
            value,
            target: value,
            velocity: 0.0,
            config,
        }
    }

    pub fn with_velocity(mut self, velocity: f32) -> Self {
        self.velocity = velocity;
        self
    }

    /// Retarget without restarting: velocity is preserved, which is what makes
    /// a release spring interruptible by the next pointer position.
    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    pub fn set_target_with_velocity(&mut self, target: f32, velocity: f32) {
        self.target = target;
        self.velocity = velocity;
    }

    pub fn kick(&mut self, velocity: f32) {
        self.velocity += velocity;
    }

    pub fn snap_to(&mut self, value: f32) {
        self.value = value;
        self.target = value;
        self.velocity = 0.0;
    }

    pub fn is_settled(&self) -> bool {
        (self.value - self.target).abs() < 1e-3 && self.velocity.abs() < 1e-2
    }

    /// Exact analytic step. Frame-rate independent and safe to interrupt.
    pub fn step(&mut self, delta_seconds: f32) -> f32 {
        let dt = delta_seconds.clamp(0.0, 0.1);
        if dt == 0.0 || self.config.stiffness <= 0.0 {
            return self.value;
        }

        let x = self.value - self.target;
        let v = self.velocity;
        let half = self.config.damping * 0.5;
        let discriminant = half * half - self.config.stiffness;

        if discriminant.abs() < 1e-4 {
            let decay = (-half * dt).exp();
            let b = v + half * x;
            self.value = self.target + decay * (x + b * dt);
            self.velocity = decay * (v - half * b * dt);
        } else if discriminant > 0.0 {
            let root = discriminant.sqrt();
            let r1 = -half + root;
            let r2 = -half - root;
            let a = (v - r2 * x) / (r1 - r2);
            let b = x - a;
            let e1 = (r1 * dt).exp();
            let e2 = (r2 * dt).exp();
            self.value = self.target + a * e1 + b * e2;
            self.velocity = a * r1 * e1 + b * r2 * e2;
        } else {
            let omega = (-discriminant).sqrt();
            let decay = (-half * dt).exp();
            let (sin, cos) = (omega * dt).sin_cos();
            self.value = self.target + decay * (x * cos + ((v + half * x) / omega) * sin);
            self.velocity =
                decay * (v * cos - ((half * v + self.config.stiffness * x) / omega) * sin);
        }

        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
        }
        self.value
    }
}

// ---------------------------------------------------------------------------
// Press
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressPhase {
    Idle,
    Pressed,
    Releasing,
}

/// Press scale + GLISSE's touch glow (1/6 exposure, follows the pointer,
/// freezes where it was released and then fades).
#[derive(Clone, Copy, Debug)]
pub struct PressModel {
    pub scale: Spring,
    pub glow: f32,
    pub glow_target: f32,
    pub glow_center: Vec2,
    pub phase: PressPhase,
    pub glow_fade: f32,
}

impl Default for PressModel {
    fn default() -> Self {
        Self {
            scale: Spring::new(1.0, SpringConfig::press_release()),
            glow: 0.0,
            glow_target: 0.0,
            glow_center: Vec2::new(0.5, 0.5),
            phase: PressPhase::Idle,
            glow_fade: 0.0,
        }
    }
}

impl PressModel {
    /// Down: grow toward 1.04 with a single visible overshoot.
    pub fn press(&mut self, center: Vec2) {
        self.phase = PressPhase::Pressed;
        self.scale.config = SpringConfig::press_rise();
        self.scale.set_target(PRESS_SCALE);
        self.glow_center = center;
        self.glow_target = 1.0 / 6.0;
        self.glow_fade = 0.0;
    }

    /// Move the glow with the finger. It never springs back to the centre.
    pub fn track(&mut self, center: Vec2) {
        if self.phase == PressPhase::Pressed {
            self.glow_center = center;
        }
    }

    /// Release: the glow freezes in place, then fades over 220 ms while the
    /// scale settles without an overshoot.
    pub fn release(&mut self) {
        if self.phase != PressPhase::Pressed {
            return;
        }
        self.phase = PressPhase::Releasing;
        self.glow_target = 0.0;
        self.glow_fade = 220.0;
        self.scale.config = SpringConfig::press_release();
        self.scale.set_target(1.0);
    }

    pub fn cancel(&mut self) {
        self.phase = PressPhase::Idle;
        self.scale.config = SpringConfig::press_release();
        self.scale.set_target(1.0);
        self.glow_target = 0.0;
    }

    /// Returns the current scale; call once per frame with the frame delta.
    pub fn step(&mut self, dt: f32) -> f32 {
        let scale = self.scale.step(dt);
        let rate = if self.phase == PressPhase::Pressed {
            // A touch lights up quickly but never snaps.
            18.0
        } else {
            // Frozen position, fading alpha only.
            5.0
        };
        let k = 1.0 - (-rate * dt.max(0.0)).exp();
        self.glow += (self.glow_target - self.glow) * k;
        if self.phase == PressPhase::Releasing && self.glow < 0.001 {
            self.glow = 0.0;
            self.phase = PressPhase::Idle;
        }
        scale
    }

    pub fn is_animating(&self) -> bool {
        !self.scale.is_settled() || self.glow > 0.001 || self.phase == PressPhase::Pressed
    }
}

// ---------------------------------------------------------------------------
// Dead zone / rubber band
// ---------------------------------------------------------------------------

/// GLISSE's rubber band: `0.5 * d / (1 + d / 100)`, with a 50 pt asymptote.
/// The fraction by which a dragged floating lens should squash vertically.
///
/// A slow drag is still (`0`); a quick flick approaches the maximum. The
/// response is smoothstepped so the lens does not pop when the hand crosses
/// the threshold, and the value is small enough to keep the label legible.
pub fn velocity_squash(speed_pt_s: f32) -> f32 {
    let t = ((speed_pt_s.abs() - 140.0) / 520.0).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn rubber_band(distance: f32) -> f32 {
    let sign = if distance < 0.0 { -1.0 } else { 1.0 };
    sign * 0.5 * distance.abs() / (1.0 + distance.abs() / 100.0)
}

/// Same as [`rubber_band`] for a vector, preserving its direction.
pub fn rubber_band_vec(delta: Vec2) -> Vec2 {
    let len = delta.length();
    if len <= f32::EPSILON {
        Vec2::ZERO
    } else {
        delta * (rubber_band(len) / len)
    }
}

/// Removes the 3 pt slop before the rubber band sees the drag. The direction
/// is preserved so a slow, slightly diagonal pull still pulls diagonally.
pub fn apply_dead_zone(delta: Vec2, slop: f32) -> Vec2 {
    let len = delta.length();
    if len <= slop {
        Vec2::ZERO
    } else {
        delta * ((len - slop) / len)
    }
}

/// Resistance outside a range. Asymptote is `limit + 44` for the default
/// resistance, so an overlay can be pulled out but never lost.
pub fn rubber_beyond(value: f32, min: f32, max: f32) -> f32 {
    if value < min {
        min - resistance(min - value)
    } else if value > max {
        max + resistance(value - max)
    } else {
        value
    }
}

fn resistance(excess: f32) -> f32 {
    0.55 * excess / (1.0 + excess / 80.0)
}

/// Fraction of an overscroll that remains visible after resistance.
pub fn rubber_fraction(excess: f32) -> f32 {
    if excess <= 0.0 {
        0.0
    } else {
        resistance(excess) / excess
    }
}

// ---------------------------------------------------------------------------
// Anchor stretch
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StretchParams {
    pub intensity: f32,
    pub squash: f32,
    pub translation_damping: f32,
    pub bounciness: f32,
    pub slop: f32,
    pub large_surface: f32,
    pub large_strain_scale: f32,
    pub large_extension_cap: f32,
}

impl Default for StretchParams {
    fn default() -> Self {
        Self {
            intensity: 0.8,
            squash: 0.22,
            translation_damping: 0.15,
            bounciness: 0.2,
            slop: DEAD_ZONE,
            large_surface: LARGE_SURFACE,
            large_strain_scale: 0.2,
            large_extension_cap: 2.0,
        }
    }
}

impl StretchParams {
    /// Release spring driven by `bounciness` (fractional overshoot).
    pub fn release_spring(self) -> SpringConfig {
        SpringConfig::from_overshoot(self.bounciness, PRESS_RELEASE_SECONDS)
    }
}

/// The affine description of a pulled glass shape.
///
/// Path points are transformed around `pivot`; the layout box never changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StretchGeometry {
    pub pivot: Vec2,
    pub translation: Vec2,
    pub axis: Vec2,
    pub scale_along: f32,
    pub scale_across: f32,
    pub strain: f32,
    pub squash: f32,
    pub rubbered: Vec2,
    pub large: bool,
}

impl Default for StretchGeometry {
    fn default() -> Self {
        Self {
            pivot: Vec2::ZERO,
            translation: Vec2::ZERO,
            axis: Vec2::new(1.0, 0.0),
            scale_along: 1.0,
            scale_across: 1.0,
            strain: 0.0,
            squash: 0.0,
            rubbered: Vec2::ZERO,
            large: false,
        }
    }
}

impl StretchGeometry {
    /// Transform a local point (relative to the element's centre) into the
    /// deformed local space. Control points are transformed exactly like
    /// vertices, so the path bends rather than merely scaling.
    pub fn deform(&self, point: Vec2) -> Vec2 {
        let relative = point - self.pivot;
        let along = relative.dot(self.axis);
        let across = relative.dot(self.axis.perp());
        self.pivot
            + self.axis * (along * self.scale_along)
            + self.axis.perp() * (across * self.scale_across)
            + self.translation
    }

    pub fn is_deformed(&self) -> bool {
        self.strain > 0.0001
    }
}

/// Computes the shape of a dragged element from the pointer delta.
///
/// * The 3 pt dead zone is applied first.
/// * The rubber band saturates at 50 pt.
/// * Saturated displacement becomes a ratio of the half-size along the pull,
///   capped at 1.
/// * Wide/tall bars keep their spine; compact controls stretch diagonally.
/// * Surfaces >= 160 dp get one-fifth strain and a 2 dp extension cap.
pub fn anchor_stretch(size: Vec2, drag: Vec2, params: StretchParams) -> StretchGeometry {
    anchor_stretch_at(size, drag, params, Vec2::ZERO)
}

/// Like [`anchor_stretch`], but the material deforms around `anchor`, a local
/// offset from the element centre. Passing the press point makes the shape
/// grow away from the point the hand actually grabbed, instead of around the
/// geometric centre.
pub fn anchor_stretch_at(
    size: Vec2,
    drag: Vec2,
    params: StretchParams,
    anchor: Vec2,
) -> StretchGeometry {
    let delta = apply_dead_zone(drag, params.slop);
    if delta.length_squared() <= f32::EPSILON || size.x <= 0.0 || size.y <= 0.0 {
        return StretchGeometry::default();
    }

    let rubbered = rubber_band_vec(delta);
    let aspect = size.x / size.y;
    let large = size.x.max(size.y) >= params.large_surface;

    // Wide surfaces keep a horizontal spine; tall ones keep a vertical spine.
    // Compact controls pull in the actual direction of the finger.
    let axis = if aspect >= 2.5 {
        Vec2::new(if delta.x < 0.0 { -1.0 } else { 1.0 }, 0.0)
    } else if aspect <= 0.4 {
        Vec2::new(0.0, if delta.y < 0.0 { -1.0 } else { 1.0 })
    } else {
        delta.normalized()
    };

    // Half-size of the rectangle's support along the pull direction.
    let half_extent = (axis.x.abs() * size.x + axis.y.abs() * size.y) * 0.5;
    let ratio = if half_extent > 0.0 {
        (rubbered.length() / half_extent).min(1.0)
    } else {
        0.0
    };

    let mut strain = ratio * params.intensity;
    let mut squash_factor = params.squash;
    if large {
        strain *= params.large_strain_scale;
        squash_factor *= 0.35;
        // Total visible extension cap in points.
        if half_extent > 0.0 {
            strain = strain.min(params.large_extension_cap / half_extent);
        }
    }

    let squash = strain * squash_factor;
    let translation = rubbered * params.translation_damping;

    StretchGeometry {
        pivot: anchor,
        translation,
        axis,
        scale_along: 1.0 + strain,
        scale_across: (1.0 - squash).max(0.05),
        strain,
        squash,
        rubbered,
        large,
    }
}

/// Release spring configuration for a geometry (bounciness default 0.2).
pub fn release_config(geometry: &StretchGeometry, params: StretchParams) -> SpringConfig {
    // Larger surfaces settle a little slower but never wobble more: the
    // strain is already reduced, so the spring keeps the same visual energy.
    let mut config = params.release_spring();
    if geometry.large {
        config.stiffness *= 0.72;
        config.damping *= 0.85;
    }
    config
}

// ---------------------------------------------------------------------------
// Velocity tracking + snapping
// ---------------------------------------------------------------------------

/// Tracks pointer velocity in points per second without allocation.
#[derive(Clone, Copy, Debug, Default)]
pub struct VelocityTracker {
    last_position: Vec2,
    last_time: f64,
    velocity: Vec2,
    started: bool,
    smoothing: f32,
}

impl VelocityTracker {
    pub fn new() -> Self {
        Self {
            smoothing: 0.65,
            ..Default::default()
        }
    }

    pub fn reset(&mut self, position: Vec2, time_seconds: f64) {
        self.last_position = position;
        self.last_time = time_seconds;
        self.velocity = Vec2::ZERO;
        self.started = true;
    }

    pub fn push(&mut self, position: Vec2, time_seconds: f64) -> Vec2 {
        if !self.started {
            self.reset(position, time_seconds);
            return Vec2::ZERO;
        }
        let dt = (time_seconds - self.last_time).max(1.0 / 1000.0);
        let instant = (position - self.last_position) / dt as f32;
        self.velocity = self.velocity * (1.0 - self.smoothing) + instant * self.smoothing;
        self.last_position = position;
        self.last_time = time_seconds;
        self.velocity
    }

    pub fn velocity(&self) -> Vec2 {
        self.velocity
    }

    /// Velocity along one axis, e.g. the scroll/tab axis.
    pub fn along(&self, axis: Vec2) -> f32 {
        self.velocity.dot(axis)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapConfig {
    /// How far ahead (seconds) release velocity is projected.
    pub projection: f32,
    /// Above this speed (pt/s) snapping favours the next slot.
    pub fast_velocity: f32,
    /// A small bias (pt) that avoids flip-flopping exactly on a boundary.
    pub hysteresis: f32,
}

impl Default for SnapConfig {
    fn default() -> Self {
        Self {
            projection: 0.16,
            fast_velocity: 420.0,
            hysteresis: 6.0,
        }
    }
}

/// Picks the nearest snap point, projecting release velocity first.
///
/// `current` is the slot the drag started from. A fast flick always advances
/// at least one slot in its direction, which is what makes a quick tab flick
/// feel decisive instead of mushy.
pub fn snap_index(
    positions: &[f32],
    position: f32,
    velocity: f32,
    current: usize,
    config: SnapConfig,
) -> usize {
    if positions.is_empty() {
        return 0;
    }
    if positions.len() == 1 {
        return 0;
    }

    let projected = position + velocity * config.projection;
    let mut nearest = 0;
    let mut best = f32::INFINITY;
    for (index, candidate) in positions.iter().enumerate() {
        let distance = (candidate - projected).abs();
        let bias = if index == current {
            -config.hysteresis
        } else {
            0.0
        };
        if distance + bias < best {
            best = distance + bias;
            nearest = index;
        }
    }

    if velocity.abs() >= config.fast_velocity {
        let direction = velocity.signum();
        let next = if direction > 0.0 {
            (current + 1).min(positions.len() - 1)
        } else {
            current.saturating_sub(1)
        };
        // Only override if the flick points toward the next slot.
        let toward_next = (positions[next] - positions[current]) * direction > 0.0;
        if toward_next && nearest == current {
            return next;
        }
    }
    nearest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(actual: f32, expected: f32, tolerance: f32) {
        assert!(
            (actual - expected).abs() <= tolerance,
            "expected {expected} ± {tolerance}, got {actual}"
        );
    }

    #[test]
    fn dead_zone_is_three_points_and_keeps_direction() {
        assert_eq!(apply_dead_zone(Vec2::new(2.9, 0.0), DEAD_ZONE), Vec2::ZERO);
        let p = apply_dead_zone(Vec2::new(10.0, 0.0), DEAD_ZONE);
        close(p.x, 7.0, 1e-5);
        let diagonal = apply_dead_zone(Vec2::new(3.0, 4.0), DEAD_ZONE);
        close(diagonal.length(), 2.0, 1e-5);
        close(diagonal.y / diagonal.x, 4.0 / 3.0, 1e-5);
    }

    #[test]
    fn rubber_band_saturates_at_fifty_points() {
        close(rubber_band(0.0), 0.0, 1e-6);
        close(rubber_band(100.0), 25.0, 1e-5);
        close(rubber_band(10_000.0), 50.0 * 10_000.0 / 10_100.0, 1e-3);
        assert!(rubber_band(1_000_000.0) < 50.0);
        close(rubber_band(-100.0), -25.0, 1e-5);
    }

    #[test]
    fn anchor_stretch_uses_intensity_and_squash() {
        let params = StretchParams::default();
        let size = Vec2::new(100.0, 40.0);
        let g = anchor_stretch(size, Vec2::new(80.0, 0.0), params);
        assert!(g.scale_along > 1.0);
        assert!(g.scale_across < 1.0);
        close(g.scale_across, 1.0 - g.strain * params.squash, 1e-5);
        close(g.translation.x, rubber_band(77.0) * 0.15, 1e-4);
        assert!((g.scale_along - 1.0) <= 1.0);

        let more = anchor_stretch(
            size,
            Vec2::new(80.0, 0.0),
            StretchParams {
                intensity: 1.6,
                ..params
            },
        );
        assert!(more.scale_along > g.scale_along);
    }

    #[test]
    fn large_surfaces_stretch_one_fifth_and_cap_at_two_points() {
        let params = StretchParams::default();
        let size = Vec2::new(320.0, 44.0);
        let g = anchor_stretch(size, Vec2::new(400.0, 0.0), params);
        assert!(g.large);
        let extension = (g.scale_along - 1.0) * size.x * 0.5;
        assert!(extension <= 2.0 + 1e-3, "extension was {extension}");
        assert!(g.strain <= 0.2 + 1e-5);
        // Wide bar keeps a horizontal spine.
        close(g.axis.y, 0.0, 1e-6);
        assert_eq!(g.axis.x, 1.0);
    }

    #[test]
    fn compact_controls_allow_diagonal_stretch() {
        let g = anchor_stretch(
            Vec2::new(40.0, 40.0),
            Vec2::new(60.0, 60.0),
            StretchParams::default(),
        );
        let ratio = g.axis.y / g.axis.x;
        close(ratio, 1.0, 0.05);
        assert!(g.strain > 0.0);
        // Material stays around a fixed centre: the translation is a damped
        // fraction of the saturated drag, never a free follow.
        assert!(g.translation.length() <= rubber_band(84.85) * 0.16);
    }

    #[test]
    fn stretch_pivot_can_be_the_press_anchor() {
        let params = StretchParams::default();
        let size = Vec2::new(100.0, 40.0);
        let anchor = Vec2::new(-40.0, 0.0);
        let g = anchor_stretch_at(size, Vec2::new(70.0, 0.0), params, anchor);
        // The grabbed point stays near where it was pressed, while the far
        // side carries the extension.
        let moved_anchor = g.deform(anchor);
        assert!((moved_anchor.x - anchor.x).abs() <= 8.0);
        let moved_far = g.deform(Vec2::new(50.0, 0.0));
        assert!(moved_far.x - 50.0 > 15.0);
    }

    #[test]
    fn press_overshoots_once_to_about_four_percent() {
        let mut press = PressModel::default();
        press.press(Vec2::new(0.5, 0.5));
        let mut peak = 0.0_f32;
        for _ in 0..200 {
            let value = press.step(1.0 / 120.0);
            peak = peak.max(value);
        }
        assert!(
            (peak - 1.04).abs() < 0.003,
            "press peak was {peak}, expected 1.04"
        );
        // It really does come back down after the overshoot.
        close(press.scale.value, 1.04, 1e-2);
    }

    #[test]
    fn release_is_critically_damped_and_never_overshoots() {
        let mut press = PressModel::default();
        press.press(Vec2::new(0.5, 0.5));
        for _ in 0..20 {
            press.step(1.0 / 120.0);
        }
        press.release();
        let mut minimum = 1.0_f32;
        let mut values = Vec::new();
        for _ in 0..120 {
            let value = press.step(1.0 / 120.0);
            values.push(value);
            minimum = minimum.min(value);
        }
        assert!(minimum >= 0.999, "release undershot to {minimum}");
        close(*values.last().unwrap(), 1.0, 0.002);
    }

    #[test]
    fn glow_freezes_where_released_and_fades() {
        let mut press = PressModel::default();
        press.press(Vec2::new(0.2, 0.2));
        for _ in 0..30 {
            press.step(1.0 / 120.0);
        }
        press.track(Vec2::new(0.8, 0.6));
        press.release();
        let frozen = press.glow_center;
        for _ in 0..30 {
            press.step(1.0 / 120.0);
        }
        assert_eq!(press.glow_center, frozen);
        assert!(press.glow < 0.1);
    }

    #[test]
    fn spring_retarget_preserves_velocity() {
        let mut spring = Spring::new(0.0, SpringConfig::new(500.0, 30.0));
        spring.set_target(1.0);
        for _ in 0..5 {
            spring.step(1.0 / 120.0);
        }
        let velocity = spring.velocity;
        assert!(velocity > 0.0);
        spring.set_target(0.0);
        assert_eq!(spring.velocity, velocity);
    }

    #[test]
    fn spring_from_overshoot_is_within_tolerance() {
        for overshoot in [0.04_f32, 0.2] {
            let mut spring = Spring::new(0.0, SpringConfig::from_overshoot(overshoot, 0.26));
            spring.set_target(1.0);
            let mut peak = 0.0_f32;
            for _ in 0..600 {
                peak = peak.max(spring.step(1.0 / 240.0));
            }
            let measured = peak - 1.0;
            assert!(
                (measured - overshoot).abs() < 0.02,
                "overshoot {overshoot} measured {measured}"
            );
        }
    }

    #[test]
    fn velocity_snap_projects_a_flick() {
        let positions = [0.0, 84.0, 168.0];
        assert_eq!(
            snap_index(&positions, 80.0, 0.0, 0, SnapConfig::default()),
            1
        );
        assert_eq!(
            snap_index(&positions, 84.0, 900.0, 1, SnapConfig::default()),
            2
        );
        assert_eq!(
            snap_index(&positions, 84.0, -900.0, 1, SnapConfig::default()),
            0
        );
    }

    #[test]
    fn rubber_beyond_never_loses_an_overlay() {
        let pulled = rubber_beyond(400.0, 0.0, 100.0);
        assert!(pulled > 100.0);
        assert!(pulled < 150.0);
        let fraction = rubber_fraction(300.0);
        assert!(fraction < 0.2);
        assert!(fraction > 0.0);
    }

    #[test]
    fn velocity_tracker_is_directionally_correct() {
        let mut tracker = VelocityTracker::new();
        tracker.reset(Vec2::new(0.0, 0.0), 0.0);
        tracker.push(Vec2::new(10.0, 0.0), 0.01);
        tracker.push(Vec2::new(20.0, 0.0), 0.02);
        assert!(tracker.along(Vec2::new(1.0, 0.0)) > 0.0);
        assert!(tracker.along(Vec2::new(0.0, 1.0)).abs() < 1e-3);
    }

    #[test]
    fn velocity_squash_is_slow_when_slow_and_saturates_on_a_flick() {
        assert_eq!(velocity_squash(0.0), 0.0);
        assert_eq!(velocity_squash(100.0), 0.0);
        assert!(velocity_squash(300.0) > 0.0);
        assert!(velocity_squash(300.0) < velocity_squash(600.0));
        assert!((velocity_squash(4000.0) - 1.0).abs() < 1e-6);
    }
}
