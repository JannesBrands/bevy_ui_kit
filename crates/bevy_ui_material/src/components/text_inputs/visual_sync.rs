//! Visual synchronisation of the text field and search shells.

use bevy::color::{Alpha, Color};
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::{Has, Or, With};
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy::input_focus::InputFocus;
use bevy::picking::hover::PickingInteraction;
use bevy::text::{LineBreak, TextColor, TextLayout};
use bevy::time::Time;
use bevy::ui::widget::Text;
use bevy::ui::{
    BackgroundColor, BorderColor, BorderRadius, InteractionDisabled, Node, UiRect, Val,
};
use bevy_ui_foundation::date::Locale;
use bevy_ui_foundation::text::grapheme_byte_lengths;

use crate::core::a11y::{Md3A11yMeta, Md3FocusRing};
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Disabled;
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::theme::{
    Md3SchemeCache, Md3Theme, ThemeBackgroundColor, ThemeBorderColor, ThemeColorAlpha,
    ThemeTextColor, resolve_scheme,
};

use super::markers::{
    Md3NativeTextInput, Md3SearchClearButton, Md3SearchPlaceholderText, Md3SearchQueryText,
    Md3TextFieldClearButton, Md3TextFieldContainer, Md3TextFieldCounterText, Md3TextFieldLabelText,
    Md3TextFieldPlaceholderText, Md3TextFieldPrefixText, Md3TextFieldShellStyle,
    Md3TextFieldSuffixText, Md3TextFieldSupportingText, Md3TextFieldValueText,
};
use super::motion::{Md3TextFieldMotion, hint_alpha, label_is_floating};
use super::search_state::Md3SearchState;
use super::text_state::Md3TextFieldState;

/// Derives the disabled markers and tab stop of one text field from its
/// runtime `enabled` flag.
///
/// Single runtime source of truth: [`Md3TextFieldState::enabled`] (the
/// builder flag is baked into it at spawn). The [`Md3Disabled`] marker,
/// Bevy's `InteractionDisabled`, the interaction state's `disabled`
/// flag, and the tab stop are derived output. The tab index a
/// re-enabled field regains is the default `0` (a custom spawn index is
/// not retained across a disable cycle). Every write is guarded on the
/// current marker/tab presence, so repeated runs are idempotent.
fn sync_text_field_enabled_markers(
    commands: &mut Commands,
    entity: Entity,
    enabled: bool,
    has_disabled_marker: bool,
    has_tab_stop: bool,
    interaction: Option<&mut Md3InteractionState>,
) {
    let disabled = !enabled;
    if disabled {
        if !has_disabled_marker {
            commands
                .entity(entity)
                .insert((Md3Disabled, InteractionDisabled));
        }
        if has_tab_stop {
            commands
                .entity(entity)
                .remove::<(bevy::input_focus::tab_navigation::TabIndex, Md3FocusRing)>();
        }
    } else {
        if has_disabled_marker {
            commands
                .entity(entity)
                .remove::<(Md3Disabled, InteractionDisabled)>();
        }
        if !has_tab_stop {
            commands.entity(entity).insert((
                bevy::input_focus::tab_navigation::TabIndex(0),
                Md3FocusRing::new(),
            ));
        }
    }
    if let Some(interaction) = interaction
        && interaction.disabled != disabled
    {
        interaction.disabled = disabled;
    }
}

/// Refreshes every text field's derived disabled markers from its
/// runtime `enabled` flag.
///
/// Registered ahead of the keyboard/clear/native input paths in the
/// plugin chain, so a runtime `enabled` flip blocks (or re-allows)
/// input in the same frame it lands; the full visual sync below
/// re-derives the same markers idempotently for standalone use.
pub(super) fn sync_text_field_enabled_system(
    mut fields: Query<
        (
            Entity,
            &Md3TextFieldState,
            Option<&Md3Disabled>,
            Option<&mut Md3InteractionState>,
        ),
        With<Md3TextFieldState>,
    >,
    tabs: Query<(), With<bevy::input_focus::tab_navigation::TabIndex>>,
    mut commands: Commands,
) {
    for (entity, state, disabled_marker, mut interaction) in &mut fields {
        sync_text_field_enabled_markers(
            &mut commands,
            entity,
            state.enabled,
            disabled_marker.is_some(),
            tabs.contains(entity),
            interaction.as_deref_mut(),
        );
    }
}

/// Per-field decorated-shell plan (B25-01): computed on the field
/// wrapper row, applied to its [`Md3TextFieldContainer`] child in a
/// second pass over the same query (border/padding/radius/fill live
/// on the container; the wrapper keeps width/height constraints).
#[derive(Clone, Copy)]
struct TextFieldShellPlan {
    border: UiRect,
    border_radius: BorderRadius,
    padding: UiRect,
    min_height: Val,
    max_height: Val,
    fill: Color,
    border_color: BorderColor,
    border_token: Option<SemanticToken>,
    background_token: Option<SemanticToken>,
}

