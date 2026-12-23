//! Date-picker builder and column spawning (WP-4 split of
//! `date_picker.rs`): the fluent [`CupertinoDatePicker`] builder and
//! the per-column wheel spawns. The selection state and its
//! meridiem/validity logic live in `date_picker.rs`/`date_logic.rs`.

use std::sync::Arc;

use super::date_picker::{
    CupertinoDateColumn, CupertinoDateOrder, CupertinoDatePickerMode, CupertinoDatePickerState,
};
use super::{
    AlignItems, BackgroundColor, ChildOf, Color, Commands, CupertinoChangeReportingBehavior,
    CupertinoDateTime, CupertinoThemeData, CupertinoWheelKind, DATE_PICKER_COLUMN_PAD_DP,
    DATE_PICKER_HEIGHT, DATE_PICKER_WIDTH, Entity, Node, PickerColumnParams, Val,
    distribute_picker_column_widths, spawn_picker_column, usize_to_f32, wheel_pickable,
};
use crate::foundations::colors::CupertinoDynamicColor;
use crate::foundations::theme::CupertinoBgColor;

/// iOS-style multi-column date picker.
///
/// ```ignore
/// let picker = CupertinoDatePicker::new(
///     CupertinoDatePickerMode::DateAndTime,
///     CupertinoDateTime::new(2024, 6, 15, 12, 30, 0),
/// )
/// .min_date(CupertinoDateTime::new(2024, 1, 1, 0, 0, 0))
/// .max_date(CupertinoDateTime::new(2024, 12, 31, 23, 59, 0))
/// .use_24h_format(true)
/// .spawn(&mut commands, parent, &theme);
/// ```
pub struct CupertinoDatePicker {
    pub(super) state: CupertinoDatePickerState,
    pub(super) height: Option<f32>,
    width: Option<f32>,
    fill_parent: bool,
    background_color: Option<CupertinoDynamicColor>,
    pub(super) selection_overlay_builder: Option<Arc<super::CupertinoSelectionOverlayBuilder>>,
}

impl CupertinoDatePicker {
    /// Creates a date picker for `mode` at `initial`.
    #[must_use]
    pub fn new(mode: CupertinoDatePickerMode, initial: CupertinoDateTime) -> Self {
        Self {
            state: CupertinoDatePickerState::new(mode, initial),
            height: None,
            width: None,
            fill_parent: false,
            background_color: None,
            selection_overlay_builder: None,
        }
    }

    /// Overrides the drum height, which defaults to [`DATE_PICKER_HEIGHT`].
    ///
    /// Flutter sizes the picker by its parent (`SizedBox(height: 150)` in the
    /// gallery), so the wheels are centred in the requested height instead of
    /// the 216 dp intrinsic one. Non-finite or non-positive values are ignored.
    #[must_use]
    pub fn height(mut self, height: f32) -> Self {
        if height.is_finite() && height > 0.0 {
            self.height = Some(height);
        }
        self
    }

