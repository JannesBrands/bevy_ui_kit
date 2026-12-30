//! Cupertino pickers: the wheel drum, the date picker, and the timer picker.
//!
//! Mirrors Flutter's `cupertino/picker.dart` and `cupertino/date_picker.dart`:
//!
//! * [`CupertinoPicker`] is the content-agnostic wheel drum. It renders a
//!   fixed-extent item column inside a clipped viewport, paints the iOS 14
//!   selection overlay (`tertiarySystemFill`, 8 dp corners, 9 dp side margins),
//!   and drives a [`CupertinoWheelState`] paint/selection adapter on top of
//!   the foundation scroll stack.
//! * [`CupertinoDatePicker`] stacks one wheel per date/time column for each
//!   [`CupertinoDatePickerMode`], with 12 h/24 h formats and minimum/maximum
//!   date clamping.
//! * [`CupertinoTimerPicker`] stacks hour/minute/second wheels for a countdown
//!   duration in `hm`, `ms`, or `hms` mode.
//!
//! Date arithmetic is delegated to `bevy_ui_foundation::date` (backed by
//! the `jiff` crate): [`CupertinoDateTime`] wraps a foundation `Date`, and
//! [`days_from_civil`] / [`civil_from_days`] are the proleptic-Gregorian
//! conversions behind it.
//!
//! # Wheel scroll architecture (WP-3)
//!
//! Wheel motion is owned by the foundation scroll stack, exactly like
//! Flutter's delegation to `ListWheelScrollView` +
//! `FixedExtentScrollPhysics` (`cupertino/picker.dart:356-373`): each
//! wheel root is a foundation `ScrollView` carrying
//! `ScrollViewState`/`ScrollPosition` (pixel offset) and a
//! `FixedExtentSnap` policy, and the foundation sync pass steps
//! drags, wheel notches, flings (iOS friction projection, drag
//! `0.135`), and programmatic animations. `bevy_ui_cupertino` keeps only
//! the cylindrical paint projection (`wheel_paint.rs`: centre travel
//! `sin(angle) * radius`, non-uniform row scales, off-axis origin),
//! selection reporting/haptics (`wheel_selection.rs`), and the
//! slot-pool row recycling the drum paints through. The former local
//! phase machine (item-unit offset, own ballistic/spring phases,
//! manual column `top`) is deleted; `CupertinoWheelState` is now the
//! paint/selection adapter mirroring the foundation offset, with
//! `offset_items()` derived from pixels.
//!
//! Wheels are keyboard-operable adjustable spin buttons: each enabled
//! wheel root is a `TabIndex(0)` stop, arrow/`PageUp`/`PageDown`/`Home`/
//! `End` keys scroll it (see `wheel_observers.rs`), and the selected
//! index/label is mirrored into its `AccessibilityNode`. The centre
//! compensation (selected row centred in the drum) lives in the
//! paint layer: rows are painted at `legal_offset + centre +
//! cylindrical_travel`, and the drum height follows the measured
//! parent `ComputedNode` extent when layout has run (C25), so
//! `visible_items` is only the slot-pool sizing hint.

use bevy::app::{App, Plugin, Update};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::Changed;
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::picking::Pickable;
use bevy::prelude::{Color, Text, TextColor};
use bevy::text::{FontSize, Justify, TextFont, TextLayout};
use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, JustifyContent, Node, PositionType, Val,
};
use bevy_ui_foundation::{EasingCurve, TimedCurve};

use crate::foundations::colors::{CupertinoColors, CupertinoDynamicColor};
use crate::foundations::theme::{CupertinoBgColor, CupertinoTextColor, CupertinoThemeData};
use crate::{f32_to_i64, f32_to_usize, u32_to_f32, usize_to_f32};

mod date_logic;
mod date_measurement;
mod date_picker;
mod date_spawn;
mod date_time;
mod metrics;
mod picker;
mod picker_spawn;
mod programmatic_syncs;
mod selection_sync;
mod systems;
mod timer_picker;
mod wheel;
mod wheel_fonts;
mod wheel_observers;
mod wheel_paint;
mod wheel_selection;
mod wheel_spawn;

