//! Wheel font sync: projects theme/registry fonts onto pool rows
//! and timer unit labels when the theme, scale, or rows change.

use super::{
    CupertinoThemeData, CupertinoWheelFontStyle, CupertinoWheelItemText, CupertinoWheelLayout,
    CupertinoWheelUnitLabel, Entity, Query, Res, TIMER_PICKER_FONT_MAGNIFICATION,
};
use crate::components::shared::{
    TextScaleInputs, effective_letter_spacing, effective_text_style, project_text_font,
    scaled_size_for_factor, style_binding_color,
};
use crate::foundations::font_registry::CupertinoFontRegistry;
use bevy::ecs::change_detection::DetectChanges as _;
use bevy::ecs::query::{Added, Without};
use bevy::ecs::system::ParamSet;
use bevy::text::{FontSize, FontWeight, LetterSpacing, TextFont};
use bevy_ui_foundation::numeric::non_negative_or;

/// Re-derives wheel row font sizes/weights/tracking from the bound theme
/// styles when any text-scale input changes (WP-16 live text scaling; WP-3
/// subtree gate).
///
/// Idle frames return unless the theme, media query, a subtree scaler, or a
/// scope changed (or was removed). Writes land only on divergence, and the
/// base size always comes from the theme style, never back-computed from a
/// previously scaled size.
///
/// Timer rows re-derive from `pickerTextStyle` magnified by 34/32, date rows
/// from `dateTimePickerTextStyle` — but both stay at scale 1.0 under
/// Flutter's `withNoTextScaling` wrappers (re-audit C-05), while plain-picker
/// rows follow the resolved ambient scale. Timer unit labels keep their fixed
/// 17 pt/w600 base, with tracking inherited from the picker style.
pub(super) fn sync_wheel_fonts_system(
    theme: Res<CupertinoThemeData>,
    registry: Option<Res<CupertinoFontRegistry>>,
    mut scale_inputs: TextScaleInputs<'_, '_>,
    // The row/unit queries and their `Added` gates touch the same
    // components, so they share one ParamSet (sequential borrows).
    mut access: ParamSet<(
        Query<
            (
                Entity,
                &mut CupertinoWheelItemText,
                &mut TextFont,
                Option<&mut LetterSpacing>,
            ),
            Without<CupertinoWheelUnitLabel>,
        >,
        Query<
            (
                Entity,
                &CupertinoWheelUnitLabel,
                &mut TextFont,
                Option<&mut LetterSpacing>,
            ),
            Without<CupertinoWheelItemText>,
        >,
        Query<(), Added<CupertinoWheelItemText>>,
        Query<(), Added<CupertinoWheelUnitLabel>>,
    )>,
    mut layouts: Query<&mut CupertinoWheelLayout>,
) {
    // Rows spawned after the theme settled still carry the spawn
    // placeholder font (`FontSource::default`): their first
    // projection is due on arrival, exactly like the button label
    // sync's added-label gate — otherwise a late-spawned wheel
    // would paint in the ambient default font forever.
    let dirty = scale_inputs.dirty(theme.is_changed(), Some(theme.effective_text_scale()));
    let rows_added = access.p2().iter().next().is_some() || access.p3().iter().next().is_some();
    if !dirty && !rows_added {
        return;
    }
    // WP-26-5 (CUP-F01/F05): rows project the whole effective style
    // (slant/features/variations/font/weight) and the media-query
    // overrides (`boldText`, `letterSpacingOverride`); the marker's
    // base colour follows the scoped style colour so the paint
    // sync's opacity dimming re-derives from it.
    let registry = registry.as_deref();
    let bold_text = scale_inputs.bold_text();
    let letter_override = scale_inputs.letter_spacing_override();
    for (entity, mut item, mut font, spacing) in &mut access.p0() {
        // Flutter wraps every date/timer build in
        // `MediaQuery.withNoTextScaling` (`date_picker.dart:1318,
        // 1761,2104,2941`): date rows stay at their style size and
        // timer rows at style size × 34/32 regardless of the ambient
        // text scale (re-audit C-05). Only plain-picker rows follow
        // the live ambient scale, resolved per row through the
        // subtree scalers/scopes.
        // WP-24-7/CUP-F02: the bound styles resolve through the
        // nearest theme scope snapshot when one governs the row.
        let text_theme = scale_inputs.text_theme_for(entity, &theme);
        let (style, size) = match item.font_style {
            CupertinoWheelFontStyle::Picker => {
                let style = &text_theme.picker;
                (
                    style,
                    scaled_size_for_factor(style.font_size, scale_inputs.factor(entity, &theme)),
                )
            }
            CupertinoWheelFontStyle::DateTimePicker => {
                let style = &text_theme.date_time_picker;
                (style, non_negative_or(style.font_size, 0.0))
            }
            CupertinoWheelFontStyle::TimerPicker => {
                let style = &text_theme.picker;
                (
                    style,
                    non_negative_or(style.font_size, 0.0) * TIMER_PICKER_FONT_MAGNIFICATION,
                )
            }
        };
        if font.font_size != FontSize::Px(size) {
            font.font_size = FontSize::Px(size);
        }
        let scoped_theme = scale_inputs.theme_for(entity, &theme);
        let effective = effective_text_style(style, &scoped_theme);
        project_text_font(font.reborrow(), &effective, bold_text, registry, None);
        let base = style_binding_color(&effective);
        if item.base != base {
            item.base = base;
            // A parked wheel skips its paint pass, so request one.
            if let Ok(mut layout) = layouts.get_mut(item.wheel) {
                layout.paint_primed = false;
            }
        }
        if let Some(mut spacing) = spacing
            && *spacing != LetterSpacing::Px(effective_letter_spacing(&effective, letter_override))
        {
            *spacing = LetterSpacing::Px(effective_letter_spacing(&effective, letter_override));
        }
    }
    // Timer unit labels are explicitly styled at 17 pt
    // (`_kTimerPickerLabelFontSize`, `date_picker.dart:54,2483-2486`)
    // under the same no-text-scaling wrapper: fixed, never scaled.
    let unit_size = 17.0;
    for (unit_entity, _unit, mut font, spacing) in &mut access.p1() {
        // WP-24-7/CUP-F02 + WP-26-5 (CUP-F01/F05): the unit label's
        // slant/features/font/tracking inherit the picker style of
        // the nearest scope governing it (its 17 pt/w600 base stays
        // explicit), with the media overrides applied.
        let scoped_theme = scale_inputs.theme_for(unit_entity, &theme);
        let picker = effective_text_style(&scoped_theme.text_theme.picker, &scoped_theme);
        let unit_spacing = LetterSpacing::Px(effective_letter_spacing(&picker, letter_override));
        if font.font_size != FontSize::Px(unit_size) {
            font.font_size = FontSize::Px(unit_size);
        }
        project_text_font(
            font.reborrow(),
            &picker,
            bold_text,
            registry,
            Some(FontWeight(600)),
        );
        if let Some(mut spacing) = spacing
            && *spacing != unit_spacing
        {
            *spacing = unit_spacing;
        }
    }
}

// ── Paint sync ────────────────────────────────────────────────────────────
