//! Plain `CupertinoPicker` wheel builder, its change events, and the wheel
//! target/drag components shared by every picker family.

use super::{
    BackgroundColor, Color, Commands, Component, CupertinoBgColor,
    CupertinoChangeReportingBehavior, CupertinoDateColumn, CupertinoDynamicColor,
    CupertinoThemeData, CupertinoTimerColumn, CupertinoWheelFontStyle, CupertinoWheelState,
    DEFAULT_ITEM_EXTENT, DEFAULT_VISIBLE_ITEMS, Entity, Pickable, Val, WHEEL_PERSPECTIVE,
    WheelOverlayParams, normalize_visible_items, spawn_wheel_column, usize_to_f32,
};
use accesskit::Role;
use bevy::math::Vec2;
#[allow(unused_imports, reason = "EntityEvent derive macro")]
use bevy::prelude::EntityEvent;
use bevy_ui_foundation::numeric::{VelocitySmoother, positive_or};
use bevy_ui_foundation::scroll::{FixedExtentSnap, ScrollPhysics};
use bevy_ui_foundation::{
    IntoUiElement, ScrollView, Styled, VirtualItemBuildFn, VirtualListBuilder,
};
use std::sync::Arc;

// ── Events ────────────────────────────────────────────────────────────────

/// Emitted when a [`CupertinoPicker`] settles on a different item.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CupertinoPickerChanged {
    /// The picker whose selection changed.
    pub entity: Entity,
    /// The newly selected item index.
    pub index: usize,
}

/// Emitted when a [`crate::components::pickers::CupertinoDatePicker`] column
/// changes the selected date or time.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CupertinoDateTimeChanged {
    /// The date picker whose value changed.
    pub entity: Entity,
    /// The selected wall-clock value as Unix seconds.
    pub timestamp_secs: i64,
}

/// Emitted when a [`crate::components::pickers::CupertinoTimerPicker`] column
/// changes the countdown duration.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CupertinoTimerChanged {
    /// The timer picker whose value changed.
    pub entity: Entity,
    /// The selected duration in seconds.
    pub duration_secs: u32,
}

/// Representative selected index of a spawned wheel root.
///
/// Mirrored from the foundation scroll offset by the selection sync
/// every frame (WP-3/C28): hosts that only need the current selection
/// read this component instead of deriving it from `ScrollViewState`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CupertinoPickerSelectedIndex {
    /// Representative item index nearest the scroll offset
    /// (`0` for an empty wheel).
    pub index: usize,
}

/// Context handed to a [`CupertinoSelectionOverlayBuilder`] hook.
///
/// Flutter's `selectionOverlayBuilder(selectedIndex:, columnCount:)`
/// callback arguments (`cupertino/date_picker.dart:1263-1268`), plus
/// the drum geometry the default bar is centred from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CupertinoSelectionOverlayContext {
    /// Zero-based column index (`0` for a plain picker).
    pub column_index: usize,
    /// Total column count (`1` for a plain picker).
    pub column_count: usize,
    /// Drum height in logical pixels at spawn.
    pub drum_height: f32,
    /// Uniform row extent in logical pixels.
    pub item_extent: f32,
}

/// Custom selection-overlay builder hook (F10).
///
/// Spawns the overlay subtree for one column under `wheel` and
/// returns its root. The hook owns positioning (the paint sync only
/// tracks the default bar); returning the wheel entity itself is
/// legal but pointless.
pub type CupertinoSelectionOverlayBuilder =
    dyn Fn(&mut Commands, Entity, CupertinoSelectionOverlayContext) -> Entity + Send + Sync;

// ── Picker widget ────────────────────────────────────────────────────────

