//! Visual sync for Cupertino text fields and search fields: focus flags,
//! surface colours/borders, value span painting, placeholder and clear
//! button visibility. Extracted move-only from `text_field.rs`. Since
//! WP-14/C50 the search surface paints its decoration colour in every
//! state (no invented focus tint, no disabled shade).

use super::text_field_paint::{
    CupertinoTextFieldSpanKind, CupertinoTextFieldValueSpan, value_text_segments,
};
use super::{
    BackgroundColor, BorderColor, ChildOf, Color, Commands, ComputedNode, CupertinoColors,
    CupertinoNativeTextInput, CupertinoSearchTextFieldIcon, CupertinoSearchTextFieldRoot,
    CupertinoTextColor, CupertinoTextFieldAccessibilityLabel, CupertinoTextFieldAutofocusRequest,
    CupertinoTextFieldBorderWidth, CupertinoTextFieldClearButton,
    CupertinoTextFieldLocalizedClearLabel, CupertinoTextFieldPlaceholderText,
    CupertinoTextFieldPrefixText, CupertinoTextFieldState, CupertinoTextFieldSuffixText,
    CupertinoTextFieldSurface, CupertinoTextFieldValueText, CupertinoThemeData, Display, Entity,
    FocusCause, FontSize, InputFocus, Node, Pickable, Query, Res, ResMut,
    SEARCH_FIELD_MAX_PREFIX_ICON_SIZE_DP, SystemParam, TEXT_FIELD_BACKGROUND_COLOR,
    TEXT_FIELD_BORDER_COLOR, TEXT_FIELD_CLEAR_ICON_SIZE_DP, TEXT_FIELD_DISABLED_BACKGROUND_COLOR,
    TEXT_SELECTION_HIGHLIGHT_ALPHA, TabIndex, Text, TextColor, TextFont, TextLayout, UiRect, Val,
    hairline_width_dp, solved_alpha_on_backdrop, solved_exact_on_backdrop, text_field_semantics,
    text_justify,
};
use crate::components::shared::{
    TextScaleInputs, effective_letter_spacing, effective_text_style, project_text_font,
    scaled_size_for_factor, style_binding_color, write_letter_spacing,
};
use crate::foundations::localization::CupertinoLocalizations;
use crate::foundations::localization_scope::CupertinoLocalizationInputs;
use crate::foundations::theme::CupertinoBgColor;
use accesskit::{Invalid, Role};
use bevy::color::Alpha;
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::{Has, Without};
use bevy::text::LetterSpacing;
use bevy::text::LineBreak;
use bevy::text::{TextBackgroundColor, TextCursorStyle, TextSpan, Underline, UnderlineColor};
use bevy_ui_foundation::NativeTextInputActive;
use bevy_ui_foundation::SemanticsProperties;

