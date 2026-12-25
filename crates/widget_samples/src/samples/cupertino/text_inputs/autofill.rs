//! The autofill section of the `CupertinoTextField` sample.

use bevy::prelude::*;
use bevy_ui_cupertino::components::text_inputs::CupertinoKeyboardType;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoButton, CupertinoButtonSize, CupertinoColors,
    CupertinoTextChanged, CupertinoTextColor, CupertinoTextField, CupertinoTextFieldState,
    CupertinoThemeData,
};
use bevy_ui_foundation::{AutofillGroup, AutofillHint};

use crate::runtime::SampleContext;

use super::common::{
    spawn_caption, spawn_card, spawn_cell, spawn_split_row, spawn_text, spawn_text_weighted,
    update_status,
};

/// A login form and a field for a one-time code.
pub(super) fn spawn_autofill(cx: &mut SampleContext<'_, '_, '_>, body: Entity, status: Entity) {
    let card = spawn_card(cx, body);
    spawn_text_weighted(cx, card, "Autofill", 14.0, 600, CupertinoColors::LABEL);
    spawn_caption(
        cx,
        card,
        "On the web, the on-screen keyboard can offer saved values. After Sign In, the browser can save the login.",
    );
    let row = spawn_split_row(cx, card, 14.0);

    let cell = spawn_cell(cx, row);
    spawn_text(cx, cell, "Login in one group", 13.0, CupertinoColors::LABEL);
    spawn_login(cx.commands, cx.cupertino_theme, cell, status);

    let cell = spawn_cell(cx, row);
    spawn_text(cx, cell, "One-time code", 13.0, CupertinoColors::LABEL);
    let code = CupertinoTextField::new()
        .placeholder("Verification code")
        .keyboard_type(CupertinoKeyboardType::Number)
        .autofill_hints([AutofillHint::OneTimeCode])
        .border_width(1.0)
        .accessibility_label("Verification code")
        .spawn(cx.commands, cell, cx.cupertino_theme);
    cx.commands.entity(code).observe(
        move |event: On<CupertinoTextChanged>, mut texts: Query<&mut Text>| {
            let text = format!("Verification code: \"{}\"", event.text);
            update_status(&mut texts, status, text);
        },
    );
}

/// Spawns a column under `parent`. It is despawned as a whole.
fn spawn_group(commands: &mut Commands, parent: Entity) -> Entity {
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                row_gap: Val::Px(8.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

fn spawn_login(
    commands: &mut Commands,
    theme: &CupertinoThemeData,
    parent: Entity,
    status: Entity,
) {
    let group = spawn_group(commands, parent);
    commands.entity(group).insert(AutofillGroup);
    let user = CupertinoTextField::new()
        .placeholder("User name")
        .autofill_hints([AutofillHint::Username])
        .border_width(1.0)
        .accessibility_label("User name")
        .spawn(commands, group, theme);
    let password = CupertinoTextField::new()
        .placeholder("Password")
        .secure(true)
        .autofill_hints([AutofillHint::Password])
        .border_width(1.0)
        .accessibility_label("Login password")
        .spawn(commands, group, theme);
    commands.entity(user).observe(
        move |event: On<CupertinoTextChanged>, mut texts: Query<&mut Text>| {
            let text = format!("User name: \"{}\"", event.text);
            update_status(&mut texts, status, text);
        },
    );
    commands.entity(password).observe(
        move |event: On<CupertinoTextChanged>, mut texts: Query<&mut Text>| {
            let text = format!("Login password: {} chars", event.text.chars().count());
            update_status(&mut texts, status, text);
        },
    );
    let button = CupertinoButton::filled("Sign In")
        .size(CupertinoButtonSize::Medium)
        .spawn(commands, group, theme);
    commands.entity(button).observe(
        move |_: On<CupertinoActivated>,
              fields: Query<&CupertinoTextFieldState>,
              theme: Res<CupertinoThemeData>,
              mut commands: Commands| {
            let name = fields.get(user).map_or("", |state| state.value.as_str());
            // Without the group, the browser offers to save the values.
            commands.entity(group).despawn();
            spawn_account(&mut commands, &theme, parent, status, name);
        },
    );
}

fn spawn_account(
    commands: &mut Commands,
    theme: &CupertinoThemeData,
    parent: Entity,
    status: Entity,
    name: &str,
) {
    let group = spawn_group(commands, parent);
    let text = if name.is_empty() {
        "Signed in".to_owned()
    } else {
        format!("Signed in as {name}")
    };
    commands.spawn((
        Text::new(text),
        TextFont::from_font_size(theme.scaled_font_size(16.0)),
        TextColor(theme.resolved_color(&CupertinoColors::LABEL)),
        CupertinoTextColor(CupertinoColors::LABEL),
        ChildOf(group),
    ));
    let button = CupertinoButton::tinted("Sign Out")
        .size(CupertinoButtonSize::Medium)
        .spawn(commands, group, theme);
    commands.entity(button).observe(
        move |_: On<CupertinoActivated>, theme: Res<CupertinoThemeData>, mut commands: Commands| {
            commands.entity(group).despawn();
            spawn_login(&mut commands, &theme, parent, status);
        },
    );
}
