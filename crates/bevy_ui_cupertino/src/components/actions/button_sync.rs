//! Live Dynamic-Type scaling for Cupertino button labels and icons
//! (WP-3, C-03; full style projection WP-26-5, CUP-F01/F02/F05).
//!
//! Flutter rebuilds button text whenever the ambient
//! `MediaQuery.textScaler` changes (`widgets/media_query.dart:325-340`):
//! the label re-derives its size from the bound action text style
//! (`action` 17 pt, `actionSmall` 15 pt for small buttons,
//! `cupertino/button.dart:501-505`), and a subtree
//! `TextScaler.noScaling` (`painting/text_scaler.dart:32`) holds the
//! authored size against a scaled theme. This sync is the ECS
//! equivalent: [`sync_cupertino_button_fonts_system`] re-derives
//! each [`CupertinoButtonLabel`](super::CupertinoButtonLabel)'s
//! `TextFont.font_size` from its marker-selected style base at the
//! entity's resolved factor
//! (`components::shared::resolved_theme_text_scale` — scope
//! snapshot, driven media-query scaler, nearest subtree scaler)
//! whenever any scale input changed, plus on the frame a label is
//! added so a spawn under a `NoScaling` subtree is corrected on
//! the next frame instead of keeping its globally-scaled spawn
//! size. Leading icon glyphs (direct children carrying
//! `CupertinoIconGlyph`) follow at the button's bound size × 1.2,
//! the spawn-time ratio, so label and icon stay in step. That
//! ratio is the button's *explicit* local size — Flutter merges
//! `IconTheme.of(context).copyWith(size: fontSize * 1.2)` over the
//! ambient theme (`cupertino/button.dart:506-511`), so it wins
//! over an ambient `icon_theme.size` (WP-28-1, CUP-F06 precedence
//! `size ?? iconTheme.size`); the scoped icon theme's axes and
//! opacity dimming still apply live. Base sizes and the icon theme
//! resolve through the nearest `CupertinoThemeScope` snapshot when
//! one governs the entity (WP-24-7, CUP-F02). The base
//! size always comes from the theme style, never back-computed
//! from an already-scaled size, so repeated scale changes
//! (1.0 → 2.0 → 1.0) round-trip exactly.
//!
//! WP-26-5 (CUP-F01/F02/F05): each gated pass also projects the
//! *whole* effective bound style — font handle (explicit, else the
//! [`CupertinoFontRegistry`](crate::foundations::font_registry::CupertinoFontRegistry)
//! entry for the style's family name), slant, OpenType features,
//! variable-font axes, weight, and tracking — plus the
//! media-query text overrides (`boldText` → bold weight,
//! `letterSpacingOverride` → tracking,
//! `lineHeightScaleFactorOverride` → line height;
//! `widgets/text.dart:731-750`), the decoration components, and
//! the label colour binding re-derived from the button spec
//! against the scoped theme (variant/disabled/explicit foreground
//! precedence preserved, so a filled button keeps its contrasting
//! colour). Icon children follow the same colour derivation
//! through the scoped icon theme's opacity dimming.
//! Explicit
//! [`CupertinoWidgetContent`](crate::components::content::CupertinoWidgetContent)
//! children carry no label marker and are left alone (their
//! leading-icon children still follow the icon rule, matching the
//! previous fade-system sizing).

use super::{CupertinoButton, CupertinoButtonLabel, CupertinoButtonSize};
use crate::components::shared::{
    TextScaleInputs, effective_letter_spacing, effective_line_height, effective_text_style,
    project_text_color, project_text_font, scaled_size_for_factor, sync_text_style_decorations,
    write_font_size_if_changed,
};
use crate::foundations::font_registry::CupertinoFontRegistry;
use crate::foundations::icons::CupertinoIconGlyph;
use crate::foundations::theme::{CupertinoIconColor, CupertinoTextColor, CupertinoThemeData};
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::Added;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::text::{LetterSpacing, TextColor, TextFont};

