//! Switch state, builder, and visuals.

mod theme_methods;
mod thumb_paint;

pub(super) use thumb_paint::{
    SWITCH_ROOT_WIDTH_DP, SWITCH_THUMB_PRESSED_RADIUS_DP, SWITCH_TRACK_HEIGHT_DP,
    SWITCH_TRACK_LEFT_DP, SWITCH_TRACK_WIDTH_DP, switch_default_thumb_token, switch_disc_left,
    switch_icon_color, switch_icon_color_at_progress, switch_thumb_diameter, switch_thumb_icon,
    switch_thumb_icon_for_progress, switch_thumb_margin, switch_thumb_margin_for,
    switch_thumb_size,
};

use super::common::{
    Md3ToggleReactionDisc, TOGGLE_REACTION_RADIUS_DP, ToggleRootSpec, bool_toggled,
    disabled_container_color, disabled_content_color, finish_toggle_activation,
    selected_overlay_token, spawn_labelled_toggle_row, spawn_selection_label,
    spawn_toggle_reaction_disc, spawn_toggle_root, switch_overlay_token_for_state,
    sync_toggle_disabled_marker,
};
use super::transition::{Md3SelectionTransition, Md3SelectionTransitionKind, SWITCH_TOGGLE_SECS};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, sync_tab_stop};
use crate::core::assets::Md3ButtonIcon;
use crate::core::events::{Activate, Md3Toggled};
use crate::core::interaction::{
    Md3InteractionState, Md3TouchGestureState, track_md3_pointer_move, track_md3_pointer_press,
};
use crate::core::states::{Md3Disabled, Md3Selected};
use crate::effects::Md3RippleState;
use crate::effects::ripple::{Md3RippleBackdropRect, Md3RipplePaintTarget};
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::elevation::{ElevationLevel, ThemeElevation, ThemeElevationBoxShadowTable};
use crate::foundations::state_layer::{StateLayerTokens, disabled_color_for};
use crate::foundations::state_property::{
    Md3StateProperty, Md3SwitchThemeData, resolve_state_property,
};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeBorderColor};
use bevy::color::Color;
use bevy::ecs::change_detection::{DetectChanges, Ref};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::query::{Has, With, Without};
use bevy::ecs::system::{Commands, Query, Res, SystemParam};
use bevy::picking::Pickable;
use bevy::prelude::{Text, TextColor};
use bevy::text::{FontSize, TextFont, TextLayout};
use bevy::ui::{
    AlignItems, BackgroundColor, BorderColor, BorderRadius, Checked, InteractionDisabled,
    JustifyContent, Node, PositionType, UiRect, Val, ZIndex,
};
use bevy::ui_widgets::Checkbox as UiCheckbox;
use bevy::ui_widgets::ValueChange;
use bevy_ui_foundation::{ControlledSync, reconcile};

/// Runtime state of a Material Design 3 switch.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity state; flags mirror independent Flutter properties"
)]
pub struct Md3SwitchState {
    /// Whether the switch is on.
    pub checked: bool,
    /// Whether optional state icons are shown inside the thumb.
    pub show_icons: bool,
    /// Whether validation error styling is active.
    pub error: bool,
    /// Whether the switch ignores user activation.
    pub disabled: bool,
}

impl Md3SwitchState {
    /// Creates a switch with the given checked value.
    #[must_use]
    pub const fn new(checked: bool) -> Self {
        Self {
            checked,
            show_icons: false,
            error: false,
            disabled: false,
        }
    }

    /// Returns a copy with state icons enabled.
    #[must_use]
    pub const fn with_icons(mut self) -> Self {
        self.show_icons = true;
        self
    }

    /// Returns a copy with the disabled flag enabled.
    #[must_use]
    pub const fn with_disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// Toggles the switch and returns the new checked value.
    ///
    /// Disabled switches keep their value.
    #[must_use]
    pub const fn toggle(&mut self) -> bool {
        if !self.disabled {
            self.checked.toggle();
        }
        self.checked
    }

    /// Sets the checked value directly and returns it.
    #[must_use]
    pub const fn set_checked(&mut self, checked: bool) -> bool {
        self.checked = checked;
        self.checked
    }

    /// Builds the semantic toggle event for the current value.
    #[must_use]
    pub const fn toggled_event(self, entity: Entity) -> Md3Toggled {
        Md3Toggled {
            entity,
            selected: self.checked,
        }
    }
}

/// Diameter of the icon drawn inside a switch thumb.
///
/// `_SwitchConfigM3.iconSize = 16.0`
/// (`switch_defaults_m3.g.dart:152`).
pub(super) const SWITCH_THUMB_ICON_DP: f32 = 16.0;

/// Default thumb-shadow elevation in dp (WP-27-1/MAT-16): M3
/// default elevation 0 (`_SwitchConfigM3.thumbShadow =
/// kElevationToShadow[0]` = empty, `switch.dart:2373`), bound on the
/// thumb as a [`ThemeElevation`](crate::foundations::elevation::ThemeElevation)
/// with the table marker so a theme/builder slot raises the painted
/// `kElevationToShadow` layers (the thumb shadow is a real
/// `BoxShadow` list in Flutter, not a `drawShadow` elevation).
pub(super) const SWITCH_THUMB_SHADOW_DEFAULT_DP: f32 = 0.0;

/// Marker for the icon inside a switch thumb.
#[derive(Component)]
pub(super) struct Md3SwitchThumbIcon;

/// Creates the bridge consensus marker adopted with the spawn-time value.
const fn adopted_switch_sync(checked: bool) -> ControlledSync<bool> {
    ControlledSync::adopted(checked)
}

