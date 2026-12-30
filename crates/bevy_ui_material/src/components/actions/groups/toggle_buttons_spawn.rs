//! Toggle-button cell spawning and selection repaint: builds each
//! cell's outer footprint button, painted inner surface, icon, and
//! label, and applies selection changes to every cell of the group.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use bevy::color::Alpha;
use bevy::ecs::change_detection::{DetectChanges, Ref};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query, Res, SystemParam};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{
    AlignItems, BackgroundColor, BorderColor, BorderRadius, Color, JustifyContent, Node, UiRect,
    Val, Vec4,
};
use bevy::text::TextColor;
use bevy::ui::InteractionDisabled;
use bevy::ui::PositionType;
use bevy::ui_widgets::Button as UiWidgetButton;

use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3A11yToggled, Md3FocusRing};
use crate::core::events::{Activate, Md3MultiSelectionChanged, Md3Toggled};
use crate::core::interaction::{
    Md3InteractionState, Md3MouseCursor, Md3TouchGestureState, track_md3_pointer_move,
    track_md3_pointer_press,
};
use crate::core::states::{Md3Disabled, Md3Selected};
use crate::effects::highlights::Md3StackedHighlights;
use crate::effects::ripple::{Md3RipplePaintTarget, Md3RipplePhase, Md3RippleState};
use crate::effects::shape_morph::Md3ShapeMorphState;
use crate::effects::state_layer::{Md3BaseElevation, Md3StateLayerFade};
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::elevation::{ElevationLevel, ThemeElevation};
use crate::foundations::shape::MorphShapeId;
use crate::foundations::state_layer::{
    DISABLED_CONTAINER_OPACITY, DISABLED_CONTENT_OPACITY, disabled_color,
};
use crate::foundations::theme::Md3Theme;
use crate::foundations::theme_geometry_sync::{
    Md3ThemeGeometryBinding, Md3ThemeGeometryCrossAxis, Md3ThemeGeometryHints,
};
use crate::foundations::typography::TypeScaleToken;
use crate::foundations::visual_density::Md3VisualDensity;

use crate::components::actions::buttons::{
    ActionColors, MIN_ACTION_TARGET_DP, on_action_keyboard_activated,
    on_action_long_press_feedback_requested, resolve_tap_target_size, spawn_action_icon,
    spawn_action_label, sync_disabled_markers, tap_target_material,
};

use super::toggle_buttons::{
    Md3ToggleButtonCell, Md3ToggleButtonItem, TOGGLE_BUTTON_FOCUS_ALPHA, TOGGLE_BUTTON_HOVER_ALPHA,
    TOGGLE_BUTTON_ICON_DP, TOGGLE_BUTTON_PRESSED_ALPHA, TOGGLE_BUTTON_SELECTED_FILL_ALPHA,
    TOGGLE_BUTTON_UNSELECTED_CONTENT_ALPHA, ToggleButtons, ToggleLayout,
};

/// Whether the outer frame and cell dividers paint
/// (`ToggleButtons.renderBorder`, `toggle_buttons.dart:233`).
fn toggle_render_border(
    theme: crate::foundations::component_themes_buttons::Md3ToggleButtonsThemeData,
) -> bool {
    theme.render_border.unwrap_or(true)
}

/// Border colour of one cell (WP-24-6 theme resolution, Flutter
/// `toggle_buttons.dart:596-619,630-653,672-695`): the disabled /
/// selected / enabled theme slot wins, else `onSurface` at 12 % in
/// every state.
fn toggle_border_color(
    scheme: &Md3ColorScheme,
    selected: bool,
    disabled: bool,
    theme: crate::foundations::component_themes_buttons::Md3ToggleButtonsThemeData,
) -> Color {
    let themed = if disabled {
        theme.disabled_border_color
    } else if selected {
        theme.selected_border_color
    } else {
        theme.border_color
    };
    themed.unwrap_or_else(|| disabled_color(scheme, DISABLED_CONTAINER_OPACITY))
}

/// Sanitised theme border width: finite non-negative wins, else the
/// 1 dp default.
fn toggle_border_width(
    theme: crate::foundations::component_themes_buttons::Md3ToggleButtonsThemeData,
) -> f32 {
    theme
        .border_width_dp
        .filter(|width| width.is_finite() && *width >= 0.0)
        .unwrap_or(1.0)
}

