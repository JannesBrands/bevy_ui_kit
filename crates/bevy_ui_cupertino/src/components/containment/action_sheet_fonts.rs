//! Action-sheet font sync: binds the registry font onto content
//! texts and action labels, split from [`super::action_sheet`]
//! for the file-size limit.

use super::action_sheet::{
    ACTION_SHEET_ACTION_PRESSED_COLOR, ACTION_SHEET_ACTIONS_SECTION_MIN_HEIGHT_DP,
    ACTION_SHEET_BACKGROUND_COLOR, ACTION_SHEET_CONTENT_TEXT_COLOR,
    ACTION_SHEET_DIVIDER_THICKNESS_DP,
};
use super::action_sheet::{
    ACTION_SHEET_CONTENT_FONT_SIZE, CupertinoActionSheetActionLabel, CupertinoActionSheetText,
};
use super::shared::{
    bind_registry_font, modal_dimmed_scaffold, solved_against_backdrop_exact,
    solved_pressed_over_surface,
};
use crate::foundations::colors::CupertinoDynamicColor;
use crate::foundations::font_registry::CupertinoFontRegistry;
use crate::foundations::text_theme::{
    CUPERTINO_SYSTEM_DISPLAY_FONT_FAMILY, CUPERTINO_SYSTEM_TEXT_FONT_FAMILY,
};
use crate::foundations::theme::{CupertinoTextStyle, CupertinoThemeData};
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::query::{Added, With, Without};
use bevy::ecs::system::{Query, Res};
use bevy::text::{FontWeight, TextFont};

/// The action-sheet content text style (`_kActionSheetContentStyle`,
/// `cupertino/dialog.dart:74-82`): 13 pt in `CupertinoSystemText`
/// (the theme text style family it inherits), semibold or regular by
/// sibling presence (`cupertino/dialog.dart:1210-1216`).
pub(super) const fn action_sheet_content_style(semibold: bool) -> CupertinoTextStyle {
    CupertinoTextStyle::new(
        ACTION_SHEET_CONTENT_FONT_SIZE,
        if semibold {
            FontWeight::SEMIBOLD.0
        } else {
            FontWeight::NORMAL.0
        },
        0.0,
    )
    .with_font_family_name(CUPERTINO_SYSTEM_TEXT_FONT_FAMILY)
}

/// The action-sheet action text style (`_kActionSheetActionStyle`,
/// `cupertino/dialog.dart:67-73`): 17 pt regular before the
/// `_buttonFontSize` adjustment, no letter-spacing term, in
/// `CupertinoSystemDisplay`.
pub(super) const fn action_sheet_action_style() -> CupertinoTextStyle {
    CupertinoTextStyle::new(17.0, FontWeight::NORMAL.0, 0.0)
        .with_font_family_name(CUPERTINO_SYSTEM_DISPLAY_FONT_FAMILY)
}

/// Binds the registry font onto action-sheet title/message texts
/// and action labels.
///
/// Spawns cannot reach the
/// [`CupertinoFontRegistry`](crate::foundations::font_registry::CupertinoFontRegistry)
/// resource, so a sheet spawned after the registry landed (for
/// example by an activation observer) keeps Bevy's ambient font
/// until this sync runs. Action labels bind the
/// `CupertinoSystemDisplay` family of `_kActionSheetActionStyle`
/// (`cupertino/dialog.dart:67-73`); contents bind
/// `CupertinoSystemText`. Gated on added texts/labels or a
/// theme/registry change; idle frames return before touching any
/// font, and writes land only on a difference.
#[allow(
    clippy::too_many_arguments,
    reason = "the gated pass mirrors the other font syncs' parameter sets"
)]
pub fn sync_cupertino_action_sheet_fonts_system(
    theme: Option<Res<CupertinoThemeData>>,
    registry: Option<Res<CupertinoFontRegistry>>,
    added_texts: Query<(), Added<CupertinoActionSheetText>>,
    added_labels: Query<(), Added<CupertinoActionSheetActionLabel>>,
    mut texts: Query<
        (&CupertinoActionSheetText, &mut TextFont),
        Without<CupertinoActionSheetActionLabel>,
    >,
    mut labels: Query<
        &mut TextFont,
        (
            With<CupertinoActionSheetActionLabel>,
            Without<CupertinoActionSheetText>,
        ),
    >,
) {
    let registry_changed = registry.as_ref().is_some_and(DetectChanges::is_changed);
    let theme_changed = theme.as_ref().is_some_and(DetectChanges::is_changed);
    if !theme_changed
        && !registry_changed
        && added_texts.iter().next().is_none()
        && added_labels.iter().next().is_none()
    {
        return;
    }
    let Some(theme) = theme else {
        return;
    };
    let registry = registry.as_deref();
    for (_text, mut font) in &mut texts {
        let style = action_sheet_content_style(false);
        bind_registry_font(&mut font, &style, &theme, registry);
    }
    let label_style = action_sheet_action_style();
    for mut font in &mut labels {
        bind_registry_font(&mut font, &label_style, &theme, registry);
    }
}