/// Re-derives button label and icon fonts from their bound
/// action styles (see the module docs).
///
/// Gated on `TextScaleInputs::dirty` (theme/media/scaler/scope
/// edits and removals) or a freshly added
/// [`CupertinoButtonLabel`]; idle frames return before touching
/// any font. Registered by `CupertinoActionsPlugin` beside the
/// press-fade systems, which no longer own font sizes.
#[allow(
    private_interfaces,
    reason = "the crate-private TextScaleInputs bundle is the WP-3 gate input; hosts register this system through CupertinoActionsPlugin"
)]
#[allow(
    clippy::too_many_lines,
    reason = "one gated pass over label and icon children (WP-26-5 full projection)"
)]
pub fn sync_cupertino_button_fonts_system(
    theme: Option<Res<CupertinoThemeData>>,
    registry: Option<Res<CupertinoFontRegistry>>,
    mut scale_inputs: TextScaleInputs,
    added_labels: Query<(), Added<CupertinoButtonLabel>>,
    buttons: Query<(&CupertinoButton, &Children)>,
    mut fonts: Query<(
        bevy::ecs::entity::Entity,
        Option<&CupertinoButtonLabel>,
        Option<&CupertinoIconGlyph>,
        &mut TextFont,
        Option<&mut LetterSpacing>,
        Option<&mut CupertinoTextColor>,
        Option<&mut TextColor>,
        Option<&mut CupertinoIconColor>,
    )>,
    mut commands: Commands,
) {
    let label_added = added_labels.iter().next().is_some();
    let theme_changed = theme.as_ref().is_some_and(DetectChanges::is_changed);
    // The removal stores drain even without a theme resource (the
    // fade system's optional-theme host shape); a later theme
    // insert dues the pass through `theme_changed` then.
    let theme_factor = theme
        .as_deref()
        .map(CupertinoThemeData::effective_text_scale);
    let dirty = scale_inputs.dirty(theme_changed, theme_factor);
    let Some(theme) = theme.as_deref() else {
        return;
    };
    if !dirty && !label_added {
        return;
    }
    let registry = registry.as_deref();
    let bold_text = scale_inputs.bold_text();
    let letter_override = scale_inputs.letter_spacing_override();
    let line_override = scale_inputs.line_height_override();
    for (button, children) in &buttons {
        for child in children.iter().copied() {
            let Ok((
                entity,
                label,
                icon,
                mut font,
                mut spacing,
                mut text_binding,
                mut text_color,
                mut icon_binding,
            )) = fonts.get_mut(child)
            else {
                continue;
            };
            // WP-24-7/CUP-F02: the bound styles (action size, icon
            // theme) come from the nearest `CupertinoThemeScope`
            // snapshot when one governs this label/icon, else the
            // global theme — Flutter's `CupertinoTheme.of` text
            // theme (`cupertino/theme.dart:69-73`), not the resource alone.
            let text_theme = scale_inputs.text_theme_for(entity, theme);
            let icon_theme = scale_inputs.icon_theme_for(entity, theme);
            let scoped_theme = scale_inputs.theme_for(entity, theme);
            let style_for = |size: CupertinoButtonSize| match size {
                CupertinoButtonSize::Small => &text_theme.action_small,
                CupertinoButtonSize::Medium | CupertinoButtonSize::Large => &text_theme.action,
            };
            let factor = scale_inputs.factor(entity, theme);
            match (label, icon) {
                (Some(label), _) => {
                    let raw_style = style_for(label.size);
                    let style = effective_text_style(raw_style, &scoped_theme);
                    let size = scaled_size_for_factor(style.font_size, factor);
                    write_font_size_if_changed(&mut font, size);
                    project_text_font(&mut font, &style, bold_text, registry, None);
                    let tracking =
                        LetterSpacing::Px(effective_letter_spacing(&style, letter_override));
                    match spacing.as_deref_mut() {
                        Some(spacing_mut) => *spacing_mut = tracking,
                        None => {
                            commands.entity(entity).try_insert(tracking);
                        }
                    }
                    // The button foreground is always derived from
                    // the button spec (variant/disabled/explicit),
                    // resolved against the scoped snapshot — never
                    // the action style's own colour directly.
                    let foreground = button.resolved_foreground(&scoped_theme);
                    if let (Some(binding), Some(color)) =
                        (text_binding.as_deref_mut(), text_color.as_deref_mut())
                    {
                        project_text_color(binding, color, foreground, &scoped_theme);
                    }
                    let line_height = effective_line_height(&style, line_override);
                    sync_text_style_decorations(
                        &mut commands,
                        entity,
                        &style,
                        &scoped_theme,
                        line_height,
                    );
                }
                (None, Some(_)) => {
                    // The button's local explicit size (bound size
                    // × 1.2, Flutter's `copyWith(size:)` in
                    // `button.dart:506-511`) wins over the ambient
                    // `icon_theme.size` (WP-28-1/CUP-F06); it rides
                    // the label's resolved factor like the spawn
                    // ratio it derives from.
                    let size =
                        scaled_size_for_factor(style_for(button.size).font_size, factor) * 1.2;
                    write_font_size_if_changed(&mut font, size);
                    let variations = icon_theme.font_variations();
                    if font.font_variations != variations {
                        font.font_variations = variations;
                    }
                    let foreground = button.resolved_foreground(&scoped_theme);
                    let dimmed = icon_theme.dimmed_color(foreground);
                    if let (Some(binding), Some(color)) =
                        (icon_binding.as_deref_mut(), text_color.as_deref_mut())
                    {
                        let resolved = scoped_theme.resolved_color(&dimmed);
                        if binding.0 != dimmed {
                            binding.0 = dimmed;
                        }
                        if color.0 != resolved {
                            color.0 = resolved;
                        }
                    }
                }
                (None, None) => {}
            }
        }
    }
}