/// iOS-style wheel picker: a clipped drum of fixed-extent items with a
/// centred selection overlay, scrolling on the foundation
/// `ScrollView`/`FixedExtentSnap` stack (WP-3).
///
/// ```ignore
/// let picker = CupertinoPicker::new()
///     .items(["Red", "Green", "Blue"])
///     .item_extent(32.0)
///     .selection_overlay(true)
///     .looping(true)
///     .initial_index(1)
///     .spawn(&mut commands, parent, &theme);
/// ```
#[allow(
    clippy::struct_excessive_bools,
    reason = "picker builder flags are independent Flutter parameters (overlay/looping/enabled/magnifier/fill)"
)]
pub struct CupertinoPicker {
    pub(super) items: Vec<String>,
    pub(super) item_extent: f32,
    pub(super) visible_items: u32,
    selection_overlay: bool,
    pub(super) looping: bool,
    initial_index: usize,
    pub(super) enabled: bool,
    diameter_ratio: f32,
    perspective: f32,
    magnification: f32,
    off_axis_factor: f32,
    squeeze: f32,
    use_magnifier: bool,
    over_and_under_center_opacity: f32,
    background_color: Option<CupertinoDynamicColor>,
    width: Option<f32>,
    height: Option<f32>,
    fill_parent: bool,
    overlay_color: Option<CupertinoDynamicColor>,
    overlay_height: Option<f32>,
    change_reporting_behavior: CupertinoChangeReportingBehavior,
    item_builder_count: Option<usize>,
    item_builder: Option<Arc<VirtualItemBuildFn>>,
    selection_overlay_builder: Option<Arc<CupertinoSelectionOverlayBuilder>>,
}

impl Default for CupertinoPicker {
    fn default() -> Self {
        Self::new()
    }
}

