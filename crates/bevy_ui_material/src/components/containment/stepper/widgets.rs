//! Step header, marker, label, body, and connector spawning helpers.
//!
//! Split from the builder for the 1,000-line limit (WP-29-1, NAV-05).

use super::state::{
    Md3Step, Md3StepContent, Md3StepHeader, Md3StepState, Md3StepperClipBehavior,
    STEPPER_CONNECTOR_LENGTH_DP, STEPPER_LABEL_SLOT_HEIGHT_DP, STEPPER_MARKER_SIZE_DP,
};
use super::transition::{Md3StepOwner, on_md3_step_header_activated};
use crate::components::actions::buttons::md3_icon_glyph;
use crate::components::containment::{spawn_text, spawn_text_tinted};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::assets::{Md3ButtonIcon, Md3IconId};
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Disabled;
use crate::effects::Md3RippleState;
use crate::effects::state_layer::Md3StateLayerFade;
use crate::foundations::color::SemanticToken;
use crate::foundations::state_layer::{
    DISABLED_CONTENT_OPACITY, disabled_color, disabled_color_for,
};
use crate::foundations::theme::{Md3Theme, ThemeColorAlpha};
use crate::foundations::typography::TypeScaleToken;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::text::{FontSize, TextColor, TextFont};
use bevy::ui::widget::Text;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, FlexDirection, InteractionDisabled, JustifyContent,
    Node, Overflow, UiRect, Val,
};
use bevy::ui_widgets::Button;

/// Content payload of one spawned step body.
#[derive(Debug, Clone, Copy)]
pub(super) enum StepBodyContent<'a> {
    /// Plain text body (`Md3Step::content`).
    Text(&'a str),
    /// Host-built entity slot (`Md3Step::content_widget`).
    Entity(Entity),
}

/// Spawns one step header with its accessibility meta and optional tap
/// contract.
///
/// `tappable` mirrors Flutter's `onStepTapped` gate
/// (`stepper.dart:854-868, 885-891`): when false the header keeps its
/// semantic marker and a11y label but carries no button, focus, or tap
/// observer (WP-29-1, NAV-05).
pub(super) fn spawn_step_header(
    parent: &mut ChildSpawnerCommands<'_>,
    owner: Entity,
    index: usize,
    step: &Md3Step,
    active: bool,
    node: Node,
    tappable: bool,
) -> Entity {
    let mut header_meta = Md3A11yMeta::new(Md3A11yRole::Button).with_label(step.title.clone());
    if active {
        header_meta = header_meta.with_selected();
    }
    if step.state.is_disabled() {
        header_meta = header_meta.with_disabled();
    }
    let mut header = parent.spawn((
        Md3StepHeader(index),
        Md3StepOwner(owner),
        header_meta,
        step.style,
        node,
    ));
    if tappable {
        header.insert((
            Button,
            PickingInteraction::default(),
            Md3InteractionState::default(),
            Md3StateLayerFade::default(),
            Md3RippleState {
                base_alpha: 0.0,
                ..Md3RippleState::new(SemanticToken::Surface)
            }
            .with_corner_radii_array([0.0; 4]),
        ));
        header.observe(on_md3_step_header_activated);
    }
    if step.state.is_disabled() {
        header.insert((Md3Disabled, InteractionDisabled));
    } else if tappable {
        header.insert((TabIndex(0), Md3FocusRing::new()));
    }
    header.id()
}

/// Repaint recipe of a step marker circle, stamped at spawn so the
/// transition system can re-solve its concrete fill (and its dimmed
/// ink) for a new scheme on a theme change.
#[derive(Component, Debug, Clone, Copy)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "the module is private to the stepper module; pub(crate) documents crate-internal reachability while the parent re-exports the system"
)]
pub(crate) struct Md3StepMarkerPaint {
    /// Fill source: the solved disabled tint, or an opaque role.
    pub(super) tint_background: bool,
    /// Opaque fill role when `tint_background` is false.
    pub(super) background_token: SemanticToken,
    /// Marker ink role (the dimmed text solves against it).
    pub(super) content_token: SemanticToken,
    /// Whether the ink paints the solved disabled tint.
    pub(super) dimmed_text: bool,
}