/// Native-focus lookup for the visual sync (WP-11/A-03), grouped into
/// one [`SystemParam`] so the system stays under Bevy's
/// 16-parameter limit: the pipeline probe plus the native-mirror
/// query that maps a focused value entity back to its owning root.
#[derive(SystemParam)]
pub(super) struct NativeFocusMap<'w, 's> {
    pub(super) probe: Option<Res<'w, NativeTextInputActive>>,
    pub(super) natives: Query<'w, 's, (Entity, &'static CupertinoNativeTextInput)>,
}

/// Clear-button child/icon queries, grouped so the visual sync
/// stays under Bevy's 16-parameter limit after the WP-3
/// text-scale inputs joined it.
#[derive(SystemParam)]
pub(super) struct ClearButtonIconQueries<'w, 's> {
    children: Query<'w, 's, &'static Children>,
    icon_fonts: Query<
        'w,
        's,
        (
            &'static mut TextFont,
            &'static crate::foundations::icons::CupertinoIconGlyph,
        ),
        (
            Without<CupertinoSearchTextFieldIcon>,
            // Glyph-marked prefix/suffix overlays are owned by the
            // prefix/suffix passes above, not the clear-icon pass.
            Without<CupertinoTextFieldPrefixText>,
            Without<CupertinoTextFieldSuffixText>,
        ),
    >,
}

/// Style with which Bevy paints the selection of the native editor in
/// `highlight`, and no caret: the field has its own.
///
/// Bevy lays out the value as `Text` with spans and as `EditableText`, and
/// both write the same `TextLayoutInfo`. Only the first has the backgrounds of
/// the spans, and only the second has the rectangles of the selection.
pub(super) fn selection_style(highlight: Color) -> TextCursorStyle {
    TextCursorStyle {
        color: Color::NONE,
        selection_color: highlight,
        unfocused_selection_color: highlight,
        ..TextCursorStyle::default()
    }
}

/// Synchronises focus flags, colours, texts, and overlay visibility.
///
/// Focus follows [`InputFocus`] — on the owning root, or on its native
/// value entity in native mode (WP-11/A-03: [`CupertinoNativeTextInput`]
/// maps the focused editor back to its owner, so the focus flag, tint,
/// and caret stay on the field the user sees) — so keyboard traversal
/// focuses a field without any pointer involvement.
///
/// The border colour never changes with focus (Flutter's default border
/// side is width `0.0` and is not tinted on focus, C57); a disabled field
/// keeps the disabled background and never reports focus. A field spawned
/// with `autofocus` carries a one-shot request marker this pass consumes
/// by claiming `InputFocus`.
///
/// Change-gated (the MD3 `visual_sync` pattern): a field's surfaces, value
/// span painting, placeholder, and clear button are only visited when its
/// [`CupertinoTextFieldState`] changed since the last run, its effective
/// focus flipped, the theme changed, or any text-scale input changed
/// (WP-3: media query, subtree scaler, or scope — font sizes resolve
/// per entity through them).
///
/// Idle fields cost one `is_changed` snapshot per frame — no
/// `display_text()` clone, no span reconciliation, and no `set_focused`
/// write (which previously marked the state changed every frame). The
/// first pass after a spawn always runs: a freshly inserted state
/// component reads as changed.
///
/// Selection painting span-splits the value (see the `value_text_segments`
/// helper): `TextSpan` children carry the selected range, the remainder
/// (normal label colour), and any IME preedit (secondary, underlined).
///
/// The selected span's *foreground* is always the normal label colour;
/// while focused it additionally carries the theme primary at
/// [`TEXT_SELECTION_HIGHLIGHT_ALPHA`] as its `TextBackgroundColor`
/// highlight behind the glyphs (CUP-19 — Flutter paints
/// `selectionColor` as the background rect,
/// `text_field.dart:1550-1555,1597`, never as a foreground tint), and
/// unfocused spans carry no background at all. The native editor lays the
/// value out without the spans, so Bevy paints its selection with the same
/// colour (see `selection_style`).
///
/// Spans are reused positionally; the caret node is offset inside the text
/// block by the caret step system when layout glyphs are available.
/// Prefix/suffix overlays follow their visibility modes (plus the
/// suffix-or-clear fallback), the value/placeholder font size follows the
/// theme's text style, and their justification follows the state's
/// alignment and resolved direction.
///
/// The search field's surface is its root: it has no border, and
/// WP-14/C50 removed its invented focus tint — the decoration
/// colour (the root's `CupertinoBgColor` binding) paints in every
/// state, focused and disabled included
/// (`cupertino/search_field.dart:525-530`).
///
/// The snapshot pass also keeps `TabIndex` in step with `disabled` (C54),
/// clears focus when a field is disabled while focused, and applies
/// `select_all_on_focus` on the focus edge (F7).
#[allow(
    private_interfaces,
    reason = "the span marker type is a module-private detail of this registered system"
)]
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive pass over focus, surfaces, value spans, placeholders, and clear buttons"
)]
pub fn sync_text_field_visuals_system(
    theme: Res<CupertinoThemeData>,
    mut localization_inputs: CupertinoLocalizationInputs,
    mut focus: Option<ResMut<InputFocus>>,
    native_focus: NativeFocusMap,
    mut scale_inputs: TextScaleInputs<'_, '_>,
    mut commands: Commands,
    mut fields: Query<(
        Entity,
        &mut CupertinoTextFieldState,
        Has<CupertinoTextFieldAutofocusRequest>,
        Has<CupertinoSearchTextFieldRoot>,
        Option<&TabIndex>,
    )>,
    mut surfaces: Query<
        (
            &CupertinoTextFieldSurface,
            Option<&CupertinoSearchTextFieldRoot>,
            &mut BackgroundColor,
            &mut BorderColor,
            &mut Node,
            Option<&mut CupertinoBgColor>,
            Option<&CupertinoTextFieldBorderWidth>,
            &ComputedNode,
        ),
        (
            Without<CupertinoTextFieldClearButton>,
            Without<CupertinoTextFieldValueText>,
        ),
    >,
    mut values: Query<
        (
            Entity,
            &CupertinoTextFieldValueText,
            &mut Text,
            &mut TextFont,
            Option<&mut LetterSpacing>,
            &mut Node,
            Option<&Children>,
            Option<&CupertinoTextColor>,
            Option<&mut TextLayout>,
            Option<&mut TextCursorStyle>,
        ),
        (
            Without<CupertinoTextFieldPlaceholderText>,
            Without<CupertinoTextFieldClearButton>,
            Without<CupertinoTextFieldSurface>,
            Without<CupertinoTextFieldPrefixText>,
            Without<CupertinoTextFieldSuffixText>,
            Without<CupertinoSearchTextFieldIcon>,
            Without<crate::foundations::icons::CupertinoIconGlyph>,
        ),
    >,
    mut spans: Query<
        (
            &mut TextSpan,
            &mut TextFont,
            &mut TextColor,
            &mut CupertinoTextFieldValueSpan,
            Has<Underline>,
            Option<&mut UnderlineColor>,
            Option<&mut TextBackgroundColor>,
        ),
        (
            Without<CupertinoTextFieldValueText>,
            Without<CupertinoTextFieldPlaceholderText>,
            Without<CupertinoTextFieldPrefixText>,
            Without<CupertinoTextFieldSuffixText>,
            Without<CupertinoSearchTextFieldIcon>,
            Without<crate::foundations::icons::CupertinoIconGlyph>,
        ),
    >,
    mut placeholders: Query<
        (
            Entity,
            &CupertinoTextFieldPlaceholderText,
            &mut Text,
            &mut TextFont,
            Option<&mut LetterSpacing>,
            &mut Node,
            Option<&mut TextLayout>,
        ),
        (
            Without<CupertinoTextFieldValueText>,
            Without<CupertinoTextFieldClearButton>,
            Without<CupertinoTextFieldSurface>,
            Without<CupertinoTextFieldPrefixText>,
            Without<CupertinoTextFieldSuffixText>,
            Without<CupertinoSearchTextFieldIcon>,
            Without<crate::foundations::icons::CupertinoIconGlyph>,
        ),
    >,
    mut prefixes: Query<
        (
            Entity,
            &CupertinoTextFieldPrefixText,
            &mut Node,
            &mut TextFont,
            Option<&mut LetterSpacing>,
            Option<&crate::foundations::icons::CupertinoIconGlyph>,
        ),
        (
            Without<CupertinoTextFieldValueText>,
            Without<CupertinoTextFieldPlaceholderText>,
            Without<CupertinoTextFieldClearButton>,
            Without<CupertinoTextFieldSurface>,
            Without<CupertinoTextFieldSuffixText>,
            Without<CupertinoSearchTextFieldIcon>,
        ),
    >,
    mut suffixes: Query<
        (
            Entity,
            &CupertinoTextFieldSuffixText,
            &mut Node,
            &mut TextFont,
            Option<&mut LetterSpacing>,
            Option<&crate::foundations::icons::CupertinoIconGlyph>,
        ),
        (
            Without<CupertinoTextFieldValueText>,
            Without<CupertinoTextFieldPlaceholderText>,
            Without<CupertinoTextFieldClearButton>,
            Without<CupertinoTextFieldSurface>,
            Without<CupertinoTextFieldPrefixText>,
            Without<CupertinoSearchTextFieldIcon>,
        ),
    >,
    mut search_icons: Query<
        (
            Entity,
            &CupertinoSearchTextFieldIcon,
            &mut Node,
            &mut TextFont,
        ),
        (
            Without<CupertinoTextFieldValueText>,
            Without<CupertinoTextFieldPlaceholderText>,
            Without<CupertinoTextFieldClearButton>,
            Without<CupertinoTextFieldSurface>,
            Without<CupertinoTextFieldPrefixText>,
            Without<CupertinoTextFieldSuffixText>,
        ),
    >,
    mut clear_icons: ClearButtonIconQueries<'_, '_>,
    mut clear_buttons: Query<
        (
            Entity,
            &CupertinoTextFieldClearButton,
            Has<CupertinoTextFieldLocalizedClearLabel>,
            &mut Node,
            Option<&mut SemanticsProperties>,
        ),
        (
            Without<CupertinoTextFieldValueText>,
            Without<CupertinoTextFieldPlaceholderText>,
        ),
    >,
) {
    let mut focused_entity = focus.as_deref().and_then(InputFocus::get);
    let theme_changed = theme.is_changed();
    let loc_changed = localization_inputs.changed();
    // WP-3 subtree gate (C-02/C-03): font sizes resolve per entity
    // through the subtree scalers/scopes/media query, and a scale
    // edit alone dues the owner repaint below.
    let scale_dirty = scale_inputs.dirty(theme_changed, Some(theme.effective_text_scale()));

    // Snapshot pass: decide per field whether anything visual can have
    // changed (state write, focus flip, theme change) *before* the
    // focus write below marks the state changed itself.
    let mut dirty_owners: Vec<Entity> = Vec::new();
    let native_probe = native_focus
        .probe
        .as_deref()
        .is_some_and(|enabled| enabled.0);
    for (entity, mut state, autofocus_request, _search_root, tab_index) in &mut fields {
        let state_changed = state.is_changed();
        if autofocus_request {
            // One-shot spawn focus request (C59): claim input focus once,
            // then drop the marker so later traversal is never stolen.
            // In native mode (WP-11/A-03) the claim lands on the native
            // value entity so the upstream editor is focused from the
            // start; the owner mapping below still flags this field.
            if !state.disabled
                && let Some(focus) = focus.as_deref_mut()
            {
                let target = if native_probe {
                    native_focus
                        .natives
                        .iter()
                        .find_map(|(native_entity, mirror)| {
                            (mirror.owner == entity).then_some(native_entity)
                        })
                        .unwrap_or(entity)
                } else {
                    entity
                };
                focus.set(target, FocusCause::Navigated);
                focused_entity = Some(target);
            }
            commands
                .entity(entity)
                .remove::<CupertinoTextFieldAutofocusRequest>();
        }
        let focused = focused_entity == Some(entity)
            || focused_entity
                .and_then(|focused| native_focus.natives.get(focused).ok())
                .is_some_and(|(_entity, mirror)| mirror.owner == entity);
        let was_focused = state.focused;
        let focus_changed = state.focused != (focused && !state.disabled);
        if focus_changed {
            state.set_focused(focused);
        }
        // WP-14/F7 `selectAllOnFocus`: select the whole value on
        // the focus edge (Flutter `selectAllOnFocus`,
        // `cupertino/text_field.dart:293`).
        if focused && !was_focused && state.select_all_on_focus && !state.disabled {
            state.select_all();
        }
        // WP-14/C54: TabIndex follows `enabled` (Flutter
        // `canRequestFocus == false` on disabled fields), and a
        // field disabled while focused drops InputFocus entirely.
        if state_changed {
            if state.disabled {
                if tab_index.is_some() {
                    commands.entity(entity).remove::<TabIndex>();
                }
                if focused
                    && let Some(focus) = focus.as_deref_mut()
                    && focus.get().is_some_and(|current| {
                        current == entity
                            || native_focus
                                .natives
                                .get(current)
                                .is_ok_and(|(_, mirror)| mirror.owner == entity)
                    })
                {
                    focus.clear();
                    focused_entity = None;
                }
            } else if tab_index.is_none() {
                commands.entity(entity).insert(TabIndex(0));
            }
        }
        if state_changed || focus_changed || scale_dirty || loc_changed {
            dirty_owners.push(entity);
        }
    }

    for (
        surface,
        search_root,
        mut background,
        mut border,
        mut surface_node,
        binding,
        authored_border,
        computed,
    ) in &mut surfaces
    {
        // Flutter's width-0 default side paints as a one-physical-
        // pixel hairline (`cupertino/text_field.dart`), so an
        // authored zero resolves at the node's scale factor;
        // explicit widths and borderless/search surfaces keep
        // theirs. Compared every frame, written only on a
        // difference (a window scale change is not a dirty owner).
        let expected_border_width = match authored_border {
            Some(width) if width.0 == 0.0 => hairline_width_dp(computed.inverse_scale_factor),
            Some(width) => width.0,
            None => 0.0,
        };
        let old_border_width = match surface_node.border.top {
            Val::Px(value) => value.max(0.0),
            _ => 0.0,
        };
        let expected_border_rect = UiRect::all(Val::Px(expected_border_width));
        if surface_node.border != expected_border_rect {
            surface_node.border = expected_border_rect;
        }
        // Flutter's decoration border paints inside the box edge
        // without insetting the padded content; Bevy's border-box
        // layout insets content by the border on every side (text
        // measured the border width right and low). When the
        // resolved border width changes (first layout, or a window
        // scale change), shift the content insets by the delta so
        // the authored padding measures from the outer edge, as in
        // Flutter — queued once per change, never per frame.
        if authored_border.is_some()
            && (expected_border_width - old_border_width).abs() > f32::EPSILON
        {
            let owner = surface.owner;
            let delta = expected_border_width - old_border_width;
            commands.queue(move |world: &mut bevy::ecs::world::World| {
                use super::text_field_stack::CupertinoTextFieldStackPadding;
                let mut stacks = world.query::<(
                    &mut CupertinoTextFieldStackPadding,
                    &super::CupertinoTextFieldStack,
                )>();
                for (mut padding, stack) in stacks.iter_mut(world) {
                    if stack.owner == owner {
                        padding.left = (padding.left - delta).max(0.0);
                        padding.right = (padding.right - delta).max(0.0);
                        padding.top = (padding.top - delta).max(0.0);
                        padding.bottom = (padding.bottom - delta).max(0.0);
                    }
                }
                let mut values = world.query::<(&mut Node, &CupertinoTextFieldValueText)>();
                for (mut node, marker) in values.iter_mut(world) {
                    if marker.owner == owner {
                        shrink_padding(&mut node.padding, delta);
                    }
                }
                let mut placeholders =
                    world.query::<(&mut Node, &CupertinoTextFieldPlaceholderText)>();
                for (mut node, marker) in placeholders.iter_mut(world) {
                    if marker.owner == owner {
                        shrink_padding(&mut node.padding, delta);
                    }
                }
            });
        }
        if !dirty_owners.contains(&surface.owner) {
            continue;
        }
        let Ok((_, state, _, _, _)) = fields.get(surface.owner) else {
            continue;
        };
        if search_root.is_some() {
            // WP-14/C50: the search decoration colour paints in
            // every state — Flutter tints nothing on focus and a
            // disabled search field keeps its decoration
            // (`search_field.dart:525-530,541-560`); the former
            // invented focused/disabled branches are gone. The
            // colour comes from the root's `CupertinoBgColor`
            // binding (the builder's `background_color`), so the
            // foundations theme sync re-resolves the same colour.
            let decoration = binding
                .as_deref()
                .map_or(CupertinoColors::TERTIARY_SYSTEM_FILL, |binding| binding.0);
            let expected = theme.resolved_color(&decoration);
            if background.0 != expected {
                background.0 = expected;
            }
            continue;
        }
        // Re-audit C-13: explicit builder colours win over the
        // default decoration in every state but the disabled
        // default shade.
        let expected_background = state.background_color.map_or_else(
            || {
                if state.disabled {
                    theme.resolved_color(&TEXT_FIELD_DISABLED_BACKGROUND_COLOR)
                } else if surface.borderless {
                    Color::NONE
                } else {
                    theme.resolved_color(&TEXT_FIELD_BACKGROUND_COLOR)
                }
            },
            |color| theme.resolved_color(&color),
        );
        if background.0 != expected_background {
            background.0 = expected_background;
        }
        // C57: the border colour is focus-invariant; only the
        // background changes for a disabled default decoration.
        // The translucent border blends over the field surface in
        // Flutter's sRGB compositing; solve it against that surface
        // (the 0x33 default measured 231 against Flutter's 204
        // unsolved) — exact for the theme default, alpha-only for
        // an explicit host colour.
        let border_backdrop = state
            .background_color
            .unwrap_or(TEXT_FIELD_BACKGROUND_COLOR);
        let expected_border = if surface.borderless {
            Color::NONE
        } else if let Some(color) = state.border_color {
            theme.resolved_color(&solved_alpha_on_backdrop(&color, &border_backdrop))
        } else {
            theme.resolved_color(&solved_exact_on_backdrop(
                &TEXT_FIELD_BORDER_COLOR,
                &border_backdrop,
            ))
        };
        if border.top != expected_border {
            *border = BorderColor::all(expected_border);
        }
        let scaled_text_size = scaled_size_for_factor(
            // WP-24-7/CUP-F02: base sizes resolve through the nearest
            // theme scope snapshot when one governs the entity.
            scale_inputs
                .text_theme_for(surface.owner, &theme)
                .text
                .font_size,
            scale_inputs.factor(surface.owner, &theme),
        );
        let expected_min_height = Val::Px(state.surface_min_height_dp(scaled_text_size));
        if surface_node.min_height != expected_min_height {
            surface_node.min_height = expected_min_height;
        }
    }

    for (
        value_entity,
        marker,
        mut text,
        mut font,
        mut spacing,
        mut node,
        children,
        binding,
        mut layout,
        cursor_style,
    ) in &mut values
    {
        if !dirty_owners.contains(&marker.owner) {
            continue;
        }
        let Ok((_, state, _, _, _)) = fields.get(marker.owner) else {
            continue;
        };
        let (main_text, desired_spans) = value_text_segments(state);
        if text.0 != main_text {
            text.0 = main_text;
        }
        // Body size follows the theme text style at the value
        // entity's resolved subtree scale (C60, WP-3); justification
        // follows the state's alignment against its resolved direction.
        // WP-26-5 (CUP-F01/F02/F05): the whole effective (scoped)
        // `text` style projects — facets, weight, tracking with the
        // media overrides — and colours resolve against the scoped
        // snapshot.
        let scoped_theme = scale_inputs.theme_for(value_entity, &theme);
        let text_style = effective_text_style(&scoped_theme.text_theme.text, &scoped_theme);
        let font_size_dp = scaled_size_for_factor(
            text_style.font_size,
            scale_inputs.factor(value_entity, &theme),
        );
        if font.font_size != FontSize::Px(font_size_dp) {
            font.font_size = FontSize::Px(font_size_dp);
        }
        project_text_font(
            font.reborrow(),
            &text_style,
            scale_inputs.bold_text(),
            scale_inputs.registry(),
            None,
        );
        let tracking = LetterSpacing::Px(effective_letter_spacing(
            &text_style,
            scale_inputs.letter_spacing_override(),
        ));
        write_letter_spacing(&mut commands, value_entity, spacing.as_mut(), tracking);
        if let Some(layout) = layout.as_mut() {
            let expected_justify = text_justify(
                state.text_align,
                state
                    .resolved_text_direction(scale_inputs.direction_for(value_entity, &theme))
                    .is_rtl(),
            );
            // WP-5/C05: single-line fields never wrap (the value
            // scrolls horizontally instead); multiline fields wrap.
            // Kept in step here so a runtime `max_lines` write flips
            // the policy even though the scroll-view wrapper itself
            // is spawn-shaped (`super::text_field_stack`).
            let expected_linebreak = if state.is_multi_line() {
                LineBreak::WordBoundary
            } else {
                LineBreak::NoWrap
            };
            let current: &TextLayout = layout;
            let justify_changed = current.justify != expected_justify;
            let linebreak_changed = current.linebreak != expected_linebreak;
            if justify_changed || linebreak_changed {
                let layout: &mut TextLayout = layout;
                if justify_changed {
                    layout.justify = expected_justify;
                }
                if linebreak_changed {
                    layout.linebreak = expected_linebreak;
                }
            }
        }
        let normal_color = scoped_theme.resolved_color(
            &binding
                .as_ref()
                .map_or_else(|| style_binding_color(&text_style), |binding| binding.0),
        );
        // C57/CUP-19: the selection highlight exists only on the
        // focused field, and it is a *background* behind the
        // selected glyphs — the span foreground stays the normal
        // label colour in every state.
        let selection_highlight = state.focused.then(|| {
            scoped_theme
                .resolved_primary_color()
                .with_alpha(TEXT_SELECTION_HIGHLIGHT_ALPHA)
        });
        let expected_style = selection_style(selection_highlight.unwrap_or(Color::NONE));
        if let Some(mut style) = cursor_style
            && *style != expected_style
        {
            *style = expected_style;
        }
        let preedit_color = scoped_theme.resolved_color(&CupertinoColors::SECONDARY_LABEL);
        // Managed span children in hierarchy order, reused positionally.
        let mut existing_spans: Vec<Entity> = Vec::new();
        if let Some(children) = children {
            for child in children.iter().copied() {
                if spans
                    .get(child)
                    .is_ok_and(|(_, _, _, span, _, _, _)| span.owner == marker.owner)
                {
                    existing_spans.push(child);
                }
            }
        }
        for (index, (span_text, kind)) in desired_spans.iter().enumerate() {
            // CUP-19: the selected span's foreground is the normal
            // label colour like every other span; only its
            // background carries the focused highlight.
            let color = match kind {
                CupertinoTextFieldSpanKind::Selection | CupertinoTextFieldSpanKind::After => {
                    normal_color
                }
                CupertinoTextFieldSpanKind::Preedit => preedit_color,
            };
            let highlight = matches!(kind, CupertinoTextFieldSpanKind::Selection)
                .then_some(selection_highlight)
                .flatten();
            if let Some(existing) = existing_spans.get(index).copied() {
                let Ok((
                    mut span,
                    mut font,
                    mut span_color,
                    mut span_marker,
                    has_underline,
                    underline_color,
                    mut span_background,
                )) = spans.get_mut(existing)
                else {
                    continue;
                };
                if span.0 != *span_text {
                    span.0.clone_from(span_text);
                }
                let mut expected_font = TextFont {
                    font_size: FontSize::Px(font_size_dp),
                    ..TextFont::default()
                };
                project_text_font(
                    &mut expected_font,
                    &text_style,
                    scale_inputs.bold_text(),
                    scale_inputs.registry(),
                    None,
                );
                if *font != expected_font {
                    *font = expected_font;
                }
                if span_color.0 != color {
                    span_color.0 = color;
                }
                span_marker.kind = *kind;
                if *kind == CupertinoTextFieldSpanKind::Preedit {
                    if !has_underline {
                        commands.entity(existing).insert(Underline);
                    }
                    match underline_color {
                        Some(mut underline_color) => {
                            if underline_color.0 != color {
                                underline_color.0 = color;
                            }
                        }
                        None => {
                            commands.entity(existing).insert(UnderlineColor(color));
                        }
                    }
                } else {
                    if has_underline {
                        commands.entity(existing).remove::<Underline>();
                    }
                    if underline_color.is_some() {
                        commands.entity(existing).remove::<UnderlineColor>();
                    }
                }
                // CUP-19: the highlight lives on the selected
                // span's background only, and only while focused.
                match (highlight, span_background.as_mut()) {
                    (Some(expected), Some(background)) => {
                        if background.0 != expected {
                            background.0 = expected;
                        }
                    }
                    (Some(expected), None) => {
                        commands
                            .entity(existing)
                            .insert(TextBackgroundColor(expected));
                    }
                    (None, Some(_)) => {
                        commands.entity(existing).remove::<TextBackgroundColor>();
                    }
                    (None, None) => {}
                }
            } else {
                let mut span_font = TextFont {
                    font_size: FontSize::Px(font_size_dp),
                    ..TextFont::default()
                };
                project_text_font(
                    &mut span_font,
                    &text_style,
                    scale_inputs.bold_text(),
                    scale_inputs.registry(),
                    None,
                );
                let mut spawn = commands.spawn((
                    TextSpan::new(span_text.clone()),
                    span_font,
                    TextColor(color),
                    CupertinoTextFieldValueSpan {
                        owner: marker.owner,
                        kind: *kind,
                    },
                    Pickable::IGNORE,
                    ChildOf(value_entity),
                ));
                if *kind == CupertinoTextFieldSpanKind::Preedit {
                    spawn.insert((Underline, UnderlineColor(color)));
                }
                if let Some(expected) = highlight {
                    spawn.insert(TextBackgroundColor(expected));
                }
            }
        }
        for surplus in existing_spans.iter().skip(desired_spans.len()) {
            commands.entity(*surplus).despawn();
        }
        // WP-5/C04: the value always stays in flow. The placeholder
        // is an absolute underlay on the same slot, so hiding the
        // (empty) value is no longer what keeps the caret at the
        // text start — and the in-flow value is what sizes the slot
        // (its reserved height comes from the stack `min_height`).
        if node.display != Display::Flex {
            node.display = Display::Flex;
        }
    }

    for (placeholder_entity, marker, mut text, mut font, mut spacing, mut node, mut layout) in
        &mut placeholders
    {
        if !dirty_owners.contains(&marker.owner) {
            continue;
        }
        let Ok((_, state, _, is_search, _)) = fields.get(marker.owner) else {
            continue;
        };
        // WP-13: a search field still carrying its builder-default
        // placeholder paints the localized string; an explicitly set
        // placeholder always wins. CUP-F09: the nearest
        // `CupertinoLocalizationScope` governs the subtree.
        let scoped_loc = localization_inputs.resolve(marker.owner);
        let desired_placeholder = effective_placeholder(&state.placeholder, is_search, scoped_loc);
        if text.0 != desired_placeholder {
            desired_placeholder.clone_into(&mut text.0);
        }
        let scoped_theme = scale_inputs.theme_for(placeholder_entity, &theme);
        let text_style = effective_text_style(&scoped_theme.text_theme.text, &scoped_theme);
        let font_size_dp = scaled_size_for_factor(
            text_style.font_size,
            scale_inputs.factor(placeholder_entity, &theme),
        );
        if font.font_size != FontSize::Px(font_size_dp) {
            font.font_size = FontSize::Px(font_size_dp);
        }
        project_text_font(
            font.reborrow(),
            &text_style,
            scale_inputs.bold_text(),
            scale_inputs.registry(),
            None,
        );
        let tracking = LetterSpacing::Px(effective_letter_spacing(
            &text_style,
            scale_inputs.letter_spacing_override(),
        ));
        write_letter_spacing(
            &mut commands,
            placeholder_entity,
            spacing.as_mut(),
            tracking,
        );
        if let Some(layout) = layout.as_mut() {
            let expected = text_justify(
                state.text_align,
                state
                    .resolved_text_direction(scale_inputs.direction_for(placeholder_entity, &theme))
                    .is_rtl(),
            );
            if layout.justify != expected {
                layout.justify = expected;
            }
        }
        // WP-5/C04: visibility only — the placeholder is absolutely
        // positioned in the stack, so toggling it never moves the
        // value or the caret in flow.
        let display_mode =
            if state.has_text() || !state.preedit.is_empty() || state.placeholder.is_empty() {
                Display::None
            } else {
                Display::Flex
            };
        if node.display != display_mode {
            node.display = display_mode;
        }
    }

    // Prefix/suffix overlays follow their visibility modes and their font
    // follows the theme text style at each overlay's resolved subtree
    // scale (C59/C60, WP-3).
    for (prefix_entity, marker, mut node, mut font, mut spacing, glyph) in &mut prefixes {
        if !dirty_owners.contains(&marker.owner) {
            continue;
        }
        let Ok((_, state, _, _, _)) = fields.get(marker.owner) else {
            continue;
        };
        let scoped_theme = scale_inputs.theme_for(prefix_entity, &theme);
        let text_style = effective_text_style(&scoped_theme.text_theme.text, &scoped_theme);
        let font_size_dp = scaled_size_for_factor(
            text_style.font_size,
            scale_inputs.factor(prefix_entity, &theme),
        );
        if font.font_size != FontSize::Px(font_size_dp) {
            font.font_size = FontSize::Px(font_size_dp);
        }
        // A marked icon glyph keeps its font source: the icon-font
        // assigner owns it, and projecting the ambient text style
        // would revert the glyph to the text font. Size and overlay
        // visibility above/below still follow the prefix as usual.
        if glyph.is_none() {
            project_text_font(
                font.reborrow(),
                &text_style,
                scale_inputs.bold_text(),
                scale_inputs.registry(),
                None,
            );
        }
        let tracking = LetterSpacing::Px(effective_letter_spacing(
            &text_style,
            scale_inputs.letter_spacing_override(),
        ));
        write_letter_spacing(&mut commands, prefix_entity, spacing.as_mut(), tracking);
        let display_mode = if state.prefix_visible() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display_mode {
            node.display = display_mode;
        }
    }
    for (suffix_entity, marker, mut node, mut font, mut spacing, glyph) in &mut suffixes {
        if !dirty_owners.contains(&marker.owner) {
            continue;
        }
        let Ok((_, state, _, _, _)) = fields.get(marker.owner) else {
            continue;
        };
        let scoped_theme = scale_inputs.theme_for(suffix_entity, &theme);
        let text_style = effective_text_style(&scoped_theme.text_theme.text, &scoped_theme);
        let font_size_dp = scaled_size_for_factor(
            text_style.font_size,
            scale_inputs.factor(suffix_entity, &theme),
        );
        if font.font_size != FontSize::Px(font_size_dp) {
            font.font_size = FontSize::Px(font_size_dp);
        }
        // Suffix symmetry of the prefix glyph handling above.
        if glyph.is_none() {
            project_text_font(
                font.reborrow(),
                &text_style,
                scale_inputs.bold_text(),
                scale_inputs.registry(),
                None,
            );
        }
        let tracking = LetterSpacing::Px(effective_letter_spacing(
            &text_style,
            scale_inputs.letter_spacing_override(),
        ));
        write_letter_spacing(&mut commands, suffix_entity, spacing.as_mut(), tracking);
        let display_mode = if state.suffix_visible() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display_mode {
            node.display = display_mode;
        }
    }
    // Search icons scale with the text scale; the prefix icon hides at a
    // scaled size of 30+ while focused (Flutter `_kMaxPrefixIconSize`,
    // `search_field.dart:536-538`, C60).
    for (icon_entity, marker, mut node, mut font) in &mut search_icons {
        if !dirty_owners.contains(&marker.owner) {
            continue;
        }
        let Ok((_, state, _, _, _)) = fields.get(marker.owner) else {
            continue;
        };
        let scaled = scaled_size_for_factor(
            marker.item_size_dp,
            scale_inputs.factor(icon_entity, &theme),
        );
        // WP-14/C50: the focused large-text prefix icon shrinks to
        // size 0 (Flutter `size: 0.0` in the icon theme,
        // `search_field.dart:534-539`) instead of leaving layout via
        // `Display::None` — its 6 dp start inset stays reserved.
        let oversized = scaled >= SEARCH_FIELD_MAX_PREFIX_ICON_SIZE_DP;
        let hidden_prefix = marker.prefix && state.focused && oversized;
        let (width, font_size) = if hidden_prefix {
            (Val::Px(0.0), FontSize::Px(0.0))
        } else {
            (Val::Px(scaled), FontSize::Px(scaled))
        };
        if marker.prefix && node.width != width {
            node.width = width;
        }
        if font.font_size != font_size {
            font.font_size = font_size;
        }
        if node.display != Display::Flex {
            node.display = Display::Flex;
        }
    }

    for (button_entity, marker, localized_label, mut node, mut accessibility) in &mut clear_buttons
    {
        if !dirty_owners.contains(&marker.owner) {
            continue;
        }
        let Ok((_, state, _, is_search, _)) = fields.get(marker.owner) else {
            continue;
        };
        let display_mode = if state.effective_clear_button_visible() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display_mode {
            node.display = display_mode;
        }
        // WP-13/CUP-F09: a default-labelled clear button announces the
        // effective (scope-aware) localized string; an explicit builder
        // label is preserved untouched.
        if localized_label && let Some(accessibility) = accessibility.as_mut() {
            let loc = localization_inputs.resolve(marker.owner);
            if accessibility.label.as_deref() != Some(loc.clear_button_label.as_str()) {
                accessibility.label = Some(loc.clear_button_label.clone());
            }
        }
        // WP-16: a plain text field's clear glyph follows the text
        // scale (search-field suffix icons sync via the search-icon
        // pass above, keyed on their stored base size).
        if !is_search && let Ok(children) = clear_icons.children.get(button_entity) {
            for icon_entity in children.iter().copied() {
                let desired = scaled_size_for_factor(
                    TEXT_FIELD_CLEAR_ICON_SIZE_DP,
                    scale_inputs.factor(icon_entity, &theme),
                );
                if let Ok((mut font, _glyph)) = clear_icons.icon_fonts.get_mut(icon_entity) {
                    crate::components::shared::write_font_size_if_changed(&mut font, desired);
                }
            }
        }
    }
}