pub use self::date_picker::{
    CupertinoDateColumn, CupertinoDateOrder, CupertinoDatePickerMode, CupertinoDatePickerState,
    CupertinoSelectableDayPredicate,
};
pub use self::date_spawn::CupertinoDatePicker;
pub use self::date_time::{
    CupertinoDateTime, MAX_DATE_YEAR, MIN_DATE_YEAR, MONTH_ABBREVIATIONS, WEEKDAY_ABBREVIATIONS,
    civil_from_days, days_from_civil, days_in_month, hour_semantics_label, is_leap_year,
    medium_date_label, minute_semantics_label, today_utc, weekday_from_days,
};
pub use self::metrics::{
    CupertinoChangeReportingBehavior, CupertinoWheelMotionPhase, DATE_COLUMN_DATE_WIDTH_DP,
    DATE_COLUMN_DAY_PERIOD_WIDTH_DP, DATE_COLUMN_DAY_WIDTH_DP, DATE_COLUMN_HOUR_WIDTH_DP,
    DATE_COLUMN_MINUTE_WIDTH_DP, DATE_COLUMN_MONTH_WIDTH_DP, DATE_COLUMN_SCROLL_DURATION_SECS,
    DATE_COLUMN_SEPARATOR_WIDTH_DP, DATE_COLUMN_UNBOUNDED_DAYS, DATE_COLUMN_YEAR_WIDTH_DP,
    DATE_PICKER_COLUMN_PAD_DP, DATE_PICKER_HEIGHT, DATE_PICKER_WIDTH,
    DATE_TIME_PICKER_MAGNIFICATION, DATE_TIME_PICKER_SQUEEZE, DEFAULT_ITEM_EXTENT,
    DEFAULT_VISIBLE_ITEMS, MAX_TIMER_DURATION_SECS, MERIDIEM_SCROLL_DURATION_SECS,
    OVER_AND_UNDER_CENTER_OPACITY, PICKER_SQUEEZE, SELECTION_OVERLAY_HORIZONTAL_MARGIN,
    SELECTION_OVERLAY_RADIUS, TIMER_COLUMN_WIDTH_DP, TIMER_PICKER_COLUMN_PAD_DP,
    TIMER_PICKER_FONT_MAGNIFICATION, TIMER_PICKER_HMS_WIDTH, TIMER_PICKER_LABEL_FONT_SIZE_DP,
    TIMER_PICKER_LABEL_PAD_DP, WHEEL_DIAMETER_RATIO, WHEEL_MAX_VELOCITY_PX_PER_SEC,
    WHEEL_MIN_FLING_VELOCITY, WHEEL_MOMENTUM_FRICTION, WHEEL_PERSPECTIVE,
    WHEEL_SETTLE_TOLERANCE_VELOCITY_PX_PER_SEC, WHEEL_SPRING_DAMPING,
    WHEEL_SPRING_EFFECTIVE_DAMPING, WHEEL_SPRING_EFFECTIVE_STIFFNESS,
    WHEEL_SPRING_HANDOFF_VELOCITY, WHEEL_SPRING_MASS, WHEEL_SPRING_STIFFNESS, WHEEL_STOP_VELOCITY,
    WHEEL_TAP_TO_ITEM_DURATION_SECS, distribute_picker_column_widths, estimate_picker_text_width,
    widest_picker_text_width,
};
use self::metrics::{WHEEL_MAX_DT_SECS, WHEEL_POOL_BUFFER_SLOTS};
pub use self::picker::{
    CupertinoDateTimeChanged, CupertinoPicker, CupertinoPickerChanged,
    CupertinoPickerSelectedIndex, CupertinoSelectionOverlayBuilder,
    CupertinoSelectionOverlayContext, CupertinoTimerChanged, CupertinoWheelDrag,
    CupertinoWheelKind, CupertinoWheelTarget,
};
use self::picker::{wheel_pickable, wheel_semantics_properties};
use self::picker_spawn::{spawn_picker_column, spawn_picker_separator, wheel_scroll_config};
use self::programmatic_syncs::{
    sync_date_column_programmatic_system, sync_timer_column_programmatic_system,
};
use self::selection_sync::sync_wheel_selection_system;
use self::systems::{
    sync_date_picker_localizations_system, sync_date_picker_scope_locale_system,
    sync_wheel_visuals_system,
};
use self::timer_picker::timer_unit_word;
pub use self::timer_picker::{
    CupertinoTimerColumn, CupertinoTimerPicker, CupertinoTimerPickerMode, CupertinoTimerPickerState,
};
pub use self::wheel::CupertinoWheelState;
use self::wheel::normalize_visible_items;
use self::wheel_fonts::sync_wheel_fonts_system;
use self::wheel_observers::{attach_wheel_observers, sync_wheel_tab_index_system};
pub use self::wheel_selection::{animate_picker_to_item, jump_picker_to_item};
use self::wheel_selection::{normalize_date_settle, report_wheel_change, tap_picker_to_item};
pub use self::wheel_spawn::{
    BandContainerKind, CupertinoWheelBandCopy, CupertinoWheelFontStyle, CupertinoWheelItemText,
    CupertinoWheelLayout,
};
use self::wheel_spawn::{
    CupertinoWheelUnitLabel, PickerColumnParams, WheelOverlayParams, WheelSpawnParams,
    spawn_wheel_column,
};

// ── Plugin ──────────────────────────────────────────────────────────────

/// Marker resource making [`CupertinoPickersPlugin`] idempotent.
#[derive(Resource, Debug, Default)]
struct CupertinoPickersRegistered;

/// Registers the picker selection/paint systems.
///
/// Guarded-registers `UiFoundationPlugin` first (like the
/// `CupertinoPlugin` bundle) so a pickers-only host still gets the
/// foundation scroll sync that steps `FixedExtentSnap` settles,
/// drags, and wheel input on the wheel roots.
#[derive(Default)]
pub struct CupertinoPickersPlugin;

impl Plugin for CupertinoPickersPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app
            .world()
            .contains_resource::<CupertinoPickersRegistered>()
        {
            return;
        }
        if !app.is_plugin_added::<bevy_ui_foundation::UiFoundationPlugin>() {
            app.add_plugins(bevy_ui_foundation::UiFoundationPlugin);
        }
        app.init_resource::<CupertinoThemeData>()
            .init_resource::<CupertinoPickersRegistered>()
            .add_systems(
                Update,
                (
                    sync_date_column_programmatic_system,
                    // WP-24-7/CUP-F02: scope-locale label regeneration
                    // lands before the visuals pass repaints rows.
                    sync_date_picker_scope_locale_system,
                    // CUP-F09: live date-picker localization strings
                    // (AM/PM, today, hour/minute semantics formats)
                    // also refresh before the visuals pass.
                    sync_date_picker_localizations_system,
                    sync_timer_column_programmatic_system,
                    sync_wheel_tab_index_system,
                    sync_wheel_fonts_system,
                    // After the foundation sync pass: mirroring and
                    // reporting in the same frame the foundation
                    // stepped the offset keeps the adapter (and the
                    // owner states the programmatic syncs read next
                    // frame) fresh, so a just-arrived wheel is never
                    // retargeted to its previous index.
                    sync_wheel_selection_system.after(bevy_ui_foundation::sync_scroll_views_system),
                    sync_wheel_visuals_system,
                )
                    .chain(),
            );
    }
}