/// Builder state-properties carried on the entity so every repaint
/// resolves the spawned track/thumb colours (WP-2).
#[derive(Component, Debug, Clone, PartialEq, Default)]
pub(super) struct Md3SwitchStyleProperties {
    pub(super) track: Option<Md3StateProperty<SemanticToken>>,
    pub(super) thumb: Option<Md3StateProperty<SemanticToken>>,
    /// Effective theme track colour (WP-24-5).
    pub(super) theme_track: Option<Md3StateProperty<SemanticToken>>,
    /// Effective theme thumb colour (WP-24-5).
    pub(super) theme_thumb: Option<Md3StateProperty<SemanticToken>>,
    /// Effective theme track outline colour (WP-24-5).
    pub(super) theme_outline: Option<Md3StateProperty<SemanticToken>>,
    /// Effective theme overlay colour (WP-24-5).
    pub(super) theme_overlay: Option<Md3StateProperty<SemanticToken>>,
    /// Resolved track outline width in dp (the spawn-time builder/theme
    /// resolution), carried so repaints can restore the border width
    /// after a transparent-outline state zeroed it (see the track spawn).
    pub(super) outline_width_dp: f32,
}

/// Marker for the thumb of a rendered switch.
#[derive(Component)]
pub(in crate::components::selection) struct Md3SwitchThumb;

/// Marker for the painted track child of a rendered switch.
///
/// The track is a sibling of the thumb rather than its parent so the thumb
/// stays a direct child of the root: the selection transition system locates
/// the thumb among the root's children (`transition.rs`).
#[derive(Component)]
pub(in crate::components::selection) struct Md3SwitchTrack;

/// Marker for the track outline child of a rendered switch.
///
/// Flutter fills the track `RRect` and then strokes the outline inset
/// over the fill (`_paintTrackWith`, `switch.dart:1712-1749`); Bevy
/// fills a node's background only inside its border box, so the
/// outline is its own transparent-centred sibling over the fill.
#[derive(Component)]
pub(in crate::components::selection) struct Md3SwitchTrackOutline;

/// Builder for a Material Design 3 switch.
///
/// The root reserves Flutter's padded tap-target wrapper (60 × 48 dp,
/// `switch.dart:602-614`) with the 52 × 32 dp track centred inside it;
/// [`Self::tap_target_size`] with `ShrinkWrap` collapses the height to
/// 40 dp (`switchHeightCollapsed`) like Flutter.
#[derive(Debug, Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity builder; flags mirror independent Flutter options"
)]
pub struct Md3Switch {
    pub(super) checked: bool,
    pub(super) show_icons: bool,
    pub(super) error: bool,
    pub(super) disabled: bool,
    pub(super) label: Option<String>,
    pub(super) outline_width_dp: Option<f32>,
    pub(super) track_color: Option<Md3StateProperty<SemanticToken>>,
    pub(super) thumb_color: Option<Md3StateProperty<SemanticToken>>,
    pub(super) thumb_shadow_elevation_dp: Option<f32>,
    pub(super) theme_data: Option<Md3SwitchThemeData>,
    pub(super) tap_target_size: Option<super::common::Md3TapTargetSize>,
    pub(super) semantic_label: Option<String>,
}

impl Default for Md3Switch {
    fn default() -> Self {
        Self::new(false)
    }
}

impl Md3Switch {
    /// Creates a switch with the given checked value.
    #[must_use]
    pub const fn new(checked: bool) -> Self {
        Self {
            checked,
            show_icons: false,
            error: false,
            disabled: false,
            label: None,
            outline_width_dp: None,
            track_color: None,
            thumb_color: None,
            thumb_shadow_elevation_dp: None,
            theme_data: None,
            tap_target_size: None,
            semantic_label: None,
        }
    }

    /// Enables the optional on/off state icons.
    #[must_use]
    pub const fn with_icons(mut self) -> Self {
        self.show_icons = true;
        self
    }

    /// Enables validation error styling.
    ///
    /// Deprecated (WP-3/S4): Flutter's `Switch` has no error state
    /// (`switch.dart` has no error colour); the field is kept for one
    /// release instead of breaking struct literals. Not marked
    /// `#[deprecated]` yet because the gallery still exercises this
    /// builder (surfaces-owned in this wave); formal deprecation
    /// follows its removal there.
    #[must_use]
    pub const fn error(mut self) -> Self {
        self.error = true;
        self
    }

    /// Disables user activation.
    #[must_use]
    pub const fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// Sets the tap-target size (WP-3/X2+S1): padded 60×48 or
    /// shrink-wrap 60×40. Without this call the spawn resolves
    /// `theme.material_tap_target_size` (WP-27-1/MAT-14).
    #[must_use]
    pub const fn tap_target_size(mut self, size: super::common::Md3TapTargetSize) -> Self {
        self.tap_target_size = Some(size);
        self
    }

    /// Sets an invisible accessibility label (`semanticLabel`, WP-3/SE1).
    #[must_use]
    pub fn semantic_label(mut self, label: impl Into<String>) -> Self {
        self.semantic_label = Some(label.into());
        self
    }

    /// Returns the state that [`Self::spawn`] attaches.
    #[must_use]
    pub const fn state(&self) -> Md3SwitchState {
        Md3SwitchState {
            checked: self.checked,
            show_icons: self.show_icons,
            error: self.error,
            disabled: self.disabled,
        }
    }

    /// Spawns the switch as a child of `parent`.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        let state = self.state();
        let label = self.label;
        let outline_width = self.outline_width_dp;
        let scheme = theme.color_scheme();

