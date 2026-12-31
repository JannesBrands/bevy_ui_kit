//! Builder for the date picker.

use super::common::{
    DATE_PICKER_CELL_DP, DATE_PICKER_GRID_PAD_DP, DATE_PICKER_ROW_DP, Md3DateCancel,
    Md3DateContainerTransition, Md3DateDialogKind, Md3DatePickerCommitted, Md3DatePickerContent,
    Md3PickerDialogOrientation, PickerContainerAnim, date_dialog_geometry, date_dialog_text_scale,
    date_grid_pad_dp, date_grid_row_dp, spawn_picker_actions,
};
use super::date_actions::{on_date_cancelled, on_date_confirmed, on_date_modal_dialog_dismissed};
use super::date_spawn::{spawn_date_content, spawn_date_header};
use super::date_state::{
    Md3DatePickerEntryMode, Md3DatePickerMode, Md3DatePickerState, Md3SelectableRangePredicate,
};
use super::date_visuals::{Md3DateConfirm, Md3DateEffectiveTheme};
use super::dialog_host::spawn_in_picker_dialog;
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::events::Md3Date;
use crate::core::interaction::Md3InteractionState;
use crate::core::layout::{Md3EdgeInsets, Md3LayoutSpec, Md3SizeMode};
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::{
    ElevationLevel, ThemeElevation, ThemeShadowColor, apply_surface_tint,
};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeBorderColor, ThemeContext};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderColor, BorderRadius, FlexDirection, JustifyContent, Node,
    UiRect, Val,
};

/// Builder for a Material Design 3 date picker.
// WP-24-5: `Eq` dropped — the theme-data field carries `f32`
// geometry (`ShapeSpec`) that is only `PartialEq`.
#[derive(Debug, Clone, PartialEq)]
pub struct Md3DatePicker {
    pub(super) state: Md3DatePickerState,
    pub(super) theme_data:
        Option<crate::foundations::component_themes_more::Md3DatePickerThemeData>,
}

impl Default for Md3DatePicker {
    fn default() -> Self {
        Self::new(Md3DatePickerState::default())
    }
}

impl Md3DatePicker {
    /// Creates a picker from a complete state.
    #[must_use]
    pub const fn new(state: Md3DatePickerState) -> Self {
        Self {
            state,
            theme_data: None,
        }
    }

    /// Sets the component-theme overrides (`DatePickerThemeData`,
    /// WP-24-5) resolved over `Md3Theme::date_picker_theme` for the
    /// picker surface (background role, elevation, corner shape).
    #[must_use]
    pub const fn theme_data(
        mut self,
        theme_data: crate::foundations::component_themes_more::Md3DatePickerThemeData,
    ) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Sets the presentation mode.
    ///
    /// The mode also derives the initial entry mode (WP-23-14,
    /// MAT-07): [`Md3DatePickerMode::Modal`] starts in the calendar
    /// presentation (Flutter's `initialEntryMode` default,
    /// `date_picker.dart:202,318`) with the header toggle available,
    /// while [`Md3DatePickerMode::ModalInput`] keeps its legacy
    /// input-first start.
    ///
    /// Call [`Self::initial_entry_mode`] after `mode` to override the
    /// derivation for the toggleable modal families. Fluent setters
    /// apply in call order, so the explicit entry mode wins when it
    /// comes last.
    #[must_use]
    pub const fn mode(mut self, mode: Md3DatePickerMode) -> Self {
        self.state.mode = mode;
        let entry_mode = mode.implied_entry_mode();
        self.state.initial_entry_mode = entry_mode;
        self.state.show_input = entry_mode.is_input();
        self
    }

    /// Sets the initial calendar/input entry mode.
    ///
    /// This is WP-23-14/MAT-07, Flutter's `initialEntryMode`
    /// (`date_picker.dart:202,318`), independent of the presentation
    /// [`Self::mode`]. A [`Md3DatePickerMode::Modal`] picker can start
    /// in the input presentation, and a [`Md3DatePickerMode::ModalInput`]
    /// picker in the calendar presentation.
    ///
    /// Call after [`Self::mode`] so the explicit entry mode wins over the
    /// mode's implied default. The `Only` variants fix the presentation
    /// without a header toggle; the fixed modes (`Docked`,
    /// `CalendarOnly`, `InputOnly`) override the entry mode.
    #[must_use]
    pub const fn initial_entry_mode(mut self, entry_mode: Md3DatePickerEntryMode) -> Self {
        self.state.initial_entry_mode = entry_mode;
        self.state.show_input = entry_mode.is_input();
        self
    }

