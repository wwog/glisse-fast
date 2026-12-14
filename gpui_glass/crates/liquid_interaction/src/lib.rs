//! Gesture state machines for the liquid glass controls.
//!
//! These are intentionally GPUI-free: the component layer feeds pointer
//! samples in and reads phase/selection out. That keeps long-press, scrub and
//! sheet-dismiss behavior testable, and keeps every control from growing its
//! own subtly different recognizer.

#![deny(missing_debug_implementations)]

use rubber_physics::{
    SnapConfig, Spring, StretchGeometry, StretchParams, Vec2, VelocityTracker, rubber_beyond,
    snap_index,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GesturePhase {
    Idle,
    Pressed,
    Dragging,
    Released,
    Cancelled,
}

/// A single-pointer drag with a dead zone. This is the shared front half of a
/// button pull, a slider scrub and a tab selection drag.
#[derive(Clone, Debug)]
pub struct DragGesture {
    pub slop: f32,
    pub phase: GesturePhase,
    pub origin: Vec2,
    pub position: Vec2,
    pub delta: Vec2,
    pub started_at: f64,
    pub ended_at: f64,
    pub velocity: VelocityTracker,
    pub max_distance: f32,
}

impl DragGesture {
    pub fn new(slop: f32) -> Self {
        Self {
            slop,
            phase: GesturePhase::Idle,
            origin: Vec2::ZERO,
            position: Vec2::ZERO,
            delta: Vec2::ZERO,
            started_at: 0.0,
            ended_at: 0.0,
            velocity: VelocityTracker::new(),
            max_distance: 0.0,
        }
    }

    pub fn begin(&mut self, position: Vec2, time: f64) {
        self.phase = GesturePhase::Pressed;
        self.origin = position;
        self.position = position;
        self.delta = Vec2::ZERO;
        self.started_at = time;
        self.ended_at = time;
        self.max_distance = 0.0;
        self.velocity.reset(position, time);
    }

    /// Feed a moved pointer. Returns true once the gesture has crossed the
    /// dead zone.
    pub fn update(&mut self, position: Vec2, time: f64) -> bool {
        if matches!(
            self.phase,
            GesturePhase::Idle | GesturePhase::Released | GesturePhase::Cancelled
        ) {
            return false;
        }
        self.position = position;
        self.velocity.push(position, time);
        let raw = position - self.origin;
        let len = raw.length();
        self.max_distance = self.max_distance.max(len);
        if len > self.slop {
            self.phase = GesturePhase::Dragging;
            // Preserve direction, subtract the slop: the object starts
            // moving where the hand leaves the dead zone, not 3 pt late.
            self.delta = raw * ((len - self.slop) / len);
        } else {
            self.delta = Vec2::ZERO;
        }
        self.phase == GesturePhase::Dragging
    }

    pub fn release(&mut self, position: Vec2, time: f64) -> Release {
        if !matches!(self.phase, GesturePhase::Pressed | GesturePhase::Dragging) {
            return Release::default();
        }
        self.update(position, time);
        self.ended_at = time;
        let velocity = self.velocity.velocity();
        let release = Release {
            distance: self.max_distance,
            delta: self.delta,
            velocity,
            duration: (time - self.started_at).max(0.0),
            was_drag: self.phase == GesturePhase::Dragging,
        };
        self.phase = GesturePhase::Released;
        release
    }

    pub fn cancel(&mut self) {
        self.phase = GesturePhase::Cancelled;
        self.delta = Vec2::ZERO;
    }

    pub fn is_active(&self) -> bool {
        matches!(self.phase, GesturePhase::Pressed | GesturePhase::Dragging)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Release {
    pub distance: f32,
    pub delta: Vec2,
    pub velocity: Vec2,
    pub duration: f64,
    pub was_drag: bool,
}

impl Release {
    pub fn velocity_along(&self, axis: Vec2) -> f32 {
        self.velocity.dot(axis)
    }

    pub fn is_tap(&self, slop: f32, max_duration: f64) -> bool {
        self.distance <= slop && self.duration <= max_duration
    }
}

/// Long-press recognition with a movement slop.
///
/// GLISSE opens a tab's popover after 300–500 ms; the default here is 350 ms,
/// with an 8 pt slop (the platform's touch slop).
#[derive(Clone, Debug)]
pub struct LongPress {
    pub threshold: f64,
    pub slop: f32,
    pub phase: GesturePhase,
    pub origin: Vec2,
    pub position: Vec2,
    pub started_at: f64,
    pub fired: bool,
}

impl LongPress {
    pub fn new(threshold: f64, slop: f32) -> Self {
        Self {
            threshold,
            slop,
            phase: GesturePhase::Idle,
            origin: Vec2::ZERO,
            position: Vec2::ZERO,
            started_at: 0.0,
            fired: false,
        }
    }

    pub fn begin(&mut self, position: Vec2, time: f64) {
        self.phase = GesturePhase::Pressed;
        self.origin = position;
        self.position = position;
        self.started_at = time;
        self.fired = false;
    }

    /// Returns true if this move crossed the slop (cancelling the press).
    pub fn moved(&mut self, position: Vec2) -> bool {
        if self.phase != GesturePhase::Pressed {
            return false;
        }
        self.position = position;
        if (position - self.origin).length() > self.slop {
            self.phase = GesturePhase::Cancelled;
            return true;
        }
        false
    }

    /// Called on each frame/tick. Fires once, when the hold has lasted long
    /// enough and the pointer stayed within the slop.
    pub fn tick(&mut self, time: f64) -> bool {
        if self.phase == GesturePhase::Pressed
            && !self.fired
            && time - self.started_at >= self.threshold
        {
            self.fired = true;
            return true;
        }
        false
    }

    pub fn end(&mut self, time: f64) -> LongPressEnd {
        let end = LongPressEnd {
            fired: self.fired,
            duration: (time - self.started_at).max(0.0),
            moved: (self.position - self.origin).length(),
        };
        self.phase = GesturePhase::Released;
        end
    }

    pub fn cancel(&mut self) {
        self.phase = GesturePhase::Cancelled;
    }

    pub fn is_held(&self) -> bool {
        self.phase == GesturePhase::Pressed
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct LongPressEnd {
    pub fired: bool,
    pub duration: f64,
    pub moved: f32,
}

/// A button's anchor pull: drag in, shape out, release into a spring.
#[derive(Clone, Debug)]
pub struct StretchGesture {
    pub params: StretchParams,
    pub drag: DragGesture,
    pub geometry: StretchGeometry,
    pub release_spring: Option<Spring>,
    pub size: Vec2,
    /// Local offset from the element centre where the hand pressed.
    pub anchor: Vec2,
}

impl StretchGesture {
    pub fn new(params: StretchParams) -> Self {
        Self {
            params,
            drag: DragGesture::new(params.slop),
            geometry: StretchGeometry::default(),
            release_spring: None,
            size: Vec2::new(1.0, 1.0),
            anchor: Vec2::ZERO,
        }
    }

    pub fn begin(&mut self, size: Vec2, position: Vec2, time: f64) {
        self.size = size.max(Vec2::new(1.0, 1.0));
        self.drag.begin(position, time);
        self.geometry = StretchGeometry::default();
        self.release_spring = None;
    }

    pub fn update(&mut self, position: Vec2, time: f64) {
        self.drag.update(position, time);
        self.geometry =
            rubber_physics::anchor_stretch_at(self.size, self.drag.delta, self.params, self.anchor);
    }

    /// Release into a spring that preserves the pointer's last velocity.
    pub fn release(&mut self, position: Vec2, time: f64) -> Release {
        let release = self.drag.release(position, time);
        let config = rubber_physics::release_config(&self.geometry, self.params);
        let mut spring = Spring::new(self.geometry.strain, config);
        spring.set_target(0.0);
        // A fast flick adds a little outward energy to the return.
        let outward = release.velocity.dot(self.geometry.axis) / 800.0;
        spring.kick((outward * 0.02).clamp(-0.035, 0.035));
        self.release_spring = Some(spring);
        release
    }

    /// Step the release spring. Returns the current strain.
    pub fn step(&mut self, dt: f32) -> f32 {
        if let Some(spring) = self.release_spring.as_mut() {
            let strain = spring.step(dt).max(0.0);
            let axis = self.geometry.axis;
            self.geometry = StretchGeometry {
                pivot: self.geometry.pivot,
                translation: self.geometry.translation * (strain / self.geometry.strain.max(1e-5)),
                axis,
                scale_along: 1.0 + strain,
                scale_across: 1.0 - strain * self.params.squash,
                strain,
                squash: strain * self.params.squash,
                rubbered: self.geometry.rubbered,
                large: self.geometry.large,
            };
            if spring.is_settled() {
                self.geometry = StretchGeometry::default();
                self.release_spring = None;
            }
            strain
        } else {
            0.0
        }
    }

    pub fn is_animating(&self) -> bool {
        self.release_spring.is_some()
    }
}

/// Maps a drag position to a row in a menu, with rubber resistance beyond the
/// first and last row (GLISSE's scrub highlight).
#[derive(Clone, Debug, PartialEq)]
pub struct MenuScrub {
    pub row_count: usize,
    pub row_height: f32,
    pub top_padding: f32,
    pub index: Option<usize>,
    pub raw_y: f32,
    pub highlight_y: f32,
}

impl MenuScrub {
    pub fn new(row_count: usize, row_height: f32, top_padding: f32) -> Self {
        Self {
            row_count,
            row_height: row_height.max(1.0),
            top_padding,
            index: None,
            raw_y: 0.0,
            highlight_y: 0.0,
        }
    }

    pub fn begin(&mut self, y: f32) {
        self.raw_y = y;
        self.update(y);
    }

    pub fn update(&mut self, y: f32) {
        self.raw_y = y;
        let content_height = self.row_count as f32 * self.row_height;
        let local = (y - self.top_padding).clamp(0.0, content_height.max(0.0));
        let index = if content_height <= 0.0 {
            None
        } else {
            Some(((local / self.row_height).floor() as usize).min(self.row_count - 1))
        };
        self.index = index;
        self.highlight_y = local + self.top_padding;
    }

    /// Where the highlight plate should sit, with a little give beyond the
    /// last row so the plate trails the finger instead of sticking.
    pub fn plate_y(&self) -> f32 {
        let top = self.top_padding;
        let bottom = self.top_padding + self.row_height * self.row_count as f32;
        rubber_beyond(self.raw_y, top, bottom)
    }

    pub fn index_at(&self) -> Option<usize> {
        self.index
    }

    pub fn clear(&mut self) {
        self.index = None;
    }
}

/// Selection drag shared by the segmented control and the tab bar.
#[derive(Clone, Debug)]
pub struct SelectionDrag {
    pub starts: Vec<f32>,
    pub current: usize,
    pub position: f32,
    pub velocity: f32,
    pub dragging: bool,
    pub config: SnapConfig,
}

impl SelectionDrag {
    pub fn new(starts: Vec<f32>, current: usize) -> Self {
        let position = starts.get(current).copied().unwrap_or(0.0);
        Self {
            starts,
            current,
            position,
            velocity: 0.0,
            dragging: false,
            config: SnapConfig::default(),
        }
    }

    pub fn begin(&mut self, position: f32) {
        self.dragging = true;
        self.position = position;
    }

    pub fn update(&mut self, position: f32, velocity: f32) {
        self.position = position;
        self.velocity = velocity;
    }

    /// Nearest slot under the finger while still held.
    pub fn hover_index(&self) -> usize {
        nearest(&self.starts, self.position)
    }

    /// Where the selection should settle on release.
    pub fn settle(&mut self) -> usize {
        let index = snap_index(
            &self.starts,
            self.position,
            self.velocity,
            self.current,
            self.config,
        );
        self.dragging = false;
        self.current = index;
        index
    }

    pub fn cancel(&mut self) {
        self.dragging = false;
        self.position = self.starts.get(self.current).copied().unwrap_or(0.0);
    }
}

fn nearest(values: &[f32], value: f32) -> usize {
    let mut best = 0;
    let mut best_distance = f32::INFINITY;
    for (index, candidate) in values.iter().enumerate() {
        let distance = (candidate - value).abs();
        if distance < best_distance {
            best_distance = distance;
            best = index;
        }
    }
    best
}

/// Where a Sheet should settle after a vertical drag.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SheetOutcome {
    Snap(usize),
    Dismiss,
}

/// Snap points are offsets from the resting position, positive downward.
#[derive(Clone, Debug)]
pub struct SheetDrag {
    pub snap_points: Vec<f32>,
    pub current: usize,
    pub offset: f32,
    pub velocity: f32,
    pub dragging: bool,
    /// A pull this far (points) past the lowest point dismisses.
    pub dismiss_distance: f32,
    /// A downward flick this fast (pt/s) dismisses.
    pub dismiss_velocity: f32,
}

impl SheetDrag {
    pub fn new(snap_points: Vec<f32>, current: usize) -> Self {
        Self {
            snap_points,
            current,
            offset: 0.0,
            velocity: 0.0,
            dragging: false,
            dismiss_distance: 120.0,
            dismiss_velocity: 900.0,
        }
    }

    pub fn begin(&mut self) {
        self.dragging = true;
        self.offset = 0.0;
        self.velocity = 0.0;
    }

    pub fn update(&mut self, offset: f32, velocity: f32) {
        // Resistance grows as the sheet is pulled down, but it remains
        // visible: this is the rubber edge of the sheet.
        self.offset = if offset > 0.0 {
            rubber_beyond(offset, 0.0, f32::MAX)
        } else {
            offset
        };
        self.velocity = velocity;
    }

    pub fn settle(&self) -> SheetOutcome {
        if self.velocity > self.dismiss_velocity || self.offset > self.dismiss_distance {
            return SheetOutcome::Dismiss;
        }
        if self.snap_points.is_empty() {
            return SheetOutcome::Snap(self.current);
        }
        let projected = self.offset + self.velocity * 0.16;
        let mut best = self.current.min(self.snap_points.len() - 1);
        let mut best_distance = f32::INFINITY;
        for (index, point) in self.snap_points.iter().enumerate() {
            let distance = (projected - point).abs();
            if distance < best_distance {
                best_distance = distance;
                best = index;
            }
        }
        SheetOutcome::Snap(best)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_has_a_dead_zone_and_keeps_velocity() {
        let mut drag = DragGesture::new(3.0);
        drag.begin(Vec2::ZERO, 0.0);
        assert!(!drag.update(Vec2::new(2.0, 0.0), 0.01));
        assert_eq!(drag.delta, Vec2::ZERO);
        assert!(drag.update(Vec2::new(10.0, 0.0), 0.02));
        assert!((drag.delta.x - 7.0).abs() < 1e-5);
        let release = drag.release(Vec2::new(20.0, 0.0), 0.03);
        assert!(release.velocity.x > 0.0);
        assert!(release.was_drag);
    }

    #[test]
    fn long_press_fires_at_threshold_and_cancels_on_slop() {
        let mut press = LongPress::new(0.35, 8.0);
        press.begin(Vec2::ZERO, 10.0);
        assert!(!press.tick(10.2));
        assert!(press.tick(10.36));
        assert!(!press.tick(11.0));
        let end = press.end(11.0);
        assert!(end.fired);

        let mut press = LongPress::new(0.35, 8.0);
        press.begin(Vec2::ZERO, 0.0);
        assert!(press.moved(Vec2::new(9.0, 0.0)));
        assert!(!press.tick(1.0));
    }

    #[test]
    fn menu_scrub_has_edges_and_a_rubbered_plate() {
        let mut scrub = MenuScrub::new(4, 32.0, 6.0);
        scrub.begin(38.0);
        assert_eq!(scrub.index, Some(1));
        scrub.update(200.0);
        assert_eq!(scrub.index, Some(3));
        assert!(scrub.plate_y() < 200.0);
        scrub.update(0.0);
        assert!(scrub.plate_y() >= 0.0);
    }

    #[test]
    fn selection_drag_snaps_with_velocity() {
        let mut drag = SelectionDrag::new(vec![0.0, 84.0, 168.0], 0);
        drag.begin(80.0);
        drag.update(80.0, 700.0);
        assert_eq!(drag.settle(), 2);
    }

    #[test]
    fn sheet_drag_dismisses_on_distance_and_velocity() {
        let mut sheet = SheetDrag::new(vec![0.0, 200.0], 0);
        sheet.begin();
        sheet.update(40.0, 0.0);
        assert_eq!(sheet.settle(), SheetOutcome::Snap(0));
        sheet.update(150.0, 0.0);
        assert_eq!(sheet.settle(), SheetOutcome::Dismiss);
        sheet.update(20.0, 1200.0);
        assert_eq!(sheet.settle(), SheetOutcome::Dismiss);
    }

    #[test]
    fn stretch_spring_returns_to_rest() {
        let mut gesture = StretchGesture::new(StretchParams::default());
        gesture.begin(Vec2::new(100.0, 40.0), Vec2::ZERO, 0.0);
        gesture.update(Vec2::new(60.0, 0.0), 0.02);
        assert!(gesture.geometry.strain > 0.0);
        gesture.release(Vec2::new(60.0, 0.0), 0.03);
        for _ in 0..600 {
            gesture.step(1.0 / 120.0);
        }
        assert!(!gesture.is_animating());
        assert!(gesture.geometry.strain.abs() < 1e-4);
    }
}