/// The sheet fill and content-text colours exact-solved against
/// the barrier-dimmed scaffold (the translucent sheet blends over
/// the dimmed page in Flutter's sRGB compositing; the content ink
/// measured ~30% pale unsolved). Returns `(background, content)`.
pub(super) fn solved_sheet_colors(
    theme: &CupertinoThemeData,
    inline_preview: bool,
) -> (CupertinoDynamicColor, CupertinoDynamicColor) {
    let dimmed = modal_dimmed_scaffold(theme, inline_preview);
    let background = solved_against_backdrop_exact(&ACTION_SHEET_BACKGROUND_COLOR, &dimmed);
    let effective = background.blend_over(dimmed);
    let content = solved_against_backdrop_exact(&ACTION_SHEET_CONTENT_TEXT_COLOR, &effective);
    (background, content)
}

/// The `_buttonFontSize` result at text scale 1 (21 pt).
///
/// Flutter's table (`cupertino/dialog.dart:1542-1559`) maps the
/// scaled body size to 21 pt at scale 1 (body 17) — see
/// [`action_sheet_button_font_size`]. Larger scales follow the
/// piecewise table instead of scaling this constant linearly.
pub const ACTION_SHEET_ACTION_FONT_SIZE: f32 = 21.0;

/// Base term of the action-sheet button's vertical padding
/// (`_kActionSheetButtonVerticalPaddingBase`, 1.8;
/// `cupertino/dialog.dart:113`).
pub const ACTION_SHEET_BUTTON_VERTICAL_PADDING_BASE_DP: f32 = 1.8;

/// Factor of the scaled button font size in the vertical padding.
///
/// `_kActionSheetButtonVerticalPaddingFactor` (0.4,
/// `cupertino/dialog.dart:112`): the padding is `1.8 + fontSize * 0.4`,
/// i.e. 10.2 dp at scale 1 (`cupertino/dialog.dart:1583-1585`).
pub const ACTION_SHEET_BUTTON_VERTICAL_PADDING_FACTOR: f32 = 0.4;

/// Flutter's `_buttonFontSize` table for a scaled body size.
///
/// (`cupertino/dialog.dart:1542-1559`): the button font size including
/// the text-scale effect, piecewise-linear between the observed
/// native sizes (body 17 -> button 21, 19 -> 23, 21 -> 24, 24 -> 24,
/// beyond that the body size itself).
#[must_use]
pub fn action_sheet_button_font_size(context_body_size: f32) -> f32 {
    if !context_body_size.is_finite() {
        return ACTION_SHEET_ACTION_FONT_SIZE;
    }
    if context_body_size <= 17.0 {
        21.0
    } else if context_body_size <= 19.0 {
        // lerp(21, 23, (body - 17) / 2)
        (context_body_size - 17.0).mul_add(1.0, 21.0)
    } else if context_body_size <= 21.0 {
        // lerp(23, 24, (body - 19) / 2)
        (context_body_size - 19.0).mul_add(0.5, 23.0)
    } else if context_body_size <= 24.0 {
        24.0
    } else {
        context_body_size
    }
}

/// The scaled action-sheet button font size for `theme`.
///
/// Flutter feeds `_buttonFontSize` the body size scaled from the 17 pt
/// `large` reference (`cupertino/dialog.dart:1565-1569`), which is the
/// theme's `scaled_font_size(17.0)`.
#[must_use]
pub fn action_sheet_button_font_size_for_theme(theme: &CupertinoThemeData) -> f32 {
    action_sheet_button_font_size(theme.scaled_font_size(17.0))
}

/// The main-card pressed fill solved onto the painted sheet
/// surface: Flutter replaces the row background over the bare
/// dimmed backdrop (0xCAE0E0E0 over 204 grey lands at 220);
/// over the sheet surface the same paint would land at 228.
pub(super) fn solved_sheet_pressed_color(
    theme: &CupertinoThemeData,
    inline_preview: bool,
) -> CupertinoDynamicColor {
    let dimmed = modal_dimmed_scaffold(theme, inline_preview);
    let (sheet_background, _content) = solved_sheet_colors(theme, inline_preview);
    let surface_backdrop = sheet_background.blend_over(dimmed);
    solved_pressed_over_surface(
        &ACTION_SHEET_ACTION_PRESSED_COLOR,
        &dimmed,
        &surface_backdrop,
    )
}
/// Effective actions-section floor for an intrinsic actions height.
///
/// `min(84.3, intrinsic)`: the 84 dp minimum plus the 0.3 dp divider
/// (`cupertino/dialog.dart:1950,2705-2706`). A single short action
/// therefore keeps its intrinsic height instead of being stretched
/// to the unconditional 84 dp.
#[must_use]
pub fn action_sheet_actions_min_height_dp(intrinsic_height_dp: f32) -> f32 {
    if !intrinsic_height_dp.is_finite() || intrinsic_height_dp <= 0.0 {
        return 0.0;
    }
    (ACTION_SHEET_ACTIONS_SECTION_MIN_HEIGHT_DP + ACTION_SHEET_DIVIDER_THICKNESS_DP)
        .min(intrinsic_height_dp)
}
