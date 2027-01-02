//! Step header, marker, label, body, and connector spawning helpers.
//!
//! Split from the builder for the 1,000-line limit (WP-29-1, NAV-05).

use super::state::{
    Md3Step, Md3StepContent, Md3StepHeader, Md3StepState, Md3StepStyle, Md3StepperClipBehavior,
    Md3StepperSteps, STEPPER_CONNECTOR_LENGTH_DP, STEPPER_LABEL_SLOT_HEIGHT_DP,
    STEPPER_MARKER_SIZE_DP,
};
use super::transition::{Md3StepOwner, on_md3_step_header_activated};
use crate::components::actions::buttons::md3_icon_glyph;
use crate::components::containment::{spawn_text, spawn_text_tinted};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::assets::{Md3ButtonIcon, Md3IconId};
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Disabled;
use crate::effects::state_layer::{INK_WELL_FOCUS_ALPHA, INK_WELL_HOVER_ALPHA, Md3StateLayerFade};
use crate::effects::{Md3RippleState, Md3StackedHighlights};
use crate::foundations::color::SemanticToken;
use crate::foundations::state_layer::{
    DISABLED_CONTENT_OPACITY, disabled_color, disabled_color_for,
};
use crate::foundations::theme::{Md3Theme, ThemeColorAlpha};
use crate::foundations::typography::TypeScaleToken;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::text::{FontSize, TextColor, TextFont};
use bevy::ui::widget::Text;
use bevy::ui::{
    AlignItems, AlignSelf, BackgroundColor, BorderRadius, FlexDirection, InteractionDisabled,
    JustifyContent, Node, Overflow, PositionType, UiRect, Val,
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
        // Flutter's step header is a plain `InkWell` (`stepper.dart`
        // header build passes no splash/highlight colours): theme
        // hover/focus/highlight ink on the shared plain runtime,
        // not the M3 button state-layer fade.
        header.insert((
            Button,
            PickingInteraction::default(),
            Md3InteractionState::default(),
            Md3StateLayerFade::default()
                .with_hover_alpha(INK_WELL_HOVER_ALPHA)
                .with_focus_alpha(INK_WELL_FOCUS_ALPHA)
                .with_plain_ink_well(true),
            Md3StackedHighlights::plain(),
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

/// What a step's marker was spawned from, so a changed
/// [`Md3StepState`] can spawn it again.
#[allow(
    clippy::redundant_pub_crate,
    reason = "read by the step status system, which the plugin registers"
)]
#[derive(Component, Debug, Clone)]
pub(crate) struct Md3StepMarker {
    pub(super) owner: Entity,
    pub(super) index: usize,
    pub(super) step: Md3Step,
    pub(super) margin: UiRect,
    pub(super) size_dp: (f32, f32),
}

/// A title, subtitle or label line, whose ink follows the step state.
#[allow(
    clippy::redundant_pub_crate,
    reason = "read by the step status system, which the plugin registers"
)]
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct Md3StepText {
    pub(super) owner: Entity,
    pub(super) index: usize,
    pub(super) role: Md3StepTextRole,
}

/// Which line of a step header a text is.
#[allow(
    clippy::redundant_pub_crate,
    reason = "read by the step status system, which the plugin registers"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Md3StepTextRole {
    Title,
    Subtitle,
    Label,
}

impl Md3StepTextRole {
    /// The ink role in `state`: Flutter's title ink depends only on the
    /// step state, never on being active (`stepper.dart:685-699`).
    pub(super) fn token(self, style: Md3StepStyle, state: Md3StepState) -> SemanticToken {
        let error_or = |token| {
            if state.is_error() {
                SemanticToken::Error
            } else {
                token
            }
        };
        match self {
            Self::Title => style
                .title_color
                .unwrap_or_else(|| error_or(SemanticToken::OnSurface)),
            Self::Label => style
                .label_color
                .unwrap_or_else(|| error_or(SemanticToken::OnSurface)),
            Self::Subtitle => style
                .subtitle_color
                .unwrap_or(SemanticToken::OnSurfaceVariant),
        }
    }
}