/// Builder-default search placeholder (see
/// [`CupertinoSearchTextField::new`](super::CupertinoSearchTextField));
/// the sentinel the localization override keys on.
const DEFAULT_SEARCH_PLACEHOLDER: &str = "Search";

/// The placeholder text a field paints: the localized search string
/// while a search field still carries its builder default, else the
/// state's own placeholder (WP-13).
fn effective_placeholder<'a>(
    placeholder: &'a str,
    is_search: bool,
    localizations: &'a CupertinoLocalizations,
) -> &'a str {
    if is_search && placeholder == DEFAULT_SEARCH_PLACEHOLDER {
        &localizations.search_placeholder
    } else {
        placeholder
    }
}

/// Keeps text/search field semantics properties in step with their
/// state (WP-5/A-07; the foundation sync publishes the node).
///
/// Runs only for fields whose [`CupertinoTextFieldState`] changed since
/// the last run (or that have no properties yet — a host-removed
/// properties component is rebuilt with the role its root marker
/// implies: [`Role::SearchInput`] for a search field, [`Role::TextInput`]
/// otherwise).
///
/// Within a run the properties are only rewritten when a field actually
/// diverges, so idle frames stay write-free.
///
/// The label is the explicit `CupertinoTextFieldAccessibilityLabel`
/// when present, else the placeholder; with an explicit label the
/// placeholder is exposed via the `placeholder_text` property.
///
/// The value is the masked display text — secure fields expose one bullet
/// per grapheme cluster and never their secret. Disabled fields gain
/// the disabled flag (the foundation sync drops their actions).
#[allow(
    private_interfaces,
    reason = "the explicit-label marker type is a text-inputs-private detail of this registered system"
)]
pub fn sync_text_field_accessibility_system(
    mut commands: Commands,
    mut localization_inputs: CupertinoLocalizationInputs,
    mut fields: Query<(
        Entity,
        bevy::ecs::change_detection::Ref<CupertinoTextFieldState>,
        Option<&CupertinoTextFieldAccessibilityLabel>,
        Option<&CupertinoSearchTextFieldRoot>,
        Option<&mut SemanticsProperties>,
    )>,
) {
    // The query is unfiltered so a localization resource/scope change
    // can re-derive the search placeholder label; the per-field skip
    // below keeps idle runs write-free (and near-free) exactly like the
    // old `Changed` filter did.
    let loc_changed = localization_inputs.changed();
    for (entity, state_ref, explicit, search_root, node) in &mut fields {
        let changed = state_ref.is_changed() || loc_changed;
        let state = &*state_ref;
        let explicit_label = explicit
            .map(|label| label.0.as_str())
            .filter(|label| !label.is_empty());
        let Some(mut node) = node else {
            let role = if search_root.is_some() {
                Role::SearchInput
            } else {
                Role::TextInput
            };
            commands
                .entity(entity)
                .insert(text_field_semantics(role, state, explicit_label));
            continue;
        };
        if !changed {
            continue;
        }

        // WP-13/CUP-F09: the search field's announced placeholder follows
        // the effective (scope-aware) localizations while it carries the
        // builder default.
        let scoped_loc = localization_inputs.resolve(entity);
        let placeholder =
            effective_placeholder(&state.placeholder, search_root.is_some(), scoped_loc);
        let desired_label =
            explicit_label.or_else(|| (!placeholder.is_empty()).then_some(placeholder));
        if node.label.as_deref() != desired_label {
            node.label = desired_label.map(str::to_owned);
        }
        let desired_placeholder = explicit_label
            .filter(|_| !placeholder.is_empty())
            .map(|_| placeholder);
        if node.placeholder_text.as_deref() != desired_placeholder {
            node.placeholder_text = desired_placeholder.map(str::to_owned);
        }

        // Value: compare without materialising the display string in
        // the common (matching) case. Secure fields match on bullet
        // count/shape only — the secret is never read into the
        // properties (and so never into the published node).
        let value_matches = if state.value.is_empty() {
            node.value.is_none()
        } else if state.secure {
            let len = state.grapheme_len();
            node.value.as_deref().is_some_and(|value| {
                value.chars().count() == len
                    && value.chars().all(|c| c == state.obscuring_character)
            })
        } else {
            node.value.as_deref() == Some(state.value.as_str())
        };
        if !value_matches {
            if state.value.is_empty() {
                node.value = None;
            } else {
                node.value = Some(state.display_text());
            }
        }

        if node.is_disabled() != state.disabled {
            node.disabled = Some(state.disabled);
        }
        if node.read_only != Some(state.read_only) {
            node.read_only = Some(state.read_only);
        }
        // WP-26-3/TXT-09: validation state publishes at runtime —
        // the form-row sync writes `state.error`, and this pass
        // mirrors it onto the node (and clears it again when the
        // error clears).
        let desired_invalid = state.error.as_ref().map(|_| Invalid::True);
        if node.invalid != desired_invalid {
            node.invalid = desired_invalid;
        }
        // WP-9/T28: grapheme geometry over the published display
        // text (bullets for secure fields — lengths describe the
        // bullets AT sees, never the secret), kept in step with the
        // value so `SetTextSelection` positions round-trip.
        let lengths = bevy_ui_foundation::text::grapheme_byte_lengths(&state.display_text());
        let grapheme_len = lengths.len();
        if node.character_lengths != lengths {
            node.character_lengths.clone_from(&lengths);
        }
        let cursor = state.cursor.min(grapheme_len);
        let anchor = state
            .selection_anchor
            .map_or(cursor, |anchor| anchor.min(grapheme_len));
        if node.text_selection != Some((anchor, cursor)) {
            node.text_selection = Some((anchor, cursor));
        }
        // The Focus/text actions are derived by the foundation sync
        // from the role + disabled/read-only flags (WP-5/A-07,
        // WP-9/T28).
    }
}

/// Shrinks every side of `padding` by `delta` (clamped at zero),
/// for the border-inset compensation queued by the surface pass.
fn shrink_padding(padding: &mut UiRect, delta: f32) {
    let shrink = |value: Val| match value {
        Val::Px(px) => Val::Px((px - delta).max(0.0)),
        other => other,
    };
    padding.left = shrink(padding.left);
    padding.right = shrink(padding.right);
    padding.top = shrink(padding.top);
    padding.bottom = shrink(padding.bottom);
}