    /// Sets both inclusive bounds (`firstDate`/`lastDate` in
    /// Flutter, `date_picker.dart:366-369`; WP-23-14/MAT-08).
    ///
    /// Modal pickers presented through `show_date_picker` always
    /// carry both bounds; on this builder they stay optional for
    /// inline pickers. A configured pair is debug-asserted at
    /// spawn: `lastDate` on or after `firstDate`, the seed date
    /// inside the bounds and selectable
    /// (`date_picker.dart:341-349`).
    #[must_use]
    pub const fn bounds(mut self, first_date: Md3Date, last_date: Md3Date) -> Self {
        self.state.min_date = Some(first_date);
        self.state.max_date = Some(last_date);
        self
    }

    /// Sets the dialog help text above the headline (WP-10/DP3).
    #[must_use]
    pub fn help_text(mut self, text: impl Into<String>) -> Self {
        self.state.help_text = Some(text.into());
        self
    }

    /// Starts with the year grid showing (WP-10/DP3).
    #[must_use]
    pub const fn show_years(mut self, show: bool) -> Self {
        self.state.show_years = show;
        self
    }

    /// Sets the format-error override text for input commits
    /// (WP-10/DP5).
    #[must_use]
    pub fn error_format_text(mut self, text: impl Into<String>) -> Self {
        self.state.error_format_text = Some(text.into());
        self
    }

    /// Sets the invalid-date error override text for input commits
    /// (WP-10/DP5).
    #[must_use]
    pub fn error_invalid_text(mut self, text: impl Into<String>) -> Self {
        self.state.error_invalid_text = Some(text.into());
        self
    }

    /// Sets whether an empty input commit is accepted (WP-10/DP5).
    #[must_use]
    pub const fn accept_empty_date(mut self, accept: bool) -> Self {
        self.state.accept_empty_date = accept;
        self
    }

    /// Sets the inclusive minimum date.
    #[must_use]
    pub const fn min_date(mut self, date: Md3Date) -> Self {
        self.state.min_date = Some(date);
        self
    }

    /// Sets the inclusive maximum date.
    #[must_use]
    pub const fn max_date(mut self, date: Md3Date) -> Self {
        self.state.max_date = Some(date);
        self
    }

    /// Outlines today's cell in the calendar.
    #[must_use]
    pub const fn today(mut self, date: Md3Date) -> Self {
        self.state.today = Some(date);
        self
    }

    /// Overrides the dialog orientation snapshot (md-inputs WP-9/X4).
    ///
    /// Without an override the spawn resolves the orientation from the
    /// `Md3ViewportContext` resource when one is present; with neither,
    /// the picker keeps its legacy measures.
    #[must_use]
    pub const fn dialog_orientation(mut self, orientation: Md3PickerDialogOrientation) -> Self {
        self.state.dialog_orientation = orientation;
        self
    }

    /// Sets the extra selectable-day predicate (WP-9/DP2), e.g. a
    /// weekdays-only check.
    #[must_use]
    pub const fn selectable_day(mut self, predicate: fn(Md3Date) -> bool) -> Self {
        self.state.selectable_day = Some(predicate);
        self
    }

    /// Sets the range-endpoint predicate (WP-9/DP2; context-aware
    /// since md-inputs WP-11/T22).
    ///
    /// The predicate receives the candidate day plus the current
    /// pending start/end selection, like Flutter's
    /// `SelectableDayForRangePredicate` (`date_picker.dart:1061-1065`).
    ///
    /// Hosts migrating from the pre-WP-11 `fn(Md3Date) -> bool` signature
    /// keep their logic by ignoring the two new parameters
    /// (`|day, _, _| ...` as a plain `fn` item).
    #[must_use]
    pub const fn selectable_range(mut self, predicate: Md3SelectableRangePredicate) -> Self {
        self.state.selectable_range = Some(predicate);
        self
    }

    /// Returns the state that [`Self::spawn`] attaches.
    #[must_use]
    pub fn state(&self) -> Md3DatePickerState {
        self.state.clone()
    }