/// Repaint recipe of a step marker circle, stamped at spawn so the
/// transition system can re-solve its concrete fill (and its dimmed
/// ink) for a new scheme on a theme change and for the active/inactive
/// flip on a step change (Flutter's `AnimatedContainer` circle,
/// `stepper.dart:521-548`).
#[derive(Component, Debug, Clone, Copy)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "the module is private to the stepper module; pub(crate) documents crate-internal reachability while the parent re-exports the system"
)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "marker paint recipe: tint/dimmed/error/disabled are independent Flutter step states"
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
    /// Owning stepper root.
    pub(super) owner: Entity,
    /// Step index of this marker.
    pub(super) index: usize,
    /// `StepStyle.color` override fill, when set.
    pub(super) style_color: Option<SemanticToken>,
    /// Whether this marker paints the error state (circle path).
    pub(super) is_error: bool,
    /// Whether the step is disabled (dimmed ink, never active fill).
    pub(super) disabled_step: bool,
    /// Running colour change of the circle: where it started and how
    /// far it is (`AnimatedContainer`).
    pub(super) fade: Option<(Color, f32)>,
    /// `StepStyle.index_color` override ink, when set.
    pub(super) index_color: Option<SemanticToken>,
}

/// Resolves the settled marker paint `(tint_background, background,
/// content)` for one step state, shared by spawn and by the
/// transition's active/inactive repaint (`stepper.dart:501-548`).
pub(super) const fn marker_paint_for(
    style_color: Option<SemanticToken>,
    is_error: bool,
    disabled_step: bool,
    active: bool,
    index_color: Option<SemanticToken>,
) -> (bool, SemanticToken, SemanticToken) {
    match style_color {
        Some(token) => (
            false,
            token,
            match index_color {
                Some(token) => token,
                None => {
                    if is_error {
                        SemanticToken::OnError
                    } else {
                        SemanticToken::OnSurface
                    }
                }
            },
        ),
        None => {
            if is_error {
                (
                    false,
                    SemanticToken::Error,
                    match index_color {
                        Some(token) => token,
                        None => SemanticToken::OnError,
                    },
                )
            } else if active && !disabled_step {
                (
                    false,
                    SemanticToken::Primary,
                    match index_color {
                        Some(token) => token,
                        None => SemanticToken::OnPrimary,
                    },
                )
            } else {
                // Inactive indexed markers keep the white `_kStepStyle`
                // ink on the 38 % tint fill (`stepper.dart:118, 501`).
                (
                    true,
                    SemanticToken::OnSurface,
                    match index_color {
                        Some(token) => token,
                        None => SemanticToken::OnPrimary,
                    },
                )
            }
        }
    }
}

/// Marks a step label line painted with the solved disabled tint, so
/// the transition system can re-solve it on a theme change.
#[derive(Component, Debug, Clone, Copy)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "the module is private to the stepper module; pub(crate) documents crate-internal reachability while the parent re-exports the system"
)]
pub(crate) struct Md3StepDimmedLabel;

/// Which segment of a step a connector line belongs to; the active
/// state of each segment derives from it and the step index
/// (`stepper.dart:472-484, 771-778, 796-806`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Md3StepConnectorKind {
    /// The `16 dp` segment above a vertical marker.
    Above,
    /// The `16 dp` segment below a vertical marker.
    Below,
    /// The line through a vertical step body.
    Body,
    /// The segment between two horizontal headers.
    Horizontal,
}

/// Inactive connector colour without a `connectorColor` override:
/// Flutter's `Colors.grey.shade400` in both brightnesses
/// (`stepper.dart:478`), unlike the active `primary` role.
pub(super) const STEPPER_INACTIVE_CONNECTOR_COLOR: Color = Color::srgba_u8(189, 189, 189, 255);

/// Connector line repaint recipe, stamped at spawn for the same
/// repaint as the markers: the resolved active/inactive roles plus
/// the currently painted role (`None` paints the grey-400 fallback).
#[derive(Component, Debug, Clone, Copy)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "the module is private to the stepper module; pub(crate) documents crate-internal reachability while the parent re-exports the system"
)]
pub(crate) struct Md3StepConnector {
    /// Owning stepper root.
    pub(super) owner: Entity,
    /// Step index this segment belongs to.
    pub(super) index: usize,
    /// Segment position relative to its step.
    pub(super) kind: Md3StepConnectorKind,
    /// Fill role while the segment is active.
    pub(super) active_token: SemanticToken,
    /// Fill role while inactive; `None` paints
    /// [`STEPPER_INACTIVE_CONNECTOR_COLOR`].
    pub(super) inactive_token: Option<SemanticToken>,
    /// Currently painted role; `None` paints the grey-400 fallback.
    pub(super) token: Option<SemanticToken>,
}