/// Marks a step label line painted with the solved disabled tint, so
/// the transition system can re-solve it on a theme change.
#[derive(Component, Debug, Clone, Copy)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "the module is private to the stepper module; pub(crate) documents crate-internal reachability while the parent re-exports the system"
)]
pub(crate) struct Md3StepDimmedLabel;

/// Connector line role, stamped at spawn for the same repaint.
#[derive(Component, Debug, Clone, Copy)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "the module is private to the stepper module; pub(crate) documents crate-internal reachability while the parent re-exports the system"
)]
pub(crate) struct Md3StepConnector {
    /// Connector colour role for the current scheme.
    pub(super) token: SemanticToken,
}

/// Spawns the error-step marker: Flutter draws a filled triangle
/// (`_buildTriangle`, `stepper.dart:549-576, 592-596`) rather than a
/// circle.
///
/// The Material Symbols `warning` glyph is the same triangle with the
/// exclamation mark, so it reproduces the shape without a custom mesh.
///
/// An explicit `marker_text` override bypasses this path and falls
/// through to the circle in `spawn_step_marker`, mirroring a Flutter
/// `stepIconBuilder` that returns `Text('!')` for the error step
/// (`containment.dart:2032, 2146-2147`).
fn spawn_error_triangle_marker(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    scheme: &crate::foundations::color::Md3ColorScheme,
    icon_margin: UiRect,
    icon_width_dp: f32,
    icon_height_dp: f32,
    step: &Md3Step,
) {
    let icon = Md3IconId::Warning;
    let error_token = step.style.error_color.unwrap_or(SemanticToken::Error);
    let mut triangle = parent.spawn((
        step.style,
        Node {
            width: Val::Px(icon_width_dp),
            height: Val::Px(icon_height_dp),
            margin: icon_margin,
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..Node::default()
        },
        Pickable::IGNORE,
    ));
    triangle.with_children(|shape| {
        shape.spawn((
            Md3ButtonIcon { icon: icon.clone() },
            Text::new(md3_icon_glyph(&icon)),
            TextFont {
                font_size: FontSize::Px(theme.scaled_sp(icon_height_dp)),
                ..TextFont::default()
            },
            TextColor(scheme.color(error_token)),
            Pickable::IGNORE,
        ));
    });
}

/// Fill source of a step marker: the solved disabled tint, or the
/// opaque role the spawn paint resolved (explicit style colour,
/// error role, or the active primary).
const fn step_marker_background_kind(
    step: &Md3Step,
    active_enabled: bool,
) -> (bool, SemanticToken) {
    match (step.style.color, step.state.is_error(), active_enabled) {
        (Some(token), _, _) => (false, token),
        (None, true, _) => (false, SemanticToken::Error),
        (None, false, true) => (false, SemanticToken::Primary),
        (None, _, _) => (true, SemanticToken::OnSurface),
    }
}

