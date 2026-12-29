//! Alert-dialog font sync: binds the registry font onto title,
//! content and action-label texts (spawns cannot reach the
//! registry resource), split from [`super::dialog`] for the
//! file-size limit.

use super::dialog::{
    CupertinoAlertDialogText, CupertinoAlertDialogTextRole, CupertinoDialogActionButton,
    CupertinoDialogActionLabel, DIALOG_ACTION_FONT_SIZE, DIALOG_CONTENT_FONT_SIZE,
    DIALOG_CONTENT_LINE_HEIGHT_FACTOR, DIALOG_SURFACE_COLOR, DIALOG_TITLE_FONT_SIZE,
    DIALOG_TITLE_LINE_HEIGHT_FACTOR,
};
use super::modal_slide::ModalActionDividerColors;
use super::shared::{
    bind_registry_font, modal_dimmed_scaffold, saturated_modal_backdrop,
    solved_dialog_surface_color,
};
use crate::foundations::colors::CupertinoColors;
use crate::foundations::font_registry::CupertinoFontRegistry;
use crate::foundations::text_theme::CUPERTINO_SYSTEM_TEXT_FONT_FAMILY;
use crate::foundations::theme::{CupertinoTextStyle, CupertinoThemeData};
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::{Added, With, Without};
use bevy::ecs::system::{Query, Res};
use bevy::text::{FontWeight, TextFont};

/// The alert title text style (`_kCupertinoDialogTitleStyle`,
/// `cupertino/dialog.dart:38-46`): 17 pt semibold in
/// `CupertinoSystemText`, which the font sync resolves through the
/// registry.
pub(super) const fn dialog_title_style() -> CupertinoTextStyle {
    CupertinoTextStyle::new(
        DIALOG_TITLE_FONT_SIZE,
        FontWeight::SEMIBOLD.0,
        super::shared::DIALOG_TITLE_LETTER_SPACING_DP,
    )
    .with_line_height(DIALOG_TITLE_LINE_HEIGHT_FACTOR)
    .with_font_family_name(CUPERTINO_SYSTEM_TEXT_FONT_FAMILY)
}

/// The alert content text style (`_kCupertinoDialogContentStyle`,
/// `cupertino/dialog.dart:48-56`): 13 pt regular in
/// `CupertinoSystemText`.
pub(super) const fn dialog_content_style() -> CupertinoTextStyle {
    CupertinoTextStyle::new(
        DIALOG_CONTENT_FONT_SIZE,
        FontWeight::NORMAL.0,
        super::shared::DIALOG_CONTENT_LETTER_SPACING_DP,
    )
    .with_line_height(DIALOG_CONTENT_LINE_HEIGHT_FACTOR)
    .with_font_family_name(CUPERTINO_SYSTEM_TEXT_FONT_FAMILY)
}

/// The alert action text style (`_kCupertinoDialogActionStyle`,
/// `cupertino/dialog.dart:58-65`): 16.8 pt regular, no
/// letter-spacing term, in `CupertinoSystemText`.
pub(super) const fn dialog_action_style() -> CupertinoTextStyle {
    CupertinoTextStyle::new(DIALOG_ACTION_FONT_SIZE, FontWeight::NORMAL.0, 0.0)
        .with_font_family_name(CUPERTINO_SYSTEM_TEXT_FONT_FAMILY)
}

/// Binds the registry font onto alert-dialog title/content texts
/// and action labels.
///
/// Spawns cannot reach the
/// [`CupertinoFontRegistry`](crate::foundations::font_registry::CupertinoFontRegistry)
/// resource, so a dialog spawned after the registry landed (for
/// example by an activation observer) keeps Bevy's ambient font
/// until this sync runs. Gated on added texts/labels or a
/// theme/registry change; idle frames return before touching any
/// font, and writes land only on a difference.
#[allow(
    clippy::too_many_arguments,
    reason = "the gated pass mirrors the other font syncs' parameter sets"
)]
pub fn sync_cupertino_dialog_fonts_system(
    theme: Option<Res<CupertinoThemeData>>,
    registry: Option<Res<CupertinoFontRegistry>>,
    added_texts: Query<(), Added<CupertinoAlertDialogText>>,
    added_labels: Query<(), Added<CupertinoDialogActionLabel>>,
    mut texts: Query<
        (&CupertinoAlertDialogText, &mut TextFont),
        Without<CupertinoDialogActionLabel>,
    >,
    mut labels: Query<
        (&mut TextFont, &ChildOf),
        (
            With<CupertinoDialogActionLabel>,
            Without<CupertinoAlertDialogText>,
        ),
    >,
    buttons: Query<&CupertinoDialogActionButton>,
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
    for (text, mut font) in &mut texts {
        let style = match text.role {
            CupertinoAlertDialogTextRole::Title => dialog_title_style(),
            CupertinoAlertDialogTextRole::Content => dialog_content_style(),
        };
        bind_registry_font(&mut font, &style, &theme, registry);
    }
    for (mut font, parent) in &mut labels {
        let mut style = dialog_action_style();
        if buttons
            .get(parent.parent())
            .is_ok_and(|button| button.is_default_action)
        {
            style.font_weight = FontWeight::SEMIBOLD.0;
        }
        bind_registry_font(&mut font, &style, &theme, registry);
    }
}

/// The divider colours of an alert dialog (separator over the
/// dialog surface, saturated backdrop), for the action dividers
/// and the actions container's top rule.
pub(super) fn dialog_divider_colors(
    theme: &CupertinoThemeData,
    inline_preview: bool,
) -> ModalActionDividerColors {
    ModalActionDividerColors {
        normal: CupertinoColors::SEPARATOR,
        hidden: DIALOG_SURFACE_COLOR,
        surface_backdrop: solved_dialog_surface_color(theme, inline_preview)
            .blend_over(modal_dimmed_scaffold(theme, inline_preview)),
        backdrop: saturated_modal_backdrop(theme, inline_preview),
    }
}