    /// Spawns the picker as a child of `parent` and returns the
    /// picker entity.
    ///
    /// Presentation contract (WP-22-7, F-09): a docked picker spawns the
    /// naked inline surface, like Flutter's `CalendarDatePicker` embedded
    /// in a page.
    ///
    /// A modal presentation (`Modal`, `ModalInput`, `CalendarOnly`,
    /// `InputOnly`) composes the same surface into an `Md3Dialog` wrapper
    /// under `parent`, including the modal scrim, focus trap, barrier
    /// dismissal, and Escape.
    ///
    /// This mirrors Flutter's `DatePickerDialog` building a `Dialog`
    /// around its content (`date_picker.dart:744-756`) presented by a
    /// `DialogRoute`.
    ///
    /// The hosting dialog surface is the picker's ancestor carrying
    /// `Md3DialogState`. `OK`/`Cancel` dismiss it, and a barrier/Escape
    /// dismissal restores the last confirmed selection and emits
    /// `Md3PickerCancelled`.
    #[must_use]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        if !self.state.mode.is_modal() {
            return self.spawn_surface(commands, parent, theme, None);
        }
        // The dialog wrapper mirrors the content geometry computed
        // again inside `spawn_surface`: the range calendar fills the
        // viewport with zero inset (`date_picker.dart:1666-1667`),
        // every other modal surface uses the picker dialog's
        // `EdgeInsets.symmetric(horizontal: 16, vertical: 24)`
        // (`date_picker.dart:333`).
        let dialog_kind = Md3DateDialogKind::from_selection(
            self.state.mode,
            self.state.selection,
            self.state.input_active(),
        );
        let dialog_text_scale = date_dialog_text_scale(theme, dialog_kind);
        let (dialog_width_dp, _) = date_dialog_geometry(
            self.state.mode,
            self.state.input_active(),
            self.state.dialog_orientation,
            None,
            dialog_text_scale,
            dialog_kind,
        );
        let inset = if matches!(dialog_kind, Md3DateDialogKind::RangeCalendar) {
            Md3EdgeInsets::ZERO
        } else {
            Md3EdgeInsets::axes(24.0, 16.0)
        };
        let (dialog, picker) = spawn_in_picker_dialog(
            commands,
            parent,
            theme,
            dialog_width_dp,
            inset,
            0.0,
            move |picker_commands, picker_parent, dialog_entity| {
                self.spawn_surface(picker_commands, picker_parent, theme, Some(dialog_entity))
            },
        );
        commands
            .entity(dialog)
            .observe(on_date_modal_dialog_dismissed);
        picker
    }

    /// Spawns the picker content surface under `parent`.
    ///
    /// `host_dialog` is the wrapping dialog surface in a modal
    /// presentation: the viewport-snapshot patch below retargets its
    /// tight width alongside the picker's own geometry.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    fn spawn_surface(
        self,
        commands: &mut Commands,
        parent: Entity,
        theme: &Md3Theme,
        host_dialog: Option<Entity>,
    ) -> Entity {
        // WP-24-5 + WP-31/THEME-03: effective picker theme = builder
        // clone filled from `Md3Theme.date_picker_theme`. The merged
        // clone rides a cloned `Md3Theme` into the header/content
        // spawns (which read `date_picker_theme` for the day/header
        // slots) and is stamped on the root for the frame sync.
        let theme_data = self
            .theme_data
            .clone()
            .unwrap_or_default()
            .filled_from_opt(theme.date_picker_theme.as_ref());
        let effective_theme = {
            let mut merged = theme.clone();
            merged.date_picker_theme = Some(theme_data.clone());
            merged
        };
        let surface_token = theme_data
            .background_color
            .unwrap_or(SemanticToken::SurfaceContainerHigh);
        let elevation_level = theme_data.elevation.unwrap_or_else(|| {
            if self.state.mode.is_modal() {
                ElevationLevel::Level3
            } else {
                ElevationLevel::Level0
            }
        });
        let surface_color = theme_data.surface_tint_color.map_or_else(
            || theme.color_scheme().color(surface_token),
            |tint| {
                apply_surface_tint(
                    theme.color_scheme().color(surface_token),
                    Some(tint),
                    elevation_level.dp(),
                )
            },
        );
        // Snapshot the theme locale at spawn; the frame sync
        // (`sync_date_picker_visuals_system`) rewrites it live whenever
        // `Md3Theme::locale` changes, so week start, weekday/month
        // labels, and typed-date parsing follow the theme.
        let mut state = self.state;
        state.locale = theme.locale.clone();
        // Seed contract (WP-23-14/MAT-08, `date_picker.dart:341-349`):
        // a configured bound pair must be ordered and the seeded
        // selection must lie inside it and be selectable. Debug
        // builds fail loudly here instead of silently accepting an
        // out-of-range seed; the visible-page clamp below remains
        // for paging, which legitimately stops at the bound months.
        state.debug_assert_valid_seed();
        // The painted page always intersects the configured bounds
        // (WP-9/DP2), even when the host seeded an out-of-range month.
        state.clamp_visible_to_bounds();
        let scheme = theme.color_scheme();
        // Dialog geometry (WP-9/X4): a builder override resolves
        // synchronously; the viewport snapshot patches in below via a
        // queued closure (builders receive no `World` at spawn).
        // The text-scale factor is clamped once here (WP-11/T19:
        // 3.0 single / 1.3 range) and captured by value for the patch.
        let orientation = state.dialog_orientation;
        // Range dialogs take their dedicated surfaces (WP-11/T21):
        // the calendar presentation fills the viewport (720×560
        // fallback without a snapshot), the input presentation uses
        // the fixed 328×270 / 496×164 table.
        let dialog_kind =
            Md3DateDialogKind::from_selection(state.mode, state.selection, state.input_active());
        let range_modal = dialog_kind.is_range();
        let dialog_text_scale = date_dialog_text_scale(theme, dialog_kind);
        let (dialog_width_dp, dialog_height_dp) = date_dialog_geometry(
            state.mode,
            state.input_active(),
            orientation,
            None,
            dialog_text_scale,
            dialog_kind,
        );
        let context = if state.mode.is_modal() {
            ThemeContext::Dialog
        } else {
            ThemeContext::Card
        };
        let corner_radius = theme_data
            .shape
            .and_then(|shape| {
                let radius = shape.top_left;
                (radius.is_finite() && radius >= 0.0).then_some(radius)
            })
            .unwrap_or_else(|| if state.mode.is_modal() { 28.0 } else { 12.0 });

        let a11y = Md3A11yMeta::new(Md3A11yRole::Dialog).with_label(md3_builtin_label(
            &theme.locale,
            Md3BuiltInLabel::DatePicker,
        ));

        let entity = commands
            .spawn((
                state.clone(),
                Md3DateContainerTransition {
                    // Keyed by presentation too (WP-23-14/MAT-07):
                    // toggling calendar <-> input within `Modal` /
                    // `ModalInput` retargets the container height
                    // like Flutter's entry-mode switch.
                    anim: PickerContainerAnim::new(
                        (state.mode, state.input_active()),
                        dialog_height_dp,
                        dialog_width_dp,
                        state.mode.is_modal(),
                        false,
                        0.0,
                    ),
                },
                Md3DatePickerCommitted {
                    selection: state.selection,
                    visible_year: state.visible_year,
                    visible_month: state.visible_month,
                },
                context,
                Md3InteractionState::new(),
                a11y,
                // M3: the inline docked picker is a level-0 surface; the modal
                // picker sits at level 3 (6 dp).
                ThemeElevation::new(elevation_level),
                ChildOf(parent),
                Node {
                    width: Val::Px(dialog_width_dp),
                    height: if range_modal {
                        Val::Px(dialog_height_dp)
                    } else {
                        Val::Auto
                    },
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    // Flutter's date dialog clips to its animated
                    // surface (`Dialog.clipBehavior: Clip.antiAlias`).
                    overflow: if state.mode.is_modal() && !state.dialog_orientation.is_landscape() {
                        bevy::ui::Overflow::clip()
                    } else {
                        bevy::ui::Overflow::visible()
                    },
                    // Flutter's portrait dialog carries no outer padding
                    // (the header/grid/actions pad themselves); legacy
                    // and landscape surfaces keep their 12 dp inset.
                    padding: if state.mode.is_modal() && !state.dialog_orientation.is_landscape() {
                        UiRect::ZERO
                    } else {
                        UiRect::all(Val::Px(12.0))
                    },
                    // Surface chrome per mode (WP-9/DP4): modal dialogs
                    // are borderless; the docked picker keeps its 1 dp
                    // outline-variant border.
                    border: if state.mode.is_modal() {
                        UiRect::ZERO
                    } else {
                        UiRect::all(Val::Px(1.0))
                    },
                    border_radius: BorderRadius::all(Val::Px(corner_radius)),
                    ..Node::default()
                },
                BackgroundColor(surface_color),
                BorderColor::all(scheme.color(SemanticToken::OutlineVariant)),
                ThemeBackgroundColor::new(surface_token),
                ThemeBorderColor::new(SemanticToken::OutlineVariant),
            ))
            .id();
        // WP-31/THEME-03: stamp the effective picker theme for the
        // frame sync, and paint the shadow/tint surface slots (a
        // tinted fill is a spawn snapshot without the token binding,
        // like the app-bar/button precedent).
        commands.entity(entity).insert(Md3DateEffectiveTheme {
            data: theme_data.clone(),
        });
        if theme_data.surface_tint_color.is_some() {
            commands.entity(entity).remove::<ThemeBackgroundColor>();
        }
        if let Some(shadow) = theme_data.shadow_color {
            commands
                .entity(entity)
                .insert(ThemeShadowColor::new(shadow));
        } else if state.mode.is_modal() {
            // Flutter's M3 date-picker default `shadowColor` is
            // transparent (`date_picker_theme.dart` defaults): the
            // elevation-6 surface casts no shadow.
            commands
                .entity(entity)
                .insert(ThemeShadowColor::new(bevy::color::Color::NONE));
        }

        // Header block: dialog help/headline rows (modal modes) above
        // the 52 dp month row with the year button and chevrons.
        let _header = spawn_date_header(commands, entity, &effective_theme, &state, entity);

        // Content container: the subtree that rebuilds on presentation
        // changes (WP-10/DP3). The initial spawn goes through the same
        // `spawn_date_content` the rebuild uses.
        let content_container = commands
            .spawn((
                Md3DatePickerContent {
                    owner: entity,
                    mode: state.mode,
                    input_active: state.input_active(),
                    show_years: state.show_years,
                    decade: state.decade_start(),
                },
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(12.0),
                    // Modal surfaces flex the content area so the
                    // input form centres in it (Flutter's Expanded
                    // picker); the sync flips justification with the
                    // presentation.
                    flex_grow: if state.mode.is_modal() { 1.0 } else { 0.0 },
                    justify_content: if state.input_active() {
                        JustifyContent::Center
                    } else {
                        JustifyContent::FlexStart
                    },
                    ..Node::default()
                },
                ChildOf(entity),
            ))
            .id();
        spawn_date_content(
            commands,
            content_container,
            &effective_theme,
            &state,
            entity,
        );

        // Dialog actions exist only in modal modes (WP-10/DP3): the
        // docked picker is a pure calendar surface.
        if state.mode.is_modal() {
            let (cancel, ok) = spawn_picker_actions(
                commands,
                entity,
                theme,
                false,
                if state.dialog_orientation.is_landscape() {
                    0.0
                } else {
                    // Flutter's dialog actions pad 8 dp horizontally
                    // (`date_picker.dart:604`); with this kit's button
                    // padding the labels land left of Flutter's, so
                    // the row insets 7 dp here.
                    7.0
                },
                // Portrait: the flexing content area absorbs the
                // slack and the 52 dp actions band centres the
                // buttons, so no extra top margin.
                if state.dialog_orientation.is_landscape() {
                    12.0
                } else {
                    0.0
                },
                md3_builtin_label(&theme.locale, Md3BuiltInLabel::Cancel),
                md3_builtin_label(&theme.locale, Md3BuiltInLabel::Ok),
                theme_data
                    .cancel_button_foreground_color
                    .unwrap_or(SemanticToken::Primary),
                theme_data
                    .confirm_button_foreground_color
                    .unwrap_or(SemanticToken::Primary),
            );
            commands
                .entity(ok)
                .insert(Md3DateConfirm { picker: entity })
                .observe(on_date_confirmed);
            commands
                .entity(cancel)
                .insert(Md3DateCancel { picker: entity })
                .observe(on_date_cancelled);
        }

        // Viewport snapshot (WP-9/X4): without a builder override the
        // orientation resolves from `Md3ViewportContext` when present.
        // The closure patches the root width (and modal height), the
        // calendar padding, and the legacy-height grid slots, then
        // records the resolved orientation in the state so later grid
        // rebuilds keep the same metrics. Spawn-snapshot only: live
        // viewport changes do not re-resolve (see the WP-13 rollout).
        if orientation == Md3PickerDialogOrientation::Unknown {
            let mode = state.mode;
            commands.queue(move |world: &mut bevy::ecs::world::World| {
                let viewport = world
                    .get_resource::<crate::foundations::breakpoints::Md3ViewportContext>()
                    .map(|context| (context.width_dp, context.height_dp));
                let resolved = Md3PickerDialogOrientation::from_viewport(viewport);
                if resolved == Md3PickerDialogOrientation::Unknown {
                    return;
                }
                // Mode -> size selection (WP-11/T21): the dialog kind
                // derives from the live state (selection + active
                // presentation), so range calendars fill the viewport
                // and range inputs take their table sizes; the spawn
                // text scale captured above scales both exactly once.
                let (kind, input_active) = world.get::<Md3DatePickerState>(entity).map_or(
                    (Md3DateDialogKind::Single, false),
                    |picker_state| {
                        (
                            Md3DateDialogKind::from_selection(
                                picker_state.mode,
                                picker_state.selection,
                                picker_state.input_active(),
                            ),
                            picker_state.input_active(),
                        )
                    },
                );
                let (width_dp, height_dp) = date_dialog_geometry(
                    mode,
                    input_active,
                    resolved,
                    viewport,
                    dialog_text_scale,
                    kind,
                );
                if let Some(mut picker_state) = world.get_mut::<Md3DatePickerState>(entity) {
                    picker_state.dialog_orientation = resolved;
                }
                if let Some(mut node) = world.get_mut::<Node>(entity) {
                    node.width = Val::Px(width_dp);
                    if mode.is_modal() {
                        node.height = Val::Px(height_dp);
                    }
                }
                // Keep the container animation's settled size in step
                // with the resolved dialog geometry so a later toggle
                // animates from the painted size.
                if let Some(mut transition) = world.get_mut::<Md3DateContainerTransition>(entity) {
                    transition.anim.height_dp = height_dp;
                    transition.anim.from_height_dp = height_dp;
                    transition.anim.to_height_dp = height_dp;
                    transition.anim.width_dp = width_dp;
                    transition.anim.from_width_dp = width_dp;
                    transition.anim.to_width_dp = width_dp;
                }
                // The hosting dialog wraps the picker at the same
                // tight width (WP-22-7): retarget it with the patch,
                // Node and layout spec alike (the spec apply would
                // otherwise rewrite the spawn width every frame).
                if let Some(dialog) = host_dialog {
                    if let Some(mut dialog_node) = world.get_mut::<Node>(dialog) {
                        dialog_node.width = Val::Px(width_dp);
                    }
                    if let Some(mut dialog_spec) = world.get_mut::<Md3LayoutSpec>(dialog) {
                        dialog_spec.width = Md3SizeMode::Fixed(width_dp);
                    }
                }
                let target_row = Val::Px(date_grid_row_dp(resolved));
                let legacy_row = Val::Px(DATE_PICKER_ROW_DP);
                let target_pad = UiRect::horizontal(Val::Px(date_grid_pad_dp(resolved)));
                patch_grid_slot_heights(world, entity, legacy_row, target_row, target_pad);
            });
        }

        entity
    }
}

