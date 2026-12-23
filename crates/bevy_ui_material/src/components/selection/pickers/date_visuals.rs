//! Date-picker calendar repainting and activation handlers.

use super::common::{
    DATE_GRID_PAGE_WIDTH_DP, MONTH_SLIDE_SECS, Md3DateContainerTransition, Md3DateDialogKind,
    Md3DatePageSlide, Md3DatePickerContent, date_dialog_geometry, date_dialog_text_scale,
    date_grid_row_dp, picker_disabled_content, spawn_picker_row,
};
use super::date_spawn::{spawn_date_blank, spawn_date_cell, spawn_date_content, spawn_date_day};
use super::date_state::{
    Md3DatePickerState, date_headline, date_key, date_semantics_label, is_selected_date, shift_date,
};
use super::dialog_host::Md3PickerDialogHost;
use crate::components::text_inputs::Md3TextFieldState;
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::a11y::Md3A11yMeta;
use crate::core::assets::{Md3ButtonIcon, Md3IconId, material_symbol_glyph};
use crate::core::events::Md3Date;
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Disabled;
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes_more::{Md3DatePickerDayKind, Md3DatePickerThemeData};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeBorderColor, ThemeTextColor};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::{With, Without};
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut, SystemParam};
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::{Color, Text, TextColor};
use bevy::time::Time;
use bevy::ui::{
    BackgroundColor, BorderColor, InteractionDisabled, Node, UiRect, UiTransform, Val, Val2,
};
use bevy_ui_foundation::date::first_weekday_of_locale;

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
}