impl CupertinoPicker {
    /// Creates an empty picker with the iOS defaults (32 dp items, 7 visible
    /// slots, selection overlay on, no looping).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            items: Vec::new(),
            item_extent: DEFAULT_ITEM_EXTENT,
            visible_items: DEFAULT_VISIBLE_ITEMS,
            selection_overlay: true,
            looping: false,
            initial_index: 0,
            enabled: true,
            diameter_ratio: super::WHEEL_DIAMETER_RATIO,
            perspective: WHEEL_PERSPECTIVE,
            magnification: 1.0,
            off_axis_factor: 0.0,
            squeeze: super::PICKER_SQUEEZE,
            use_magnifier: false,
            over_and_under_center_opacity: super::OVER_AND_UNDER_CENTER_OPACITY,
            background_color: None,
            width: None,
            height: None,
            fill_parent: false,
            overlay_color: None,
            overlay_height: None,
            change_reporting_behavior: CupertinoChangeReportingBehavior::OnScrollUpdate,
            item_builder_count: None,
            item_builder: None,
            selection_overlay_builder: None,
        }
    }

    /// Replaces the wheel labels (the convenience row path: each
    /// pool slot paints one label as centred text).
    #[must_use]
    pub fn items<I, S>(mut self, items: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.items = items.into_iter().map(Into::into).collect();
        self
    }

    /// Builds rows from a foundation `VirtualItemBuildFn` delegate instead of
    /// labels (C28).
    ///
    /// The closure receives the representative item index, commands, and the
    /// pool-slot entity to parent under, and returns the built subtree root —
    /// exactly Flutter's `IndexedWidgetBuilder` flattened onto the slot pool.
    /// `total_count` bounds the wheel (the foundation build type is
    /// `usize`-indexed, so infinite Flutter delegates map to a finite count
    /// here). The pool recycles slots by despawning the previous subtree and
    /// rebuilding for the new index.
    #[must_use]
    pub fn item_builder(
        mut self,
        total_count: usize,
        build_item: impl Fn(usize, &mut Commands, Entity) -> Entity + Send + Sync + 'static,
    ) -> Self {
        self.item_builder_count = Some(total_count);
        self.item_builder = Some(Arc::new(build_item));
        self
    }

    /// Sets the uniform row extent in logical pixels.
    #[must_use]
    pub const fn item_extent(mut self, item_extent: f32) -> Self {
        self.item_extent = positive_or(item_extent, DEFAULT_ITEM_EXTENT);
        self
    }

    /// Sets the number of visible item slots (normalized to an odd
    /// count). Slot-pool sizing hint only since WP-3/C25: with
    /// [`Self::fill_parent`] the drum height follows the measured
    /// parent extent instead.
    #[must_use]
    pub fn visible_items(mut self, visible_items: u32) -> Self {
        self.visible_items = normalize_visible_items(visible_items);
        self
    }

    /// Shows or hides the `tertiarySystemFill` selection bar (the
    /// default overlay; a custom builder set via
    /// [`Self::selection_overlay_builder`] replaces it).
    #[must_use]
    pub const fn selection_overlay(mut self, selection_overlay: bool) -> Self {
        self.selection_overlay = selection_overlay;
        self
    }

    /// Installs a custom selection-overlay builder hook (F10, Flutter
    /// `selectionOverlayBuilder`): called once at spawn with the wheel root
    /// and column context; the returned subtree replaces the default bar.
    ///
    /// Live reconfiguration happens through the adapter state
    /// (`CupertinoWheelState` paint parameters are re-read every frame), not
    /// by rebuilding the overlay.
    #[must_use]
    pub fn selection_overlay_builder(
        mut self,
        builder: impl Fn(&mut Commands, Entity, CupertinoSelectionOverlayContext) -> Entity
        + Send
        + Sync
        + 'static,
    ) -> Self {
        self.selection_overlay_builder = Some(Arc::new(builder));
        self
    }

    /// Enables or disables endless wraparound.
    #[must_use]
    pub const fn looping(mut self, looping: bool) -> Self {
        self.looping = looping;
        self
    }

    /// Selects the initial item, clamped into the item range.
    #[must_use]
    pub const fn initial_index(mut self, initial_index: usize) -> Self {
        self.initial_index = initial_index;
        self
    }

    /// Enables or disables pointer input.
    #[must_use]
    pub const fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Sets the cylinder diameter ratio (Flutter `diameterRatio`,
    /// default `1.07`); non-positive/non-finite fall back to the default.
    #[must_use]
    pub fn diameter_ratio(mut self, diameter_ratio: f32) -> Self {
        debug_assert!(
            diameter_ratio > 0.0 && diameter_ratio.is_finite(),
            "diameterRatio must be > 0 (picker.dart:98)"
        );
        self.diameter_ratio = positive_or(diameter_ratio, super::WHEEL_DIAMETER_RATIO);
        self
    }

    /// Sets the perspective strength of the simplified cylindrical
    /// paint projection (Flutter `perspective`, default `0.003`,
    /// `0 < p <= 0.01`); finite values clamp, non-finite fall back.
    #[must_use]
    pub const fn perspective(mut self, perspective: f32) -> Self {
        self.perspective = if perspective.is_finite() {
            perspective.clamp(0.0, 0.01)
        } else {
            WHEEL_PERSPECTIVE
        };
        self
    }

    /// Sets the magnifier zoom (Flutter `magnification`, default
    /// `1.0`); the centred row zooms by it only with
    /// [`Self::use_magnifier`].
    #[must_use]
    pub fn magnification(mut self, magnification: f32) -> Self {
        debug_assert!(
            magnification > 0.0 && magnification.is_finite(),
            "magnification must be > 0 (picker.dart:99)"
        );
        self.magnification = positive_or(magnification, 1.0);
        self
    }

    /// Sets the magnifier/projector centre offset fraction (Flutter
    /// `offAxisFraction`, default `0.0`); the paint sync applies it
    /// from the measured column width (C26).
    #[must_use]
    pub const fn off_axis_factor(mut self, off_axis_factor: f32) -> Self {
        self.off_axis_factor = if off_axis_factor.is_finite() {
            off_axis_factor.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        self
    }

    /// Sets the cylindrical squeeze (Flutter `squeeze`, default
    /// `1.45` for a plain picker).
    #[must_use]
    pub fn squeeze(mut self, squeeze: f32) -> Self {
        debug_assert!(
            squeeze > 0.0 && squeeze.is_finite(),
            "squeeze must be > 0 (picker.dart:101)"
        );
        self.squeeze = positive_or(squeeze, super::PICKER_SQUEEZE);
        self
    }

    /// Turns the centred-row magnifier zoom on or off (Flutter
    /// `useMagnifier`, default off for a plain picker).
    #[must_use]
    pub const fn use_magnifier(mut self, use_magnifier: bool) -> Self {
        self.use_magnifier = use_magnifier;
        self
    }

    /// Sets the opacity of the rows above and under the centred row
    /// (Flutter's `overAndUnderCenterOpacity`, default 0.447). At
    /// `1.0` (with the magnifier off) no row is dimmed and no row is
    /// split at the magnifier band edges.
    #[must_use]
    pub const fn over_and_under_center_opacity(mut self, opacity: f32) -> Self {
        self.over_and_under_center_opacity = if opacity.is_finite() {
            opacity.clamp(0.0, 1.0)
        } else {
            super::OVER_AND_UNDER_CENTER_OPACITY
        };
        self
    }

    /// Paints the picker root with `color` (Flutter
    /// `backgroundColor`); unset keeps the transparent default.
    #[must_use]
    pub const fn background_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.background_color = Some(color);
        self
    }

    /// Overrides the drum width in logical pixels (default: fill
    /// the parent, CUP-03 — Flutter `picker.dart:48-49` "Sizes
    /// itself to its parent").
    #[must_use]
    pub fn width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.width = Some(width);
        }
        self
    }

    /// Overrides the drum height in logical pixels (default: fill
    /// the parent height, CUP-03; the measured parent extent wins
    /// over the `item_extent * visible_items` fallback, C25).
    #[must_use]
    pub fn height(mut self, height: f32) -> Self {
        if height.is_finite() && height > 0.0 {
            self.height = Some(height);
        }
        self
    }

    /// Sizes the picker to its parent (`100%` width and height) even when
    /// explicit sizes are set.
    ///
    /// Retained for source compatibility: CUP-03 made parent-filling the
    /// default (Flutter fills the parent constraints,
    /// `picker.dart:48-49,353`), so this now only overrides an explicit
    /// [`Self::width`]/[`Self::height`]; `fill_parent(false)` keeps the
    /// explicit sizes, and unset sizes fill either way.
    ///
    /// The drum height then follows the measured `ComputedNode` extent of the
    /// laid-out root (C25): a 150 dp parent centres the selection at 75 dp.
    #[must_use]
    pub const fn fill_parent(mut self, fill_parent: bool) -> Self {
        self.fill_parent = fill_parent;
        self
    }

    /// Overrides the selection overlay fill (default
    /// `tertiarySystemFill`).
    #[must_use]
    pub const fn overlay_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.overlay_color = Some(color);
        self
    }

    /// Overrides the selection overlay height in logical pixels
    /// (default: `item_extent * magnification` when magnified, else
    /// `item_extent`, per `picker.dart:326`).
    #[must_use]
    pub fn overlay_height(mut self, height: f32) -> Self {
        if height.is_finite() && height > 0.0 {
            self.overlay_height = Some(height);
        }
        self
    }

    /// Sets when [`CupertinoPickerChanged`] fires (Flutter
    /// `changeReportingBehavior`, default `OnScrollUpdate`).
    #[must_use]
    pub const fn change_reporting_behavior(
        mut self,
        behavior: CupertinoChangeReportingBehavior,
    ) -> Self {
        self.change_reporting_behavior = behavior;
        self
    }

    /// Spawns the wheel under `parent` and returns its root entity.
    ///
    /// The root is a foundation `ScrollView` (vertical, clipped cross axis)
    /// carrying `ScrollViewState`/`ScrollPosition`, `FixedExtentSnap`, the
    /// [`CupertinoWheelState`] paint/selection adapter, and
    /// [`CupertinoPickerSelectedIndex`].
    ///
    /// The visible drum is a fixed pool of row entities with a
    /// [`CupertinoWheelItemText`](super::CupertinoWheelItemText) marker,
    /// recycled over the labels (or built by the `VirtualItemBuildFn`
    /// delegate). The selection overlay is an absolutely positioned
    /// [`CupertinoBgColor`] node, or the custom hook's subtree.
    #[must_use]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        let item_count = self.item_builder_count.unwrap_or(self.items.len());
        let initial_index = if item_count == 0 {
            0
        } else {
            self.initial_index.min(item_count - 1)
        };
        let wheel = self.build_wheel_state(item_count, initial_index);
        let height = wheel.drum_height();
        let content_extent =
            usize_to_f32(item_count.saturating_sub(1)).mul_add(self.item_extent, height);
        let initial_px = usize_to_f32(initial_index) * self.item_extent;

        // CUP-03: fill the parent by default (Flutter
        // `picker.dart:48-49,353`); explicit sizes win, and the
        // intrinsic drum height stays the measured fallback.
        let node_width = if self.fill_parent || self.width.is_none() {
            Val::Percent(100.0)
        } else {
            self.width.map_or(Val::Percent(100.0), Val::Px)
        };
        let node_height = if self.fill_parent || self.height.is_none() {
            Val::Percent(100.0)
        } else {
            Val::Px(height)
        };
        // No `with_initial_item`: the spawn offset already sits on
        // `initial_index`, and a pending initial item would only fire
        // on the first snap step — after the first programmatic
        // scroll finishes — teleporting the wheel back to the start.
        let snap = FixedExtentSnap::bounded(self.item_extent, item_count)
            .with_looping(self.looping)
            .with_enabled(self.enabled);
        let mut view = ScrollView::vertical()
            .scroll_config(super::wheel_scroll_config())
            .fixed_extent_snap(snap)
            .physics(if self.enabled {
                ScrollPhysics::Bouncing
            } else {
                ScrollPhysics::NeverScrollable
            })
            .extents(Vec2::ZERO.with_y(height), Vec2::ZERO.with_y(content_extent))
            .offset(Vec2::ZERO.with_y(initial_px));
        view.style_mut().width = node_width;
        view.style_mut().height = node_height;
        let root = view.spawn_into(commands, Some(parent));

        // Spawn the virtualized slot pool while `wheel` is still borrowed;
        // the pool reads its labels/geometry from the state.
        spawn_wheel_column(
            commands,
            root,
            theme,
            &wheel,
            super::WheelSpawnParams {
                show_overlay: self.selection_overlay,
                cap_start: true,
                cap_end: true,
                unit_column: None,
                timer_unit_word: None,
                overlay: WheelOverlayParams {
                    color: self.overlay_color,
                    height: self.overlay_height,
                },
                item_builder: self.item_builder.clone(),
                selection_overlay_builder: self.selection_overlay_builder.clone(),
                overlay_column_index: 0,
                overlay_column_count: 1,
            },
            &theme.text_theme.picker,
            CupertinoWheelFontStyle::Picker,
        );

        self.insert_spawned_components(commands, root, theme, wheel, initial_index, item_count);
        super::attach_wheel_observers(commands, root);
        root
    }

    /// Builds the [`CupertinoWheelState`] adapter for [`Self::spawn`]
    /// from the picker builder fields.
    fn build_wheel_state(&self, item_count: usize, initial_index: usize) -> CupertinoWheelState {
        let mut wheel = CupertinoWheelState::new(item_count, self.item_extent)
            .with_looping(self.looping)
            .with_visible_items(self.visible_items)
            .with_squeeze(self.squeeze)
            .with_diameter_ratio(self.diameter_ratio)
            .with_perspective(self.perspective)
            .with_magnification(self.magnification)
            .with_off_axis_factor(self.off_axis_factor)
            .with_use_magnifier(self.use_magnifier)
            .with_over_and_under_center_opacity(self.over_and_under_center_opacity)
            .with_change_reporting_behavior(self.change_reporting_behavior)
            .with_initial_index(initial_index);
        wheel.labels.clone_from(&self.items);
        wheel.width_hint_px = self.width;
        if let Some(height) = self.height {
            wheel = wheel.with_height(height);
        }
        wheel.set_enabled(self.enabled);
        wheel
    }

    /// Inserts the wheel adapter and its companion components onto
    /// the spawned root for [`Self::spawn`].
    fn insert_spawned_components(
        &self,
        commands: &mut Commands,
        root: Entity,
        theme: &CupertinoThemeData,
        wheel: CupertinoWheelState,
        initial_index: usize,
        item_count: usize,
    ) {
        let background = self
            .background_color
            .map_or(Color::NONE, |color| theme.resolved_color(&color));
        commands.entity(root).insert((
            BackgroundColor(background),
            wheel_pickable(self.enabled),
            wheel_semantics_properties(
                initial_index,
                item_count,
                self.items.get(initial_index).map(String::as_str),
                self.items.get(initial_index).map(String::as_str),
                self.looping,
                self.enabled,
            ),
            wheel,
            CupertinoPickerSelectedIndex {
                index: initial_index,
            },
            CupertinoWheelDrag::default(),
            CupertinoWheelTarget {
                owner: root,
                kind: CupertinoWheelKind::Picker,
            },
        ));
        if let Some(color) = self.background_color {
            commands.entity(root).insert(CupertinoBgColor(color));
        }
        if let Some(builder) = &self.item_builder {
            commands.entity(root).insert(VirtualListBuilder {
                build_item: Arc::clone(builder),
            });
        }
        // Keyboard focus: enabled wheels are tab stops (disabled wheels
        // have none; runtime flips sync in `sync_wheel_tab_index_system`).
        if self.enabled {
            commands
                .entity(root)
                .insert(bevy::input_focus::tab_navigation::TabIndex(0));
        }
    }
}