/// Sanitised uniform theme corner radius: finite non-negative
/// wins, else the square default `0`.
fn toggle_border_radius(
    theme: crate::foundations::component_themes_buttons::Md3ToggleButtonsThemeData,
) -> f32 {
    theme
        .border_radius_dp
        .filter(|radius| radius.is_finite() && *radius >= 0.0)
        .unwrap_or(0.0)
}

/// Uniform corner radii for a theme radius: `BorderRadius::ZERO`
/// at `0` (Flutter's square default), else `all(px)`.
fn toggle_border_radii(
    theme: crate::foundations::component_themes_buttons::Md3ToggleButtonsThemeData,
) -> BorderRadius {
    let radius = toggle_border_radius(theme);
    if radius == 0.0 {
        BorderRadius::ZERO
    } else {
        BorderRadius::all(Val::Px(radius))
    }
}

/// Pressed overlay tint for a selection state
/// (`_ToggleButtonDefaultOverlay`, `toggle_buttons.dart:958-980`):
/// `splashColor` wins in both states; `highlightColor` only backs
/// the unselected pressed state.
fn toggle_pressed_tint(
    theme: crate::foundations::component_themes_buttons::Md3ToggleButtonsThemeData,
    selected: bool,
) -> Option<Color> {
    if selected {
        theme.splash_color
    } else {
        theme.splash_color.or(theme.highlight_color)
    }
}

/// Selected fill: the theme `fillColor`, else `primary` at 12 %
/// (`toggle_buttons.dart:929`); transparent when unselected or
/// disabled — disabled drops the `selected` widget state
/// (`toggle_buttons.dart:738-744`, and `_ResolveFillColor` only
/// paints a concrete fill while selected).
fn toggle_fill_color(
    scheme: &Md3ColorScheme,
    selected: bool,
    disabled: bool,
    theme: crate::foundations::component_themes_buttons::Md3ToggleButtonsThemeData,
) -> Color {
    if selected && !disabled {
        theme.fill_color.unwrap_or_else(|| {
            scheme
                .color(SemanticToken::Primary)
                .with_alpha(TOGGLE_BUTTON_SELECTED_FILL_ALPHA)
        })
    } else {
        Color::NONE
    }
}

/// Content colour (`toggle_buttons.dart:746-757`, WP-24-6 theme
/// resolution): the theme's disabled/selected/plain colour wins,
/// else `onSurface` at 38 % / `primary` / `onSurface` at 87 %.
fn toggle_content_color(
    scheme: &Md3ColorScheme,
    selected: bool,
    disabled: bool,
    theme: crate::foundations::component_themes_buttons::Md3ToggleButtonsThemeData,
) -> Color {
    if disabled {
        theme
            .disabled_color
            .unwrap_or_else(|| disabled_color(scheme, DISABLED_CONTENT_OPACITY))
    } else if selected {
        theme
            .selected_color
            .unwrap_or_else(|| scheme.color(SemanticToken::Primary))
    } else {
        theme.color.unwrap_or_else(|| {
            scheme
                .on_surface
                .with_alpha(TOGGLE_BUTTON_UNSELECTED_CONTENT_ALPHA)
        })
    }
}

/// Divider border of one painted cell: the leading edge facing the
/// previous cell only (the group root paints the outer frame), with
/// the side mirrored for RTL rows and reversed vertical stacks.
const fn divider_border(index: usize, layout: &ToggleLayout, width_dp: f32) -> UiRect {
    if index == 0 {
        return UiRect::ZERO;
    }
    let edge = Val::Px(width_dp);
    if layout.vertical {
        if layout.vertical_direction_reversed {
            UiRect::bottom(edge)
        } else {
            UiRect::top(edge)
        }
    } else if layout.rtl {
        UiRect::right(edge)
    } else {
        UiRect::left(edge)
    }
}