/// Rewrites legacy-height calendar slot wrappers under `root` to the
/// resolved row height and the legacy grid padding to the resolved
/// padding (viewport-snapshot patch, see `Md3DatePicker::spawn`).
fn patch_grid_slot_heights(
    world: &mut bevy::ecs::world::World,
    root: Entity,
    legacy_row: Val,
    target_row: Val,
    target_pad: UiRect,
) {
    let legacy_pad = UiRect::horizontal(Val::Px(DATE_PICKER_GRID_PAD_DP));
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if let Some(mut node) = world.get_mut::<Node>(entity) {
            if node.height == legacy_row && matches!(node.width, Val::Percent(_)) {
                node.height = target_row;
            }
            if node.padding == legacy_pad {
                node.padding = target_pad;
            }
            // Portrait rows paint the 40 dp day circle (Flutter's 4 dp
            // cell padding); the Unknown-orientation spawn used the
            // legacy 42 dp circle, so shrink those nodes too.
            if target_row == Val::Px(48.0)
                && node.width == Val::Px(DATE_PICKER_CELL_DP)
                && node.height == Val::Px(DATE_PICKER_CELL_DP)
                && node.border_radius.top_left == Val::Px(DATE_PICKER_CELL_DP / 2.0).into()
            {
                node.width = Val::Px(40.0);
                node.height = Val::Px(40.0);
                node.min_width = Val::Px(40.0);
                node.min_height = Val::Px(40.0);
                node.border_radius = BorderRadius::all(Val::Px(20.0));
            }
        }
        if let Some(children) = world.get::<bevy::ecs::hierarchy::Children>(entity) {
            stack.extend(children.iter());
        }
    }
}