/// Spawns the marker for one step.
///
/// Error steps without a `marker_text` override render a triangle; other steps
/// render a circle.
pub(super) fn spawn_step_marker(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    index: usize,
    step: &Md3Step,
    active: bool,
    icon_margin: UiRect,
    icon_width_dp: f32,
    icon_height_dp: f32,
) {
    let scheme = theme.color_scheme();
    let disabled_step = step.state.is_disabled();

    // Error steps without a `marker_text` override render the warning
    // triangle instead of the circle (see `spawn_error_triangle_marker`).
    if step.state.is_error() && step.marker_text.is_none() {
        spawn_error_triangle_marker(
            parent,
            theme,
            &scheme,
            icon_margin,
            icon_width_dp,
            icon_height_dp,
            step,
        );
        return;
    }

    // With a `marker_text` override an error step reaches this circle path:
    // the gallery paints it in the `error` role with `onError` ink
    // (`containment.dart:2012-2023`), and Flutter's default error marker is
    // likewise a `Text('!')` in `_kStepStyle` (`stepper.dart:501`).
    // `StepStyle.color` wins over every state-derived fill
    // (`stepper.dart:530`).
    let (background, content_token) = step.style.color.map_or_else(
        || {
            if step.state.is_error() {
                (scheme.color(SemanticToken::Error), SemanticToken::OnError)
            } else if active && !disabled_step {
                (
                    scheme.color(SemanticToken::Primary),
                    SemanticToken::OnPrimary,
                )
            } else {
                (
                    disabled_color(&scheme, DISABLED_CONTENT_OPACITY),
                    SemanticToken::OnSurface,
                )
            }
        },
        |token| {
            let content = if step.state.is_error() && step.style.index_color.is_none() {
                SemanticToken::OnError
            } else {
                SemanticToken::OnSurface
            };
            (scheme.color(token), content)
        },
    );
    let content_token = step.style.index_color.unwrap_or(content_token);
    let (tint_background, background_token) =
        step_marker_background_kind(step, active && !disabled_step);
    let content_style = step.style.index_style.unwrap_or(TypeScaleToken::BodyMedium);
    let label = step
        .marker_text
        .clone()
        .unwrap_or_else(|| match step.state {
            Md3StepState::Editing => md3_icon_glyph(&Md3IconId::Edit).to_owned(),
            Md3StepState::Complete => md3_icon_glyph(&Md3IconId::Check).to_owned(),
            Md3StepState::Error => "!".to_owned(),
            Md3StepState::Indexed | Md3StepState::Disabled => (index + 1).to_string(),
        });
    // An override is ordinary text: it must not be routed through the icon
    // font like the state-derived edit/check glyphs.
    let is_glyph = step.marker_text.is_none()
        && matches!(step.state, Md3StepState::Editing | Md3StepState::Complete);
    let radius_dp = step
        .style
        .resolved_shape_radius_dp(icon_width_dp, icon_height_dp);
    let mut marker = parent.spawn((
        step.style,
        Md3StepMarkerPaint {
            tint_background,
            background_token,
            content_token,
            dimmed_text: disabled_step,
        },
        BackgroundColor(background),
        Node {
            width: Val::Px(icon_width_dp),
            height: Val::Px(icon_height_dp),
            margin: icon_margin,
            border_radius: BorderRadius::all(Val::Px(radius_dp)),
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..Node::default()
        },
        Pickable::IGNORE,
    ));
    // Route glyph states (edit/check) through the icon font; without
    // the marker the glyph falls back to the text font and renders
    // as a bar. A `marker_text` override stays ordinary text.
    let glyph_icon = is_glyph.then(|| {
        if step.state == Md3StepState::Editing {
            Md3IconId::Edit
        } else {
            Md3IconId::Check
        }
    });
    marker.with_children(|circle| {
        spawn_step_marker_text(
            circle,
            theme,
            &scheme,
            label,
            content_token,
            content_style,
            disabled_step,
            glyph_icon,
        );
    });
}

/// Spawns the marker circle's ink text, dimmed to the solved tint
/// for disabled steps.
#[allow(
    clippy::too_many_arguments,
    reason = "spawn helper over the marker's own inputs"
)]
fn spawn_step_marker_text(
    circle: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    scheme: &crate::foundations::color::Md3ColorScheme,
    label: String,
    content_token: SemanticToken,
    content_style: TypeScaleToken,
    dimmed: bool,
    glyph_icon: Option<Md3IconId>,
) {
    let entity = if dimmed {
        spawn_text_tinted(
            circle,
            theme,
            label,
            disabled_color_for(
                scheme,
                scheme.color(content_token),
                DISABLED_CONTENT_OPACITY,
            ),
            content_style,
        )
    } else {
        spawn_text(circle, theme, label, content_token, content_style)
    };
    if let Some(icon) = glyph_icon {
        circle
            .commands()
            .entity(entity)
            .insert(Md3ButtonIcon { icon });
    }
}

/// Spawns the title/subtitle block of a vertical step header.
pub(super) fn spawn_step_label_block(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    step: &Md3Step,
    active: bool,
) {
    let dimmed = step.state.is_disabled();
    let title_token = step.style.title_color.unwrap_or_else(|| {
        if step.state.is_error() {
            SemanticToken::Error
        } else if active {
            SemanticToken::Primary
        } else {
            SemanticToken::OnSurface
        }
    });
    if let Some(entity) = step.title_widget {
        let host = parent.target_entity();
        parent.commands().entity(entity).insert(ChildOf(host));
    } else {
        spawn_step_label_text(
            parent,
            theme,
            step.title.clone(),
            title_token,
            TypeScaleToken::BodyLarge,
            dimmed,
        );
    }
    if let Some(entity) = step.subtitle_widget {
        let host = parent.target_entity();
        parent.commands().entity(entity).insert(ChildOf(host));
    } else if let Some(subtitle) = &step.subtitle {
        spawn_step_label_text(
            parent,
            theme,
            subtitle.clone(),
            step.style
                .subtitle_color
                .unwrap_or(SemanticToken::OnSurfaceVariant),
            TypeScaleToken::BodySmall,
            dimmed,
        );
    }
}

