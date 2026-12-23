//! `CUP-X08`: `CupertinoFormRow` (`cupertino-cupertinoformrow`).

use bevy::prelude::*;
use bevy::text::{FontSize, FontWeight};
use bevy_ui_cupertino::{
    CupertinoColors, CupertinoFormRow, CupertinoFormRowRoot, CupertinoFormRowText,
    CupertinoFormRowTextRole, CupertinoFormSection, CupertinoTextChanged, CupertinoTextColor,
    CupertinoTextField, CupertinoThemeData, CupertinoValidatorId,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    spawn_caption, spawn_card, spawn_dark_log_panel, spawn_scroll_body, spawn_text_weighted,
};

/// Marks the live-validated email field so its changes can drive the row
/// helper and error line.
#[derive(Component)]
struct LiveEmailField;

/// Marks the status line that reports whether the live email field is valid.
#[derive(Component)]
struct LiveEmailStatus;

/// Builds the `CUP-X08` page with a live-validating email row and static
/// form row variants.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoFormRow",
        "Build a live-validating form row around a borderless text field and compare helper, validator-error, explicit-error, and custom-padding rows.",
    );
    let _ = cx.commands.add_observer(on_live_email_changed);
    let body = spawn_scroll_body(cx, page);
    let theme = cx.cupertino_theme;

    let live_card = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        live_card,
        "Live validation row · spawn_with_child_slot",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        live_card,
        "The row provides the prefix, end-aligned child slot, and helper line; a borderless CupertinoTextField is spawned into the slot with child_min_height 34 dp. The field flexes to fill the slot, so its text stays start-aligned inside the field (only the slot itself is end-aligned). Type an invalid email and watch the helper swap to a destructive-red error, then fix it to restore the helper.",
    );
    let mut live_field = Entity::PLACEHOLDER;
    let _live_row = CupertinoFormRow::new("")
        .prefix("Email")
        .helper("We never share your address.")
        .child_min_height(34.0)
        .spawn_with_child_slot(cx.commands, live_card, theme, |commands, slot| {
            let field = CupertinoTextField::borderless()
                .flex(true)
                .placeholder("name@example.com")
                .value("jane@example.com")
                .spawn(commands, slot, theme);
            live_field = field;
            field
        });
    cx.commands.entity(live_field).insert(LiveEmailField);
    let status = spawn_dark_log_panel(cx, live_card, "Live status: valid — helper shown");
    cx.commands.entity(status).insert(LiveEmailStatus);

    let _variants = CupertinoFormSection::inset_grouped()
        .header("Form row variants")
        .footer("Helper text uses the theme label colour; errors use destructive red at weight 500 with zero tracking. Explicit errors win over validators.")
        .row(
            CupertinoFormRow::new("Pro")
                .prefix("Plan")
                .helper("Renews monthly. Cancel anytime."),
        )
        .row(
            CupertinoFormRow::new("jane@")
                .prefix("Backup email")
                .validator(|value| {
                    let valid = value
                        .split_once('@')
                        .is_some_and(|(local, domain)| {
                            !local.is_empty() && !domain.is_empty() && domain.contains('.')
                        });
                    if valid {
                        None
                    } else {
                        Some("Enter a valid email address".to_owned())
                    }
                }),
        )
        .row(
            CupertinoFormRow::new("Expired")
                .prefix("License")
                .error("Your license has expired."),
        )
        .row(
            CupertinoFormRow::new("Works on all your devices")
                .prefix("Syncing")
                .helper("Custom padding and a taller child slot demonstrate layout control.")
                .child_min_height(28.0)
                .padding(UiRect::new(
                    Val::Px(20.0),
                    Val::Px(6.0),
                    Val::Px(10.0),
                    Val::Px(10.0),
                )),
        )
        .spawn(cx.commands, body, theme);
}

/// Swaps the live row between helper and error text by validating the email
/// field on each change.
fn on_live_email_changed(
    changed: On<CupertinoTextChanged>,
    fields: Query<&LiveEmailField>,
    parents: Query<&ChildOf>,
    roots: Query<&CupertinoFormRowRoot>,
    children: Query<&Children>,
    theme: Res<CupertinoThemeData>,
    mut row_texts: Query<
        (
            &mut CupertinoFormRowText,
            &mut Text,
            &mut TextColor,
            &mut CupertinoTextColor,
            &mut TextFont,
        ),
        Without<LiveEmailStatus>,
    >,
    mut statuses: Query<&mut Text, With<LiveEmailStatus>>,
) {
    if fields.get(changed.entity).is_err() {
        return;
    }
    let mut current = Some(changed.entity);
    let mut row_root = None;
    for _ in 0..12 {
        let Some(entity) = current else {
            break;
        };
        if roots.get(entity).is_ok() {
            row_root = Some(entity);
            break;
        }
        current = parents.get(entity).ok().map(ChildOf::parent);
    }
    let Some(row_root) = row_root else {
        return;
    };
    let Some(error) = CupertinoValidatorId::Email.validate(&changed.text) else {
        if let Ok(children) = children.get(row_root) {
            for child in children.iter() {
                if let Ok((mut marker, mut text, mut color, mut binding, mut font)) =
                    row_texts.get_mut(child)
                    && matches!(
                        marker.role,
                        CupertinoFormRowTextRole::Helper | CupertinoFormRowTextRole::Error
                    )
                {
                    marker.role = CupertinoFormRowTextRole::Helper;
                    text.0 = "We never share your address.".to_owned();
                    color.0 = theme.resolved_color(&CupertinoColors::LABEL);
                    binding.0 = CupertinoColors::LABEL;
                    font.font_size =
                        FontSize::Px(theme.scaled_font_size(theme.text_theme.text.font_size));
                    font.weight = FontWeight(400);
                }
            }
        }
        for mut status in &mut statuses {
            status.0 = "Live status: valid — helper shown".to_owned();
        }
        return;
    };
    if let Ok(children) = children.get(row_root) {
        for child in children.iter() {
            if let Ok((mut marker, mut text, mut color, mut binding, mut font)) =
                row_texts.get_mut(child)
                && matches!(
                    marker.role,
                    CupertinoFormRowTextRole::Helper | CupertinoFormRowTextRole::Error
                )
            {
                marker.role = CupertinoFormRowTextRole::Error;
                text.0 = error.clone();
                color.0 = theme.resolved_color(&CupertinoColors::DESTRUCTIVE_RED);
                binding.0 = CupertinoColors::DESTRUCTIVE_RED;
                font.weight = FontWeight(500);
            }
        }
    }
    for mut status in &mut statuses {
        status.0 = format!("Live status: invalid — \"{error}\" shown in destructive red");
    }
}