        let track_token = if state.error {
            SemanticToken::Error
        } else if state.checked {
            SemanticToken::Primary
        } else {
            SemanticToken::SurfaceContainerHighest
        };
        let outline_token = if state.error {
            SemanticToken::Error
        } else if state.checked {
            SemanticToken::Primary
        } else {
            SemanticToken::Outline
        };
        // WP-2 + WP-24-5: builder state-properties resolve once at
        // spawn, layered widget > builder theme >
        // `Md3Theme.switch_theme` > M3 defaults.
        let spawn_interaction = Md3InteractionState {
            disabled: state.disabled,
            selected: state.checked,
            error: state.error,
            ..Md3InteractionState::new()
        };
        let thumb_token = switch_default_thumb_token(state.checked, spawn_interaction);
        let theme_data = self
            .theme_data
            .clone()
            .unwrap_or_default()
            .filled_from_opt(theme.switch_theme.as_ref());
        let track_token = resolve_state_property(
            self.track_color.as_ref(),
            theme_data.track_color.as_ref(),
            spawn_interaction,
        )
        .copied()
        .unwrap_or(track_token);
        let thumb_token = resolve_state_property(
            self.thumb_color.as_ref(),
            theme_data.thumb_color.as_ref(),
            spawn_interaction,
        )
        .copied()
        .unwrap_or(thumb_token);
        let outline_token = resolve_state_property(
            None,
            theme_data.track_outline_color.as_ref(),
            spawn_interaction,
        )
        .copied()
        .unwrap_or(outline_token);
        let overlay_token =
            resolve_state_property(None, theme_data.overlay_color.as_ref(), spawn_interaction)
                .copied()
                .unwrap_or_else(|| selected_overlay_token(state.checked));
        let outline_width = outline_width
            .or_else(|| {
                resolve_state_property(
                    None,
                    theme_data.track_outline_width.as_ref(),
                    spawn_interaction,
                )
                .copied()
                .filter(|width| width.is_finite() && *width >= 0.0)
            })
            .unwrap_or(2.0);
        // WP-27-1/MAT-16: thumb shadow elevation resolves widget >
        // builder theme > `Md3Theme.switch_theme` > M3 default 0 dp
        // (`_SwitchConfigM3.thumbShadow = kElevationToShadow[0]`,
        // `switch.dart:2373`); invalid resolved values fall through
        // to the next source.
        let valid_shadow_dp = |dp: Option<f32>| dp.filter(|dp| dp.is_finite() && *dp >= 0.0);
        let thumb_shadow_dp = valid_shadow_dp(self.thumb_shadow_elevation_dp)
            .or_else(|| valid_shadow_dp(theme_data.thumb_shadow_elevation_dp))
            .unwrap_or(SWITCH_THUMB_SHADOW_DEFAULT_DP);
        // Disabled switch defaults (`switch_defaults_m3.g.dart:18-79`):
        // track `onSurface` 12 % (selected) or `surfaceContainerHighest` 12 %
        // (unselected), outline `onSurface` 12 %, thumb `surface` (selected)
        // or `onSurface` 38 % (unselected). The disabled branch wins over
        // `error`, exactly like the Flutter resolver order.
        let (track_color, outline_color, thumb_color, theme_outline_token) = if state.disabled {
            let track_color = if state.checked {
                disabled_container_color(&scheme)
            } else {
                disabled_color_for(
                    &scheme,
                    scheme.color(SemanticToken::SurfaceContainerHighest),
                    StateLayerTokens::DISABLED_CONTAINER,
                )
            };
            let thumb_color = if state.checked {
                scheme.color(SemanticToken::Surface)
            } else {
                disabled_content_color(&scheme)
            };
            (
                track_color,
                // WP-1/S4 (Flutter `switch.dart:2254-2259`): a selected
                // switch paints a transparent outline even when disabled;
                // selected wins over disabled.
                if state.checked {
                    Color::NONE
                } else {
                    disabled_container_color(&scheme)
                },
                thumb_color,
                None,
            )
        } else {
            let outline_color = if state.checked && !state.error {
                Color::NONE
            } else {
                scheme.color(outline_token)
            };
            let theme_outline_token = (!state.checked || state.error).then_some(outline_token);
            (
                scheme.color(track_token),
                outline_color,
                scheme.color(thumb_token),
                theme_outline_token,
            )
        };

        // Flutter's `Switch` semantics carry only the toggled flag
        // (`switch.dart`); a checked switch is never "selected". The visual
        // state lives on `Md3InteractionState`/`Md3Selected`.
        let mut a11y =
            Md3A11yMeta::new(Md3A11yRole::Switch).with_toggled(bool_toggled(state.checked));
        if state.disabled {
            a11y = a11y.with_disabled();
        }
        if let Some(semantic_label) = &self.semantic_label {
            a11y = a11y.with_label(semantic_label.clone());
        } else if let Some(label) = &label {
            a11y = a11y.with_label(label.clone());
        }
        let tap_dp = super::common::effective_tap_target_dp(self.tap_target_size, theme);
        // md-inputs WP-3/T31: a visible label gets a flex row measured by
        // Taffy; without one the root spawns directly under `parent`.
        let row_parent = spawn_labelled_toggle_row(commands, parent, theme, label.is_some());

        // The root is Flutter's padded tap-target wrapper (60 × 48 dp,
        // or 60 × 40 shrink-wrap, `switch.dart:602-614`): it carries the
        // interaction, focus, and hover/press state layer, while the
        // painted 52 × 32 dp track is centred inside it
        // (`_computeTrackPaintOffset`, `switch.dart:1687-1693`).
        // The material base stays transparent so the M3 `overlayColor`
        // (hovered `primary`/`onSurface` at 8 %, `switch.dart`) composites
        // over the track and its padding like Flutter's radial reaction.
        // The tint role follows `checked` and is rewritten by the toggle
        // observers.
        let entity = spawn_toggle_root(
            commands,
            row_parent,
            ToggleRootSpec {
                node: Node {
                    width: Val::Px(SWITCH_ROOT_WIDTH_DP),
                    height: Val::Px(tap_dp),
                    // The thumb travels through `margin.left`; keeping the
                    // root at `FlexStart` lets the transition interpolate the
                    // position instead of snapping to the end alignment. The
                    // thumb stays a direct child of the root so the
                    // transition system finds it among the root's children.
                    justify_content: JustifyContent::FlexStart,
                    align_items: AlignItems::Center,
                    ..Node::default()
                },
                interaction: Md3InteractionState {
                    disabled: state.disabled,
                    selected: state.checked,
                    error: state.error,
                    ..Md3InteractionState::new()
                },
                transition: Md3SelectionTransition::settled(
                    Md3SelectionTransitionKind::Switch,
                    f32::from(u8::from(state.checked)),
                ),
                ripple: Md3RippleState {
                    base_alpha: 0.0,
                    state_layer_token: overlay_token,
                    ..Md3RippleState::new(track_token)
                }
                .with_corner_radii_array([TOGGLE_REACTION_RADIUS_DP; 4]),
                a11y,
                tabbable: !state.disabled,
            },
            (
                state,
                super::switch_drag::Md3SwitchDragState::default(),
                Md3SwitchStyleProperties {
                    track: self.track_color,
                    thumb: self.thumb_color,
                    theme_track: theme_data.track_color,
                    theme_thumb: theme_data.thumb_color,
                    theme_outline: theme_data.track_outline_color,
                    theme_overlay: theme_data.overlay_color,
                    outline_width_dp: outline_width,
                },
                UiCheckbox,
                Md3TouchGestureState::default(),
                adopted_switch_sync(state.checked),
            ),
        );