/// Spawns one step-label line, dimmed to 38 % for disabled steps.
fn spawn_step_label_text(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    text: String,
    token: SemanticToken,
    type_token: TypeScaleToken,
    dimmed: bool,
) -> Entity {
    if dimmed {
        let scheme = theme.color_scheme();
        let entity = spawn_text_tinted(
            parent,
            theme,
            text,
            disabled_color(&scheme, DISABLED_CONTENT_OPACITY),
            type_token,
        );
        parent.commands().entity(entity).insert(Md3StepDimmedLabel);
        entity
    } else {
        spawn_text(parent, theme, text, token, type_token)
    }
}

/// Spawns the compact label used by the horizontal layout.
pub(super) fn spawn_step_label(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    step: &Md3Step,
    active: bool,
    title_margin: UiRect,
) {
    if let Some(custom) = step.title_widget {
        let host = parent.target_entity();
        parent.commands().entity(custom).insert(ChildOf(host));
        parent
            .commands()
            .queue(move |world: &mut bevy::ecs::world::World| {
                if let Some(mut node) = world.get_mut::<Node>(custom) {
                    node.margin = title_margin;
                }
            });
        return;
    }
    let token = step.style.title_color.unwrap_or_else(|| {
        if step.state.is_error() {
            SemanticToken::Error
        } else if active {
            SemanticToken::Primary
        } else {
            SemanticToken::OnSurface
        }
    });
    // Disabled steps dim to 38 % ink like the vertical label path
    // (`spawn_step_label_text`); the tinted spawn carries no theme-text
    // mirror, so the alpha survives theme syncs (audit X13-3).
    let entity = spawn_step_label_text(
        parent,
        theme,
        step.title.clone(),
        token,
        TypeScaleToken::BodyMedium,
        step.state.is_disabled(),
    );
    parent.commands().entity(entity).insert(Node {
        margin: title_margin,
        ..Node::default()
    });
}

/// Spawns the empty `24 dp` slot above a labelled horizontal icon
/// (`SizedBox(height: 24.0)`, `stepper.dart:899`).
pub(super) fn spawn_label_slot_spacer(parent: &mut ChildSpawnerCommands<'_>) {
    parent.spawn((
        Node {
            width: Val::Px(STEPPER_MARKER_SIZE_DP),
            height: Val::Px(STEPPER_LABEL_SLOT_HEIGHT_DP),
            flex_shrink: 0.0,
            ..Node::default()
        },
        Pickable::IGNORE,
    ));
}

/// Spawns the `24 dp` label box below a horizontal icon
/// (`SizedBox(height: 24.0, child: _buildLabelText(i))`,
/// `stepper.dart:901-902`); the label text uses `_labelStyle`
/// (`bodyLarge`, `stepper.dart:712-726`).
pub(super) fn spawn_horizontal_step_label(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    step: &Md3Step,
    active: bool,
) {
    let token = step.style.label_color.unwrap_or_else(|| {
        if step.state.is_error() {
            SemanticToken::Error
        } else if active {
            SemanticToken::Primary
        } else {
            SemanticToken::OnSurface
        }
    });
    let label = step.label.clone().unwrap_or_default();
    let mut slot = parent.spawn(Node {
        width: Val::Px(STEPPER_MARKER_SIZE_DP),
        height: Val::Px(STEPPER_LABEL_SLOT_HEIGHT_DP),
        flex_shrink: 0.0,
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..Node::default()
    });
    slot.with_children(|content| {
        spawn_text(content, theme, label, token, TypeScaleToken::BodyLarge);
    });
}