/// Synchronises text input state, focus, colours, and accessibility metadata.
///
/// [`InputFocus`] is mirrored into [`Md3TextFieldState::focused`] and
/// [`Md3SearchState::focused`]. Focus on the native editor mirror, on the
/// owner's clear action, or on any other descendant (the value and
/// placeholder text nodes carry the picking hits) counts as the owner
/// being focused, and a held press on an already-focused field keeps focus
/// for the duration of the press: the clear button is a `TabIndex` target,
/// so a pointer press on it moves [`InputFocus`] onto the button, and
/// treating that as a blur would hide the button (`Display::None`) between
/// press and release — before Bevy picking can synthesize the
/// `PointerClick` the clear action listens for. The placeholder child hits
/// the same trap on an empty field: a plain press there moves focus off
/// the native mirror before the click lands, which would drop the focus
/// ring (and the long-press latch) mid-hold. When the state
/// changed, the value/placeholder text, supporting text, counter, text
/// colour, border width, border colour, and [`Md3A11yMeta::value_text`] are
/// refreshed. The system is idempotent and safe without a renderer, window,
/// asset server, or [`InputFocus`] resource.
#[allow(
    private_interfaces,
    reason = "the shell-style marker is internal to the text-inputs module while the system stays public for standalone hosts"
)]
#[allow(
    clippy::too_many_lines,
    reason = "cohesive widget visual synchronisation step"
)]
pub fn sync_text_field_visuals_system(
    theme: Option<Res<Md3Theme>>,
    time: Option<Res<Time>>,
    input_border_theme: Option<Res<crate::foundations::state_property::Md3InputBorderThemeData>>,
    focus: Option<Res<InputFocus>>,
    natives: Query<&Md3NativeTextInput>,
    field_clear_buttons: Query<&Md3TextFieldClearButton>,
    search_clear_buttons: Query<&Md3SearchClearButton>,
    pickings: Query<&PickingInteraction>,
    mut scheme_cache: Option<ResMut<Md3SchemeCache>>,
    mut descendant_stack: Local<Vec<Entity>>,
    children: Query<&Children>,
    mut parts: Query<
        (
            &mut Text,
            &mut TextColor,
            Option<&mut ThemeTextColor>,
            Option<&mut ThemeColorAlpha>,
            Has<Md3TextFieldValueText>,
            Has<Md3TextFieldPlaceholderText>,
            Has<Md3TextFieldSupportingText>,
            Has<Md3TextFieldCounterText>,
            Has<Md3SearchQueryText>,
            Has<Md3SearchPlaceholderText>,
            Has<Md3TextFieldLabelText>,
            Has<Md3TextFieldPrefixText>,
            Has<Md3TextFieldSuffixText>,
            Option<&mut TextLayout>,
        ),
        Or<(
            With<Md3TextFieldValueText>,
            With<Md3TextFieldPlaceholderText>,
            With<Md3TextFieldSupportingText>,
            With<Md3TextFieldCounterText>,
            With<Md3SearchQueryText>,
            With<Md3SearchPlaceholderText>,
            With<Md3TextFieldLabelText>,
            With<Md3TextFieldPrefixText>,
            With<Md3TextFieldSuffixText>,
        )>,
    >,
    mut inputs: Query<
        (
            Entity,
            Option<&mut Md3TextFieldState>,
            Option<&mut Md3SearchState>,
            Option<&mut Md3A11yMeta>,
            Option<&mut Node>,
            Option<&mut BorderColor>,
            Option<&mut ThemeBorderColor>,
            Option<&mut Md3InteractionState>,
            Option<&Md3Disabled>,
            Option<&mut Md3TextFieldMotion>,
            Option<&mut BackgroundColor>,
            Option<&mut ThemeBackgroundColor>,
            Option<&Md3TextFieldShellStyle>,
            Option<&Md3TextFieldContainer>,
        ),
        Or<(
            With<Md3TextFieldState>,
            With<Md3SearchState>,
            With<Md3TextFieldContainer>,
        )>,
    >,
    tabs: Query<(), With<bevy::input_focus::tab_navigation::TabIndex>>,
    mut commands: Commands,
) {
    let focused_entity = focus.as_deref().and_then(InputFocus::get);
    let focused_owner = focused_entity.and_then(|entity| {
        natives
            .get(entity)
            .ok()
            .map(|native| native.owner)
            .or_else(|| {
                field_clear_buttons
                    .get(entity)
                    .ok()
                    .map(|button| button.owner)
            })
            .or_else(|| {
                search_clear_buttons
                    .get(entity)
                    .ok()
                    .map(|button| button.owner)
            })
    });
    let scheme = theme.as_deref().map_or_else(
        || Md3Theme::default().color_scheme(),
        |theme| resolve_scheme(theme, scheme_cache.as_deref_mut()),
    );
    // MAT-05: the obscured latest-character reveal counts down in
    // cursor ticks against this frame's delta (500 ms per tick).
    let delta_secs = time.as_deref().map_or(0.0, Time::delta_secs);
    // md-inputs WP-5/T32: the localized semantics counter reads the
    // theme locale (Flutter's `MaterialLocalizations` source).
    let locale = theme
        .as_deref()
        .map_or_else(Locale::default, |theme| theme.locale.clone());
    // WP-27-1: the effective input-decoration theme, with the
    // standalone resource winning per field over the theme field
    // (which itself merges the canonical field over the legacy subset).
    let theme_input_theme = theme
        .as_deref()
        .and_then(Md3Theme::effective_input_decoration_theme);
    let input_theme_data = match input_border_theme.as_deref() {
        Some(resource) => Some(resource.clone().filled_from_opt(theme_input_theme.as_ref())),
        None => theme_input_theme,
    };
    let theme_changed = theme.as_ref().is_some_and(DetectChanges::is_changed)
        || input_border_theme
            .as_ref()
            .is_some_and(DetectChanges::is_changed);

    // B25-01: shell plans computed on wrapper rows, applied to their
    // container children in the second pass below.
    let mut shell_plans: Vec<(Entity, TextFieldShellPlan)> = Vec::new();
    for (
        entity,
        field_state,
        search_state,
        mut a11y,
        node,
        border_color,
        mut theme_border,
        mut interaction,
        disabled_marker,
        mut motion,
        _background,
        _theme_background,
        shell_style,
        _container,
    ) in &mut inputs
    {
        if let Some(mut state) = field_state {
            // Re-derive the disabled markers here as well (idempotent):
            // standalone registrations of this system still honour a
            // runtime `enabled` flip. The plugin chain runs
            // [`sync_text_field_enabled_system`] first so the markers are
            // already fresh when the keyboard/clear paths sample them.
            sync_text_field_enabled_markers(
                &mut commands,
                entity,
                state.enabled,
                disabled_marker.is_some(),
                tabs.contains(entity),
                interaction.as_deref_mut(),
            );
            let disabled = !state.enabled;
            // MAT-05: an expired reveal must repaint fully masked
            // even when nothing else changed this frame.
            let reveal_expired = state.advance_obscure_reveal(delta_secs);
            let changed = state.is_changed() || reveal_expired;
            // Focus-within: a press can land `InputFocus` on a text child
            // (the placeholder is a separate node from the native editor
            // mirror), and a press on an already-focused field must not
            // blur it while held. Either way the owner stays focused, the
            // same contract the clear-button mapping above already honoured
            // for presses between `PointerPress` and `PointerClick`.
            let focused_within = focused_entity.is_some_and(|focused| {
                descendant_is(entity, focused, &children, &mut descendant_stack)
            });
            let pressed_within = entity_or_descendant_is_pressed(
                entity,
                &children,
                &pickings,
                &mut descendant_stack,
            );
            let focused = focused_within
                || focused_owner == Some(entity)
                || (pressed_within && state.focused);
            let focus_changed = state.focused != focused;
            // The backend mirrors `PickingInteraction` into the interaction
            // state in `PreUpdate`, so a hover-only change must still repaint
            // the indicator (`input_decorator.dart:5966-6000`). Picking usually
            // lands on the value text child, so the owner and every descendant
            // are considered.
            let hovered = interaction
                .as_ref()
                .is_some_and(|interaction| interaction.hovered)
                || pickings
                    .get(entity)
                    .is_ok_and(|picking| *picking != PickingInteraction::None)
                || descendant_is_hovered(entity, &children, &pickings, &mut descendant_stack);
            let hover_changed = motion
                .as_ref()
                .is_some_and(|motion| motion.hovered != hovered);
            if let Some(motion) = motion.as_mut()
                && motion.hovered != hovered
            {
                motion.hovered = hovered;
            }
            if focus_changed {
                state.focused = focused;
                if !focused {
                    // MAT-05: blur stops the cursor timer and resets
                    // the pending reveal ticks (Flutter
                    // `_stopCursorBlink`, `editable_text.dart:4962-4970`).
                    state.clear_obscure_reveal();
                    // MAT-32: blur disposes the selection toolbar and any
                    // secondary-tap visibility override (Flutter
                    // `_updateOrDisposeSelectionOverlayIfNeeded`,
                    // `editable_text.dart:5002-5006`).
                    state.selection_toolbar_override = None;
                } else if state.should_select_all_on_focus() {
                    // md-inputs WP-28-1/MAT-25: `selectAllOnFocus`
                    // on the focus edge (Flutter
                    // `_adjustedSelectionWhenFocused`,
                    // `editable_text.dart:5028-5048`). Pointer-origin
                    // focus never reaches this edge: the pointer
                    // observers sync `focused` synchronously with
                    // their caret placement.
                    state.select_all();
                }
            }
            if !focused && state.selection_toolbar_override.is_some() {
                state.selection_toolbar_override = None;
            }
            if let Some(interaction) = interaction.as_mut()
                && interaction.focused != focused
            {
                interaction.focused = focused;
            }
            // WP-26-3/TXT-09: the interaction error flag is the
            // `invalid` source for the projected node
            // (`meta.rs` reads `interaction.error`); keep it live
            // alongside the focused/disabled mirrors instead of
            // only seeding it at spawn, so a runtime validation
            // error publishes (and clears) `invalid` in the same
            // pass that refreshes `error_hint` below.
            if let Some(interaction) = interaction.as_mut()
                && interaction.error != state.is_error()
            {
                interaction.error = state.is_error();
            }
            if !changed && !focus_changed && !hover_changed && !theme_changed {
                continue;
            }

            if let Some(a11y) = a11y.as_mut() {
                sync_text_field_a11y_meta(a11y, &state, &locale);
            }

            // WP-4/T1 + WP-27-1: one themed resolver for token +
            // width + kind + shape; the rect shape follows the
            // resolved border kind, and a themed outline shape
            // re-derives the corner radius.
            let (border_token, border_width, border_kind, border_shape) =
                super::decoration::themed_state_border(
                    &state,
                    disabled,
                    hovered,
                    input_theme_data.as_ref(),
                );

            let decoration = state.decoration_enabled;
            // B25-01: border/radius/padding paint on the container
            // child (captured into the shell plan below); the
            // wrapper keeps only the width/height shell reserves.
            let (plan_border, plan_radius) = if decoration {
                let border = match border_kind {
                    super::decoration::Md3InputBorder::Outline => {
                        UiRect::all(Val::Px(border_width))
                    }
                    super::decoration::Md3InputBorder::Underline => {
                        UiRect::bottom(Val::Px(border_width))
                    }
                    super::decoration::Md3InputBorder::None => UiRect::ZERO,
                };
                let radius = if border_kind.is_outline()
                    && let Some(shape) = border_shape
                {
                    BorderRadius::all(Val::Px(shape.clamped_to(56.0).top_left))
                } else {
                    shell_style.map_or(BorderRadius::ZERO, |style| style.border_radius)
                };
                (border, radius)
            } else {
                (UiRect::ZERO, BorderRadius::ZERO)
            };
            let (plan_padding, plan_min_height, plan_max_height) = if decoration {
                shell_style.map_or((UiRect::ZERO, Val::Auto, Val::Auto), |style| {
                    (style.padding, style.min_height, style.max_height)
                })
            } else {
                (UiRect::ZERO, Val::Auto, Val::Auto)
            };
            if let Some(mut node) = node {
                if decoration {
                    if let Some(style) = shell_style {
                        if node.min_width != style.min_width {
                            node.min_width = style.min_width;
                        }
                        if node.max_width != style.max_width {
                            node.max_width = style.max_width;
                        }
                        if node.min_height != style.min_height {
                            node.min_height = style.min_height;
                        }
                        if node.max_height != style.max_height {
                            node.max_height = style.max_height;
                        }
                    }
                } else {
                    // md-inputs WP-29-1/MAT-24 + WP-30-1/MAT-24: `decoration: null`
                    // unmounts the whole InputDecorator shell reserves,
                    // width constraints included.
                    if node.min_width != Val::Auto {
                        node.min_width = Val::Auto;
                    }
                    if node.max_width != Val::Auto {
                        node.max_width = Val::Auto;
                    }
                    if node.min_height != Val::Auto {
                        node.min_height = Val::Auto;
                    }
                    if node.max_height != Val::Auto {
                        node.max_height = Val::Auto;
                    }
                }
            }
            if decoration && !disabled {
                match theme_border.as_deref_mut() {
                    Some(binding) if binding.0 != border_token => binding.0 = border_token,
                    Some(_) => {}
                    None => {
                        commands
                            .entity(entity)
                            .insert(ThemeBorderColor::new(border_token));
                    }
                }
            } else if theme_border.is_some() {
                commands.entity(entity).remove::<ThemeBorderColor>();
            }
            // Flutter's disabled tint: outlined outline 12 %, filled
            // active indicator 38 % `onSurface`
            // (`input_decorator.dart` › `_InputDecoratorDefaultsM3`).
            let expected_border_color = BorderColor::all(if !decoration {
                Color::NONE
            } else if disabled {
                scheme
                    .on_surface
                    .with_alpha(if border_kind.is_outline() { 0.12 } else { 0.38 })
            } else {
                scheme.color(border_token)
            });
            if let Some(mut border_color) = border_color
                && *border_color != expected_border_color
            {
                *border_color = expected_border_color;
            }
            let filled = super::decoration::resolve_filled(&state, input_theme_data.as_ref());
            let background_token = super::decoration::input_fill_token_from(
                input_theme_data.as_ref(),
                state.is_error(),
                filled && !disabled,
            );
            let expected_fill = if !decoration {
                Color::NONE
            } else if disabled {
                if filled {
                    scheme.on_surface.with_alpha(0.04)
                } else {
                    Color::NONE
                }
            } else {
                background_token.map_or(Color::NONE, |token| scheme.color(token))
            };
            // B25-01: the fill (and its token binding) paint on the
            // container child, applied in the second pass below.
            shell_plans.push((
                entity,
                TextFieldShellPlan {
                    border: plan_border,
                    border_radius: plan_radius,
                    padding: plan_padding,
                    min_height: plan_min_height,
                    max_height: plan_max_height,
                    fill: expected_fill,
                    border_color: expected_border_color,
                    border_token: (decoration && !disabled).then_some(border_token),
                    background_token: if decoration && !disabled {
                        background_token
                    } else {
                        None
                    },
                },
            ));
            let content_alpha = if disabled { 0.38 } else { 1.0 };

            let display_token = if disabled {
                SemanticToken::OnSurface
            } else if state.value.is_empty() {
                SemanticToken::OnSurfaceVariant
            } else {
                SemanticToken::OnSurface
            };
            let display = state.display_text();
            // Found-text WP-7/T29: the value text never wraps on a
            // single-line field (and wraps on multiline fields); a
            // runtime `max_lines` write re-syncs the policy here
            // (the scroll wrapper itself stays spawn-shaped).
            let value_linebreak = if state.effective_multiline() {
                LineBreak::WordBoundary
            } else {
                LineBreak::NoWrap
            };
            let placeholder_text = if display.is_empty() {
                state.placeholder.clone()
            } else {
                String::new()
            };
            // md-inputs WP-4/T16: hovered unfocused error resolves the
            // label (and the suffix icon below) to `onErrorContainer`.
            let label_token = super::decoration::label_token(&state, disabled, hovered);
            // WP-27-1: themed affix colours resolve over the M3
            // affix defaults per interaction state; the token binding
            // written by `apply_token_color` keeps them repainting
            // with the scheme.
            let affix_interaction = Md3InteractionState {
                disabled,
                hovered,
                focused: state.focused,
                error: state.is_error(),
                ..Md3InteractionState::new()
            };
            let prefix_token = input_theme_data
                .as_ref()
                .and_then(|theme_data| theme_data.prefix_icon_color.as_ref())
                .and_then(|property| property.resolve(affix_interaction))
                .copied()
                .unwrap_or_else(|| {
                    super::decoration::affix_token(&state, disabled, hovered, false)
                });
            let suffix_token = input_theme_data
                .as_ref()
                .and_then(|theme_data| theme_data.suffix_icon_color.as_ref())
                .and_then(|property| property.resolve(affix_interaction))
                .copied()
                .unwrap_or_else(|| super::decoration::affix_token(&state, disabled, hovered, true));
            let label = state.label.clone();
            let supporting_token = if disabled && !state.is_error() {
                SemanticToken::OnSurface
            } else if state.is_error() {
                SemanticToken::Error
            } else {
                SemanticToken::OnSurfaceVariant
            };
            let supporting = if state.is_error() {
                state.error_text.clone()
            } else {
                state.supporting_text.clone()
            };
            let counter_token = super::decoration::counter_token(&state, disabled);
            let counter = state.counter_text().unwrap_or_default();
            // The inline hint only shows while the label has floated away
            // (`showHint = isEmpty && !_hasInlineLabel`,
            // `input_decorator.dart:2337`).
            let hint_fade = hint_alpha(&state, motion.as_deref());
            let hint_alpha_value = content_alpha * hint_fade;
            let float = if label_is_floating(&state) { 1.0 } else { 0.0 };
            let themed_colors = super::decoration::themed_text_colors(
                input_theme_data.as_ref(),
                state.is_error(),
                float,
            );
            let hint_style_color = themed_colors
                .hint
                .map(|color| color.with_alpha(color.alpha() * hint_fade));

            visit_descendants(entity, &children, &mut descendant_stack, |child| {
                let Ok((
                    mut text,
                    mut text_color,
                    mut theme_color,
                    mut theme_alpha,
                    is_value,
                    is_placeholder,
                    is_supporting,
                    is_counter,
                    _is_query,
                    _is_search_placeholder,
                    is_label,
                    is_prefix,
                    is_suffix,
                    mut text_layout,
                )) = parts.get_mut(child)
                else {
                    return;
                };
                if is_label {
                    apply_text_visual(
                        &mut text,
                        &mut text_color,
                        theme_color.as_deref_mut(),
                        child,
                        &mut commands,
                        label.clone(),
                        label_token,
                        &scheme,
                        content_alpha,
                        themed_colors.label,
                        !disabled,
                    );
                } else if is_value {
                    apply_text_visual(
                        &mut text,
                        &mut text_color,
                        theme_color.as_deref_mut(),
                        child,
                        &mut commands,
                        display.clone(),
                        display_token,
                        &scheme,
                        content_alpha,
                        None,
                        false,
                    );
                    if let Some(layout) = text_layout.as_deref_mut()
                        && layout.linebreak != value_linebreak
                    {
                        layout.linebreak = value_linebreak;
                    }
                } else if is_placeholder {
                    apply_text_visual(
                        &mut text,
                        &mut text_color,
                        theme_color.as_deref_mut(),
                        child,
                        &mut commands,
                        placeholder_text.clone(),
                        if disabled {
                            SemanticToken::OnSurface
                        } else {
                            SemanticToken::OnSurfaceVariant
                        },
                        &scheme,
                        hint_alpha_value,
                        hint_style_color,
                        !disabled,
                    );
                    // Keep the alpha in the theme binding as well, so
                    // `sync_theme_colors_system` cannot restore an opaque hint
                    // on the next frame.
                    if let Some(theme_alpha) = theme_alpha.as_mut() {
                        let next = ThemeColorAlpha::new(hint_alpha_value);
                        if theme_alpha.0.to_bits() != next.0.to_bits() {
                            **theme_alpha = next;
                        }
                    }
                } else if is_supporting {
                    apply_text_visual(
                        &mut text,
                        &mut text_color,
                        theme_color.as_deref_mut(),
                        child,
                        &mut commands,
                        supporting.clone(),
                        supporting_token,
                        &scheme,
                        content_alpha,
                        themed_colors.supporting,
                        !disabled,
                    );
                } else if is_counter {
                    apply_text_visual(
                        &mut text,
                        &mut text_color,
                        theme_color.as_deref_mut(),
                        child,
                        &mut commands,
                        counter.clone(),
                        counter_token,
                        &scheme,
                        content_alpha,
                        themed_colors.counter,
                        !disabled,
                    );
                } else if is_prefix {
                    // Affix text/glyph is host content: only the colour
                    // follows the state tokens (md-inputs WP-4/T16).
                    apply_token_color(
                        &mut text_color,
                        theme_color.as_deref_mut(),
                        child,
                        &mut commands,
                        prefix_token,
                        &scheme,
                        content_alpha,
                        themed_colors.prefix,
                        !disabled,
                    );
                } else if is_suffix {
                    apply_token_color(
                        &mut text_color,
                        theme_color.as_deref_mut(),
                        child,
                        &mut commands,
                        suffix_token,
                        &scheme,
                        content_alpha,
                        themed_colors.suffix,
                        !disabled,
                    );
                }
            });
        } else if let Some(mut state) = search_state {
            let disabled = disabled_marker.is_some();
            let changed = state.is_changed();
            // Focus-within, as for text fields: focus on any descendant
            // (query text, placeholder, clear action) or a held press on
            // the bar counts as the search surface being focused.
            let focused_within = focused_entity.is_some_and(|focused| {
                descendant_is(entity, focused, &children, &mut descendant_stack)
            });
            let pressed_within = entity_or_descendant_is_pressed(
                entity,
                &children,
                &pickings,
                &mut descendant_stack,
            );
            let focused = focused_within
                || focused_owner == Some(entity)
                || (pressed_within && state.focused);
            let focus_changed = state.focused != focused;
            if focus_changed {
                // Focus and expansion are coupled: focusing opens the search
                // view, blurring closes it (Flutter `SearchAnchor.openView` /
                // `closeView`).
                state.set_focused(focused);
            }
            if let Some(interaction) = interaction.as_mut()
                && interaction.focused != focused
            {
                interaction.focused = focused;
            }
            if !changed && !focus_changed {
                continue;
            }

            if let Some(a11y) = a11y.as_mut() {
                sync_a11y_value_text(a11y, &state.query);
                // WP-9/T28: same grapheme geometry as the text field
                // (the query is never masked).
                let (anchor, focus) = state.a11y_text_selection_graphemes();
                sync_a11y_text_geometry(a11y, &state.query, anchor, focus, state.read_only);
                if a11y.expanded != Some(state.expanded) {
                    a11y.expanded = Some(state.expanded);
                }
            }

            let display_token = if disabled {
                SemanticToken::OnSurface
            } else if state.query.is_empty() {
                SemanticToken::OnSurfaceVariant
            } else {
                SemanticToken::OnSurface
            };
            let display = state.display_text();
            let placeholder_text = if display.is_empty() {
                state.placeholder.clone()
            } else {
                String::new()
            };

            visit_descendants(entity, &children, &mut descendant_stack, |child| {
                let Ok((
                    mut text,
                    mut text_color,
                    mut theme_color,
                    _theme_alpha,
                    _is_value,
                    _is_placeholder,
                    _is_supporting,
                    _is_counter,
                    is_query,
                    is_search_placeholder,
                    _is_label,
                    _is_prefix,
                    _is_suffix,
                    _text_layout,
                )) = parts.get_mut(child)
                else {
                    return;
                };
                if is_query {
                    apply_text_visual(
                        &mut text,
                        &mut text_color,
                        theme_color.as_deref_mut(),
                        child,
                        &mut commands,
                        display.clone(),
                        display_token,
                        &scheme,
                        if disabled { 0.38 } else { 1.0 },
                        None,
                        false,
                    );
                } else if is_search_placeholder {
                    apply_text_visual(
                        &mut text,
                        &mut text_color,
                        theme_color.as_deref_mut(),
                        child,
                        &mut commands,
                        placeholder_text.clone(),
                        if disabled {
                            SemanticToken::OnSurface
                        } else {
                            SemanticToken::OnSurfaceVariant
                        },
                        &scheme,
                        if disabled { 0.38 } else { 1.0 },
                        None,
                        false,
                    );
                }
            });
        }
    }

    // B25-01 second pass: apply each field's shell plan to its
    // decorated container child (border/padding/radius/fill and
    // their theme bindings).
    for (
        entity,
        _field_state,
        _search_state,
        _a11y,
        node,
        border_color,
        theme_border,
        _interaction,
        _disabled_marker,
        _motion,
        background,
        theme_background,
        shell_style,
        container,
    ) in &mut inputs
    {
        // A split `Md3TextField` wrapper has `Md3TextFieldShellStyle` and
        // a `Md3TextFieldContainer` child; its plan is applied by the
        // container entity's own pass. Other `Md3TextFieldState` hosts
        // (e.g. time-picker input tiles) have no split container and keep
        // their decoration directly on the field entity.
        let plan_owner = match container {
            Some(container) => container.owner,
            None if shell_style.is_none() => entity,
            None => continue,
        };
        let Some((_, plan)) = shell_plans
            .iter()
            .find(|(owner, _plan)| *owner == plan_owner)
        else {
            continue;
        };
        if let Some(mut node) = node {
            if node.border != plan.border {
                node.border = plan.border;
            }
            if node.border_radius != plan.border_radius {
                node.border_radius = plan.border_radius;
            }
            if node.padding != plan.padding {
                node.padding = plan.padding;
            }
            if node.min_height != plan.min_height {
                node.min_height = plan.min_height;
            }
            if node.max_height != plan.max_height {
                node.max_height = plan.max_height;
            }
        }
        if let Some(mut border_color) = border_color
            && *border_color != plan.border_color
        {
            *border_color = plan.border_color;
        }
        if let Some(mut background) = background
            && background.0 != plan.fill
        {
            background.0 = plan.fill;
        }
        match (plan.border_token, theme_border) {
            (Some(token), Some(mut binding)) => {
                if binding.0 != token {
                    binding.0 = token;
                }
            }
            (Some(token), None) => {
                commands.entity(entity).insert(ThemeBorderColor::new(token));
            }
            (None, Some(_binding)) => {
                commands.entity(entity).remove::<ThemeBorderColor>();
            }
            (None, None) => {}
        }
        match (plan.background_token, theme_background) {
            (Some(token), Some(mut binding)) => {
                if binding.0 != token {
                    binding.0 = token;
                }
            }
            (Some(token), None) => {
                commands
                    .entity(entity)
                    .insert(ThemeBackgroundColor::new(token));
            }
            (None, Some(_binding)) => {
                commands.entity(entity).remove::<ThemeBackgroundColor>();
            }
            (None, None) => {}
        }
    }
}