        // The painted track: absolutely positioned so it centres in the
        // padded box (8 dp above/below) without taking part in the root's
        // flex row, which would push the thumb past the track edge. Spawned
        // before the thumb so the thumb paints above it.
        let track = commands
            .spawn((
                Md3SwitchTrack,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(SWITCH_TRACK_LEFT_DP),
                    top: Val::Px((tap_dp - SWITCH_TRACK_HEIGHT_DP) / 2.0),
                    width: Val::Px(SWITCH_TRACK_WIDTH_DP),
                    height: Val::Px(SWITCH_TRACK_HEIGHT_DP),
                    // The outline strokes over the fill on its own
                    // sibling node (see `Md3SwitchTrackOutline`); the
                    // fill node itself takes no border so it spans
                    // the whole 52x32 track.
                    border: UiRect::all(Val::Px(0.0)),
                    border_radius: BorderRadius::all(Val::Px(SWITCH_TRACK_HEIGHT_DP / 2.0)),
                    justify_content: JustifyContent::FlexStart,
                    align_items: AlignItems::Center,
                    ..Node::default()
                },
                BackgroundColor(track_color),
                // No border on the fill node: the outline sibling
                // carries the border colour (see the spawn below).
                BorderColor::all(Color::NONE),
                // Track and thumb never take the hit: picking lands on the
                // root so the hover mirror follows the pointer over the
                // thumb/track instead of stopping at these children.
                Pickable::IGNORE,
                ChildOf(entity),
            ))
            .id();

        if !state.disabled {
            commands
                .entity(track)
                .insert(ThemeBackgroundColor::new(track_token));
        }
        // The outline sibling over the fill (see the marker docs),
        // spawned after the track so it paints above the fill and
        // below the reaction disc and thumb.
        thumb_paint::spawn_track_outline(
            commands,
            entity,
            tap_dp,
            outline_width,
            outline_color,
            theme_outline_token,
        );

        if state.checked {
            commands.entity(entity).insert((Md3Selected, Checked));
        }
        if state.disabled {
            commands
                .entity(entity)
                .insert((InteractionDisabled, Md3Disabled));
        }

        let (thumb_width, thumb_margin) = {
            let progress = f32::from(u8::from(state.checked));
            (
                switch_thumb_diameter(progress, state.show_icons),
                switch_thumb_margin(progress, state.show_icons, theme.direction.is_rtl()),
            )
        };
        // WP-27-1/MAT-16: the thumb carries the elevation binding
        // (M3 default 0 dp; theme/builder slot raises it) next to the
        // spawn-painted shadow; the elevation sync keeps the
        // `BoxShadow` in step with the theme's shadow role. Unlike
        // `Material` elevations, Flutter paints the thumb shadow from
        // the `kElevationToShadow` table (`switch.dart` ›
        // `thumbShadow`), so the thumb carries the table marker.
        let thumb = commands
            .spawn((
                Md3SwitchThumb,
                // The reaction disc spawns after the thumb; this local
                // order keeps it between track and thumb in paint order
                // (Flutter: track, radial reaction, thumb).
                ZIndex(1),
                Pickable::IGNORE,
                ThemeElevation::at_dp(thumb_shadow_dp),
                ThemeElevationBoxShadowTable,
                ElevationLevel::box_shadow_table_at_dp(
                    thumb_shadow_dp,
                    scheme.color(SemanticToken::Shadow),
                ),
                Node {
                    width: Val::Px(thumb_width),
                    height: Val::Px(thumb_width),
                    border_radius: BorderRadius::all(Val::Px(thumb_width / 2.0)),
                    margin: thumb_margin,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..Node::default()
                },
                BackgroundColor(thumb_color),
                ChildOf(entity),
            ))
            .id();
        if !state.disabled {
            commands
                .entity(thumb)
                .insert(ThemeBackgroundColor::new(thumb_token));
        }

        if state.show_icons {
            let (glyph, icon) = switch_thumb_icon(state.checked);
            commands.spawn((
                Md3SwitchThumbIcon,
                Md3ButtonIcon { icon },
                Text::new(glyph),
                TextFont {
                    font_size: FontSize::Px(SWITCH_THUMB_ICON_DP),
                    ..TextFont::default()
                },
                TextColor(switch_icon_color(&scheme, state.checked, state.disabled)),
                TextLayout::justify(bevy::text::Justify::Center),
                Pickable::IGNORE,
                ChildOf(thumb),
            ));
        }

        // Flutter centres the radial reaction on the thumb
        // (`radialReactionOrigin` at the M3 splash radius 20); the disc
        // node carries the root's ripple material and follows the thumb
        // centre through the transition/drag repaints.
        let disc = spawn_toggle_reaction_disc(
            commands,
            entity,
            TOGGLE_REACTION_RADIUS_DP,
            Val::Px(switch_disc_left(thumb_margin, thumb_width)),
            Val::Percent(50.0),
            UiRect {
                top: Val::Px(-TOGGLE_REACTION_RADIUS_DP),
                ..UiRect::ZERO
            },
            0,
        );
        commands.entity(entity).insert(Md3RipplePaintTarget(disc));
        // The disc floats over the track (below) and the surface
        // (around it): naming the track as its backdrop rect makes
        // the ripple shader blend its ink over the track colour
        // inside the track and over the surface outside it, instead
        // of assuming the surface everywhere (which tinted the
        // selected primary track a visible off-colour circle).
        commands
            .entity(disc)
            .insert(Md3RippleBackdropRect { source: track });

        if let Some(label) = &label {
            spawn_selection_label(commands, row_parent, theme, label, state.disabled);
        }

        commands.entity(entity).observe(on_switch_activated);
        commands.entity(entity).observe(on_switch_value_changed);
        commands
            .entity(entity)
            .observe(super::switch_drag::on_switch_pointer_drag);
        commands
            .entity(entity)
            .observe(super::switch_drag::on_switch_pointer_drag_end);
        commands.entity(entity).observe(track_md3_pointer_press);
        commands.entity(entity).observe(track_md3_pointer_move);

        entity
    }
}

