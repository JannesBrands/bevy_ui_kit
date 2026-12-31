//! Builder for the time picker.

use super::common::{
    Md3PickerDialogOrientation, Md3TimeCancel, Md3TimeContainerTransition, Md3TimePickerCommitted,
    Md3TimePickerContent, PickerContainerAnim, TIME_DIALOG_DIAL_PADDING_START_DP,
    TIME_DIALOG_FIELD_HEIGHT_DP, TIME_DIALOG_HEADER_GAP_DP, TIME_DIALOG_HEADER_WIDTH_DP,
    TIME_DIALOG_HEIGHT_DP, TIME_DIALOG_SEPARATOR_WIDTH_DP, TIME_DIALOG_WIDTH_DP,
    spawn_picker_action, spawn_picker_text, time_dialog_geometry, time_dialog_text_scale,
    time_picker_mode_height,
};
use super::dialog_host::spawn_in_picker_dialog;
use super::time_dial_spawn::{
    spawn_dial_time_field, spawn_time_content, spawn_time_dial_in, spawn_time_mode_toggle,
};
use super::time_fields::spawn_dial_period_segmented;
use super::time_handlers::{on_time_cancelled, on_time_confirmed, on_time_modal_dialog_dismissed};
use super::time_state::{
    Md3HourFormat, Md3TimePickerField, Md3TimePickerMode, Md3TimePickerOrientation,
    Md3TimePickerState,
};
use super::time_visuals::{
    Md3TimeConfirm, Md3TimeDialLayout, Md3TimeEffectiveTheme, Md3TimeHeadline, Md3TimeHelpText,
};
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::interaction::Md3InteractionState;
use crate::core::layout::{Md3EdgeInsets, Md3LayoutSpec, Md3SizeMode};
use crate::core::states::Md3Disabled;
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::{
    ElevationLevel, ThemeElevation, ThemeShadowColor, apply_surface_tint,
};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeBorderColor, ThemeContext};
use crate::foundations::typography::TypeScaleToken;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::prelude::Color;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderColor, BorderRadius, FlexDirection, InteractionDisabled,
    JustifyContent, Node, PositionType, UiRect, Val,
};

/// Builder for a Material Design 3 time picker.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Md3TimePicker {
    pub(super) state: Md3TimePickerState,
    pub(super) cancel_text: Option<&'static str>,
    pub(super) confirm_text: Option<&'static str>,
    pub(super) help_text: Option<&'static str>,
    pub(super) landscape_dial: bool,
    /// Tri-state hour-cycle override (WP-11/TP2): `None` derives the
    /// format from the theme locale at spawn (documented heuristic).
    pub(super) hour_format_override: Option<Md3HourFormat>,
    pub(super) theme_data:
        Option<crate::foundations::component_themes_more::Md3TimePickerThemeData>,
}

/// Derives the hour cycle from a locale tag (WP-11/TP2 heuristic):
/// common 24-hour languages and day-first English regions use
/// 24-hour; everything else falls back to 12-hour. This is a
/// documented stand-in until ICU hour-cycle data is wired through
/// the foundation locale prefs.
fn hour_format_for_locale(locale: &bevy_ui_foundation::date::Locale) -> Md3HourFormat {
    let language_24h = matches!(
        locale.language(),
        "de" | "fr"
            | "es"
            | "it"
            | "nl"
            | "pt"
            | "da"
            | "sv"
            | "pl"
            | "cs"
            | "sk"
            | "fi"
            | "nb"
            | "nn"
            | "hr"
            | "sl"
            | "et"
            | "lv"
            | "lt"
            | "ro"
            | "el"
            | "tr"
            | "id"
            | "vi"
            | "hu"
            | "ru"
            | "uk"
            | "bg"
            | "sr"
            | "bs"
            | "mk"
            | "sq"
    );
    let english_region_24h = locale.language() == "en"
        && matches!(
            locale.as_str().split('-').nth(1),
            Some("GB" | "AU" | "NZ" | "IE")
        );
    if language_24h || english_region_24h {
        Md3HourFormat::TwentyFourHour
    } else {
        Md3HourFormat::TwelveHour
    }
}