/// Writes the textual value into [`Md3A11yMeta::value_text`] when it changed.
/// Mirrors a text field's value/lengths/error/counter/label onto its
/// accessibility metadata (WP-1/T01 masked value, WP-4/T12 lengths,
/// WP-5/T32 localized remaining counter + focused live region).
fn sync_text_field_a11y_meta(a11y: &mut Md3A11yMeta, state: &Md3TextFieldState, locale: &Locale) {
    // md-inputs WP-1/T01: assistive technology only ever receives the
    // masked representation of an obscured field, never the raw value.
    let a11y_value = super::editing_value::masked_if_obscured(
        &state.value,
        state.obscure_text,
        state.obscuring_character,
    );
    sync_a11y_value_text(a11y, &a11y_value);
    // WP-9/T28: per-grapheme lengths + selection over the published
    // (masked) display text — the same units the AT text-action
    // handler sets, so `SetTextSelection` positions round-trip.
    let (anchor, focus) = state.a11y_text_selection_graphemes();
    sync_a11y_text_geometry(a11y, &a11y_value, anchor, focus, state.read_only);
    // WP-4/T12: lengths, error hint, counter, label fallback.
    let current = state.char_count();
    if a11y.current_length != Some(current) {
        a11y.current_length = Some(current);
    }
    if a11y.max_length != state.max_chars {
        a11y.max_length = state.max_chars;
    }
    // md-inputs WP-5/T32: assistive technology hears Flutter's
    // localized remaining text, not the painted `count/max`; the
    // live region announces it only while focused with a limit
    // (single-node boundary: the flag sits on the field node).
    // md-inputs WP-28-1/MAT-24: no decoration, no counter semantics.
    let counter = if state.decoration_enabled {
        super::decoration::semantic_counter_text(state, locale)
    } else {
        None
    };
    if a11y.counter_text != counter {
        a11y.counter_text = counter;
    }
    let live = if state.decoration_enabled {
        super::decoration::counter_live_region(state)
    } else {
        None
    };
    if a11y.live != live {
        a11y.live = live;
    }
    let hint = (!state.error_text.is_empty() && state.is_error()).then(|| state.error_text.clone());
    if a11y.error_hint != hint {
        a11y.error_hint = hint;
    }
    let desired_label = if state.label.is_empty() {
        state.placeholder.as_str()
    } else {
        state.label.as_str()
    };
    if !desired_label.is_empty() && a11y.label.as_deref() != Some(desired_label) {
        a11y.label = Some(desired_label.to_owned());
    }
    if a11y.placeholder_text.as_deref() != Some(state.placeholder.as_str()) {
        a11y.placeholder_text = (!state.placeholder.is_empty()).then(|| state.placeholder.clone());
    }
}