/// Queries used to repaint a switch track and its thumb.
#[derive(SystemParam)]
pub(in crate::components::selection) struct SwitchVisuals<'w, 's> {
    pub(super) tracks: Query<
        'w,
        's,
        (
            &'static mut Node,
            &'static mut BackgroundColor,
            &'static mut BorderColor,
        ),
        (
            Without<Md3SwitchThumb>,
            Without<Md3ToggleReactionDisc>,
            Without<Md3SwitchTrackOutline>,
        ),
    >,
    pub(super) thumbs: Query<
        'w,
        's,
        (
            &'static mut Node,
            &'static mut BackgroundColor,
            Option<&'static Children>,
        ),
        (With<Md3SwitchThumb>, Without<Md3SwitchTrackOutline>),
    >,
    pub(super) thumb_icons: Query<
        'w,
        's,
        (
            &'static mut Text,
            &'static mut Md3ButtonIcon,
            &'static mut TextColor,
        ),
        With<Md3SwitchThumbIcon>,
    >,
    pub(super) interactions: Query<'w, 's, &'static Md3InteractionState>,
    pub(super) a11ys: Query<'w, 's, &'static mut Md3A11yMeta>,
    pub(super) transitions: Query<'w, 's, &'static mut Md3SelectionTransition>,
    pub(super) ripples: Query<'w, 's, &'static mut Md3RippleState>,
    pub(super) track_markers: Query<'w, 's, (), With<Md3SwitchTrack>>,
    pub(super) outline_markers: Query<'w, 's, (), With<Md3SwitchTrackOutline>>,
    pub(super) outlines:
        Query<'w, 's, (&'static mut Node, &'static mut BorderColor), With<Md3SwitchTrackOutline>>,
    pub(super) reaction_discs: Query<
        'w,
        's,
        &'static mut Node,
        (
            With<Md3ToggleReactionDisc>,
            Without<Md3SwitchThumb>,
            Without<Md3SwitchTrackOutline>,
        ),
    >,
    pub(super) tabs: Query<'w, 's, (), With<bevy::input_focus::tab_navigation::TabIndex>>,
    pub(super) styles: Query<'w, 's, &'static Md3SwitchStyleProperties>,
    pub(super) list_tile_rows: Query<'w, 's, &'static super::common::Md3ListTileControlRow>,
}