/// Spawns one toggle cell: an outer footprint `Button` carrying at
/// least the cross-axis tap target, with the painted surface (radius
/// 0, padding 0, divider border) as its centred inner child.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive spawn of the cell subtree and its observers"
)]
pub(super) fn spawn_toggle_cell(
    commands: &mut Commands<'_, '_>,
    parent: Entity,
    theme: &Md3Theme,
    index: usize,
    entry: &Md3ToggleButtonItem,
    selected: bool,
    group_disabled: bool,
    layout: &ToggleLayout,
) -> Entity {
    let disabled = group_disabled || entry.disabled;
    let scheme = theme.color_scheme();
    let toggle_theme = layout.theme;
    let render_border = toggle_render_border(toggle_theme);
    let border_color = toggle_border_color(&scheme, selected, disabled, toggle_theme);
    let fill_color = toggle_fill_color(&scheme, selected, disabled, toggle_theme);
    let content_color = toggle_content_color(&scheme, selected, disabled, toggle_theme);
    let disabled_content = disabled_color(&scheme, DISABLED_CONTENT_OPACITY);
    let overlay_token = if selected && !disabled {
        SemanticToken::Primary
    } else {
        SemanticToken::OnSurface
    };
    let colors = ActionColors {
        container: None,
        content: overlay_token,
        border: None,
        state_layer: overlay_token,
        state_layer_hover: None,
        state_layer_pressed: None,
        state_layer_focus: None,
        state_layer_focus_alpha: None,
        elevation: ElevationLevel::Level0,
    };

    let mut interaction = Md3InteractionState::new();
    interaction.disabled = disabled;
    interaction.selected = selected;

    // Flutter cells expose `checked` semantics only (`toggle_buttons.dart:838`):
    // `toggled` carries the selection, `selected` never does.
    let mut a11y = Md3A11yMeta::new(Md3A11yRole::Button).with_toggled(if selected {
        Md3A11yToggled::True
    } else {
        Md3A11yToggled::False
    });
    if let Some(label) = &entry.label {
        a11y = a11y.with_label(label.clone());
    } else if let Some(tooltip) = &entry.tooltip {
        a11y = a11y.with_label(tooltip.clone());
    } else if let Some(icon) = &entry.icon {
        a11y = a11y.with_label(icon.name());
    }
    if disabled {
        a11y = a11y.with_disabled();
    }

    // Outer footprint: the padded tap target floors only the cross
    // axis at 48 dp (`toggle_buttons.dart:767-769`); the main axis
    // floors at the painted minimum. (The foundation's both-axes
    // `tap_target_outer_node` would also floor the main axis, which
    // Flutter's cross-only `_InputPadding` never does.)
    let constraints = layout.constraints_min_dp;
    let cross_floor = if layout.padded {
        MIN_ACTION_TARGET_DP
    } else {
        0.0
    };
    let (min_width, min_height) = if layout.vertical {
        (constraints[0].max(cross_floor), constraints[1])
    } else {
        (constraints[0], constraints[1].max(cross_floor))
    };

    let cell = commands
        .spawn((
            UiWidgetButton,
            PickingInteraction::default(),
            Node {
                min_width: Val::Px(min_width),
                min_height: Val::Px(min_height),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
            interaction,
            a11y,
            Md3ShapeMorphState::resting(MorphShapeId::Square),
            ThemeElevation::new(ElevationLevel::Level0),
            Md3RippleState {
                base_token: overlay_token,
                // The painted surface child carries the selection fill
                // (and its alpha), so the ripple material base stays
                // clear and never double-paints it.
                base_alpha: 0.0,
                state_layer_token: overlay_token,
                state_alpha: 0.0,
                ripple_origin: bevy::math::Vec2::splat(0.5),
                ripple_progress: 1.0,
                phase: Md3RipplePhase::Idle,
                press_elapsed_secs: 0.0,
                fade_elapsed_secs: 0.0,
                fade_start_progress: 1.0,
                confirmed: false,
                cancelled: false,
                corner_radii_px: Vec4::splat(toggle_border_radius(toggle_theme)),
                press_point: None,
            },
            ChildOf(parent),
        ))
        .id();

    // Flutter overlay alphas: hovered 4 %, focused 12 %, pressed 16 %
    // over the per-selection tint (`toggle_buttons.dart:958-980`). The
    // stacked highlights carry the same per-surface alphas, so a hovered
    // pressed cell composes 0.04 under 0.16 (`ink_well.dart:1352-1372`,
    // re-audit A02) instead of snapping to the pressed layer alone.
    let mut fade = Md3StateLayerFade::default()
        .with_hover_alpha(TOGGLE_BUTTON_HOVER_ALPHA)
        .with_focus_alpha(TOGGLE_BUTTON_FOCUS_ALPHA)
        .with_pressed_alpha(TOGGLE_BUTTON_PRESSED_ALPHA);
    fade.hover_tint = toggle_theme.hover_color;
    fade.focus_tint = toggle_theme.focus_color;
    fade.pressed_tint = toggle_pressed_tint(toggle_theme, selected);
    let mut stacked_highlights = Md3StackedHighlights::default()
        .with_hover_alpha(TOGGLE_BUTTON_HOVER_ALPHA)
        .with_focus_alpha(TOGGLE_BUTTON_FOCUS_ALPHA)
        .with_pressed_alpha(TOGGLE_BUTTON_PRESSED_ALPHA);
    stacked_highlights.hover_tint = toggle_theme.hover_color;
    stacked_highlights.focus_tint = toggle_theme.focus_color;
    stacked_highlights.pressed_tint = toggle_pressed_tint(toggle_theme, selected);
    commands.entity(cell).insert((
        Md3TouchGestureState::default(),
        fade,
        stacked_highlights,
        Md3BaseElevation::new(ElevationLevel::Level0),
    ));
    if let Some(cursor) = layout.mouse_cursor {
        commands.entity(cell).insert(Md3MouseCursor::from_property(
            crate::foundations::state_property::Md3StateProperty::constant(cursor),
        ));
    }
    commands.entity(cell).observe(track_md3_pointer_press);
    commands.entity(cell).observe(track_md3_pointer_move);
    commands.entity(cell).observe(on_action_keyboard_activated);
    // Long-press feedback (WP-25-5/B16): Flutter hard-codes
    // `enableFeedback: true` for toggle cells
    // (`toggle_buttons.dart:817`), so no gate component is stamped —
    // the shared observer's absent gate means enabled, and its
    // `Md3Disabled` guard keeps disabled cells silent.
    commands
        .entity(cell)
        .observe(on_action_long_press_feedback_requested);

    if !disabled {
        // The directional marker rides the enabled branch
        // (WP-22-9/F-08) so a disabled toggle is never an arrow
        // target; neighbouring manual edges still win.
        commands.entity(cell).insert((
            TabIndex(0),
            Md3FocusRing::new(),
            bevy::ui::auto_directional_navigation::AutoDirectionalNavigation::default(),
        ));
    }

    if selected {
        commands.entity(cell).insert(Md3Selected);
    }
    if disabled {
        commands
            .entity(cell)
            .insert((Md3Disabled, InteractionDisabled));
    }

    // The painted inner surface: radius 0 like Flutter's
    // `RoundedRectangleBorder()` TextButton
    // (`toggle_buttons.dart:809,812`); it fills the cross axis of the
    // footprint (painted cross = max(constraints, cross floor)) and
    // carries only its divider border — the group root owns the
    // outer frame. Horizontal cells pad their content by 8 dp on the
    // main axis (audit A09-1): with the Flutter-zero padding the cell
    // was exactly content-tight, so neighbouring icons/labels touched
    // across the dividers and read as one merged string. Vertical
    // cells keep the zero main-axis padding (their main axis is the
    // cross axis here, which the tap-target floor already sizes).
    let cell_padding = if layout.vertical {
        [0.0; 4]
    } else {
        [8.0, 0.0, 8.0, 0.0]
    };
    let surface = commands
        .spawn((
            Node {
                width: if layout.vertical {
                    Val::Percent(100.0)
                } else {
                    Val::Auto
                },
                height: if layout.vertical {
                    Val::Auto
                } else {
                    Val::Percent(100.0)
                },
                min_width: Val::Px(constraints[0]),
                min_height: Val::Px(constraints[1]),
                padding: UiRect {
                    left: Val::Px(cell_padding[0]),
                    top: Val::Px(cell_padding[1]),
                    right: Val::Px(cell_padding[2]),
                    bottom: Val::Px(cell_padding[3]),
                },
                border: if render_border {
                    divider_border(index, layout, toggle_border_width(toggle_theme))
                } else {
                    UiRect::ZERO
                },
                border_radius: toggle_border_radii(toggle_theme),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: Val::Px(crate::components::actions::buttons::scaled_icon_gap_dp(
                    theme.effective_text_scale(),
                )),
                ..Node::default()
            },
            BackgroundColor(fill_color),
            BorderColor::all(if render_border {
                border_color
            } else {
                Color::NONE
            }),
            TextColor(content_color),
            Pickable::IGNORE,
            ChildOf(cell),
        ))
        .id();

    // The ripple paints on this absolute child of the painted
    // surface — its padding box, inside the divider — spawned before
    // the content so the wash stays under icon and label, exactly
    // like the segmented surface paint child.
    let paint_surface = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                border_radius: toggle_border_radii(toggle_theme),
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
            Pickable::IGNORE,
            ChildOf(surface),
        ))
        .id();
    commands
        .entity(cell)
        .insert(Md3RipplePaintTarget(paint_surface));

    let icon_entity = entry.icon.clone().map(|icon| {
        let icon_entity = spawn_action_icon(
            commands,
            &scheme,
            colors,
            disabled,
            disabled_content,
            Some(content_color),
            None,
            icon,
            TOGGLE_BUTTON_ICON_DP,
            false,
        );
        commands.entity(surface).add_child(icon_entity);
        icon_entity
    });

    let label_token = toggle_theme
        .text_style
        .unwrap_or(TypeScaleToken::BodyMedium);
    let label_entity =
        entry.label.clone().map(|label| {
            let label_entity = spawn_action_label(
                commands,
                theme,
                colors,
                disabled,
                disabled_content,
                Some(content_color),
                label,
                label_token,
            );
            // The theme text style binds on the label like every other
            // action label (WP-24-6).
            commands.entity(label_entity).insert(
                crate::foundations::typography::ThemeTypography::new(label_token),
            );
            commands.entity(surface).add_child(label_entity);
            label_entity
        });

    // WP-29-1/B18: cells follow the effective theme's tap-target policy
    // while pinning `VisualDensity.standard` (Flutter's inner TextButton
    // style, `toggle_buttons.dart:814`). The padded floor applies to the
    // cross axis only (`toggle_buttons.dart:765-775`).
    let resolved_tap = tap_target_material(resolve_tap_target_size(theme, layout.tap_target_size));
    let mut geometry_binding =
        Md3ThemeGeometryBinding::new(constraints[0], constraints[1], cell_padding)
            .with_density_override(Md3VisualDensity::STANDARD)
            .with_applied_geometry(Md3VisualDensity::STANDARD, resolved_tap)
            .adopting_baseline_on_first_sync();
    geometry_binding.tap_target_size = layout.tap_target_size.map(tap_target_material);
    geometry_binding.painted_entity = Some(surface);
    commands.entity(cell).insert((
        geometry_binding,
        Md3ThemeGeometryHints {
            cross_axis_floor: Some(if layout.vertical {
                Md3ThemeGeometryCrossAxis::Vertical
            } else {
                Md3ThemeGeometryCrossAxis::Horizontal
            }),
            ..Md3ThemeGeometryHints::default()
        },
    ));

    commands.entity(cell).insert(Md3ToggleButtonCell {
        index,
        label: entry.label.clone(),
        icon: entry.icon.clone(),
        selected,
        disabled: entry.disabled,
        surface,
        label_entity,
        icon_entity,
    });

    cell
}