/// Editable date text field of an input-presentation picker.
///
/// The marker sits on the `Md3TextField` root next to its
/// [`Md3TextFieldState`]. `invalid` latches when the committed text does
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
/// [`Md3TextFieldState`]; the submit observer refreshes `value` on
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
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub(super) struct Md3DateVisualSnapshot {
    state: Md3DatePickerState,
    input_invalid: bool,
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

/// Queries used to repaint a calendar after its state changed.
#[derive(SystemParam)]
pub(in crate::components::selection) struct DatePickerVisuals<'w, 's> {
    pub(super) days: Query<
        'w,
        's,
        (
            Entity,
            &'static Md3DateDayCell,
            &'static mut BackgroundColor,
            &'static mut BorderColor,
            &'static mut Node,
            &'static mut Md3InteractionState,
            &'static mut Md3A11yMeta,
            &'static Children,
        ),
        (
            Without<Md3DateBandCell>,
            Without<Md3DateGrid>,
            Without<Md3DateContainerTransition>,
            Without<Md3DateMonthStep>,
            Without<Md3DateConfirm>,
            Without<Md3DateModeToggle>,
            Without<Md3DateYearToggle>,
        ),
    >,
    pub(super) texts: Query<
        'w,
        's,
        (
            &'static mut Text,
            &'static mut TextColor,
            &'static mut ThemeTextColor,
        ),
        Without<Md3DateDayCell>,
    >,
    pub(super) headers: Query<'w, 's, (Entity, &'static Md3DateHeader)>,
    /// Header chevron buttons, repainted disabled at the bounds
    /// (md-inputs WP-9/DP4).
    pub(super) steps: Query<
        'w,
        's,
        (
            Entity,
            &'static Md3DateMonthStep,
            &'static mut Md3InteractionState,
            &'static mut Md3A11yMeta,
            &'static Children,
        ),
        (
            Without<Md3DateConfirm>,
            Without<Md3DateModeToggle>,
            Without<Md3DateYearToggle>,
        ),
    >,
    /// Dialog headlines rewritten from the pending selection.
    pub(super) headlines: Query<'w, 's, (Entity, &'static Md3DateHeadline)>,
    /// Calendar/input toggle buttons (glyph + label follow the mode).
    pub(super) toggles: Query<
        'w,
        's,
        (
            Entity,
            &'static Md3DateModeToggle,
            &'static mut Md3A11yMeta,
            &'static Children,
        ),
        (
            Without<Md3DateConfirm>,
            Without<Md3DateMonthStep>,
            Without<Md3DateYearToggle>,
        ),
    >,
    /// Toggle glyph icons, swapped with the presentation.
    pub(super) toggle_icons: Query<'w, 's, &'static mut Md3ButtonIcon>,
    /// `OK` actions, disabled while a range is incomplete (WP-10).
    pub(super) confirms: Query<
        'w,
        's,
        (
            Entity,
            &'static Md3DateConfirm,
            &'static mut Md3InteractionState,
            &'static mut Md3A11yMeta,
            &'static Children,
        ),
        (
            Without<Md3DateMonthStep>,
            Without<Md3DateModeToggle>,
            Without<Md3DateYearToggle>,
        ),
    >,
    /// Content containers rebuilt on presentation changes (WP-10).
    pub(super) contents: Query<
        'w,
        's,
        (Entity, &'static mut Md3DatePickerContent, &'static Children),
        Without<Md3DateGrid>,
    >,
    /// Header year buttons (label follows the visible month).
    pub(super) year_toggles: Query<
        'w,
        's,
        (Entity, &'static Md3DateYearToggle, &'static mut Md3A11yMeta),
        (
            Without<Md3DateConfirm>,
            Without<Md3DateMonthStep>,
            Without<Md3DateModeToggle>,
        ),
    >,
    pub(super) grids: Query<
        'w,
        's,
        (
            Entity,
            &'static Md3DateGrid,
            &'static mut Node,
            &'static mut UiTransform,
            Option<&'static mut Md3DatePageSlide>,
            &'static Children,
        ),
        Without<Md3DateContainerTransition>,
    >,
    pub(super) containers: Query<
        'w,
        's,
        (
            Entity,
            &'static mut Node,
            &'static mut Md3DateContainerTransition,
        ),
        (With<Md3DateContainerTransition>, Without<Md3DateGrid>),
    >,
    pub(super) bands: Query<
        'w,
        's,
        (
            Entity,
            &'static Md3DateBandCell,
            &'static mut BackgroundColor,
        ),
        Without<Md3DateDayCell>,
    >,
    pub(super) date_inputs: Query<
        'w,
        's,
        (
            Entity,
            &'static mut Md3DateInputField,
            &'static mut Md3TextFieldState,
        ),
        Without<Md3DateDayCell>,
    >,
    pub(super) snapshots: Query<'w, 's, &'static Md3DateVisualSnapshot>,
    /// Hosting-dialog back-references of modal presentations (WP-22-7):
    /// confirm/cancel dismiss the host dialog, barrier/Escape
    /// dismissal restores the committed snapshot through it.
    pub(super) hosts: Query<'w, 's, (Entity, &'static Md3PickerDialogHost)>,
    /// Builder-stamped effective picker themes (WP-31/THEME-03).
    pub(super) effective_themes: Query<'w, 's, &'static Md3DateEffectiveTheme>,
}

impl DatePickerVisuals<'_, '_> {
    /// Returns `true` when the committed snapshot already matches
    /// `state` (the same gate [`Self::sync`] applies at entry), so the
    /// caller can skip the state clone entirely on unchanged pickers.
    pub(super) fn snapshot_current(&self, picker: Entity, state: &Md3DatePickerState) -> bool {
        let input_invalid = self
            .date_inputs
            .iter()
            .any(|(_, marker, _)| marker.picker == picker && marker.invalid);
        self.snapshots.get(picker).is_ok_and(|snapshot| {
            snapshot.state == *state && snapshot.input_invalid == input_invalid
        })
    }

    /// Returns `true` when `picker`'s content container still renders
    /// the presentation named by `state` (mode/input/years key).
    pub(super) fn content_matches(&self, picker: Entity, state: &Md3DatePickerState) -> bool {
        self.contents.iter().any(|(_, content, _)| {
            content.owner == picker
                && content.mode == state.mode
                && content.input_active == state.input_active()
                && content.show_years == state.show_years
                && (!state.show_years || content.decade == state.decade_start())
        })
    }

    /// Respawns the content container of `picker` for `state`'s
    /// presentation (WP-10/DP3 rebuild machinery): despawns the old
    /// subtree and spawns the new one through `spawn_date_content`,
    /// then records the new key. The committed snapshot and the
    /// pending selection live in the state, so they survive.
    pub(super) fn rebuild_content(
        &mut self,
        picker: Entity,
        state: &Md3DatePickerState,
        theme: &Md3Theme,
        commands: &mut Commands,
    ) {
        let Some((container, children)) =
            self.contents
                .iter()
                .find_map(|(entity, content, children)| {
                    (content.owner == picker)
                        .then_some((entity, children.iter().copied().collect::<Vec<_>>()))
                })
        else {
            return;
        };
        for child in children {
            commands.entity(child).despawn();
        }
        spawn_date_content(commands, container, theme, state, picker);
        if let Ok((_, mut content, _)) = self.contents.get_mut(container) {
            content.mode = state.mode;
            content.input_active = state.input_active();
            content.show_years = state.show_years;
            content.decade = state.decade_start();
        }
    }

    /// Returns `true` when `picker` still renders the month named by `state`.
    pub(super) fn grid_matches(&self, picker: Entity, state: &Md3DatePickerState) -> bool {
        self.grids.iter().any(|(_, grid, _, _, _, _)| {
            grid.picker == picker
                && grid.year == state.visible_year
                && grid.month == state.visible_month
        })
    }

    /// Rebuilds the day cells when the visible month changed.
    ///
    /// Flutter keeps the six-week grid mounted and pages it horizontally;
    /// the headless crate respawns the 42 cells for the new page so day
    /// labels, enabled states, and accessibility labels stay in sync.
    ///
    /// Focus is preserved across the respawn: the cell for the previously
    /// focused date (or, when the page moved, the selection start, else the
    /// same day-of-month) is refocused after the rebuild instead of
    /// stranding `InputFocus` on a despawned entity.
    #[allow(clippy::too_many_lines, reason = "cohesive grid rebuild step")]
    pub(super) fn rebuild_grid(
        &self,
        picker: Entity,
        state: &Md3DatePickerState,
        theme: Option<&Md3Theme>,
        focus: Option<&mut InputFocus>,
        commands: &mut Commands,
        force: bool,
    ) {
        let Some((grid, year, month, weekday_labels, children)) = self
            .grids
            .iter()
            .find(|(_, grid, _, _, _, _)| grid.picker == picker)
            .map(|(entity, grid, _, _, _, children)| {
                let children = children.iter().copied().collect::<Vec<_>>();
                (
                    entity,
                    grid.year,
                    grid.month,
                    grid.weekday_labels.clone(),
                    children,
                )
            })
        else {
            return;
        };
        if !force && year == state.visible_year && month == state.visible_month {
            return;
        }
        let Some(theme) = theme else {
            return;
        };
        let scheme = theme.color_scheme();
        // WP-31/THEME-03: the rebuilt band takes the themed range role.
        let range_token = theme
            .date_picker_theme
            .clone()
            .unwrap_or_default()
            .range_background();

        // Capture the focused day before its entity is despawned.
        let focused_date = focus
            .as_deref()
            .and_then(InputFocus::get)
            .and_then(|focused| self.days.get(focused).ok())
            .and_then(|(_, cell, ..)| (cell.picker == picker).then_some(cell.date));
        let in_new_page =
            |date: Md3Date| date.year == state.visible_year && date.month == state.visible_month;
        let refocus_date = focused_date
            .filter(|date| in_new_page(*date))
            .or_else(|| {
                let start = state.selection.start();
                in_new_page(start).then_some(start)
            })
            .or_else(|| {
                focused_date.map(|date| {
                    let day = date.day.min(Md3Date::days_in_month(
                        state.visible_year,
                        state.visible_month,
                    ));
                    Md3Date::new(state.visible_year, state.visible_month, day)
                })
            });

        for child in children {
            commands.entity(child).despawn();
        }
        let mut cells: Vec<Entity> = Vec::new();
        let mut bands: Vec<Entity> = Vec::new();
        let mut refocus_entity: Option<Entity> = None;
        let row_dp = date_grid_row_dp(state.dialog_orientation);
        // WP-13/X3: RTL rebuilds mirror each week's columns too.
        let rtl = theme.direction.is_rtl();
        for week in state.calendar_grid().chunks(7) {
            let week_row = spawn_picker_row(commands, grid, 0.0);
            let cells_in_row: Vec<&Option<Md3Date>> = if rtl {
                week.iter().rev().collect()
            } else {
                week.iter().collect()
            };
            for cell in cells_in_row {
                let slot = spawn_date_cell(commands, week_row, row_dp);
                if let Some(date) = cell {
                    commands.entity(slot).insert(Md3DateBandCell {
                        picker,
                        date: *date,
                    });
                    if state.is_in_range(*date) {
                        commands.entity(slot).insert((
                            BackgroundColor(scheme.color(range_token)),
                            ThemeBackgroundColor::new(range_token),
                        ));
                    }
                    bands.push(slot);
                    let day_entity = spawn_date_day(commands, slot, theme, state, picker, *date);
                    if Some(*date) == refocus_date {
                        refocus_entity = Some(day_entity);
                    }
                    cells.push(day_entity);
                } else {
                    spawn_date_blank(commands, slot, row_dp);
                }
            }
        }
        if let (Some(focus), Some(entity)) = (focus, refocus_entity) {
            focus.set(entity, FocusCause::Pressed);
        }
        // Flutter pages the rebuilt grid in from the side the new month
        // comes from (`calendar_date_picker.dart:748-765`): the incoming
        // page starts one page width away and slides to rest over 200 ms.
        let forward = (state.visible_year, state.visible_month) > (year, month);
        commands.entity(grid).insert((
            Md3DateGrid {
                picker,
                year: state.visible_year,
                month: state.visible_month,
                cells,
                bands,
                weekday_labels,
            },
            Md3DatePageSlide {
                from_offset_dp: if forward {
                    DATE_GRID_PAGE_WIDTH_DP
                } else {
                    -DATE_GRID_PAGE_WIDTH_DP
                },
                elapsed: 0.0,
                active: true,
            },
        ));
    }

    /// Advances every in-flight month page slide by one frame.
    ///
    /// The slide runs over 200 ms on `Curves.ease`
    /// (`calendar_date_picker.dart:748-765`); Reduced Motion snaps the page
    /// straight to rest.
    pub(super) fn advance_page_slides(&mut self, dt_secs: f32, reduced_motion: bool) {
        for (_, _, _, mut transform, slide, _) in &mut self.grids {
            let Some(mut slide) = slide else {
                continue;
            };
            if !slide.active {
                continue;
            }
            if reduced_motion || !dt_secs.is_finite() {
                slide.active = false;
                transform.translation = Val2::ZERO;
                continue;
            }
            slide.elapsed += dt_secs.max(0.0);
            let t = (slide.elapsed / MONTH_SLIDE_SECS).clamp(0.0, 1.0);
            if t >= 1.0 {
                slide.active = false;
                transform.translation = Val2::ZERO;
            } else {
                let eased = bevy_ui_foundation::EasingCurve::Ease.ease(t);
                transform.translation =
                    Val2::new(Val::Px(slide.from_offset_dp * (1.0 - eased)), Val::ZERO);
            }
        }
    }

    /// Advances date-picker container size animations by one frame.
    ///
    /// A mode switch retargets the 200 ms `Curves.easeIn` container run
    /// (`date_picker.dart:756-760`); the painted height is explicit only
    /// while animating and returns to `Val::Auto` at rest so the settled
    /// layout stays exactly the spawn layout. Reduced Motion snaps.
    pub(super) fn advance_containers(&mut self, dt_secs: f32, reduced_motion: bool) {
        for (_, mut node, mut transition) in &mut self.containers {
            transition.anim.advance(&mut node, dt_secs, reduced_motion);
        }
    }

    /// Repaints every day cell and the headline of `picker`.
    ///
    /// Mirrors the roles [`spawn_date_day`](super::date_spawn::spawn_date_day)
    /// applies: a selected day is filled with `primary`/`onPrimary`, an
    /// enabled day uses `onSurface`, and a day outside the constraints is
    /// drawn `onSurfaceVariant` and disabled (`calendar_date_picker.dart`
    /// selected/inactive day roles).
    ///
    /// Only this picker's recorded day/band entities are visited (no scan
    /// over every picker's cells), and a state that was already synced this
    /// frame is skipped entirely so the observer path and the `Changed`
    /// frame path never repaint twice.
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive widget visual synchronisation step"
    )]
    pub(super) fn sync(
        &mut self,
        picker: Entity,
        state: &Md3DatePickerState,
        theme: Option<&Md3Theme>,
        focus: Option<&mut InputFocus>,
        commands: &mut Commands,
    ) {
        let input_invalid = self
            .date_inputs
            .iter()
            .any(|(_, marker, _)| marker.picker == picker && marker.invalid);
        let previous_locale = self
            .snapshots
            .get(picker)
            .ok()
            .map(|snapshot| snapshot.state.locale.clone());
        if let Ok(snapshot) = self.snapshots.get(picker)
            && snapshot.state == *state
            && snapshot.input_invalid == input_invalid
        {
            return;
        }
        let locale_changed = previous_locale
            .as_ref()
            .is_some_and(|previous| previous != &state.locale);
        // Mode switches retarget the container-height run here (instead of
        // in `advance_containers`, whose query must not also borrow the
        // picker state — observers hold `&mut Md3DatePickerState`).
        if let Ok((_, _, mut transition)) = self.containers.get_mut(picker) {
            // The animation target height carries the same single
            // text-scale application as the spawn geometry (WP-11/T19)
            // — range-aware, because the 1.3 range clamp differs from
            // the 3.0 single-date clamp.
            let dialog_kind = Md3DateDialogKind::from_selection(
                state.mode,
                state.selection,
                state.input_active(),
            );
            let text_scale = theme.map_or(1.0, |theme| date_dialog_text_scale(theme, dialog_kind));
            // Keyed by (mode, input_active) since WP-23-14/MAT-07:
            // a calendar <-> input toggle inside one toggleable
            // presentation retargets the container animation to the
            // other presentation's height, like Flutter's
            // entry-mode-driven `_dialogSize`.
            transition.anim.retarget_if_changed(
                (state.mode, state.input_active()),
                date_dialog_geometry(
                    state.mode,
                    state.input_active(),
                    state.dialog_orientation,
                    None,
                    text_scale,
                    dialog_kind,
                )
                .1,
            );
        }
        let scheme = theme.map(Md3Theme::color_scheme);
        // WP-31/THEME-03: the builder-stamped effective picker theme
        // wins over the resource field (spawn/sync parity); rebuilds
        // receive a merged theme clone when the two differ so the
        // respawned cells repaint from the same slots.
        let stamped_theme = self
            .effective_themes
            .get(picker)
            .ok()
            .map(|stamp| stamp.data.clone());
        let picker_theme = stamped_theme
            .clone()
            .or_else(|| theme.and_then(|theme| theme.date_picker_theme.clone()))
            .unwrap_or_default();
        let effective_theme_owned = match (&stamped_theme, theme) {
            (Some(data), Some(theme)) if theme.date_picker_theme.as_ref() != Some(data) => {
                let mut merged = theme.clone();
                merged.date_picker_theme.clone_from(&stamped_theme);
                Some(merged)
            }
            _ => None,
        };
        let rebuild_theme = effective_theme_owned.as_ref().or(theme);

        // This picker's recorded entities (populated at spawn/rebuild);
        // fall back to a filtered scan only for a grid that predates the
        // recorded lists.
        let (mut day_entities, mut band_entities) = (Vec::new(), Vec::new());
        if let Some((_, grid, _, _, _, _)) = self
            .grids
            .iter()
            .find(|(_, grid, _, _, _, _)| grid.picker == picker)
        {
            day_entities.clone_from(&grid.cells);
            band_entities.clone_from(&grid.bands);
        }
        if day_entities.is_empty() {
            day_entities = self
                .days
                .iter()
                .filter_map(|(entity, cell, ..)| (cell.picker == picker).then_some(entity))
                .collect();
        }
        if band_entities.is_empty() {
            band_entities = self
                .bands
                .iter()
                .filter_map(|(entity, band, _)| (band.picker == picker).then_some(entity))
                .collect();
        }

        for entity in &day_entities {
            let Ok((
                entity,
                cell,
                mut background,
                mut border,
                mut node,
                mut interaction,
                mut a11y,
                children,
            )) = self.days.get_mut(*entity)
            else {
                continue;
            };
            let enabled = state.is_date_enabled(cell.date);
            // Bounds-first paint (WP-9/DP2): a selected day the host
            // moved out of bounds repaints disabled/unselected.
            let selected = enabled && is_selected_date(state, cell.date);
            let today_date = state
                .today
                .is_some_and(|today| date_key(today) == date_key(cell.date));
            let today = !selected && today_date;
            // WP-31/THEME-03: themed day roles (bounds-first kind,
            // selected > today > range precedence, matching the
            // previous `date_day_tokens` defaults when unset).
            let kind = if !enabled {
                Md3DatePickerDayKind::Disabled
            } else if selected {
                Md3DatePickerDayKind::Selected
            } else if today_date {
                Md3DatePickerDayKind::Today
            } else if state.is_in_range(cell.date) {
                Md3DatePickerDayKind::Range
            } else {
                Md3DatePickerDayKind::Default
            };
            let (background_token, text_token) = picker_theme.resolve_day(kind);
            let (today_border_token, today_border_width) = picker_theme.today_border();

            background.0 = background_token
                .zip(scheme.as_ref())
                .map_or(Color::NONE, |(token, scheme)| scheme.color(token));
            node.border = if today {
                UiRect::all(Val::Px(today_border_width))
            } else {
                UiRect::ZERO
            };
            if today {
                if let Some(scheme) = scheme.as_ref() {
                    *border = BorderColor::all(scheme.color(today_border_token));
                }
                commands
                    .entity(entity)
                    .insert(ThemeBorderColor::new(today_border_token));
            } else {
                *border = BorderColor::all(Color::NONE);
                commands.entity(entity).remove::<ThemeBorderColor>();
            }
            interaction.selected = selected;
            interaction.disabled = !enabled;
            a11y.selected = selected;
            a11y.disabled = !enabled;
            // The screen-reader label follows the (live-synced) locale;
            // the visible day number below stays ASCII digits.
            a11y.label = Some(date_semantics_label(state, cell.date));

            if let Some(token) = background_token {
                commands
                    .entity(entity)
                    .insert(ThemeBackgroundColor::new(token));
            } else {
                commands.entity(entity).remove::<ThemeBackgroundColor>();
            }
            commands
                .entity(entity)
                .insert(ThemeTextColor::new(text_token));
            if enabled {
                commands
                    .entity(entity)
                    .remove::<(InteractionDisabled, Md3Disabled)>();
            } else {
                commands
                    .entity(entity)
                    .insert((InteractionDisabled, Md3Disabled));
            }

            for child in children.iter().copied() {
                if let Ok((_, mut color, mut theme_color)) = self.texts.get_mut(child) {
                    if let Some(scheme) = scheme.as_ref() {
                        // Disabled days fade to `onSurface` at 38 %
                        // (WP-9/DP2); enabled days take the token colour.
                        color.0 = if enabled {
                            scheme.color(text_token)
                        } else {
                            picker_disabled_content(scheme)
                        };
                    }
                    theme_color.0 = text_token;
                }
            }
        }

        // Range band: Flutter paints `rangeSelectionBackgroundColor`
        // (`secondaryContainer`) across every tile strictly between the two
        // endpoints, so the band colours the full column wrapper and the day
        // circle above it stays transparent.
        for entity in &band_entities {
            let Ok((entity, band, mut background)) = self.bands.get_mut(*entity) else {
                continue;
            };
            let in_range = state.is_in_range(band.date);
            let range_token = picker_theme.range_background();
            background.0 = if in_range {
                scheme
                    .as_ref()
                    .map_or(Color::NONE, |scheme| scheme.color(range_token))
            } else {
                Color::NONE
            };
            if in_range {
                commands
                    .entity(entity)
                    .insert(ThemeBackgroundColor::new(range_token));
            } else {
                commands.entity(entity).remove::<ThemeBackgroundColor>();
            }
        }

        if locale_changed {
            let weekday_entities = self
                .grids
                .iter()
                .find(|(_, grid, _, _, _, _)| grid.picker == picker)
                .map_or_else(Vec::new, |(_, grid, _, _, _, _)| {
                    grid.weekday_labels.clone()
                });
            let rtl = theme.is_some_and(|theme| theme.direction.is_rtl());
            for (entity, label) in weekday_entities
                .iter()
                .zip(state.weekday_labels_visual(rtl))
            {
                if let Ok((mut text, _, _)) = self.texts.get_mut(*entity) {
                    text.0 = label;
                }
            }
        }

        for (entity, header) in &self.headers {
            if header.picker != picker {
                continue;
            }
            if let Ok((mut text, _, _)) = self.texts.get_mut(entity) {
                format!("{} {}", state.month_name(), state.visible_year).clone_into(&mut text.0);
            }
        }

        // Month chevrons disable at the bounds (WP-9/DP4): interaction,
        // semantics, and the glyph fade to `onSurface` at 38 %.
        for (entity, step, mut interaction, mut a11y, children) in &mut self.steps {
            if step.picker != picker {
                continue;
            }
            // In the year grid the chevrons page decades (WP-10/DP3);
            // otherwise they page months.
            let year_mode = state.show_years && !state.input_active();
            let can_step = if year_mode {
                if step.forward {
                    state.can_next_decade()
                } else {
                    state.can_previous_decade()
                }
            } else if step.forward {
                state.can_next_month()
            } else {
                state.can_previous_month()
            };
            interaction.disabled = !can_step;
            a11y.disabled = !can_step;
            if can_step {
                commands
                    .entity(entity)
                    .remove::<(InteractionDisabled, Md3Disabled)>();
            } else {
                commands
                    .entity(entity)
                    .insert((InteractionDisabled, Md3Disabled));
            }
            for child in children.iter().copied() {
                if let Ok((_, mut color, _)) = self.texts.get_mut(child)
                    && let Some(scheme) = scheme.as_ref()
                {
                    color.0 = if can_step {
                        scheme.color(SemanticToken::OnSurfaceVariant)
                    } else {
                        picker_disabled_content(scheme)
                    };
                }
            }
        }

        // Dialog headline follows the pending selection (WP-10/DP3).
        for (entity, headline) in &self.headlines {
            if headline.picker != picker {
                continue;
            }
            if let Ok((mut text, _, _)) = self.texts.get_mut(entity) {
                date_headline(state).clone_into(&mut text.0);
            }
        }

        // Year-button labels follow the visible month (WP-10/DP3).
        for (_, toggle, mut a11y) in &mut self.year_toggles {
            if toggle.picker == picker {
                a11y.label = Some(format!("{} {}", state.month_name(), state.visible_year));
            }
        }

        // Mode toggle glyph/label follow the active presentation:
        // calendar showing → edit glyph (switch to input); input
        // showing → calendar glyph (WP-10/DP3).
        for (_, toggle, mut a11y, children) in &mut self.toggles {
            if toggle.picker != picker {
                continue;
            }
            let input_active = state.input_active();
            let (icon, label) = if input_active {
                (
                    Md3IconId::CalendarToday,
                    md3_builtin_label(&state.locale, Md3BuiltInLabel::ShowCalendar),
                )
            } else {
                (
                    Md3IconId::Edit,
                    md3_builtin_label(&state.locale, Md3BuiltInLabel::ShowInput),
                )
            };
            a11y.label = Some(label.to_owned());
            let glyph = material_symbol_glyph(&icon);
            for child in children.iter().copied() {
                if let Ok((mut text, _, _)) = self.texts.get_mut(child) {
                    glyph.clone_into(&mut text.0);
                }
                if let Ok(mut button_icon) = self.toggle_icons.get_mut(child) {
                    button_icon.icon = icon.clone();
                }
            }
        }

        // OK stays disabled while a range endpoint is missing
        // (WP-10/DP3 range gating), with the disabled fade.
        let range_incomplete = state.range_incomplete();
        for (entity, confirm, mut interaction, mut a11y, children) in &mut self.confirms {
            if confirm.picker != picker {
                continue;
            }
            interaction.disabled = range_incomplete;
            a11y.disabled = range_incomplete;
            if range_incomplete {
                commands
                    .entity(entity)
                    .insert((InteractionDisabled, Md3Disabled));
            } else {
                commands
                    .entity(entity)
                    .remove::<(InteractionDisabled, Md3Disabled)>();
            }
            for child in children.iter().copied() {
                if let Ok((_, mut color, _)) = self.texts.get_mut(child)
                    && let Some(scheme) = scheme.as_ref()
                {
                    color.0 = if range_incomplete {
                        picker_disabled_content(scheme)
                    } else {
                        scheme.color(
                            picker_theme
                                .confirm_button_foreground_color
                                .unwrap_or(SemanticToken::Primary),
                        )
                    };
                }
            }
        }

        // Input fields mirror the selection as ISO text unless the last
        // commit was invalid (the user's digits stay put): the start
        // field tracks the start date, the end field the range end
        // (empty while the range is incomplete).
        for (_, marker, mut field_state) in &mut self.date_inputs {
            if marker.picker != picker || marker.invalid {
                continue;
            }
            let formatted = if marker.is_end {
                state.selection.end().map_or_else(String::new, |end| {
                    format!("{:04}-{:02}-{:02}", end.year, end.month, end.day)
                })
            } else {
                let start = state.selection.start();
                format!("{:04}-{:02}-{:02}", start.year, start.month, start.day)
            };
            if field_state.value != formatted {
                field_state.value = formatted;
                field_state.cursor = field_state.value.len();
                field_state.selection = None;
                field_state.error_text.clear();
                field_state.error_decoration = false;
            }
        }

        // Rebuild last: commands for the old cells are already queued, so the
        // despawns run after their repaint updates instead of invalidating them.
        // A locale change whose week start differs (e.g. en-US Sunday ->
        // de-DE Monday) also forces the rebuild so leading blank cells
        // shift; same-week-start locale changes only repaint labels above.
        let week_start_changed = previous_locale.as_ref().is_some_and(|previous| {
            first_weekday_of_locale(previous) != first_weekday_of_locale(&state.locale)
        });
        if !self.grid_matches(picker, state) || week_start_changed {
            self.rebuild_grid(
                picker,
                state,
                rebuild_theme,
                focus,
                commands,
                week_start_changed,
            );
        }

        // Presentation rebuilds (WP-10/DP3): mode, input toggle, and
        // year-grid changes respawn the content container. Without a
        // theme the respawn cannot run this frame; skip the snapshot
        // so the next sync retries instead of marking it done.
        if !self.content_matches(picker, state) {
            let Some(theme) = rebuild_theme else {
                return;
            };
            self.rebuild_content(picker, state, theme, commands);
        }

        commands.entity(picker).insert(Md3DateVisualSnapshot {
            state: state.clone(),
            input_invalid,
        });
    }
}

/// Repaints calendars whose [`Md3DatePickerState`] changed after spawning,
/// and keeps each picker's locale live against `Md3Theme::locale`.
///
/// Programmatic state changes (`show_month`, `select`, constraint
/// updates) have no observer to hook into, so the frame system reapplies
/// the same visuals the spawn snapshot used; the snapshot gate in `sync`
/// keeps that to one repaint per actual change.
///
/// A theme-locale change alone fires no `Changed<Md3DatePickerState>`, so
/// this system iterates every picker (pickers are few and the gate
/// early-outs). When the theme resource's locale *changes* since the
/// previous frame (an edge, tracked in a `Local`), every picker's
/// `state.locale` is rewritten from it. The week-start grid, weekday/month
/// labels, typed-date parsing, and the invalid-date message then all
/// follow the live theme instead of the spawn snapshot.
///
/// A picker spawned against a builder theme that differs from the
/// resource keeps its spawn snapshot until the resource locale actually
/// moves.
pub(in crate::components::selection) fn sync_date_picker_visuals_system(
    time: Option<Res<Time>>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mut pickers: Query<(Entity, &mut Md3DatePickerState)>,
    mut visuals: DatePickerVisuals,
    theme: Option<Res<Md3Theme>>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
    mut last_theme_locale: Local<Option<bevy_ui_foundation::date::Locale>>,
) {
    let theme_locale = theme.as_deref().map(|theme| theme.locale.clone());
    let locale_edge = match (&theme_locale, &*last_theme_locale) {
        (Some(current), Some(previous)) => current != previous,
        _ => false,
    };
    if let Some(current) = &theme_locale {
        *last_theme_locale = Some(current.clone());
    }
    for (picker, mut state) in &mut pickers {
        if locale_edge
            && let Some(current) = &theme_locale
            && state.locale != *current
        {
            state.locale = current.clone();
        }
        // Grid arrow navigation (md-inputs WP-9/DP4): while a day cell
        // of this picker is focused, arrow keys move focus by ±1 day
        // (Left/Right, mirrored under RTL) or ±7 days (Up/Down). The
        // selection itself does not move; activation still selects.
        let mut nav_target: Option<Md3Date> = None;
        if let (Some(keys), Some(focus)) = (keys.as_deref(), focus.as_deref())
            && let Some(focused) = focus.get()
            && let Ok((_, cell, ..)) = visuals.days.get(focused)
            && cell.picker == picker
        {
            let horizontal_sign: i32 = if theme
                .as_deref()
                .is_some_and(|theme| theme.direction.is_rtl())
            {
                -1
            } else {
                1
            };
            let delta_days = if keys.just_pressed(KeyCode::ArrowRight) {
                horizontal_sign
            } else if keys.just_pressed(KeyCode::ArrowLeft) {
                -horizontal_sign
            } else if keys.just_pressed(KeyCode::ArrowDown) {
                7
            } else if keys.just_pressed(KeyCode::ArrowUp) {
                -7
            } else {
                0
            };
            if delta_days != 0
                && let Some(target) = shift_date(cell.date, delta_days)
                && state.is_date_enabled(target)
            {
                state.visible_year = target.year;
                state.visible_month = target.month;
                state.clamp_visible_to_bounds();
                nav_target = Some(target);
            }
        }
        // Unchanged pickers skip the clone and the repaint entirely
        // (the snapshot gate `sync` would apply anyway). A pending
        // arrow move must never gate out even when it stays on the
        // visible month (`state` then still equals the snapshot): the
        // queued focus move below is the whole point of the nav.
        if nav_target.is_none() && visuals.snapshot_current(picker, &state) {
            continue;
        }
        // Clone the small state so the component borrow is released before
        // the (longer) repaint; observers keep the same no-overlap rule.
        let state = (*state).clone();
        visuals.sync(
            picker,
            &state,
            theme.as_deref(),
            focus.as_deref_mut(),
            &mut commands,
        );
        // Focus lands on the target day of the (possibly rebuilt) grid.
        // The rebuild spawns its cells through commands, so the search
        // runs in a queued closure after those spawns apply — a direct
        // query here would still see the despawned page.
        if let Some(target) = nav_target {
            commands.queue(move |world: &mut bevy::ecs::world::World| {
                let target_entity = {
                    let mut cells = world.query::<(Entity, &Md3DateDayCell)>();
                    cells.iter(world).find_map(|(entity, cell)| {
                        (cell.picker == picker && cell.date == target).then_some(entity)
                    })
                };
                if let (Some(entity), Some(mut focus)) =
                    (target_entity, world.get_resource_mut::<InputFocus>())
                {
                    focus.set(entity, FocusCause::Navigated);
                }
            });
        }
    }
    let dt_secs = time.as_deref().map_or(0.0, Time::delta_secs);
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);
    visuals.advance_page_slides(dt_secs, reduced_motion);
    visuals.advance_containers(dt_secs, reduced_motion);
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        reason = "test fixtures assert on spawned entities"
    )]
    use super::super::date_builder::Md3DatePicker;
    use super::super::date_state::{Md3DatePickerMode, Md3DatePickerState};
    use super::Md3DateInputField;
    use crate::Md3Plugin;
    use crate::components::text_inputs::Md3TextFieldState;
    use crate::core::events::{Md3Date, Md3TextSubmitted};
    use crate::foundations::theme::Md3Theme;
    use bevy::app::App;
    use bevy::prelude::{MinimalPlugins, Text};

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(Md3Plugin);
        app
    }

    #[test]
    fn theme_locale_change_repaints_calendar_live() {
        let mut app = test_app();
        let parent = app.world_mut().spawn_empty().id();
        let theme = Md3Theme::default();
        let picker = {
            let mut commands = app.world_mut().commands();
            Md3DatePicker::new(Md3DatePickerState::new_single(
                Md3DatePickerMode::Docked,
                Md3Date::new(2026, 1, 15),
            ))
            .spawn(&mut commands, parent, &theme)
        };
        app.update();

        let texts = |app: &App| -> Vec<String> {
            let mut found = Vec::new();
            let mut stack = vec![picker];
            while let Some(entity) = stack.pop() {
                if let Some(text) = app.world().get::<Text>(entity) {
                    found.push(text.0.clone());
                }
                if let Some(children) = app.world().get::<bevy::ecs::hierarchy::Children>(entity) {
                    stack.extend(children.iter());
                }
            }
            found
        };
        assert!(texts(&app).iter().any(|text| text == "January 2026"));
        assert!(texts(&app).iter().any(|text| text == "S"));

        // Runtime theme-locale switch (de starts weeks on Monday).
        let mut german = Md3Theme::default();
        german.set_locale(bevy_ui_foundation::date::Locale::parse("de-DE").expect("de-DE locale"));
        app.world_mut().insert_resource(german);
        app.update();

        let state = app
            .world()
            .get::<Md3DatePickerState>(picker)
            .expect("picker state");
        assert_eq!(state.locale.as_str(), "de-DE", "state locale follows theme");
        let texts = texts(&app);
        assert!(
            texts.iter().any(|text| text == "Januar 2026"),
            "header repainted in German, got {texts:?}"
        );
        assert!(
            texts.iter().any(|text| text == "M"),
            "weekday labels repainted (Monday-first), got {texts:?}"
        );
        // Typed-date parsing follows the live locale too (day-first).
        assert_eq!(
            crate::components::selection::pickers::date_state::parse_date_text(
                "05/06/2026",
                &state.locale,
            ),
            Some(Md3Date::new(2026, 6, 5))
        );
    }

    #[test]
    fn modal_input_commits_typed_dates_and_flags_invalid_ones() {
        let mut app = test_app();
        let parent = app.world_mut().spawn_empty().id();
        let theme = Md3Theme::default();
        let picker = {
            let mut commands = app.world_mut().commands();
            Md3DatePicker::new(Md3DatePickerState::new_single(
                Md3DatePickerMode::ModalInput,
                Md3Date::new(2026, 1, 15),
            ))
            .spawn(&mut commands, parent, &theme)
        };
        app.update();

        // The dialog root is not a button.
        assert!(
            app.world()
                .get::<bevy::ui_widgets::Button>(picker)
                .is_none()
        );

        let field_entity = {
            let mut found = None;
            let mut stack = vec![picker];
            while let Some(entity) = stack.pop() {
                if app.world().get::<Md3DateInputField>(entity).is_some() {
                    found = Some(entity);
                }
                if let Some(children) = app.world().get::<bevy::ecs::hierarchy::Children>(entity) {
                    stack.extend(children.iter());
                }
            }
            found.expect("date input field")
        };

        let set_and_submit = |app: &mut App, text: &str| {
            {
                let mut state = app
                    .world_mut()
                    .get_mut::<Md3TextFieldState>(field_entity)
                    .expect("field state");
                state.value = text.to_owned();
                state.cursor = state.value.len();
                state.selection = None;
            }
            app.world_mut().trigger(Md3TextSubmitted {
                entity: field_entity,
                value: text.to_owned(),
            });
            app.update();
        };

        // Valid ISO text moves the selection and the visible page.
        set_and_submit(&mut app, "2026-03-05");
        let state = app
            .world()
            .get::<Md3DatePickerState>(picker)
            .expect("picker state");
        assert_eq!(state.selection.start(), Md3Date::new(2026, 3, 5));
        assert_eq!(state.visible_month, 3);
        let marker = app
            .world()
            .get::<Md3DateInputField>(field_entity)
            .expect("marker");
        assert!(!marker.invalid);

        // The header shows the localized month name.
        let mut stack = vec![picker];
        let mut header_found = false;
        while let Some(entity) = stack.pop() {
            if app
                .world()
                .get::<Text>(entity)
                .is_some_and(|text| text.0 == "March 2026")
            {
                header_found = true;
            }
            if let Some(children) = app.world().get::<bevy::ecs::hierarchy::Children>(entity) {
                stack.extend(children.iter());
            }
        }
        assert!(header_found, "header should read \"March 2026\"");

        // Invalid text latches the error and leaves the selection alone.
        set_and_submit(&mut app, "2026-02-30");
        let state = app
            .world()
            .get::<Md3DatePickerState>(picker)
            .expect("picker state");
        assert_eq!(state.selection.start(), Md3Date::new(2026, 3, 5));
        let marker = app
            .world()
            .get::<Md3DateInputField>(field_entity)
            .expect("marker");
        assert!(marker.invalid);
        let field_state = app
            .world()
            .get::<Md3TextFieldState>(field_entity)
            .expect("field state");
        assert_ne!(field_state.error_text.as_str(), "");
    }
}