/// Builds the accessibility node of a wheel root.
///
/// The node is an adjustable spin-button whose numeric value is the selected
/// index (bounded by the item range; a looping wheel has no maximum —
/// Flutter's loop does not count as max, C33). Its textual `value` is the
/// selected row's screen-reader label (plain label for a bare picker, the
/// column semantics label for date/timer columns). Enabled wheels advertise
/// Increment/Decrement (±1, wrapping on looping wheels) where a neighbour
/// exists.
///
/// AccessKit has no increased/decreased-value properties, so Flutter's
/// neighbour-value announcement channel is approximated by the live
/// `value` update on every selection change (WP-12).
///
/// The node is seeded at spawn; the paint sync mirrors later
/// selection changes into it.
#[allow(
    clippy::too_many_arguments,
    reason = "a11y seed mirrors the wheel spawn fields one for one"
)]
pub(super) fn wheel_semantics_properties(
    selected: usize,
    item_count: usize,
    label: Option<&str>,
    semantics_value: Option<&str>,
    looping: bool,
    enabled: bool,
) -> bevy_ui_foundation::SemanticsProperties {
    let mut properties = bevy_ui_foundation::SemanticsProperties::new(Role::SpinButton);
    let selected_u32 = u32::try_from(selected).unwrap_or(u32::MAX);
    properties.numeric_value = Some(f64::from(selected_u32));
    properties.numeric_min = Some(0.0);
    if !looping {
        let max = u32::try_from(item_count.saturating_sub(1)).unwrap_or(u32::MAX);
        properties.numeric_max = Some(f64::from(max));
    }
    if let Some(label) = label {
        properties.label = Some(label.to_owned());
        properties.value = Some(semantics_value.unwrap_or(label).to_owned());
    }
    if !enabled {
        properties.disabled = Some(true);
    }
    if enabled && item_count > 0 {
        // WP-5/A-07: boundary-aware action advertisement (Flutter's
        // null `onIncreased`/`onDecreased` at the ends).
        properties.can_increment = Some(looping || selected + 1 < item_count);
        properties.can_decrement = Some(looping || selected > 0);
    }
    properties
}