/// Queries used to repaint every cell of a toggle-buttons group.
#[derive(SystemParam)]
pub(crate) struct ToggleButtonVisuals<'w, 's> {
    pub(super) cells: Query<'w, 's, &'static mut Md3ToggleButtonCell>,
    pub(super) interactions: Query<'w, 's, &'static mut Md3InteractionState>,
    pub(super) a11ys: Query<'w, 's, &'static mut Md3A11yMeta>,
    pub(super) ripples: Query<'w, 's, &'static mut Md3RippleState>,
    pub(super) texts: Query<'w, 's, &'static mut TextColor>,
    pub(super) tabs: Query<'w, 's, (), bevy::ecs::query::With<TabIndex>>,
    pub(super) fades: Query<'w, 's, &'static mut Md3StateLayerFade>,
    pub(super) stackeds: Query<'w, 's, &'static mut Md3StackedHighlights>,
    pub(super) borders: Query<'w, 's, &'static mut BorderColor>,
}

/// Repaints every cell for `selected` and synchronises each mirror.
///
/// Shared by the activation observer and the programmatic `Changed`
/// sync; never emits events (the observer owns them). Borders never
/// change: the frame and dividers are `onSurface` at 12 % in every
/// state, so only fill, content, and the overlay token follow the
/// selection.
pub(super) fn apply_toggle_buttons_selection(
    visuals: &mut ToggleButtonVisuals,
    group_items: &[Entity],
    selected: &[usize],
    group_disabled: bool,
    scheme: &Md3ColorScheme,
    theme_data: crate::foundations::component_themes_buttons::Md3ToggleButtonsThemeData,
    mouse_cursor: Option<bevy_ui_foundation::MouseCursor>,
    commands: &mut Commands,
) {
    for child in group_items {
        let Ok(entry) = visuals.cells.get(*child) else {
            continue;
        };
        let entry_index = entry.index;
        let surface = entry.surface;
        let label_entity = entry.label_entity;
        let icon_entity = entry.icon_entity;
        let entry_disabled = group_disabled || entry.disabled;
        let selected_now = selected.contains(&entry_index);
        let fill_color = toggle_fill_color(scheme, selected_now, entry_disabled, theme_data);
        let content_color = toggle_content_color(scheme, selected_now, entry_disabled, theme_data);
        let border_color = if toggle_render_border(theme_data) {
            toggle_border_color(scheme, selected_now, entry_disabled, theme_data)
        } else {
            Color::NONE
        };
        let overlay_token = if selected_now && !entry_disabled {
            SemanticToken::Primary
        } else {
            SemanticToken::OnSurface
        };

        if let Ok(mut entry) = visuals.cells.get_mut(*child) {
            entry.selected = selected_now;
        }
        if let Ok(mut interaction) = visuals.interactions.get_mut(*child) {
            interaction.selected = selected_now;
            interaction.disabled = entry_disabled;
        }
        if let Ok(mut a11y) = visuals.a11ys.get_mut(*child) {
            // `checked` semantics only: `toggled` mirrors the
            // selection, `selected` stays false in every state
            // (`toggle_buttons.dart:838`).
            a11y.selected = false;
            a11y.toggled = Some(if selected_now {
                Md3A11yToggled::True
            } else {
                Md3A11yToggled::False
            });
            a11y.disabled = entry_disabled;
        }
        sync_disabled_markers(
            commands,
            *child,
            entry_disabled,
            visuals.tabs.contains(*child),
        );
        if selected_now {
            commands.entity(*child).insert(Md3Selected);
        } else {
            commands.entity(*child).remove::<Md3Selected>();
        }

        commands.entity(surface).insert((
            BackgroundColor(fill_color),
            TextColor(content_color),
            BorderColor::all(border_color),
        ));
        // Overlay tints follow the theme snapshot; the pressed tint
        // resolves per selection state (WP-24-6).
        if let Ok(mut fade) = visuals.fades.get_mut(*child) {
            fade.hover_tint = theme_data.hover_color;
            fade.focus_tint = theme_data.focus_color;
            fade.pressed_tint = toggle_pressed_tint(theme_data, selected_now);
        }
        if let Ok(mut stacked) = visuals.stackeds.get_mut(*child) {
            stacked.hover_tint = theme_data.hover_color;
            stacked.focus_tint = theme_data.focus_color;
            stacked.pressed_tint = toggle_pressed_tint(theme_data, selected_now);
        }
        if let Ok(mut text) = visuals.texts.get_mut(surface) {
            text.0 = content_color;
        }
        for entity in [label_entity, icon_entity].into_iter().flatten() {
            if let Ok(mut text) = visuals.texts.get_mut(entity) {
                text.0 = content_color;
            }
        }
        if let Ok(mut ripple) = visuals.ripples.get_mut(*child) {
            ripple.base_token = overlay_token;
            ripple.base_alpha = 0.0;
            ripple.state_layer_token = overlay_token;
        }
        if let Some(cursor) = mouse_cursor {
            commands
                .entity(*child)
                .insert(Md3MouseCursor::from_property(
                    crate::foundations::state_property::Md3StateProperty::constant(cursor),
                ));
        } else {
            commands.entity(*child).remove::<Md3MouseCursor>();
        }
    }
}