/// Spawns the content area of one step, mounted for every step like
/// Flutter's cross-fade second child / `Visibility` panel
/// (`stepper.dart:823-839, 933-942`).
///
/// A `collapsed` body (every inactive step) keeps its content mounted at
/// zero height with zero padding and fully transparent ink, clipped by
/// the body's `Overflow::clip()` — the same clip Flutter puts around the
/// content (`ClipRect`, `stepper.dart:829, 939`) and the banner/drawer
/// height reveals use for their animated explicit heights.
///
/// The transition restores the padding and lerps the height when the
/// step activates.
///
/// WP-29-1 (NAV-05): the body payload is either plain text (spawned with
/// the faded `ThemeColorAlpha` ink) or a pre-spawned host entity reparented
/// under the body slot with its own `Node` untouched.
pub(super) fn spawn_step_body(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    owner: Entity,
    index: usize,
    content: StepBodyContent<'_>,
    padding: UiRect,
    collapsed: bool,
    clip_behavior: Md3StepperClipBehavior,
) -> Entity {
    let alpha = if collapsed { 0.0 } else { 1.0 };
    let mut body = parent.spawn((
        Md3StepContent(index),
        Md3StepOwner(owner),
        ThemeColorAlpha::new(alpha),
        Node {
            width: Val::Percent(100.0),
            height: if collapsed { Val::Px(0.0) } else { Val::Auto },
            flex_direction: FlexDirection::Column,
            // Both axes start-align their body content: the vertical
            // body's 60 dp start padding (`STEPPER_CONTENT_START_DP`)
            // already insets the content under the title, so centring it
            // in the full width would contradict that inset (audit
            // X13-1 adjudicated this over the former Flutter
            // `AnimatedCrossFade` centring reading; the horizontal body
            // was always start-aligned, `stepper.dart:944-968`).
            align_items: AlignItems::FlexStart,
            // A collapsed body always clips (its zero height must hide
            // the mounted content); an expanded body follows the
            // stepper's `clipBehavior` (`stepper.dart:382-389`).
            overflow: if collapsed {
                Overflow::clip()
            } else {
                clip_behavior.overflow()
            },
            padding: if collapsed { UiRect::ZERO } else { padding },
            ..Node::default()
        },
    ));
    let body_id = body.id();
    body.with_children(|column| match content {
        StepBodyContent::Text(content) => {
            let text = spawn_text(
                column,
                theme,
                content.to_owned(),
                SemanticToken::OnSurface,
                TypeScaleToken::BodyMedium,
            );
            // The cross-fade drives the body text alpha alongside the container.
            column
                .commands()
                .entity(text)
                .insert(ThemeColorAlpha::new(alpha));
        }
        StepBodyContent::Entity(entity) => {
            let host = column.target_entity();
            column.commands().entity(entity).insert(ChildOf(host));
        }
    });
    body_id
}

/// Spawns a vertical connector segment between two markers.
///
/// Flutter always reserves a `16 dp`-high line, even when it is invisible: the
/// width becomes zero but the height keeps the marker column at `56 dp`
/// (`stepper.dart:480-484, 771-778`).
pub(super) fn spawn_vertical_connector(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    thickness_dp: f32,
    token: SemanticToken,
    visible: bool,
) {
    let width = if visible { thickness_dp.max(0.0) } else { 0.0 };
    parent.spawn((
        Md3StepConnector { token },
        BackgroundColor(theme.color_scheme().color(token)),
        Node {
            width: Val::Px(width),
            height: Val::Px(STEPPER_CONNECTOR_LENGTH_DP),
            flex_shrink: 0.0,
            ..Node::default()
        },
        Pickable::IGNORE,
    ));
}

/// Spawns a horizontal connector segment between two horizontal headers.
pub(super) fn spawn_horizontal_connector(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    thickness_dp: f32,
    token: SemanticToken,
    margin: UiRect,
) {
    // Flutter expands the line between the two step rows and pads it by
    // `stepIconMargin` (default 8 dp horizontally, `stepper.dart:913-929`).
    parent.spawn((
        Md3StepConnector { token },
        BackgroundColor(theme.color_scheme().color(token)),
        Node {
            height: Val::Px(thickness_dp.max(1.0)),
            flex_grow: 1.0,
            flex_shrink: 1.0,
            margin,
            ..Node::default()
        },
        Pickable::IGNORE,
    ));
}