/// Spawns a single-date picker.
#[must_use]
pub fn md_date_picker(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    date: Md3Date,
) -> Entity {
    Md3DatePicker::new(Md3DatePickerState::new_single(
        Md3DatePickerMode::Docked,
        date,
    ))
    .spawn(commands, parent, theme)
}

/// Validator for the input-date form field: compact-first parse in
/// the default locale (ISO always accepted), localized invalid-date
/// message otherwise. Runs through the WP-5 form-field sync.
fn input_date_form_validator(text: &str) -> Option<String> {
    let locale = bevy_ui_foundation::date::Locale::default();
    if super::date_state::parse_date_text(text, &locale).is_some() {
        None
    } else {
        Some(md3_builtin_label(&locale, Md3BuiltInLabel::InvalidDate).to_owned())
    }
}

/// Builder for a standalone compact date input form field
/// (md-inputs WP-10/DP5).
///
/// A validated `Md3TextFormField` whose submissions parse
/// compact-first (then locale numeric, month names, ISO — see
/// `parse_date_text`) into an `Md3InputDateFormFieldState` marker
/// the host reads back.
///
/// Flutter's `InputDatePickerFormField` model: the field shows the
/// locale's compact text, valid submits normalize to it, invalid
/// submits latch the field error, and `accept_empty_date` lets an
/// empty field stand for "no date".
#[derive(Debug, Clone, Default)]
pub struct Md3InputDatePickerFormField {
    label: String,
    value: Option<Md3Date>,
    accept_empty: bool,
    error_format_text: Option<String>,
    error_invalid_text: Option<String>,
}