/// Entity-scoped observer that updates the owning toggle-buttons
/// group.
///
/// Flutter is stateless — the host rewrites `isSelected` in its
/// `onPressed` (`toggle_buttons.dart:821-825`). The ECS convention
/// here stores the selection on the root: multi-select toggles the
/// tapped cell; single-select (`allow_multiple_selection == false`)
/// selects only the tapped cell and a re-tap on the selected cell
/// clears the selection. Every effective change emits
/// [`Md3Toggled`] for the activated cell plus
/// [`Md3MultiSelectionChanged`] with the complete index set on the
/// root.
pub(super) fn on_toggle_buttons_activate(
    activate: On<Activate>,
    theme: Res<Md3Theme>,
    mut visuals: ToggleButtonVisuals,
    parents: Query<&ChildOf>,
    mut roots: Query<&mut ToggleButtons>,
    mut commands: Commands,
) {
    let cell_entity = activate.entity;
    let Ok(cell) = visuals.cells.get(cell_entity) else {
        return;
    };
    let index = cell.index;
    let cell_disabled = cell.disabled;
    let Ok(parent) = parents.get(cell_entity) else {
        return;
    };
    let root_entity = parent.parent();

    let (selected, group_items, group_disabled, theme_data, mouse_cursor) = {
        let Ok(mut root) = roots.get_mut(root_entity) else {
            return;
        };
        if root.disabled || cell_disabled {
            return;
        }
        if root.allow_multiple_selection {
            if let Some(position) = root.selected.iter().position(|entry| *entry == index) {
                root.selected.remove(position);
            } else {
                root.selected.push(index);
                root.selected.sort_unstable();
            }
        } else if root.selected == [index] {
            root.selected.clear();
        } else {
            root.selected = vec![index];
        }
        (
            root.selected.clone(),
            root.items.clone(),
            root.disabled,
            root.theme_data,
            root.mouse_cursor,
        )
    };
    let selected_now = selected.contains(&index);

    let scheme = theme.color_scheme();
    apply_toggle_buttons_selection(
        &mut visuals,
        &group_items,
        &selected,
        group_disabled,
        &scheme,
        theme_data,
        mouse_cursor,
        &mut commands,
    );

    // Feedback (WP-25-5/B16): Flutter hard-codes `enableFeedback: true`
    // for toggle cells (`toggle_buttons.dart:817`) and `InkWell` fires
    // `Feedback.forTap` before `onTap` (`ink_well.dart:1220-1222`), so
    // every enabled activation requests feedback exactly once; the
    // disabled guards above return first for disabled cells/groups.
    commands.trigger(bevy_ui_foundation::FeedbackRequested {
        entity: cell_entity,
    });
    commands.trigger(Md3Toggled {
        entity: cell_entity,
        selected: selected_now,
    });
    commands.trigger(Md3MultiSelectionChanged {
        entity: root_entity,
        indices: selected,
    });
}

