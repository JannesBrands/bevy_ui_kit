//! Component markers of a spawned date picker.

use super::date_state::Md3DatePickerState;
use crate::core::events::Md3Date;
use crate::foundations::component_themes_more::Md3DatePickerThemeData;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;

/// Calendar day button of a spawned date picker.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3DateDayCell {
    /// Owning date picker entity.
    pub(super) picker: Entity,
    /// Date the button represents.
    pub(super) date: Md3Date,
}

/// Column wrapper of one in-month calendar day.
///
/// Flutter paints the range band across the full grid tile, so the band lives
/// on the 45.43 dp column wrapper instead of the 42 dp day circle. Adjacent
/// tiles then form one continuous `secondaryContainer` row like
/// `_HighlightPainterStyle.highlightAll` in `date_picker.dart`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3DateBandCell {
    /// Owning date picker entity.
    pub(super) picker: Entity,
    /// Date the column represents.
    pub(super) date: Md3Date,
}

/// Month/year headline of a spawned date picker.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3DateHeader {
    /// Owning date picker entity.
    pub(super) picker: Entity,
}

/// Month/year sub-header row of a spawned date picker (hidden while
/// the text-input presentation is active, like Flutter's dialog
/// which shows only header, divider, form and actions in input
/// mode).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3DateMonthRow {
    /// Owning date picker entity.
    pub(super) picker: Entity,
}

/// Day grid of a spawned date picker and the page it currently renders.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub(super) struct Md3DateGrid {
    /// Owning date picker entity.
    pub(super) picker: Entity,
    /// Year of the rendered month.
    pub(super) year: i32,
    /// Month of the rendered month in `1..=12`.
    pub(super) month: u8,
    /// Day button entities of the rendered page, in grid order.
    ///
    /// The repaint path iterates exactly these entities (`iter_many_mut`)
    /// instead of scanning every picker's days and filtering by owner.
    pub(super) cells: Vec<Entity>,
    /// Column-wrapper (band) entities of the rendered page, in grid order.
    pub(super) bands: Vec<Entity>,
    /// Weekday header text entities, in column order, so a live locale
    /// change can rewrite the weekday labels without respawning the row.
    pub(super) weekday_labels: Vec<Entity>,
    /// Weekday header row entity, translated with the day grid during
    /// a month page slide (Flutter's pages carry their weekday row).
    pub(super) weekday_row: Option<Entity>,
    /// Outgoing page container still sliding out beside the incoming
    /// page (Flutter's `PageView` keeps both pages mounted), despawned
    /// when the slide lands.
    pub(super) outgoing_page: Option<Entity>,
}

/// Autofocus marker on an input-presentation date field: while it
/// rides the field, the sync keeps re-asserting the full selection
/// until one survives a frame (the native buffer mirror can
/// otherwise pull the selection back to empty before the queued
/// native edits land).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3DateInputAutoSelect {
    /// Owning date picker entity.
    pub(super) picker: Entity,
}

/// Editable date text field of an input-presentation picker.
///
/// The marker sits on the `Md3TextField` root next to its
/// `Md3TextFieldState`. `invalid` latches when the committed text does
/// not parse (or names a disabled date) until a valid commit or a
/// calendar-driven repaint clears it.
///
/// Range input presentations carry two fields: the start field
/// (`is_end == false`) and the end field.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3DateInputField {
    /// Owning date picker entity.
    pub(super) picker: Entity,
    /// Whether the last commit failed validation.
    pub(super) invalid: bool,
    /// Whether this field commits the range end (vs. start/single).
    pub(super) is_end: bool,
}

/// Selected-date headline text entity of a modal date picker
/// (md-inputs WP-10/DP3); the sync rewrites it from
/// [`date_headline`](super::date_state::date_headline).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3DateHeadline {
    /// Owning date picker entity.
    pub(super) picker: Entity,
}

/// Calendar/input toggle button of a toggleable modal picker
/// (WP-10/DP3, WP-23-14/MAT-07): flips
/// [`Md3DatePickerState::show_input`] between the calendar and
/// input presentations.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3DateModeToggle {
    /// Owning date picker entity.
    pub(super) picker: Entity,
}

/// Header year button of a spawned date picker (WP-10/DP3): the
/// month-title row that toggles the year grid.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3DateYearToggle {
    /// Owning date picker entity.
    pub(super) picker: Entity,
}

/// Parsed value state of an `Md3InputDatePickerFormField` (WP-10/DP5).
///
/// Attached to the wrapper's text field next to its
/// `Md3TextFieldState`; the submit observer refreshes `value` on
/// every valid commit (compact-first parsing, ISO normalization).
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Md3InputDateFormFieldState {
    /// Last valid parsed date, if the field currently holds one.
    pub value: Option<Md3Date>,
    /// Whether an empty commit is accepted (clears `value`).
    pub accept_empty: bool,
    /// Error text for unparsable input; `None` uses the localized
    /// invalid-date builtin.
    pub error_format_text: Option<String>,
    /// Reserved split for parsed-but-unselectable input (the form
    /// field has no bounds, so this currently mirrors the format
    /// fallback; kept for API symmetry with the picker state).
    pub error_invalid_text: Option<String>,
}

/// One year button of the year grid (WP-10/DP3).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3DateYearCell {
    /// Owning date picker entity.
    pub(super) picker: Entity,
    /// Year the button selects.
    pub(super) year: i32,
}

/// Last state the visuals were synced from, used to skip the duplicate
/// repaint when an observer sync and the `Changed` frame sync run in the
/// same frame.
#[derive(Component, Debug, Clone, PartialEq)]
pub(super) struct Md3DateVisualSnapshot {
    pub(super) state: Md3DatePickerState,
    pub(super) input_invalid: bool,
    /// Scheme the paints were resolved from: a theme change differs
    /// here even when the picker state does not, so the sync does
    /// not gate out the repaint a scheme switch needs (the
    /// sub-header blend colours carry no theme binding).
    pub(super) scheme: Option<crate::foundations::color::Md3ColorScheme>,
}

/// Effective date-picker theme stamped by the builder at spawn
/// (WP-31/THEME-03).
///
/// The builder's `theme_data(…)` clone is filled from
/// `Md3Theme::date_picker_theme`, exactly like the surface slots.
///
/// The frame sync repaints day/today/range colours from it, falling back
/// to the resource theme's field for pickers spawned without one, so
/// builder-supplied day colours survive state-change repaints instead of
/// reverting to the resource theme.
#[derive(Component, Debug, Clone, PartialEq)]
pub(super) struct Md3DateEffectiveTheme {
    /// The merged picker theme resolved at spawn.
    pub(super) data: Md3DatePickerThemeData,
}

/// One header action that pages the calendar by a month.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3DateMonthStep {
    /// Owning date picker entity.
    pub(super) picker: Entity,
    /// `true` for the next month, `false` for the previous one.
    pub(super) forward: bool,
}

/// The `OK` action of a spawned date picker.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3DateConfirm {
    /// Owning date picker entity.
    pub(super) picker: Entity,
}