impl Md3TimePicker {
    /// Creates a picker with validated hour and minute values.
    #[must_use]
    pub fn new(hour: u8, minute: u8, use_24h: bool) -> Self {
        Self {
            state: Md3TimePickerState::new(hour, minute, use_24h),
            cancel_text: None,
            confirm_text: None,
            help_text: None,
            landscape_dial: false,
            hour_format_override: Some(if use_24h {
                Md3HourFormat::TwentyFourHour
            } else {
                Md3HourFormat::TwelveHour
            }),
            theme_data: None,
        }
    }

    /// Sets the component-theme overrides (`TimePickerThemeData`,
    /// WP-24-5) resolved over `Md3Theme::time_picker_theme` for the
    /// picker surface (background role, elevation, corner shape).
    #[must_use]
    pub const fn theme_data(
        mut self,
        theme_data: crate::foundations::component_themes_more::Md3TimePickerThemeData,
    ) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Sets the hour-cycle preference explicitly, or derives it from
    /// the theme locale when passed `None` (WP-11/TP2 tri-state).
    ///
    /// The derivation is a documented heuristic, not ICU hour-cycle
    /// data: locales whose primary language commonly uses the
    /// 24-hour clock (de, fr, es, it, nl, pt, tr, …) and the
    /// day-first English regions (GB/AU/NZ/IE) resolve to 24-hour;
    /// everything else falls back to the existing 12-hour default.
    #[must_use]
    pub const fn hour_format(mut self, format: Option<Md3HourFormat>) -> Self {
        self.hour_format_override = format;
        self
    }