/// Writes the per-grapheme `character_lengths`, the
/// `(anchor, focus)` grapheme selection, and the read-only flag for
/// the *published* text (found-text-input WP-9/T28) onto the meta,
/// diff-guarded so idle frames stay write-free. Indices clamp to
/// the published grapheme count, mirroring the foundation form
/// bridge (`a11y/form_bridge.rs`). Shared by the per-frame syncs
/// above and the spawn sites (`text_field`, `search_bar`), so the
/// node geometry is correct from the first frame.
pub(super) fn sync_a11y_text_geometry(
    a11y: &mut Md3A11yMeta,
    published: &str,
    anchor: usize,
    focus: usize,
    read_only: bool,
) {
    let lengths = grapheme_byte_lengths(published);
    let grapheme_len = lengths.len();
    let selection = (anchor.min(grapheme_len), focus.min(grapheme_len));
    if a11y.character_lengths != lengths {
        a11y.character_lengths = lengths;
    }
    if a11y.text_selection != Some(selection) {
        a11y.text_selection = Some(selection);
    }
    if a11y.read_only != read_only {
        a11y.read_only = read_only;
    }
}

fn sync_a11y_value_text(a11y: &mut Md3A11yMeta, value: &str) {
    let desired = (!value.is_empty()).then_some(value);
    if a11y.value_text.as_deref() != desired {
        a11y.value_text = desired.map(str::to_owned);
    }
}