impl SwitchVisuals<'_, '_> {
    /// Repaints the track and thumb and synchronises every state mirror.
    #[allow(
        clippy::too_many_lines,
        clippy::fn_params_excessive_bools,
        reason = "cohesive widget visual synchronisation step; flags mirror independent switch state"
    )]
    pub(super) fn apply_visuals(
        &mut self,
        entity: Entity,
        checked: bool,
        error: bool,
        show_icons: bool,
        disabled: bool,
        rtl: bool,
        scheme: Option<&Md3ColorScheme>,
        children: &[Entity],
        commands: &mut Commands,
    ) {
        // md-inputs WP-3/T12: snapshot the live root interaction
        // (hovered/focused/pressed preserved) for the style resolvers
        // below; only the selected/disabled/error mirrors move.
        let live_interaction = {
            let current = self.interactions.get(entity).ok().copied();
            let mut live = current.unwrap_or_else(Md3InteractionState::new);
            live.selected = checked;
            live.disabled = disabled;
            live.error = error;
            if current.is_some_and(|before| before != live) {
                commands.entity(entity).insert(live);
            }
            live
        };
        if let Ok(mut a11y) = self.a11ys.get_mut(entity) {
            a11y.selected = false;
            a11y.toggled = Some(bool_toggled(checked));
            a11y.disabled = disabled;
        }
        // WP-3/SE1: keep the embedding list-tile row's meta in sync.
        if let Ok(row) = self.list_tile_rows.get(entity)
            && let Ok(mut row_meta) = self.a11ys.get_mut(row.0)
        {
            row_meta.selected = false;
            row_meta.toggled = Some(bool_toggled(checked));
            row_meta.disabled = disabled;
        }
        if checked {
            commands.entity(entity).insert((Md3Selected, Checked));
        } else {
            commands.entity(entity).remove::<(Md3Selected, Checked)>();
        }
        sync_toggle_disabled_marker(commands, entity, disabled);
        sync_tab_stop(commands, entity, !disabled, self.tabs.contains(entity));

        let track_token = if error {
            SemanticToken::Error
        } else if checked {
            SemanticToken::Primary
        } else {
            SemanticToken::SurfaceContainerHighest
        };
        let outline_token = if error {
            SemanticToken::Error
        } else if checked {
            SemanticToken::Primary
        } else {
            SemanticToken::Outline
        };
        // WP-26-2/MAT-16: with no custom property resolving, the
        // default thumb token follows the live interaction
        // (hovered/focused/pressed variants of `_SwitchDefaultsM3`),
        // not just `checked`.
        let thumb_token = switch_default_thumb_token(checked, live_interaction);
        // WP-2 + WP-24-5: carried builder properties win over the
        // effective theme properties on every repaint, resolved
        // against the live interaction (WP-3/T12).
        let (track_token, thumb_token, outline_token) = {
            let style_interaction = live_interaction;
            let style = self.styles.get(entity).ok();
            let track = resolve_state_property(
                style.and_then(|style| style.track.as_ref()),
                style.and_then(|style| style.theme_track.as_ref()),
                style_interaction,
            )
            .copied()
            .unwrap_or(track_token);
            let thumb = resolve_state_property(
                style.and_then(|style| style.thumb.as_ref()),
                style.and_then(|style| style.theme_thumb.as_ref()),
                style_interaction,
            )
            .copied()
            .unwrap_or(thumb_token);
            let outline = resolve_state_property(
                None,
                style.and_then(|style| style.theme_outline.as_ref()),
                style_interaction,
            )
            .copied()
            .unwrap_or(outline_token);
            (track, thumb, outline)
        };
        let outline_color = if checked && !error {
            Color::NONE
        } else {
            scheme.map_or(Color::NONE, |scheme| scheme.color(outline_token))
        };
        // The rendered progress as of the last advance (a retarget
        // alone does not move it): the thumb icon follows this
        // animated position, flipping at `0.5` like Flutter's painter
        // (`switch.dart` `_SwitchPainter.paint`), not the target
        // `checked` (WP-26-2/MAT-16).
        let (animated, animated_progress) = match self.transitions.get_mut(entity) {
            Ok(mut transition) => {
                transition.retarget(f32::from(u8::from(checked)), SWITCH_TOGGLE_SECS);
                (true, transition.progress)
            }
            Err(_) => (false, f32::from(u8::from(checked))),
        };
        // The state layer follows the track and the live interaction
        // (the switch overlay hue never swaps on press, T12).
        if let Ok(mut ripple) = self.ripples.get_mut(entity) {
            ripple.state_layer_token = resolve_state_property(
                None,
                self.styles
                    .get(entity)
                    .ok()
                    .and_then(|style| style.theme_overlay.as_ref()),
                live_interaction,
            )
            .copied()
            .unwrap_or_else(|| switch_overlay_token_for_state(checked, live_interaction));
        }
        let (thumb_width, thumb_margin) = {
            let progress = f32::from(u8::from(checked));
            (
                switch_thumb_diameter(progress, show_icons),
                switch_thumb_margin(progress, show_icons, rtl),
            )
        };

        // The painted track is the `Md3SwitchTrack` child among the root's
        // children; the padded root box itself carries no background/border.
        // The outline strokes over the fill on its own sibling (see
        // `Md3SwitchTrackOutline`): the resolved outline width rides
        // the style properties, and the fill node takes no border.
        let outline_width = self.styles.get(entity).map_or(2.0, |style| {
            if style.outline_width_dp > 0.0 && style.outline_width_dp.is_finite() {
                style.outline_width_dp
            } else {
                2.0
            }
        });
        let outline_entity = children
            .iter()
            .copied()
            .find(|child| self.outline_markers.contains(*child));
        let track = children
            .iter()
            .copied()
            .find(|child| self.track_markers.contains(*child));
        if let Some(track) = track
            && let Ok((mut node, mut background, mut border)) = self.tracks.get_mut(track)
        {
            node.justify_content = JustifyContent::FlexStart;
            node.border = UiRect::all(Val::Px(0.0));
            *border = BorderColor::all(Color::NONE);
            if disabled {
                // Disabled defaults (see the spawn path): the direct colours
                // carry the 12 %/38 % alphas the theme tokens cannot express.
                if let Some(scheme) = scheme {
                    background.0 = if checked {
                        disabled_container_color(scheme)
                    } else {
                        disabled_color_for(
                            scheme,
                            scheme.color(SemanticToken::SurfaceContainerHighest),
                            StateLayerTokens::DISABLED_CONTAINER,
                        )
                    };
                }
                commands.entity(track).remove::<ThemeBackgroundColor>();
            } else {
                if let Some(scheme) = scheme {
                    background.0 = scheme.color(track_token);
                }
                commands
                    .entity(track)
                    .insert(ThemeBackgroundColor::new(track_token));
            }
        }
        if let Some(outline) = outline_entity
            && let Ok((mut outline_node, mut outline_border)) = self.outlines.get_mut(outline)
        {
            outline_node.border = UiRect::all(Val::Px(outline_width));
            if disabled {
                if let Some(scheme) = scheme {
                    // WP-1/S4: selected > disabled for the outline.
                    *outline_border = BorderColor::all(if checked {
                        Color::NONE
                    } else {
                        disabled_container_color(scheme)
                    });
                }
                commands.entity(outline).remove::<ThemeBorderColor>();
            } else {
                *outline_border = BorderColor::all(outline_color);
                if checked && !error {
                    commands.entity(outline).remove::<ThemeBorderColor>();
                } else {
                    commands
                        .entity(outline)
                        .insert(ThemeBorderColor::new(outline_token));
                }
            }
        }

        for child in children.iter().copied() {
            // The reaction disc follows the thumb centre (see the spawn);
            // while a transition is in flight the transition system owns
            // both margins, exactly like the thumb branch below.
            if !animated && let Ok(mut disc_node) = self.reaction_discs.get_mut(child) {
                disc_node.left = Val::Px(switch_disc_left(thumb_margin, thumb_width));
            }
            if let Ok((mut node, mut background, thumb_children)) = self.thumbs.get_mut(child) {
                if !animated {
                    node.width = Val::Px(thumb_width);
                    node.height = Val::Px(thumb_width);
                    node.border_radius = BorderRadius::all(Val::Px(thumb_width / 2.0));
                    node.margin = thumb_margin;
                }
                if disabled {
                    if let Some(scheme) = scheme {
                        background.0 = if checked {
                            scheme.color(SemanticToken::Surface)
                        } else {
                            disabled_content_color(scheme)
                        };
                    }
                    commands.entity(child).remove::<ThemeBackgroundColor>();
                } else {
                    if let Some(scheme) = scheme {
                        background.0 = scheme.color(thumb_token);
                    }
                    commands
                        .entity(child)
                        .insert(ThemeBackgroundColor::new(thumb_token));
                }

                if show_icons {
                    let (glyph, icon) = switch_thumb_icon_for_progress(animated_progress);
                    let icon_color = scheme.map(|scheme| {
                        switch_icon_color_at_progress(scheme, animated_progress, disabled)
                    });
                    for icon_entity in thumb_children.into_iter().flatten().copied() {
                        if let Ok((mut text, mut icon_component, mut color)) =
                            self.thumb_icons.get_mut(icon_entity)
                        {
                            glyph.clone_into(&mut text.0);
                            icon_component.icon = icon.clone();
                            if let Some(icon_color) = icon_color {
                                color.0 = icon_color;
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Toggles a switch from a semantic [`Activate`] event and emits
/// [`Md3Toggled`].
pub(super) fn on_switch_activated(
    activate: On<Activate>,
    mut switches: Query<(
        &mut Md3SwitchState,
        &Children,
        Option<&mut ControlledSync<bool>>,
        Option<&mut super::switch_drag::Md3SwitchDragState>,
    )>,
    mut visuals: SwitchVisuals,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let entity = activate.entity;
    let Ok((mut state, children, mut sync, mut drag_state)) = switches.get_mut(entity) else {
        return;
    };
    // WP-3/S2: a drag release fires a click after the commit; eat it.
    if let Some(drag_state) = drag_state.as_deref_mut()
        && drag_state.suppress_next_click
    {
        drag_state.suppress_next_click = false;
        return;
    }
    // Single source of truth: the state flag (the marker is derived output
    // and only propagates in PostUpdate).
    if state.disabled {
        return;
    }

    let previous = state.checked;
    let checked = state.toggle();
    if checked == previous {
        return;
    }

    let scheme = theme.as_deref().map(Md3Theme::color_scheme);
    visuals.apply_visuals(
        entity,
        checked,
        state.error,
        state.show_icons,
        state.disabled,
        theme
            .as_deref()
            .is_some_and(|theme| theme.direction.is_rtl()),
        scheme.as_ref(),
        children,
        &mut commands,
    );
    // The semantic activation is an own-side write: the repaint above already
    // mirrored it into `Checked`, so the new value becomes the consensus.
    finish_toggle_activation(
        sync.as_deref_mut(),
        checked,
        checked != previous,
        &mut commands,
        |commands| commands.trigger((*state).toggled_event(entity)),
    );
}

/// Applies the native [`ValueChange<bool>`] emitted by [`UiCheckbox`] to a
/// switch and emits [`Md3Toggled`] only for a real value change.
///
/// The payload, the own checked value, and the last agreed value are
/// reconciled three-way: a payload that still equals the consensus while the
/// own state moved in the same frame is stale and only repaints the own
/// value — no revert and no event. Entities without a consensus marker keep
/// the plain payload-authoritative behaviour.
pub(super) fn on_switch_value_changed(
    change: On<ValueChange<bool>>,
    mut switches: Query<(
        &mut Md3SwitchState,
        &Children,
        Has<UiCheckbox>,
        Option<&mut ControlledSync<bool>>,
        Option<&mut super::switch_drag::Md3SwitchDragState>,
    )>,
    mut visuals: SwitchVisuals,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let entity = change.source;
    let Ok((mut state, children, native_present, mut sync, mut drag_state)) =
        switches.get_mut(entity)
    else {
        return;
    };
    // WP-3/S2: eat the native click that follows a drag commit and
    // repaint the committed value instead of toggling back.
    if let Some(drag_state) = drag_state.as_deref_mut()
        && drag_state.suppress_next_click
    {
        drag_state.suppress_next_click = false;
        let scheme = theme.as_deref().map(Md3Theme::color_scheme);
        visuals.apply_visuals(
            entity,
            state.checked,
            state.error,
            state.show_icons,
            state.disabled,
            theme
                .as_deref()
                .is_some_and(|theme| theme.direction.is_rtl()),
            scheme.as_ref(),
            children,
            &mut commands,
        );
        return;
    }
    if state.disabled {
        return;
    }

    let previous = state.checked;
    let native = native_present.then_some(change.value);
    let outcome = sync
        .as_deref_mut()
        .map(|sync| reconcile(native.as_ref(), &previous, sync));
    if outcome.is_some_and(|outcome| outcome.is_own()) {
        // Stale payload: the native side still sits at the consensus while
        // the own state moved. Repaint the own value (including its
        // `Checked` mirror) and emit nothing.
        let scheme = theme.as_deref().map(Md3Theme::color_scheme);
        visuals.apply_visuals(
            entity,
            previous,
            state.error,
            state.show_icons,
            state.disabled,
            theme
                .as_deref()
                .is_some_and(|theme| theme.direction.is_rtl()),
            scheme.as_ref(),
            children,
            &mut commands,
        );
        return;
    }
    let checked = state.set_checked(change.value);
    if checked == previous {
        return;
    }

    let scheme = theme.as_deref().map(Md3Theme::color_scheme);
    visuals.apply_visuals(
        entity,
        checked,
        state.error,
        state.show_icons,
        state.disabled,
        theme
            .as_deref()
            .is_some_and(|theme| theme.direction.is_rtl()),
        scheme.as_ref(),
        children,
        &mut commands,
    );

    commands.trigger((*state).toggled_event(entity));
}

/// Repaints switches whose [`Md3SwitchState`] was mutated directly, and
/// on live interaction changes (md-inputs WP-3/T12).
///
/// Registered by [`Md3SelectionPlugin`][super::super::Md3SelectionPlugin]; observer writes land
/// here too, so the repaint stays idempotent and event-free (the activation
/// observers own [`Md3Toggled`]).
#[allow(
    clippy::redundant_pub_crate,
    reason = "registered by selection/runtime.rs through the pub(in crate::components::selection) re-export in the private toggles module (toggles/mod.rs); pub(crate) on the definition keeps the effective ceiling at that re-export, pub would expose the system in the public API"
)]
pub(crate) fn sync_switch_state_system(
    mut visuals: SwitchVisuals,
    changed: Query<(
        Entity,
        Ref<Md3SwitchState>,
        &Children,
        Option<Ref<Md3InteractionState>>,
    )>,
    mut syncs: Query<&mut ControlledSync<bool>>,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    // See `sync_checkbox_state_system`: disabled switches write fixed
    // colours, so a theme change must repaint them too (issue #29).
    let theme_dirty = theme.as_ref().is_some_and(DetectChanges::is_changed);
    let scheme = theme.as_deref().map(Md3Theme::color_scheme);
    let pending: Vec<(Entity, bool, bool, bool, bool, Vec<Entity>)> = changed
        .iter()
        .filter(|(_, state, _, interaction)| {
            theme_dirty
                || state.is_changed()
                || interaction.as_ref().is_some_and(DetectChanges::is_changed)
        })
        .map(|(entity, state, children, _)| {
            (
                entity,
                state.checked,
                state.error,
                state.show_icons,
                state.disabled,
                children.iter().copied().collect(),
            )
        })
        .collect();
    for (entity, checked, error, show_icons, disabled, children) in pending {
        // Own-side write: the repaint below mirrors the value into
        // `Checked`, so it becomes the agreed value.
        if let Ok(mut sync) = syncs.get_mut(entity) {
            sync.adopt(checked);
        }
        visuals.apply_visuals(
            entity,
            checked,
            error,
            show_icons,
            disabled,
            theme
                .as_deref()
                .is_some_and(|theme| theme.direction.is_rtl()),
            scheme.as_ref(),
            &children,
            &mut commands,
        );
    }
}

/// Spawns a switch.
#[must_use]
pub fn md_switch(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    checked: bool,
) -> Entity {
    Md3Switch::new(checked).spawn(commands, parent, theme)
}

#[cfg(test)]
mod tests {
    use super::{
        switch_default_thumb_token, switch_icon_color, switch_icon_color_at_progress,
        switch_thumb_icon_for_progress, switch_thumb_margin_for, switch_thumb_size,
    };
    use crate::core::interaction::Md3InteractionState;
    use crate::foundations::color::SemanticToken;
    use crate::foundations::theme::Md3Theme;
    use bevy::ui::Val;

    #[test]
    fn default_thumb_token_follows_hover_focus_press() {
        // `_SwitchDefaultsM3.thumbColor` (`switch_defaults_m3.g.dart`):
        // selected reacts to primaryContainer, unselected to
        // onSurfaceVariant; disabled wins over both.
        let reacted = Md3InteractionState {
            hovered: true,
            ..Md3InteractionState::new()
        };
        let focused = Md3InteractionState {
            focused: true,
            ..Md3InteractionState::new()
        };
        let pressed = Md3InteractionState {
            pressed: true,
            ..Md3InteractionState::new()
        };
        let resting = Md3InteractionState::new();
        for interaction in [reacted, focused, pressed] {
            assert_eq!(
                switch_default_thumb_token(true, interaction),
                SemanticToken::PrimaryContainer
            );
            assert_eq!(
                switch_default_thumb_token(false, interaction),
                SemanticToken::OnSurfaceVariant
            );
        }
        assert_eq!(
            switch_default_thumb_token(true, resting),
            SemanticToken::OnPrimary
        );
        assert_eq!(
            switch_default_thumb_token(false, resting),
            SemanticToken::Outline
        );
        let disabled = Md3InteractionState {
            disabled: true,
            hovered: true,
            ..Md3InteractionState::new()
        };
        assert_eq!(
            switch_default_thumb_token(true, disabled),
            SemanticToken::Surface
        );
        assert_eq!(
            switch_default_thumb_token(false, disabled),
            SemanticToken::OnSurface
        );
    }

    #[test]
    fn thumb_icon_flips_at_half_of_animated_progress() {
        // Flutter `_SwitchPainter.paint`: `currentValue < 0.5` picks
        // the inactive icon; the easeOutBack overshoot past 1.0 still
        // counts as active.
        assert_eq!(switch_thumb_icon_for_progress(0.0).0, "\u{E5CD}");
        assert_eq!(switch_thumb_icon_for_progress(0.49).0, "\u{E5CD}");
        assert_eq!(switch_thumb_icon_for_progress(0.5).0, "\u{E5CA}");
        assert_eq!(switch_thumb_icon_for_progress(1.09).0, "\u{E5CA}");
        assert_eq!(switch_thumb_icon_for_progress(-0.09).0, "\u{E5CD}");
        let scheme = Md3Theme::default().color_scheme();
        assert_eq!(
            switch_icon_color_at_progress(&scheme, 0.0, false),
            switch_icon_color(&scheme, false, false)
        );
        assert_eq!(
            switch_icon_color_at_progress(&scheme, 1.0, false),
            switch_icon_color(&scheme, true, false)
        );
        assert_eq!(
            switch_icon_color_at_progress(&scheme, 1.09, false),
            switch_icon_color(&scheme, true, false),
            "overshoot clamps to the active icon colour"
        );
    }

    #[test]
    fn thumb_size_follows_the_position_tween_sequence() {
        // Flutter's forward sequence on the raw controller
        // (`switch.dart:1553-1569`): inactive circle, the 34x22
        // transitional rectangle at the 11 % joint, active circle.
        assert_eq!(switch_thumb_size(0.0, true, 8.0, 12.0), (16.0, 16.0));
        assert_eq!(switch_thumb_size(0.11, true, 8.0, 12.0), (34.0, 22.0));
        assert_eq!(switch_thumb_size(0.83, true, 8.0, 12.0), (24.0, 24.0));
        assert_eq!(switch_thumb_size(1.0, true, 8.0, 12.0), (24.0, 24.0));
        // Reverse sequence (`switch.dart:1571-1587`): constant
        // inactive for the first 17 %, transitional at 89 %.
        assert_eq!(switch_thumb_size(0.0, false, 8.0, 12.0), (16.0, 16.0));
        assert_eq!(switch_thumb_size(0.17, false, 8.0, 12.0), (16.0, 16.0));
        assert_eq!(switch_thumb_size(0.89, false, 8.0, 12.0), (34.0, 22.0));
        assert_eq!(switch_thumb_size(1.0, false, 8.0, 12.0), (24.0, 24.0));
        // Icon thumbs use the 24 dp radius at both ends.
        assert_eq!(switch_thumb_size(0.0, true, 12.0, 12.0), (24.0, 24.0));
        assert_eq!(switch_thumb_size(1.0, true, 12.0, 12.0), (24.0, 24.0));
    }

    #[test]
    fn thumb_margin_centres_travel_on_the_track_radius() {
        // `_computeThumbPaintOffset` (`switch.dart:1696-1710`): the
        // centre sits one track radius (16 dp) from the track edge at
        // both ends of the 20 dp inner travel.
        let off = switch_thumb_margin_for(0.0, (16.0, 16.0), false);
        assert_eq!(off.left, Val::Px(12.0));
        let on = switch_thumb_margin_for(1.0, (24.0, 24.0), false);
        assert_eq!(on.left, Val::Px(28.0));
        // The easeOutBack overshoot carries past the on inset.
        let past = switch_thumb_margin_for(1.09, (24.0, 24.0), false);
        assert!(
            matches!(past.left, Val::Px(left) if (left - 20.0_f32.mul_add(0.09, 28.0)).abs() < 1e-4)
        );
        // RTL mirrors the visual position.
        let rtl_on = switch_thumb_margin_for(1.0, (24.0, 24.0), true);
        assert_eq!(rtl_on.left, Val::Px(8.0));
    }
}