    /// Sets the 24-hour preference directly.
    ///
    /// Deprecated in favour of [`Self::hour_format`], which carries
    /// the tri-state (explicit / locale-derived) contract.
    #[must_use]
    #[deprecated(
        since = "0.1.0",
        note = "use `hour_format(Some(Md3HourFormat::TwentyFourHour/TwelveHour))` instead"
    )]
    pub const fn use_24h(mut self, use_24h: bool) -> Self {
        self.hour_format_override = Some(if use_24h {
            Md3HourFormat::TwentyFourHour
        } else {
            Md3HourFormat::TwelveHour
        });
        self
    }

    /// Starts with empty fields and no preselected dial value
    /// (WP-11/TP4): pass `empty_initial_time(None)` for an unset
    /// picker, or `Some((hour, minute))` to seed one.
    #[must_use]
    pub const fn empty_initial_time(mut self, time: Option<(u8, u8)>) -> Self {
        self.state = self.state.with_empty_initial_time(time);
        self
    }

    /// Overrides the `Cancel` action label.
    #[must_use]
    pub const fn cancel_text(mut self, text: &'static str) -> Self {
        self.cancel_text = Some(text);
        self
    }

    /// Overrides the `OK` action label.
    #[must_use]
    pub const fn confirm_text(mut self, text: &'static str) -> Self {
        self.confirm_text = Some(text);
        self
    }

    /// Adds a help headline above the dial or input fields.
    #[must_use]
    pub const fn help_text(mut self, text: &'static str) -> Self {
        self.help_text = Some(text);
        self
    }

    /// Sets the presentation mode.
    #[must_use]
    pub const fn mode(mut self, mode: Md3TimePickerMode) -> Self {
        self.state.mode = mode;
        self
    }

    /// Sets the modal presentation (WP-22-7, F-09), orthogonal to the
    /// entry [`Self::mode`].
    ///
    /// `true` composes the picker surface into an `Md3Dialog` wrapper at
    /// spawn: modal scrim, focus trap, barrier dismissal, and Escape, like
    /// Flutter's `TimePickerDialog` building a `Dialog`
    /// (`time_picker.dart:2662-2674`) presented by a `DialogRoute`.
    ///
    /// `OK`/`Cancel` dismiss the hosting dialog; a barrier/Escape dismissal
    /// restores the last confirmed time and emits `Md3PickerCancelled`.
    /// `false` (the default) spawns the naked inline surface, which hosts
    /// may still embed in a dialog of their own (the landscape content
    /// layout expects exactly that, see [`Self::landscape_dial`]).
    #[must_use]
    pub const fn modal(mut self, modal: bool) -> Self {
        self.state.modal = modal;
        self
    }

    /// Sets the layout axis.
    #[must_use]
    pub const fn orientation(mut self, orientation: Md3TimePickerOrientation) -> Self {
        self.state.orientation = orientation;
        self
    }

    /// Presents the dial as the landscape dialog content of Flutter's
    /// `TimePickerDialog`: a borderless 524x342 surface with the help text,
    /// 80 dp hour/minute tiles, the segmented day-period control, and the
    /// dial on the right (`time_picker.dart:2409,3028,3076-3096`).
    ///
    /// The landscape root is content-only (transparent, unpadded) in every
    /// presentation, the one contract for this picker (WP-22-7): either
    /// host it in a dialog surface yourself, which supplies the 24 dp
    /// padding, 28 dp radius, elevation, and scrim, or combine with
    /// [`Self::modal`] (`true`) and the spawn composes that hosting
    /// `Md3Dialog` for you.
    ///
    /// The composed dialog is 572 dp wide: the 24 dp content padding around
    /// the 524 dp content. Only affects dial mode.
    #[must_use]
    pub const fn landscape_dial(mut self) -> Self {
        self.landscape_dial = true;
        self.state.dialog_orientation = Md3PickerDialogOrientation::Landscape;
        self
    }

    /// Overrides the dialog orientation snapshot (md-inputs WP-9/X4).
    ///
    /// `Landscape` is the structural alias of [`Self::landscape_dial`] for
    /// dial mode; `Portrait` keeps the inline portrait geometry (310×468
    /// dial / 312×252 input).
    ///
    /// Without an override the spawn resolves the orientation from
    /// `Md3ViewportContext` for the root width only: the landscape subtree
    /// stays builder-driven because it is structural, not a metric patch.
    #[must_use]
    pub const fn dialog_orientation(mut self, orientation: Md3PickerDialogOrientation) -> Self {
        self.state.dialog_orientation = orientation;
        self.landscape_dial = orientation.is_landscape();
        self
    }

    /// Disables user input.
    #[must_use]
    pub const fn disabled(mut self) -> Self {
        self.state.disabled = true;
        self
    }

    /// Returns the state that [`Self::spawn`] attaches.
    #[must_use]
    pub const fn state(&self) -> Md3TimePickerState {
        self.state
    }

    /// Spawns the picker as a child of `parent` and returns the
    /// picker entity.
    ///
    /// Presentation contract (WP-22-7, F-09), the same one the date picker
    /// follows: without [`Self::modal`] this spawns the naked inline
    /// surface; with `.modal(true)` it composes the surface into an
    /// `Md3Dialog` wrapper under `parent`, including modal scrim, focus
    /// trap, barrier dismissal, and Escape.
    ///
    /// This mirrors Flutter's `TimePickerDialog` building a `Dialog`
    /// (`time_picker.dart:2662-2674`). The hosting dialog surface is the
    /// picker's ancestor carrying `Md3DialogState`.
    #[must_use]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        if !self.state.modal {
            return self.spawn_surface(commands, parent, theme, None);
        }
        // Dialog geometry mirrors the surface geometry computed
        // again inside `spawn_surface`. Flutter's dialog wraps the
        // picker content in a 24 dp `Padding`
        // (`time_picker.dart:2674-2675`), so the surface is the
        // content size plus 48 dp on each axis (572 dp wide for the
        // 524 dp landscape content, 358/360 dp for portrait
        // dial/input). Insets follow
        // `EdgeInsets.symmetric(horizontal: 16, vertical: 24)` for
        // dial presentations and vertical 0 for input
        // (`time_picker.dart:2666-2673`).
        let dialog_text_scale = time_dialog_text_scale(theme);
        let landscape = (self.landscape_dial || self.state.dialog_orientation.is_landscape())
            && matches!(self.state.mode, Md3TimePickerMode::Dial);
        let portrait_width_dp =
            if self.state.dialog_orientation == Md3PickerDialogOrientation::Portrait {
                let content_width = if self.state.input_active() {
                    super::common::time_input_painted_content_size(self.state.use_24h).0
                } else {
                    time_dialog_geometry(
                        self.state.mode,
                        Md3PickerDialogOrientation::Portrait,
                        None,
                        dialog_text_scale,
                    )
                    .0
                };
                content_width + 48.0
            } else {
                328.0
            };
        let width_dp = if landscape {
            TIME_DIALOG_WIDTH_DP + 48.0
        } else {
            portrait_width_dp
        };
        let inset = if self.state.input_active() {
            Md3EdgeInsets::axes(0.0, 16.0)
        } else {
            Md3EdgeInsets::axes(24.0, 16.0)
        };
        let (dialog, picker) = spawn_in_picker_dialog(
            commands,
            parent,
            theme,
            width_dp,
            inset,
            if landscape { 24.0 } else { 0.0 },
            move |picker_commands, picker_parent, dialog_entity| {
                self.spawn_surface(picker_commands, picker_parent, theme, Some(dialog_entity))
            },
        );
        commands
            .entity(dialog)
            .observe(on_time_modal_dialog_dismissed);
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
        // clone filled from `Md3Theme.time_picker_theme`. The merged
        // clone rides a cloned `Md3Theme` into the dial/field spawns
        // (which read `time_picker_theme` for the dial/help/period
        // slots) and is stamped on the root for the frame sync.
        let theme_data = self
            .theme_data
            .clone()
            .unwrap_or_default()
            .filled_from_opt(theme.time_picker_theme.as_ref());
        let effective_theme = {
            let mut merged = theme.clone();
            merged.time_picker_theme = Some(theme_data.clone());
            merged
        };
        let surface_token = theme_data
            .background_color
            .unwrap_or(SemanticToken::SurfaceContainerHigh);
        let mut state = self.state;
        // Tri-state hour format (WP-11/TP2): explicit override wins;
        // `None` derives from the theme locale heuristic.
        let resolved_format = self
            .hour_format_override
            .unwrap_or_else(|| hour_format_for_locale(&theme.locale));
        state.set_hour_format(resolved_format);
        let cancel_text = self
            .cancel_text
            .unwrap_or_else(|| md3_builtin_label(&theme.locale, Md3BuiltInLabel::Cancel));
        let confirm_text = self
            .confirm_text
            .unwrap_or_else(|| md3_builtin_label(&theme.locale, Md3BuiltInLabel::Ok));
        let scheme = theme.color_scheme();

        let mut a11y = Md3A11yMeta::new(Md3A11yRole::Dialog).with_label(md3_builtin_label(
            &theme.locale,
            Md3BuiltInLabel::TimePicker,
        ));
        if state.disabled {
            a11y = a11y.with_disabled();
        }
        let committed = Md3TimePickerCommitted {
            hour: state.hour,
            minute: state.minute,
            value_set: state.value_set,
        };
        // The landscape dialog content is borderless and transparent: the
        // hosting dialog surface supplies the card, padding, and scrim.
        let landscape = (self.landscape_dial || state.dialog_orientation.is_landscape())
            && matches!(state.mode, Md3TimePickerMode::Dial);
        // Text-scale growth (WP-11/T19): the time dialog height scales
        // with the theme text scale clamped at 1.1
        // (`time_picker.dart:2581`); widths stay structural. The
        // clamped factor is captured by value for the snapshot patch.
        let dialog_text_scale = time_dialog_text_scale(theme);
        let landscape_height_dp = TIME_DIALOG_HEIGHT_DP * dialog_text_scale;
        // Flutter's dialog pads the content by 24 dp on every side, so
        // a modal portrait surface is the content size plus 48 dp
        // (`time_picker.dart:2674-2675`); inline surfaces keep the
        // legacy width as their full surface.
        let portrait_geometry = if state.dialog_orientation == Md3PickerDialogOrientation::Portrait
        {
            Some(time_dialog_geometry(
                state.mode,
                Md3PickerDialogOrientation::Portrait,
                None,
                dialog_text_scale,
            ))
        } else {
            None
        };
        // Modal portrait surfaces are the painted content plus the
        // dialog's 48 dp of padding; the input presentation paints
        // at its content size (216 dp tall), not the constraint box.
        let portrait_surface = portrait_geometry.map(|(width, height)| {
            if state.modal {
                if state.input_active() {
                    let (painted_w, painted_h) =
                        super::common::time_input_painted_content_size(state.use_24h);
                    (painted_w + 48.0, painted_h + 48.0)
                } else {
                    (width + 48.0, height + 48.0)
                }
            } else {
                (width, height)
            }
        });
        let portrait_width_dp = portrait_surface.map_or(328.0, |(width, _)| width);
        let initial_height = if landscape {
            landscape_height_dp
        } else if state.modal {
            portrait_surface.map_or_else(
                || time_picker_mode_height(state.mode, dialog_text_scale),
                |(_, height)| height,
            )
        } else {
            time_picker_mode_height(state.mode, dialog_text_scale)
        };
        let initial_width = if landscape {
            TIME_DIALOG_WIDTH_DP
        } else {
            portrait_width_dp
        };
        // WP-31/THEME-03 surface slots: elevation level + tinted fill
        // (landscape content stays transparent).
        let elevation_level = theme_data.elevation.unwrap_or(if landscape {
            ElevationLevel::Level0
        } else {
            ElevationLevel::Level3
        });
        let surface_color = if landscape {
            Color::NONE
        } else {
            theme_data.surface_tint_color.map_or_else(
                || scheme.color(surface_token),
                |tint| {
                    apply_surface_tint(
                        scheme.color(surface_token),
                        Some(tint),
                        elevation_level.dp(),
                    )
                },
            )
        };

        let entity = commands
            .spawn((
                state,
                committed,
                Md3TimeContainerTransition {
                    anim: PickerContainerAnim::new(
                        state.mode,
                        initial_height,
                        initial_width,
                        state.modal,
                        // Flutter's time dialog animates width and
                        // the `maxHeight` constraint only (input
                        // content swaps instantly; the height floor
                        // is the 252dp input dialog size plus the
                        // 48dp dialog padding in surface units;
                        // `time_picker.dart`).
                        true,
                        300.0,
                    ),
                },
                ThemeContext::Dialog,
                Md3InteractionState {
                    disabled: state.disabled,
                    ..Md3InteractionState::new()
                },
                a11y,
                ThemeElevation::new(elevation_level),
                ChildOf(parent),
                Node {
                    width: Val::Px(if landscape {
                        TIME_DIALOG_WIDTH_DP
                    } else {
                        portrait_width_dp
                    }),
                    height: if landscape {
                        Val::Px(landscape_height_dp)
                    } else if state.modal && portrait_geometry.is_some() {
                        Val::Px(initial_height)
                    } else {
                        Val::Auto
                    },
                    // Modal surfaces size to the Flutter dialog table
                    // (the container animation owns the height); only
                    // inline surfaces keep the legacy 360 dp floor.
                    min_height: if landscape || state.modal {
                        Val::Auto
                    } else {
                        Val::Px(360.0)
                    },
                    // Flutter's dialog clips its content to the
                    // animated surface (`Dialog.clipBehavior`).
                    overflow: if state.modal && !landscape {
                        bevy::ui::Overflow::clip()
                    } else {
                        bevy::ui::Overflow::visible()
                    },
                    flex_direction: FlexDirection::Column,
                    // Flutter's dialog column packs from the top
                    // (help row, flexible picker, actions): when
                    // the animated height is shorter than the
                    // content the flexible area absorbs the slack
                    // instead of centring the overflow onto the
                    // help row.
                    justify_content: JustifyContent::FlexStart,
                    align_items: if landscape {
                        AlignItems::Stretch
                    } else {
                        AlignItems::Center
                    },
                    // WP-11/TP5: modal surfaces pad 24 dp and stay
                    // borderless (the dialog chrome owns the outline);
                    // landscape content is hosted borderless/padding-free.
                    padding: if landscape {
                        UiRect::ZERO
                    } else {
                        UiRect::all(Val::Px(24.0))
                    },
                    border: UiRect::ZERO,
                    border_radius: BorderRadius::all(Val::Px(
                        theme_data
                            .shape
                            .and_then(|shape| {
                                let radius = shape.top_left;
                                (radius.is_finite() && radius >= 0.0).then_some(radius)
                            })
                            .unwrap_or(28.0),
                    )),
                    ..Node::default()
                },
                BackgroundColor(surface_color),
                BorderColor::all(if landscape {
                    Color::NONE
                } else {
                    scheme.color(SemanticToken::OutlineVariant)
                }),
            ))
            .id();
        if !landscape {
            commands.entity(entity).insert((
                ThemeBackgroundColor::new(surface_token),
                ThemeBorderColor::new(SemanticToken::OutlineVariant),
            ));
            // WP-31/THEME-03: a tinted fill is a spawn snapshot
            // without the token binding (app-bar/button precedent).
            if theme_data.surface_tint_color.is_some() {
                commands.entity(entity).remove::<ThemeBackgroundColor>();
            }
        }
        // WP-31/THEME-03: stamp the effective theme for the sync and
        // paint the shadow slot.
        commands.entity(entity).insert(Md3TimeEffectiveTheme {
            data: theme_data.clone(),
        });
        if let Some(shadow) = theme_data.shadow_color {
            commands
                .entity(entity)
                .insert(ThemeShadowColor::new(shadow));
        } else if state.modal {
            // Flutter's M3 time picker casts no visible shadow at
            // the measured surface edges (flat scrim colour), so
            // modal surfaces stamp a transparent shadow.
            commands
                .entity(entity)
                .insert(ThemeShadowColor::new(Color::NONE));
        }

        if state.disabled {
            commands
                .entity(entity)
                .insert((InteractionDisabled, Md3Disabled));
        }

        if landscape {
            // Landscape dialog layout (`time_picker.dart:3076-3096`): a row
            // with the 216 dp header on the left and the dial on the right,
            // then the shared action row below. The help text defaults to
            // the localised dial help text ("Select time").
            let picker_row = commands
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_grow: 1.0,
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Stretch,
                        ..Node::default()
                    },
                    ChildOf(entity),
                ))
                .id();
            let header = commands
                .spawn((
                    Node {
                        width: Val::Px(TIME_DIALOG_HEADER_WIDTH_DP),
                        flex_direction: FlexDirection::Column,
                        position_type: PositionType::Relative,
                        flex_shrink: 0.0,
                        ..Node::default()
                    },
                    ChildOf(picker_row),
                ))
                .id();
            let help = spawn_picker_text(
                commands,
                header,
                &effective_theme,
                self.help_text.unwrap_or_else(|| {
                    md3_builtin_label(&theme.locale, Md3BuiltInLabel::SelectTime)
                }),
                theme_data
                    .help_text_foreground_color
                    .unwrap_or(SemanticToken::OnSurface),
                // Flutter's M3 `helpTextStyle` is a
                // `WidgetStateTextStyle` handed to a plain `Text`,
                // where it behaves as an empty style
                // (`widget_state.dart:738`): the painted style is
                // the ambient dialog default (`bodyMedium`, 14sp),
                // not the `labelMedium` it resolves to.
                theme_data
                    .help_text_style
                    .unwrap_or(TypeScaleToken::BodyMedium),
            );
            commands.entity(help).insert(Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                ..Node::default()
            });
            let header_body = commands
                .spawn((
                    Node {
                        flex_grow: 1.0,
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        row_gap: Val::Px(TIME_DIALOG_HEADER_GAP_DP),
                        ..Node::default()
                    },
                    ChildOf(header),
                ))
                .id();
            let fields_row = commands
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        ..Node::default()
                    },
                    ChildOf(header_body),
                ))
                .id();
            let _ = spawn_dial_time_field(
                commands,
                fields_row,
                &effective_theme,
                state,
                entity,
                Md3TimePickerField::Hour,
                true,
                TIME_DIALOG_FIELD_HEIGHT_DP,
                false,
            );
            let separator_box = commands
                .spawn((
                    Node {
                        width: Val::Px(TIME_DIALOG_SEPARATOR_WIDTH_DP),
                        height: Val::Px(TIME_DIALOG_FIELD_HEIGHT_DP),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        flex_shrink: 0.0,
                        ..Node::default()
                    },
                    ChildOf(fields_row),
                ))
                .id();
            let separator = spawn_picker_text(
                commands,
                separator_box,
                &effective_theme,
                ":",
                theme_data
                    .time_selector_separator_color
                    .unwrap_or(SemanticToken::OnSurface),
                theme_data
                    .time_selector_separator_style
                    .unwrap_or(TypeScaleToken::DisplayLarge),
            );
            commands
                .entity(separator)
                .insert(Md3TimeHeadline { picker: entity });
            let _ = spawn_dial_time_field(
                commands,
                fields_row,
                &effective_theme,
                state,
                entity,
                Md3TimePickerField::Minute,
                true,
                TIME_DIALOG_FIELD_HEIGHT_DP,
                false,
            );
            if !state.use_24h {
                let _ = spawn_dial_period_segmented(
                    commands,
                    header_body,
                    &effective_theme,
                    state,
                    entity,
                );
            }
            let dial_area = commands
                .spawn((
                    Md3TimePickerContent {
                        owner: entity,
                        input_active: state.input_active(),
                        landscape: true,
                    },
                    Node {
                        flex_grow: 1.0,
                        padding: UiRect {
                            left: Val::Px(TIME_DIALOG_DIAL_PADDING_START_DP),
                            ..UiRect::default()
                        },
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..Node::default()
                    },
                    ChildOf(picker_row),
                ))
                .id();
            spawn_time_dial_in(
                commands,
                dial_area,
                entity,
                &effective_theme,
                state,
                Md3TimeDialLayout::dialog(),
                0.0,
            );
        } else {
            // Header row (WP-11/TP5): the help text alone (dial →
            // "Select time", input → "Enter time"), overridable via
            // `.help_text(..)`. Flutter's dial/input toggle lives in
            // the actions row, not the header (`time_picker.dart`
            // actions builder); modal surfaces pad the help text by
            // the header's bottom inset.
            let header_row = commands
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        // The bodyMedium help line is 4dp taller
                        // than the labelMedium line it replaces;
                        // the modal bottom inset drops by the same
                        // 4dp so the header block (help line +
                        // inset, Flutter's 20dp bottom padding at
                        // `time_picker.dart:266-271`) keeps the
                        // tiles at their measured position.
                        margin: UiRect::bottom(Val::Px(if state.modal { 4.0 } else { 0.0 })),
                        ..Node::default()
                    },
                    ChildOf(entity),
                ))
                .id();
            let default_help = self.help_text.is_none();
            let help_text = self.help_text.unwrap_or_else(|| {
                md3_builtin_label(
                    &theme.locale,
                    if state.input_active() {
                        Md3BuiltInLabel::EnterTime
                    } else {
                        Md3BuiltInLabel::SelectTime
                    },
                )
            });
            let help_entity = spawn_picker_text(
                commands,
                header_row,
                &effective_theme,
                help_text,
                theme_data
                    .help_text_foreground_color
                    .unwrap_or(SemanticToken::OnSurface),
                // Effective painted style is the ambient dialog
                // default (`bodyMedium`): Flutter hands the
                // `WidgetStateTextStyle` help style to a plain
                // `Text`, where it behaves as an empty style
                // (`widget_state.dart:738`); see the landscape
                // help spawn above.
                theme_data
                    .help_text_style
                    .unwrap_or(TypeScaleToken::BodyMedium),
            );
            if default_help {
                // The sync repaints the label on dial/input toggles.
                commands
                    .entity(help_entity)
                    .insert(Md3TimeHelpText { picker: entity });
            }

            // Content container: the mode-dependent body that rebuilds
            // on toggle (WP-11/TP2), spawned through the same
            // `spawn_time_content` the visuals rebuild uses. Modal
            // surfaces flex it so the actions row sits at the fixed
            // dialog height's foot (Flutter's `Flexible` picker area).
            let content = commands
                .spawn((
                    Md3TimePickerContent {
                        owner: entity,
                        input_active: state.input_active(),
                        landscape: false,
                    },
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        flex_grow: if state.modal { 1.0 } else { 0.0 },
                        // The flexible picker area shrinks below
                        // its content height while the container
                        // animates (Flutter's `Flexible` dial area).
                        min_height: Val::Px(0.0),
                        ..Node::default()
                    },
                    ChildOf(entity),
                ))
                .id();
            spawn_time_content(commands, content, &effective_theme, state, entity);
        }

        // Flutter's actions row leads with the entry-mode toggle
        // (keyboard/clock icon button) and trails Cancel/OK
        // (`time_picker.dart` actions builder). Modal portrait
        // surfaces sit 4 dp above the actions row (the dial area's
        // flexible slack lands there at the fixed dialog height);
        // other surfaces keep the shared 12 dp margin.
        let actions_row = commands
            .spawn((
                Node {
                    width: Val::Percent(100.0),
                    margin: UiRect::top(Val::Px(if state.modal && !landscape {
                        4.0
                    } else {
                        12.0
                    })),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    ..Node::default()
                },
                ChildOf(entity),
            ))
            .id();
        if state.mode.is_toggleable() {
            let _ = spawn_time_mode_toggle(commands, actions_row, &effective_theme, state, entity);
        }
        let buttons_row = commands
            .spawn((
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::End,
                    column_gap: Val::Px(8.0),
                    flex_grow: 1.0,
                    ..Node::default()
                },
                ChildOf(actions_row),
            ))
            .id();
        let cancel = spawn_picker_action(
            commands,
            buttons_row,
            &effective_theme,
            cancel_text,
            state.disabled,
            theme_data
                .cancel_button_foreground_color
                .unwrap_or(SemanticToken::Primary),
        );
        let ok = spawn_picker_action(
            commands,
            buttons_row,
            &effective_theme,
            confirm_text,
            state.disabled,
            theme_data
                .confirm_button_foreground_color
                .unwrap_or(SemanticToken::Primary),
        );
        commands
            .entity(ok)
            .insert(Md3TimeConfirm { picker: entity })
            .observe(on_time_confirmed);
        commands
            .entity(cancel)
            .insert(Md3TimeCancel { picker: entity })
            .observe(on_time_cancelled);

        // Viewport snapshot (WP-9/X4): without a builder override the
        // orientation resolves from `Md3ViewportContext` when present.
        // Only the root width patches; a viewport-resolved landscape
        // does not restructure the dial subtree (that stays the
        // builder's `landscape_dial()`/`dialog_orientation` call).
        if state.dialog_orientation == Md3PickerDialogOrientation::Unknown && !landscape {
            let mode = state.mode;
            let modal = state.modal;
            let use_24h = state.use_24h;
            commands.queue(move |world: &mut bevy::ecs::world::World| {
                let viewport = world
                    .get_resource::<crate::foundations::breakpoints::Md3ViewportContext>()
                    .map(|context| (context.width_dp, context.height_dp));
                let resolved = Md3PickerDialogOrientation::from_viewport(viewport);
                if resolved == Md3PickerDialogOrientation::Unknown || resolved.is_landscape() {
                    return;
                }
                let (content_width_dp, content_height_dp) =
                    time_dialog_geometry(mode, resolved, viewport, dialog_text_scale);
                // Modal portrait surfaces carry the dialog's 24 dp
                // padding around the content on every side; the
                // input presentation paints at its content size.
                let (width_dp, height_dp) = if modal
                    && matches!(
                        mode,
                        Md3TimePickerMode::Input | Md3TimePickerMode::InputOnly
                    ) {
                    let (painted_w, painted_h) =
                        super::common::time_input_painted_content_size(use_24h);
                    (painted_w + 48.0, painted_h + 48.0)
                } else if modal {
                    (content_width_dp + 48.0, content_height_dp + 48.0)
                } else {
                    (content_width_dp, content_height_dp + 48.0)
                };
                if let Some(mut time_state) = world.get_mut::<Md3TimePickerState>(entity) {
                    time_state.dialog_orientation = resolved;
                }
                if let Some(mut node) = world.get_mut::<Node>(entity) {
                    node.width = Val::Px(width_dp);
                    if modal {
                        node.height = Val::Px(height_dp);
                    }
                }
                if modal
                    && let Some(mut transition) =
                        world.get_mut::<Md3TimeContainerTransition>(entity)
                {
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
            });
        }

        entity
    }
}

/// Spawns a time picker.
#[must_use]
pub fn md_time_picker(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    hour: u8,
    minute: u8,
    use_24h: bool,
) -> Entity {
    Md3TimePicker::new(hour, minute, use_24h).spawn(commands, parent, theme)
}