/// Updates one marked text child without dirtying unchanged components.
#[allow(
    clippy::too_many_arguments,
    reason = "one text-slot apply over the child entity, its colour binding, the style override, and the state token"
)]
fn apply_text_visual(
    text: &mut Text,
    text_color: &mut TextColor,
    theme_color: Option<&mut ThemeTextColor>,
    entity: Entity,
    commands: &mut Commands,
    value: String,
    token: SemanticToken,
    scheme: &Md3ColorScheme,
    content_alpha: f32,
    style_color: Option<Color>,
    bind_token: bool,
) {
    if text.0 != value {
        text.0 = value;
    }
    apply_token_color(
        text_color,
        theme_color,
        entity,
        commands,
        token,
        scheme,
        content_alpha,
        style_color,
        bind_token,
    );
}

/// Updates only the colour binding of a text child whose text content is
/// host-owned (prefix/suffix affixes, md-inputs WP-4/T16).
#[allow(
    clippy::too_many_arguments,
    reason = "one text-slot colour apply over the child entity, its colour binding, the style override, and the state token"
)]
fn apply_token_color(
    text_color: &mut TextColor,
    theme_color: Option<&mut ThemeTextColor>,
    entity: Entity,
    commands: &mut Commands,
    token: SemanticToken,
    scheme: &Md3ColorScheme,
    content_alpha: f32,
    style_color: Option<Color>,
    bind_token: bool,
) {
    if let Some(color) = style_color {
        if text_color.0 != color {
            text_color.0 = color;
        }
        if theme_color.is_some() {
            commands.entity(entity).remove::<ThemeTextColor>();
        }
        return;
    }
    let had_binding = theme_color.is_some();
    if let Some(theme_color) = theme_color
        && theme_color.0 != token
    {
        theme_color.0 = token;
    }
    let mut resolved = scheme.color(token);
    if content_alpha < 1.0 {
        resolved = resolved.with_alpha(content_alpha);
    }
    if text_color.0 != resolved {
        text_color.0 = resolved;
    }
    if bind_token && !had_binding {
        commands.entity(entity).insert(ThemeTextColor::new(token));
    }
}