/// Picking policy of an enabled or disabled wheel.
pub(super) const fn wheel_pickable(enabled: bool) -> Pickable {
    if enabled {
        Pickable {
            should_block_lower: true,
            is_hoverable: true,
        }
    } else {
        Pickable::IGNORE
    }
}

// ── Wheel wiring ─────────────────────────────────────────────────────────

/// Which widget family a wheel reports changes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoWheelKind {
    /// A bare [`CupertinoPicker`].
    Picker,
    /// One column of a [`crate::components::pickers::CupertinoDatePicker`].
    DateColumn(CupertinoDateColumn),
    /// One column of a [`crate::components::pickers::CupertinoTimerPicker`].
    TimerColumn(CupertinoTimerColumn),
}

/// Links a wheel to the widget that consumes its changes.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CupertinoWheelTarget {
    /// Entity that receives the semantic change event.
    pub owner: Entity,
    /// Event family emitted for this wheel.
    pub kind: CupertinoWheelKind,
}

/// Last pointer velocity of a wheel drag (retained component).
///
/// Since WP-3 the foundation drag observers own velocity estimation
/// and fling seeding (`ScrollDragTracker` on the wheel root); this
/// component stays spawned for source compatibility with hosts that
/// read/mirrored it, and `record` remains a usable standalone EMA.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
pub struct CupertinoWheelDrag {
    /// Smoothed pointer velocity in logical pixels per second, positive down.
    pub velocity_px_per_s: f32,
    /// Foundation EMA backing [`Self::velocity_px_per_s`]; reseeded from
    /// the pub field when it was written directly, so external writes to
    /// the field stay honoured.
    smoother: VelocitySmoother,
}