    /// Overrides the picker width in logical pixels (default
    /// [`DATE_PICKER_WIDTH`] 320, Flutter's `_kPickerWidth` minimum).
    #[must_use]
    pub fn width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.width = Some(width);
        }
        self
    }

    /// Sizes the picker content to its parent (`100%` width and height).
    ///
    /// Retained for source compatibility: CUP-03 made parent-filling the
    /// default (Flutter `date_picker.dart:232-233` "Sizes itself to its
    /// parent"), so this now only overrides an explicit
    /// [`Self::width`]/[`Self::height`]. `fill_parent(false)` keeps the
    /// explicit sizes, and unset sizes fill either way.
    #[must_use]
    pub const fn fill_parent(mut self, fill_parent: bool) -> Self {
        self.fill_parent = fill_parent;
        self
    }

    /// Paints the picker root with `color` (Flutter
    /// `backgroundColor`); unset keeps the transparent default.
    #[must_use]
    pub const fn background_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.background_color = Some(color);
        self
    }

    /// Sets the uniform row extent threaded to every column wheel
    /// (Flutter `itemExtent`, default 32).
    #[must_use]
    pub fn item_extent(mut self, item_extent: f32) -> Self {
        self.state = self.state.with_item_extent(item_extent);
        self
    }

    /// Sets when column changes are reported (Flutter
    /// `changeReportingBehavior`).
    #[must_use]
    pub fn change_reporting_behavior(mut self, behavior: CupertinoChangeReportingBehavior) -> Self {
        self.state = self.state.with_change_reporting_behavior(behavior);
        self
    }

    /// Sets the minimum selectable date/time.
    #[must_use]
    pub fn min_date(mut self, minimum: CupertinoDateTime) -> Self {
        self.state = self.state.with_minimum(minimum);
        self
    }

    /// Sets the maximum selectable date/time.
    #[must_use]
    pub fn max_date(mut self, maximum: CupertinoDateTime) -> Self {
        self.state = self.state.with_maximum(maximum);
        self
    }

    /// Switches between 12 h and 24 h formats.
    #[must_use]
    pub fn use_24h_format(mut self, use_24h: bool) -> Self {
        self.state = self.state.with_24h_format(use_24h);
        self
    }

    /// Sets the minute granularity.
    #[must_use]
    pub fn minute_interval(mut self, minute_interval: u32) -> Self {
        self.state = self.state.with_minute_interval(minute_interval);
        self
    }

    /// Sets the lowest year the year column can show.
    #[must_use]
    pub fn minimum_year(mut self, minimum_year: i32) -> Self {
        self.state = self.state.with_minimum_year(minimum_year);
        self
    }

    /// Sets the highest year the year column can show.
    #[must_use]
    pub fn maximum_year(mut self, maximum_year: i32) -> Self {
        self.state = self.state.with_maximum_year(maximum_year);
        self
    }

    /// Shows a `:` column between hour and minute.
    #[must_use]
    pub fn time_separator(mut self, show: bool) -> Self {
        self.state = self.state.with_time_separator(show);
        self
    }

    /// Enables or disables the picker.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.state = self.state.enabled(enabled);
        self
    }

    /// Sets the locale used for month names and medium date labels.
    ///
    /// Spawning snapshots the theme's locale over this value, so at spawn
    /// time the theme passed to `spawn` wins.
    #[must_use]
    pub fn locale(mut self, locale: bevy_ui_foundation::date::Locale) -> Self {
        self.state = self.state.with_locale(locale);
        self
    }

    /// Sets the column order of the date columns (Flutter
    /// `dateOrder`); defaults to [`CupertinoDateOrder::Mdy`].
    #[must_use]
    pub fn date_order(mut self, date_order: CupertinoDateOrder) -> Self {
        self.state = self.state.with_date_order(date_order);
        self
    }

    /// Shows weekday abbreviations beside the day numbers in date
    /// mode (Flutter `showDayOfWeek`).
    #[must_use]
    pub fn show_day_of_week(mut self, show: bool) -> Self {
        self.state = self.state.with_show_day_of_week(show);
        self
    }

    /// Installs the day-selectability predicate (Flutter
    /// `selectableDayPredicate`): rejected days are greyed out,
    /// excluded from semantics, and never reported. The predicate
    /// receives the candidate day at midnight.
    #[must_use]
    pub fn selectable_day_predicate(
        mut self,
        predicate: impl Fn(CupertinoDateTime) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.state = self.state.with_selectable_day_predicate(predicate);
        self
    }

    /// Snapshots picker labels and date order from a localization resource.
    ///
    /// Reads the AM/PM labels, the today label, the hour/minute semantics
    /// formats, and the date-column order from a localization resource
    /// value (WP-13/WP-7).
    ///
    /// Spawning cannot read the `CupertinoLocalizations` resource (spawn
    /// signatures take the theme), so hosts pass the resource value they
    /// inserted for their sync systems; a later [`Self::date_order`] call
    /// wins over the snapshotted order.
    #[must_use]
    pub fn localizations(
        mut self,
        localizations: &crate::foundations::localization::CupertinoLocalizations,
    ) -> Self {
        self.state = self
            .state
            .with_localizations(localizations)
            .with_date_order(localizations.date_picker_date_order.into());
        self
    }

    /// Installs a custom selection-overlay builder hook for every
    /// column (F10, Flutter `selectionOverlayBuilder`); see
    /// [`super::CupertinoPicker::selection_overlay_builder`].
    #[must_use]
    pub fn selection_overlay_builder(
        mut self,
        builder: impl Fn(&mut Commands, Entity, super::CupertinoSelectionOverlayContext) -> Entity
        + Send
        + Sync
        + 'static,
    ) -> Self {
        self.selection_overlay_builder = Some(Arc::new(builder));
        self
    }

    /// Sets the label marking today's row in the medium date column
    /// (Flutter `todayLabel`, default `"Today"`).
    #[must_use]
    pub fn today_label(mut self, label: impl Into<String>) -> Self {
        self.state = self.state.with_today_label(label);
        self
    }

    /// Borrows the configured state.
    #[must_use]
    pub const fn state(&self) -> &CupertinoDatePickerState {
        &self.state
    }

    /// Spawns the multi-column picker under `parent` and returns its root.
    ///
    /// The spawned state's locale is a snapshot of `theme.locale` taken at
    /// spawn time; it overrides any locale configured through
    /// [`Self::locale`] and drives the month and medium date column labels.
    ///
    /// Builder values are frozen at this first spawn (Flutter ignores
    /// `initialDateTime` changes after the first build): the spawned
    /// state is a clone, and later builder edits cannot reach it. The
    /// spawned component remains the programmatic API
    /// (`set_date_time` / `set_column_index`).
    #[must_use]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        let height = self.height.unwrap_or(DATE_PICKER_HEIGHT);
        let mut state = self.state.clone();
        state.locale = theme.locale.clone();
        let root = commands.spawn_empty().id();
        // CUP-03: the picker sizes itself to its parent by default
        // (Flutter `date_picker.dart:232-233,1314-1316` lays the
        // columns out tight against the incoming size); explicit
        // builder sizes still win, and the 216 dp reference height
        // remains the measured-fallback drum height until layout
        // reports the parent extent (C25).
        let node_width = if self.fill_parent || self.width.is_none() {
            Val::Percent(100.0)
        } else {
            Val::Px(self.width.unwrap_or(DATE_PICKER_WIDTH))
        };
        let node_height = if self.fill_parent || self.height.is_none() {
            Val::Percent(100.0)
        } else {
            Val::Px(height)
        };
        let background = self
            .background_color
            .map_or(Color::NONE, |color| theme.resolved_color(&color));
        commands.entity(root).insert((
            Node {
                width: node_width,
                height: node_height,
                // RTL spawn: the logical column order mirrors through
                // RowReverse (Flutter resolves the picker row against
                // textDirection, `date_picker.dart:84-129`).
                flex_direction: crate::components::shared::rtl_row_direction(theme.direction),
                align_items: AlignItems::Center,
                ..Node::default()
            },
            BackgroundColor(background),
            wheel_pickable(state.is_enabled()),
            state.clone(),
            ChildOf(parent),
        ));
        if let Some(color) = self.background_color {
            commands.entity(root).insert(CupertinoBgColor(color));
        }

        let columns = state.columns();
        let column_count = columns.len();
        let direction_factor = if theme.direction.is_rtl() { -1.0 } else { 1.0 };
        // CUP-03: only an explicit width is a spawn-time hint; a
        // parent-filled picker measures its columns from layout.
        let picker_width_px = self.width;
        // Column widths are measured from the longest localized
        // labels at the (unscaled — Flutter wraps the builds in
        // `withNoTextScaling`) picker style size, plus `2 × 12` dp
        // of padding per column; any remaining explicit width is
        // split between the first and last columns
        // (`_DatePickerLayoutDelegate`, `date_picker.dart:93-157`).
        // Without an explicit width the padded measured widths are
        // the shares themselves and the fixed `DATE_COLUMN_*`
        // constants remain only the invalid-font-size fallback
        // inside `measured_column_content_width`.
        let picker_font_size = theme.text_theme.date_time_picker.font_size;
        let content_widths: Vec<f32> = columns
            .iter()
            .map(|column| state.measured_column_content_width(*column, picker_font_size))
            .collect();
        let padded_total: f32 = content_widths
            .iter()
            .map(|width| DATE_PICKER_COLUMN_PAD_DP.mul_add(2.0, *width))
            .sum();
        let available_width = picker_width_px.unwrap_or(padded_total);
        let column_widths_px = distribute_picker_column_widths(
            &content_widths,
            available_width,
            DATE_PICKER_COLUMN_PAD_DP,
        );
        let picker_columns = columns
            .iter()
            .filter(|column| **column != CupertinoDateColumn::TimeSeparator)
            .count();
        let mut picker_ordinal = 0usize;
        for (position, column) in columns.into_iter().enumerate() {
            let width_px = column_widths_px.get(position).copied().unwrap_or(0.0);
            let share = if available_width > 0.0 {
                100.0 * width_px / available_width
            } else {
                100.0 / usize_to_f32(column_count)
            };
            let width_hint_px = picker_width_px.map(|_| width_px);
            let off_axis_factor = if column == CupertinoDateColumn::TimeSeparator {
                0.0
            } else {
                let ordinal = picker_ordinal;
                picker_ordinal += 1;
                column_off_axis_factor(state.mode(), ordinal, picker_columns, direction_factor)
            };
            spawn_date_column(
                commands,
                root,
                theme,
                &state,
                column,
                position,
                column_count,
                height,
                share,
                off_axis_factor,
                width_hint_px,
                self.selection_overlay_builder.clone(),
            );
        }
        root
    }
}