/// Returns `true` when the pointer hovers a descendant of `root`.
///
/// `bevy_picking` reports hover on the picked entity, which is usually the
/// value-text child rather than the interactive field shell.
fn descendant_is_hovered(
    root: Entity,
    children: &Query<&Children>,
    pickings: &Query<&PickingInteraction>,
    stack: &mut Vec<Entity>,
) -> bool {
    let mut hovered = false;
    visit_descendants(root, children, stack, |child| {
        if !hovered
            && pickings
                .get(child)
                .is_ok_and(|picking| *picking != PickingInteraction::None)
        {
            hovered = true;
        }
    });
    hovered
}

/// Returns `true` when `target` is `root` itself or one of its descendants.
fn descendant_is(
    root: Entity,
    target: Entity,
    children: &Query<&Children>,
    stack: &mut Vec<Entity>,
) -> bool {
    if root == target {
        return true;
    }
    let mut found = false;
    visit_descendants(root, children, stack, |child| {
        if child == target {
            found = true;
        }
    });
    found
}

/// Returns `true` when the root or any descendant reports a pressed picking
/// interaction.
///
/// A press usually lands on the value or placeholder text child rather than
/// the shell, so press-within checks mirror the hover-within check above.
pub(super) fn entity_or_descendant_is_pressed(
    root: Entity,
    children: &Query<&Children>,
    pickings: &Query<&PickingInteraction>,
    stack: &mut Vec<Entity>,
) -> bool {
    if pickings
        .get(root)
        .is_ok_and(|picking| *picking == PickingInteraction::Pressed)
    {
        return true;
    }
    let mut pressed = false;
    visit_descendants(root, children, stack, |child| {
        if !pressed
            && pickings
                .get(child)
                .is_ok_and(|picking| *picking == PickingInteraction::Pressed)
        {
            pressed = true;
        }
    });
    pressed
}