impl Md3StepConnector {
    /// Whether this segment is painted active: the one above a marker
    /// follows the previous step, every other one its own step.
    pub(super) fn is_active(self, steps: &Md3StepperSteps) -> bool {
        match self.kind {
            Md3StepConnectorKind::Above => self.index > 0 && steps.is_active(self.index - 1),
            Md3StepConnectorKind::Below
            | Md3StepConnectorKind::Body
            | Md3StepConnectorKind::Horizontal => steps.is_active(self.index),
        }
    }

    /// The role this segment paints: `Some(active_token)` when active,
    /// else the inactive role.
    pub(super) fn resolved_token(self, steps: &Md3StepperSteps) -> Option<SemanticToken> {
        if self.is_active(steps) {
            Some(self.active_token)
        } else {
            self.inactive_token
        }
    }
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
) -> Entity {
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
    triangle.id()
}

/// Spawns the marker for one step.
///
/// Error steps without a `marker_text` override render a triangle; other steps
/// render a circle.
pub(super) fn spawn_step_marker(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    owner: Entity,
    index: usize,
    step: &Md3Step,
    active: bool,
    icon_margin: UiRect,
    icon_width_dp: f32,
    icon_height_dp: f32,
) -> Entity {
    let scheme = theme.color_scheme();
    let recipe = Md3StepMarker {
        owner,
        index,
        step: step.clone(),
        margin: icon_margin,
        size_dp: (icon_width_dp, icon_height_dp),
    };
    let disabled_step = step.state.is_disabled();

    // Error steps without a `marker_text` override render the warning
    // triangle instead of the circle (see `spawn_error_triangle_marker`).
    if step.state.is_error() && step.marker_text.is_none() {
        let triangle = spawn_error_triangle_marker(
            parent,
            theme,
            &scheme,
            icon_margin,
            icon_width_dp,
            icon_height_dp,
            step,
        );
        parent.commands().entity(triangle).insert(recipe);
        return triangle;
    }

    // With a `marker_text` override an error step reaches this circle path:
    // the gallery paints it in the `error` role with `onError` ink
    // (`containment.dart:2012-2023`), and Flutter's default error marker is
    // likewise a `Text('!')` in `_kStepStyle` (`stepper.dart:501`).
    // `StepStyle.color` wins over every state-derived fill
    // (`stepper.dart:530`); see [`marker_paint_for`].
    let (tint_background, background_token, content_token) = marker_paint_for(
        step.style.color,
        step.state.is_error(),
        disabled_step,
        active,
        step.style.index_color,
    );
    let background = if tint_background {
        disabled_color(&scheme, DISABLED_CONTENT_OPACITY)
    } else {
        scheme.color(background_token)
    };
    // Flutter's default marker ink is `_kStepStyle` at 12 dp
    // (`stepper.dart:118`), i.e. the `bodySmall` metrics here.
    let content_style = step.style.index_style.unwrap_or(TypeScaleToken::BodySmall);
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
            owner,
            index,
            style_color: step.style.color,
            is_error: step.state.is_error(),
            disabled_step,
            fade: None,
            index_color: step.style.index_color,
        },
        recipe,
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
    marker.id()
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
    owner: Entity,
    index: usize,
    step: &Md3Step,
) {
    let dimmed = step.state.is_disabled();
    let text = |role| Md3StepText { owner, index, role };
    if let Some(entity) = step.title_widget {
        let host = parent.target_entity();
        parent.commands().entity(entity).insert(ChildOf(host));
    } else {
        let role = Md3StepTextRole::Title;
        let entity = spawn_step_label_text(
            parent,
            theme,
            step.title.clone(),
            role.token(step.style, step.state),
            TypeScaleToken::BodyLarge,
            dimmed,
        );
        parent.commands().entity(entity).insert(text(role));
    }
    if let Some(entity) = step.subtitle_widget {
        let host = parent.target_entity();
        parent.commands().entity(entity).insert(ChildOf(host));
    } else if let Some(subtitle) = &step.subtitle {
        let role = Md3StepTextRole::Subtitle;
        let entity = spawn_step_label_text(
            parent,
            theme,
            subtitle.clone(),
            role.token(step.style, step.state),
            TypeScaleToken::BodySmall,
            dimmed,
        );
        parent.commands().entity(entity).insert(text(role));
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
    owner: Entity,
    index: usize,
    step: &Md3Step,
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
    let role = Md3StepTextRole::Title;
    let token = role.token(step.style, step.state);
    // Disabled steps dim to 38 % ink like the vertical label path
    // (`spawn_step_label_text`); the tinted spawn carries no theme-text
    // mirror, so the alpha survives theme syncs (audit X13-3).
    // The horizontal header title uses `_titleStyle` (`bodyLarge`),
    // like the vertical header (`stepper.dart:685-699, 894-905`).
    let entity = spawn_step_label_text(
        parent,
        theme,
        step.title.clone(),
        token,
        TypeScaleToken::BodyLarge,
        step.state.is_disabled(),
    );
    parent.commands().entity(entity).insert((
        Md3StepText { owner, index, role },
        Node {
            margin: title_margin,
            ..Node::default()
        },
    ));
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
    owner: Entity,
    index: usize,
    step: &Md3Step,
) {
    let role = Md3StepTextRole::Label;
    let token = role.token(step.style, step.state);
    let label = step.label.clone().unwrap_or_default();
    let mut slot = parent.spawn((
        Node {
            width: Val::Px(STEPPER_MARKER_SIZE_DP),
            height: Val::Px(STEPPER_LABEL_SLOT_HEIGHT_DP),
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..Node::default()
        },
        // Layout slot inside the tappable header: must not block
        // the header's picking (see `spawn_step_header` callers).
        Pickable::IGNORE,
    ));
    slot.with_children(|content| {
        let entity = spawn_text(content, theme, label, token, TypeScaleToken::BodyLarge);
        content
            .commands()
            .entity(entity)
            .insert(Md3StepText { owner, index, role });
    });
}

/// Spawns the connector line through one vertical step body: an
/// absolutely positioned line at the marker column's centre spanning
/// the body's (possibly animated) height (`stepper.dart:796-806`).
fn spawn_step_body_line(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    owner: Entity,
    index: usize,
    line: StepBodyLine,
) {
    let scheme = theme.color_scheme();
    let token = if line.active_now {
        Some(line.active_token)
    } else {
        line.inactive_token
    };
    let color = token.map_or(STEPPER_INACTIVE_CONNECTOR_COLOR, |token| {
        scheme.color(token)
    });
    parent.spawn((
        Md3StepConnector {
            owner,
            index,
            kind: Md3StepConnectorKind::Body,
            active_token: line.active_token,
            inactive_token: line.inactive_token,
            token,
        },
        BackgroundColor(color),
        Node {
            position_type: PositionType::Absolute,
            left: if line.from_right {
                Val::ZERO
            } else {
                Val::Px(line.x_dp)
            },
            right: if line.from_right {
                Val::Px(line.x_dp)
            } else {
                Val::ZERO
            },
            top: Val::ZERO,
            width: Val::Px(line.thickness_dp.max(0.0)),
            height: Val::Percent(100.0),
            flex_shrink: 0.0,
            ..Node::default()
        },
        Pickable::IGNORE,
    ));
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
/// Paint recipe of the vertical connector line drawn through a step
/// body (`stepper.dart:796-806`): an absolutely positioned `1 dp` line
/// at the marker column's centre, spanning the body's height.
#[derive(Debug, Clone, Copy)]
pub(super) struct StepBodyLine {
    /// Centre inset of the marker column from the body's start edge.
    pub(super) x_dp: f32,
    /// Whether `x_dp` measures from the right edge (RTL themes).
    pub(super) from_right: bool,
    /// Line thickness in density-independent pixels.
    pub(super) thickness_dp: f32,
    /// Fill role while this step is active.
    pub(super) active_token: SemanticToken,
    /// Fill role while inactive; `None` paints the grey-400 fallback.
    pub(super) inactive_token: Option<SemanticToken>,
    /// Whether this step is active at spawn.
    pub(super) active_now: bool,
}

#[allow(
    clippy::too_many_arguments,
    reason = "body spawn mirrors the builder's resolved body geometry"
)]
pub(super) fn spawn_step_body(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    owner: Entity,
    index: usize,
    content: StepBodyContent<'_>,
    padding: UiRect,
    collapsed: bool,
    clip_behavior: Md3StepperClipBehavior,
    line: Option<StepBodyLine>,
    center_cross_axis: bool,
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
            // Horizontal bodies start-align their content in the
            // `ListView` padding (`stepper.dart:956-970`). Vertical
            // bodies stretch their children so the content text can
            // centre in the padded content box while the controls
            // row fills the box width and start-aligns its buttons
            // (`stepper.dart:823-839`, pixel-verified against the
            // recorded reference).
            align_items: if center_cross_axis {
                AlignItems::Stretch
            } else {
                AlignItems::FlexStart
            },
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
    body.with_children(|column| {
        // The body connector line paints behind the content, spanning
        // the (possibly animated) body height at the marker centre.
        if let Some(line) = line {
            spawn_step_body_line(column, theme, owner, index, line);
        }
        match content {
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
                if center_cross_axis {
                    column
                        .commands()
                        .queue(move |world: &mut bevy::ecs::world::World| {
                            if let Some(mut node) = world.get_mut::<Node>(text) {
                                node.align_self = AlignSelf::Center;
                            }
                        });
                }
            }
            StepBodyContent::Entity(entity) => {
                let host = column.target_entity();
                column.commands().entity(entity).insert(ChildOf(host));
                if center_cross_axis {
                    column
                        .commands()
                        .queue(move |world: &mut bevy::ecs::world::World| {
                            if let Some(mut node) = world.get_mut::<Node>(entity) {
                                node.align_self = AlignSelf::Center;
                            }
                        });
                }
            }
        }
    });
    body_id
}

