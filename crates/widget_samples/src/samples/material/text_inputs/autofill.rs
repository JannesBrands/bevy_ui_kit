//! The autofill section of the Md3TextField sample.

use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy_ui_foundation::{AutofillGroup, AutofillHint, IntoUiElement, Styled, UiText};
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::actions::{Md3ButtonVariant, Md3CommonButton};
use bevy_ui_material::components::text_inputs::{Md3KeyboardType, Md3TextField, Md3TextFieldState};
use bevy_ui_material::core::events::{Activate, Md3TextChanged};

use super::helpers;
use crate::runtime::SampleContext;

/// A login form and a field for a one-time code.
pub(super) fn spawn_autofill(cx: &mut SampleContext<'_, '_, '_>, page: Entity, status: Entity) {
    let section = helpers::section(cx, page, "Autofill");
    helpers::caption(
        cx,
        section,
        "On the web, the on-screen keyboard can offer saved values. After Sign in, the browser can save the login.",
    );
    let row = helpers::row(cx, section);

    let cell = helpers::cell(cx, row, 45.0);
    helpers::caption(cx, cell, "Login · both fields are in one group");
    spawn_login(cx.commands, cx.md3_theme, cell, status);

    let cell = helpers::cell(cx, row, 45.0);
    helpers::caption(cx, cell, "One-time code · for example from an SMS");
    let code = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3TextField::new("Verification code")
            .keyboard_type(Md3KeyboardType::Number)
            .autofill_hints([AutofillHint::OneTimeCode])
            .spawn(parent, theme)
    });
    helpers::observe_text_events(cx, code, status, "Verification code");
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

fn spawn_login(commands: &mut Commands, theme: &Md3Theme, parent: Entity, status: Entity) {
    let group = spawn_group(commands, parent);
    let mut user = group;
    let mut password = group;
    commands
        .entity(group)
        .insert(AutofillGroup)
        .with_children(|group| {
            user = Md3TextField::new("User name")
                .autofill_hints([AutofillHint::Username])
                .spawn(group, theme);
            password = Md3TextField::new("Password")
                .obscure_text(true)
                .autofill_hints([AutofillHint::Password])
                .spawn(group, theme);
        });
    commands.entity(user).observe(
        move |event: On<Md3TextChanged>, mut texts: Query<&mut Text>| {
            let text = format!("User name: \"{}\"", event.value);
            helpers::update_status(&mut texts, status, text);
        },
    );
    commands.entity(password).observe(
        move |event: On<Md3TextChanged>, mut texts: Query<&mut Text>| {
            let text = format!("Login password: {} chars", event.value.chars().count());
            helpers::update_status(&mut texts, status, text);
        },
    );
    let button = Md3CommonButton::new("Sign in")
        .variant(Md3ButtonVariant::Filled)
        .spawn(commands, group, theme);
    commands.entity(button).observe(
        move |_: On<Activate>,
              fields: Query<&Md3TextFieldState>,
              theme: Res<Md3Theme>,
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
    theme: &Md3Theme,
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
    UiText::new(text)
        .size(16.0)
        .color(theme.color_scheme().on_surface)
        .spawn_into(commands, Some(group));
    let button = Md3CommonButton::new("Sign out")
        .variant(Md3ButtonVariant::Tonal)
        .spawn(commands, group, theme);
    commands.entity(button).observe(
        move |_: On<Activate>, theme: Res<Md3Theme>, mut commands: Commands| {
            commands.entity(group).despawn();
            spawn_login(&mut commands, &theme, parent, status);
        },
    );
}