/// Per-mode off-axis rule (Flutter `date_picker.dart`): date columns
/// `(i - 1) * 0.3` (`:1672-1702` build loop), month-year `-0.3/+0.5`
/// (`:2028-2044`), date-and-time/time first `-0.45` and columns from
/// the second on `+0.45` (`:1285-1289`), all scaled by the text
/// direction factor. The `:` separator is not a picker column and
/// does not consume an ordinal.
const fn column_off_axis_factor(
    mode: CupertinoDatePickerMode,
    ordinal: usize,
    picker_columns: usize,
    direction_factor: f32,
) -> f32 {
    match mode {
        CupertinoDatePickerMode::Date => (usize_to_f32(ordinal) - 1.0) * 0.3 * direction_factor,
        CupertinoDatePickerMode::MonthYear => {
            if ordinal == 0 {
                -0.3 * direction_factor
            } else {
                0.5 * direction_factor
            }
        }
        CupertinoDatePickerMode::Time | CupertinoDatePickerMode::DateAndTime => {
            if ordinal == 0 {
                -0.45 * direction_factor
            } else if ordinal >= 2 || picker_columns == 2 {
                0.45 * direction_factor
            } else {
                0.0
            }
        }
    }
}

/// Spawns one column wheel of a date picker.
#[allow(
    clippy::too_many_arguments,
    reason = "column spawn mirrors the date picker spawn fields one for one"
)]
fn spawn_date_column(
    commands: &mut Commands,
    root: Entity,
    theme: &CupertinoThemeData,
    state: &CupertinoDatePickerState,
    column: CupertinoDateColumn,
    position: usize,
    column_count: usize,
    height: f32,
    width_share_percent: f32,
    off_axis_factor: f32,
    width_hint_px: Option<f32>,
    selection_overlay_builder: Option<Arc<super::CupertinoSelectionOverlayBuilder>>,
) {
    // C33: the `:` separator is a plain centred text node — no wheel,
    // no tab stop, no spin-button semantics.
    if column == CupertinoDateColumn::TimeSeparator {
        super::spawn_picker_separator(commands, root, theme, width_share_percent);
        return;
    }
    // CUP-14/CUP-15: the medium date column (millions of rows when
    // unbounded) and the year column (up to 9999 rows) generate
    // their labels lazily per pool slot through a provider over a
    // snapshot of this state, exactly like Flutter's builders
    // (`date_picker.dart:877-898,1580-1601`); the small columns keep
    // the materialized-labels path. Semantics labels follow the
    // same split: lazy columns announce their painted label (the
    // wheel's empty semantics vec falls back to it), so no
    // whole-column `Vec<String>` is built at spawn either way.
    let lazy_labels = matches!(
        column,
        CupertinoDateColumn::Date | CupertinoDateColumn::Year
    );
    let (labels, label_provider, item_count_override, semantics_labels) = if lazy_labels {
        let snapshot = state.clone();
        (
            Vec::new(),
            Some(super::wheel::WheelLabelProvider::new(move |index| {
                snapshot.column_label_at(column, index)
            })),
            Some(state.column_item_count(column)),
            Vec::new(),
        )
    } else {
        (
            state.column_labels(column),
            None,
            None,
            state.column_semantics_labels(column),
        )
    };
    // CUP-04: the medium column is the one genuinely unbounded
    // wheel (Flutter `date_picker.dart:877-898,753`: any index,
    // bounded only by `minimumDate`/`maximumDate` returning `null`
    // in the builder). Its snap runs `total_count: None` pivoted
    // onto the spawn selection (domain index `epoch - range_start`)
    // so live offsets stay near zero; the domain count still
    // drives label generation and the settle clamp.
    let (unbounded, index_offset) = if column == CupertinoDateColumn::Date {
        (
            true,
            i64::try_from(state.selected_index(column).unwrap_or(0)).unwrap_or(0),
        )
    } else {
        (false, 0)
    };
    spawn_picker_column(
        commands,
        root,
        theme,
        &labels,
        state.selected_index(column).unwrap_or(0),
        state.column_loops(column),
        state.is_enabled(),
        height,
        position,
        column_count,
        CupertinoWheelKind::DateColumn(column),
        None,
        PickerColumnParams {
            item_extent: state.item_extent(),
            width_share_percent,
            change_reporting_behavior: state.change_reporting_behavior(),
            semantics_labels,
            off_axis_factor,
            width_hint_px,
            selection_overlay_builder,
            item_count_override,
            label_provider,
            unbounded,
            index_offset,
            ..PickerColumnParams::new()
        },
    );
}