/// Spawns a vertical connector segment between two markers.
///
/// Flutter always reserves a `16 dp`-high line, even when it is invisible: the
/// width becomes zero but the height keeps the marker column at `56 dp`
/// (`stepper.dart:480-484, 771-778`).
#[allow(
    clippy::too_many_arguments,
    reason = "connector spawn mirrors the builder's resolved segment recipe"
)]
pub(super) fn spawn_vertical_connector(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    owner: Entity,
    index: usize,
    kind: Md3StepConnectorKind,
    thickness_dp: f32,
    active_token: SemanticToken,
    inactive_token: Option<SemanticToken>,
    active_now: bool,
    visible: bool,
) {
    let scheme = theme.color_scheme();
    let token = if active_now {
        Some(active_token)
    } else {
        inactive_token
    };
    let color = token.map_or(STEPPER_INACTIVE_CONNECTOR_COLOR, |token| {
        scheme.color(token)
    });
    let width = if visible { thickness_dp.max(0.0) } else { 0.0 };
    parent.spawn((
        Md3StepConnector {
            owner,
            index,
            kind,
            active_token,
            inactive_token,
            token,
        },
        BackgroundColor(color),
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
#[allow(
    clippy::too_many_arguments,
    reason = "connector spawn mirrors the builder's resolved segment recipe"
)]
pub(super) fn spawn_horizontal_connector(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    owner: Entity,
    index: usize,
    thickness_dp: f32,
    active_token: SemanticToken,
    inactive_token: Option<SemanticToken>,
    active_now: bool,
    margin: UiRect,
) {
    // Flutter expands the line between the two step rows and pads it by
    // `stepIconMargin` (default 8 dp horizontally, `stepper.dart:913-929`).
    let scheme = theme.color_scheme();
    let token = if active_now {
        Some(active_token)
    } else {
        inactive_token
    };
    let color = token.map_or(STEPPER_INACTIVE_CONNECTOR_COLOR, |token| {
        scheme.color(token)
    });
    parent.spawn((
        Md3StepConnector {
            owner,
            index,
            kind: Md3StepConnectorKind::Horizontal,
            active_token,
            inactive_token,
            token,
        },
        BackgroundColor(color),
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