impl CupertinoWheelDrag {
    /// Folds one drag delta into the velocity estimate.
    ///
    /// The sample is clamped to `±WHEEL_MAX_VELOCITY_PX_PER_SEC` here
    /// (the per-site cap the foundation smoother deliberately does not
    /// impose); a zero or non-finite frame time leaves the estimate
    /// untouched, so a drag without timing information simply snaps on
    /// release.
    pub fn record(&mut self, delta_px: f32, dt_secs: f32) {
        use super::WHEEL_MAX_VELOCITY_PX_PER_SEC;
        if !delta_px.is_finite() || !dt_secs.is_finite() || dt_secs <= 0.0 {
            return;
        }
        let sample = (delta_px / dt_secs).clamp(
            -WHEEL_MAX_VELOCITY_PX_PER_SEC,
            WHEEL_MAX_VELOCITY_PX_PER_SEC,
        );
        if self.smoother.value.total_cmp(&self.velocity_px_per_s) != std::cmp::Ordering::Equal {
            self.smoother = VelocitySmoother::with_value(self.velocity_px_per_s);
        }
        self.velocity_px_per_s = self.smoother.record(sample);
    }

    /// Returns the velocity and resets the estimator.
    pub const fn take_velocity(&mut self) -> f32 {
        let velocity = self.velocity_px_per_s;
        self.velocity_px_per_s = 0.0;
        self.smoother.reset();
        velocity
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        reason = "inline tests assert on entities/components that must exist after spawn"
    )]
    use super::*;
    use crate::CupertinoPickersPlugin;
    use crate::foundations::haptics::{CupertinoHapticKind, CupertinoHapticRequested};
    use crate::foundations::theme::CupertinoThemeData;
    use bevy::app::App;
    use bevy::ecs::observer::On;
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};
    use bevy::input_focus::FocusedInput;
    use bevy::input_focus::tab_navigation::TabIndex;
    use bevy::prelude::{MinimalPlugins, Node};
    use bevy::time::{Time, TimeUpdateStrategy, Virtual};
    use bevy_a11y::AccessibilityNode;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    /// Headless pickers app with a manual clock primed at zero.
    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(crate::foundations::CupertinoFoundationsPlugin);
        app.add_plugins(CupertinoPickersPlugin);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
        app.world_mut()
            .resource_mut::<Time<Virtual>>()
            .set_max_delta(Duration::from_secs(60));
        app.update();
        app
    }

    /// Advances `app` by `step` for one frame.
    fn tick(app: &mut App, step: Duration) {
        app.insert_resource(TimeUpdateStrategy::ManualDuration(step));
        app.update();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    }

    /// Triggers one focused key press on `entity`.
    fn press_key(app: &mut App, entity: Entity, key_code: bevy::input::keyboard::KeyCode) {
        let key = KeyboardInput {
            key_code,
            logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        };
        app.world_mut()
            .trigger(FocusedInput::new(entity, key, Entity::PLACEHOLDER));
    }

    #[test]
    fn wheel_keyboard_and_accessibility_mirror() {
        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let events: Arc<Mutex<Vec<usize>>> = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        let wheel = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoPicker::new()
                .items(["Red", "Green", "Blue", "Gold"])
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        app.world_mut()
            .entity_mut(wheel)
            .observe(move |event: On<CupertinoPickerChanged>| {
                sink.lock().expect("event sink").push(event.index);
            });
        app.update();

        // Enabled wheel: tab stop + adjustable a11y seeded at spawn.
        assert_eq!(
            app.world().entity(wheel).get::<TabIndex>(),
            Some(&TabIndex(0))
        );
        {
            let node = app
                .world()
                .entity(wheel)
                .get::<AccessibilityNode>()
                .expect("wheel a11y");
            assert_eq!(node.role(), Role::SpinButton);
            assert_eq!(node.numeric_value(), Some(0.0));
            assert_eq!(node.max_numeric_value(), Some(3.0));
            assert_eq!(node.label(), Some("Red"));
        }

        // ArrowDown scrolls one item; the selection sync reports it.
        press_key(&mut app, wheel, bevy::input::keyboard::KeyCode::ArrowDown);
        for _ in 0..12 {
            tick(&mut app, Duration::from_millis(50));
        }
        assert_eq!(
            app.world()
                .entity(wheel)
                .get::<CupertinoWheelState>()
                .expect("wheel state")
                .selected_index(),
            1
        );
        {
            let node = app
                .world()
                .entity(wheel)
                .get::<AccessibilityNode>()
                .expect("wheel a11y");
            assert_eq!(node.numeric_value(), Some(1.0));
            assert_eq!(node.label(), Some("Green"));
        }
        assert_eq!(*events.lock().expect("event sink"), vec![1]);

        // End jumps to the last item.
        press_key(&mut app, wheel, bevy::input::keyboard::KeyCode::End);
        for _ in 0..12 {
            tick(&mut app, Duration::from_millis(50));
        }
        assert_eq!(
            app.world()
                .entity(wheel)
                .get::<CupertinoWheelState>()
                .expect("wheel state")
                .selected_index(),
            3
        );

        // Disabled wheels lose the tab stop entirely.
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let disabled = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoPicker::new()
                .items(["A", "B"])
                .enabled(false)
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        app.update();
        assert!(app.world().entity(disabled).get::<TabIndex>().is_none());
    }

    #[test]
    fn wheel_index_edge_emits_one_selection_haptic() {
        // Flutter `picker.dart:268-276`: crossing onto a new item ticks
        // Selection exactly once per index edge — the timed arrow scroll
        // 0 -> 1 must tick once, and idle frames must not re-tick.
        #[allow(unused_imports, reason = "EntityEvent derive macro")]
        use bevy::prelude::EntityEvent;

        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let ticks: Arc<Mutex<Vec<CupertinoHapticKind>>> = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&ticks);
        let wheel = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoPicker::new()
                .items(["Red", "Green", "Blue", "Gold"])
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        app.world_mut()
            .entity_mut(wheel)
            .observe(move |event: On<CupertinoHapticRequested>| {
                sink.lock().expect("haptic sink").push(event.kind);
            });
        app.update();

        press_key(&mut app, wheel, bevy::input::keyboard::KeyCode::ArrowDown);
        for _ in 0..12 {
            tick(&mut app, Duration::from_millis(50));
        }
        assert_eq!(
            *ticks.lock().expect("haptic sink"),
            [CupertinoHapticKind::Selection]
        );
        // Idle frames never re-tick.
        for _ in 0..4 {
            tick(&mut app, Duration::from_millis(50));
        }
        assert_eq!(ticks.lock().expect("haptic sink").len(), 1);
    }

    #[test]
    fn on_scroll_end_reports_exactly_once_at_settle() {
        // Flutter `changeReportingBehavior.onScrollEnd`
        // (`picker.dart:191-199`): index crossings during the scroll
        // stay silent; one event fires when the wheel settles.
        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let events: Arc<Mutex<Vec<usize>>> = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        let wheel = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoPicker::new()
                .items(["Red", "Green", "Blue", "Gold"])
                .change_reporting_behavior(CupertinoChangeReportingBehavior::OnScrollEnd)
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        app.world_mut()
            .entity_mut(wheel)
            .observe(move |event: On<CupertinoPickerChanged>| {
                sink.lock().expect("event sink").push(event.index);
            });
        app.update();

        // A long keyboard jump crosses several indices mid-flight.
        press_key(&mut app, wheel, bevy::input::keyboard::KeyCode::End);
        for _ in 0..3 {
            tick(&mut app, Duration::from_millis(50));
        }
        assert!(
            events.lock().expect("event sink").is_empty(),
            "no report before settle"
        );
        for _ in 0..40 {
            tick(&mut app, Duration::from_millis(50));
        }
        assert_eq!(*events.lock().expect("event sink"), [3]);
        assert_eq!(
            app.world()
                .entity(wheel)
                .get::<CupertinoWheelState>()
                .expect("wheel state")
                .selected_index(),
            3
        );
    }
}