/// Repaints toggle-buttons groups whose [`ToggleButtons`] root was
/// mutated directly (selection or disabled state).
///
/// Registered by `ensure_action_sync_runtime` and `Md3ActionsPlugin`;
/// observer writes land here too, so the repaint stays idempotent and
/// event-free (the activation observer owns the events).
pub(crate) fn sync_toggle_buttons_system(
    mut visuals: ToggleButtonVisuals,
    roots: Query<(Entity, Ref<ToggleButtons>)>,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let theme_dirty = theme.as_ref().is_some_and(DetectChanges::is_changed);
    let Some(theme) = theme else {
        return;
    };
    let scheme = theme.color_scheme();
    let pending: Vec<(
        Entity,
        Vec<Entity>,
        Vec<usize>,
        bool,
        crate::foundations::component_themes_buttons::Md3ToggleButtonsThemeData,
        Option<bevy_ui_foundation::MouseCursor>,
    )> = roots
        .iter()
        .filter(|(_, root)| root.is_changed() || theme_dirty)
        .map(|(root_entity, root)| {
            (
                root_entity,
                root.items.clone(),
                root.selected.clone(),
                root.disabled,
                root.theme_data,
                root.mouse_cursor,
            )
        })
        .collect();
    for (root_entity, items, selected, disabled, theme_data, mouse_cursor) in pending {
        // The group frame border is a concrete colour (the solved
        // 12 % tint when no theme border colour is set), so a theme
        // change must repaint it here — the cell repaint below only
        // touches the cells. Written only on difference.
        let frame_border = if toggle_render_border(theme_data) {
            toggle_border_color(&scheme, false, disabled, theme_data)
        } else {
            Color::NONE
        };
        if let Ok(mut border) = visuals.borders.get_mut(root_entity)
            && border.top != frame_border
        {
            *border = BorderColor::all(frame_border);
        }
        apply_toggle_buttons_selection(
            &mut visuals,
            &items,
            &selected,
            disabled,
            &scheme,
            theme_data,
            mouse_cursor,
            &mut commands,
        );
    }
}