/// Visits every descendant of `root`, including nested supporting rows.
///
/// The traversal stack is caller-provided scratch space (a system
/// `Local<Vec<Entity>>`) so per-frame walks reuse one allocation instead
/// of allocating a fresh `Vec` per widget per frame; the stack is left
/// empty on return.
pub(super) fn visit_descendants(
    root: Entity,
    children: &Query<&Children>,
    stack: &mut Vec<Entity>,
    mut visit: impl FnMut(Entity),
) {
    stack.clear();
    stack.push(root);
    while let Some(entity) = stack.pop() {
        let Ok(child_list) = children.get(entity) else {
            continue;
        };
        for child in child_list.iter().copied() {
            visit(child);
            stack.push(child);
        }
    }
}

/// Keeps prefix/suffix affix visibility in step with the float state
/// (WP-4/T5): affixes show without a label, while focused, or once
/// the label floats (`input_decorator.dart:2406-2536`).
pub(super) fn sync_text_field_affixes_system(
    mut fields: Query<
        (Entity, &Md3TextFieldState, &Children),
        bevy::ecs::query::Changed<Md3TextFieldState>,
    >,
    children: Query<&Children>,
    mut affixes: Query<
        (
            &mut Node,
            Option<&Text>,
            Option<&crate::core::assets::Md3ButtonIcon>,
        ),
        Or<(With<Md3TextFieldPrefixText>, With<Md3TextFieldSuffixText>)>,
    >,
    mut stack: Local<Vec<Entity>>,
) {
    for (entity, state, _children) in &mut fields {
        // md-inputs WP-28-1/MAT-24: entity slots and string affixes
        // alike hide with the decoration.
        let visible = state.decoration_enabled && super::decoration::affix_visible(state);
        visit_descendants(entity, &children, &mut stack, |child| {
            if let Ok((mut node, text, icon)) = affixes.get_mut(child) {
                // Icon affixes with an empty glyph (cleared by a host
                // selection write-back) stay hidden even when focused.
                // Entity slots without a `Text` glyph are host content
                // and stay visible (MAT-24 slot pattern).
                let icon_cleared = icon.is_some() && text.is_some_and(|text| text.0.is_empty());
                let display = if visible && !icon_cleared {
                    bevy::ui::Display::Flex
                } else {
                    bevy::ui::Display::None
                };
                if node.display != display {
                    node.display = display;
                }
            }
        });
    }
}