impl Md3InputDatePickerFormField {
    /// Creates a form field with the given floating `label`.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: None,
            accept_empty: false,
            error_format_text: None,
            error_invalid_text: None,
        }
    }

    /// Sets the initial date value.
    #[must_use]
    pub const fn value(mut self, date: Md3Date) -> Self {
        self.value = Some(date);
        self
    }

    /// Sets whether an empty field is accepted as "no date".
    #[must_use]
    pub const fn accept_empty_date(mut self, accept: bool) -> Self {
        self.accept_empty = accept;
        self
    }

    /// Sets the format-error override text.
    #[must_use]
    pub fn error_format_text(mut self, text: impl Into<String>) -> Self {
        self.error_format_text = Some(text.into());
        self
    }

    /// Sets the invalid-date error override text (kept for symmetry
    /// with the picker state; the form field has no bounds, so
    /// unparsable input reports the format text/fallback).
    #[must_use]
    pub fn error_invalid_text(mut self, text: impl Into<String>) -> Self {
        self.error_invalid_text = Some(text.into());
        self
    }

    /// Spawns the form field as a child of `parent` and returns the
    /// wrapper root. The text field (with the
    /// `Md3InputDateFormFieldState` marker) is its child.
    #[must_use]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        use super::date_actions::on_input_date_form_submitted;
        use super::date_visuals::Md3InputDateFormFieldState;
        use crate::components::text_inputs::Md3TextFormField;
        use bevy::ecs::hierarchy::ChildOf;

        let initial_text = self.value.map_or_else(String::new, |date| {
            super::date_spawn::compact_date_text(date, &theme.locale)
        });
        let root = commands
            .spawn((
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    ..Node::default()
                },
                ChildOf(parent),
            ))
            .id();
        let mut field_entity = None;
        commands.entity(root).with_children(|child| {
            field_entity = Some(
                Md3TextFormField::new(self.label.clone())
                    .value(initial_text)
                    .validator(input_date_form_validator)
                    .autovalidate(bevy_ui_foundation::AutovalidateMode::OnUserInteraction)
                    .spawn(child, theme),
            );
        });
        if let Some(field) = field_entity {
            commands
                .entity(field)
                .insert(Md3InputDateFormFieldState {
                    value: self.value,
                    accept_empty: self.accept_empty,
                    error_format_text: self.error_format_text,
                    error_invalid_text: self.error_invalid_text,
                })
                .observe(on_input_date_form_submitted);
        }
        root
    }
}
