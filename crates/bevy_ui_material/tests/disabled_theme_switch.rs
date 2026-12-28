//! Disabled colours must follow a runtime theme switch.
//!
//! The disabled-tint solve (`disabled_color`/`srgb_matched_alpha`)
//! produces theme-dependent alphas (light scheme ~0.61 at the nominal
//! 38 %, dark scheme ~0.15), so a disabled widget spawned in one theme
//! and switched to the other must repaint exactly the colours a fresh
//! spawn in the new theme paints. Each case below spawns its widget
//! disabled in one theme, flips `Md3Theme` to the other, settles, then
//! spawns a fresh disabled specimen and compares the whole subtree's
//! paint signature (backgrounds, borders, text/icon colours, image
//! tint, shadows and theme-alpha bindings) in both directions.

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    dead_code,
    missing_docs,
    unreachable_pub
)]

#[allow(
    dead_code,
    missing_docs,
    clippy::expect_used,
    clippy::must_use_candidate,
    clippy::panic,
    clippy::redundant_pub_crate,
    unreachable_pub,
    clippy::unwrap_used
)]
#[path = "common/mod.rs"]
mod common;
use common::{
    current_theme, destinations, spawn_parent, spawn_ui, spawn_widget_frame, test_app,
    test_app_with_communication, tick_n,
};

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::prelude::Node;
use bevy::ui::widget::ImageNode;
use bevy::ui::{BackgroundColor, BorderColor, BoxShadow};
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::foundations::theme::{
    Md3Theme, ThemeBackgroundColor, ThemeBorderColor, ThemeColorAlpha, ThemeIconColor, ThemeMode,
    ThemeTextColor,
};

/// Formats a colour for the signature. Fully transparent paints are
/// normalised to a plain `transparent`: their RGB carries no visual
/// information, and several alpha-0 ripple discs keep their spawn
/// RGB across a theme switch (a pre-existing deviation, verified on
/// enabled menus too — listed in the PR text, not fixed here).
fn fmt_color(color: bevy::color::Color) -> String {
    use bevy::color::Alpha as _;
    if color.alpha() == 0.0 {
        "transparent".to_owned()
    } else {
        format!("{color:?}")
    }
}

/// Depth-first paint signature of a subtree: every concrete colour
/// component (and theme-alpha binding) in traversal order, so two
/// identically built widgets compare equal regardless of entity ids.
fn paint_signature(app: &App, root: Entity) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        let world = app.world();
        let mut parts = Vec::new();
        if let Some(background) = world.get::<BackgroundColor>(entity) {
            parts.push(format!("bg={}", fmt_color(background.0)));
        }
        if let Some(border) = world.get::<BorderColor>(entity) {
            parts.push(format!(
                "border=[{},{},{},{}]",
                fmt_color(border.top),
                fmt_color(border.right),
                fmt_color(border.bottom),
                fmt_color(border.left)
            ));
        }
        if let Some(color) = world.get::<bevy::text::TextColor>(entity) {
            parts.push(format!("text={}", fmt_color(color.0)));
        }
        if let Some(image) = world.get::<ImageNode>(entity) {
            parts.push(format!("image={}", fmt_color(image.color)));
        }
        if let Some(shadow) = world.get::<BoxShadow>(entity)
            && !shadow.0.is_empty()
        {
            let colors: Vec<String> = shadow
                .0
                .iter()
                .map(|s| {
                    format!(
                        "{}@{:?},{:?} spread={:?} blur={:?}",
                        fmt_color(s.color),
                        s.x_offset,
                        s.y_offset,
                        s.spread_radius,
                        s.blur_radius
                    )
                })
                .collect();
            parts.push(format!("shadow=[{}]", colors.join(";")));
        }
        if let Some(alpha) = world.get::<ThemeColorAlpha>(entity) {
            parts.push(format!("theme_alpha={:?}", alpha.get()));
        }
        if let Some(token) = world.get::<ThemeBackgroundColor>(entity) {
            parts.push(format!("theme_bg={:?}", token.0));
        }
        if let Some(token) = world.get::<ThemeBorderColor>(entity) {
            parts.push(format!("theme_border={:?}", token.0));
        }
        if let Some(token) = world.get::<ThemeTextColor>(entity) {
            parts.push(format!("theme_text={:?}", token.0));
        }
        if let Some(token) = world.get::<ThemeIconColor>(entity) {
            parts.push(format!("theme_icon={:?}", token.0));
        }
        out.push(parts.join(" "));
        if let Some(children) = world.get::<Children>(entity) {
            stack.extend(children.iter().rev());
        }
    }
    out
}

fn set_mode(app: &mut App, dark: bool) {
    let mode = if dark {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    app.world_mut().resource_mut::<Md3Theme>().mode = mode;
}

fn settle(app: &mut App) {
    // Cross-fades (slider 75 ms, palettes ~200 ms, snack-bar entrance)
    // must finish before comparing.
    tick_n(app, Duration::from_millis(50), 24);
    app.update();
    tick_n(app, Duration::from_millis(50), 4);
}

/// Spawns `spawn` disabled in one theme, flips to the other, and
/// asserts the switched specimen paints exactly like a fresh spawn
/// in the new theme — in both directions. Failures are collected in
/// `failures` so one run reports every deviating widget.
fn check_theme_switch(
    failures: &mut Vec<String>,
    name: &str,
    app_factory: fn() -> App,
    spawn: fn(&mut App) -> Entity,
) {
    for from_dark in [false, true] {
        let mut app = app_factory();
        set_mode(&mut app, from_dark);
        let existing = spawn(&mut app);
        settle(&mut app);

        set_mode(&mut app, !from_dark);
        settle(&mut app);
        let fresh = spawn(&mut app);
        settle(&mut app);

        let switched = paint_signature(&app, existing);
        let fresh_signature = paint_signature(&app, fresh);
        if switched.len() != fresh_signature.len() {
            failures.push(format!(
                "{name} (from_dark={from_dark}): subtree size changed across the switch ({} vs {})",
                switched.len(),
                fresh_signature.len()
            ));
            continue;
        }
        let mut mismatches = Vec::new();
        for (index, (a, b)) in switched.iter().zip(&fresh_signature).enumerate() {
            if a != b {
                mismatches.push(format!("  [{index}] switched={a}\n      fresh    ={b}"));
            }
        }
        if !mismatches.is_empty() {
            failures.push(format!(
                "{name} (from_dark={from_dark}):\n{}",
                mismatches.join("\n")
            ));
        }
    }
}

fn check(failures: &mut Vec<String>, name: &str, spawn: fn(&mut App) -> Entity) {
    check_theme_switch(failures, name, test_app, spawn);
}

// ── Buttons / groups / chips (disabled-tint solve, PR #286) ──────────

fn spawn_common_button_filled(app: &mut App) -> Entity {
    use bevy_ui_material::components::actions::{Md3ButtonVariant, Md3CommonButton};
    let parent = spawn_parent(app);
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    Md3CommonButton::new("Save")
        .variant(Md3ButtonVariant::Filled)
        .disabled(true)
        .spawn(&mut commands, parent, &theme)
}

fn spawn_common_button_outlined(app: &mut App) -> Entity {
    use bevy_ui_material::components::actions::{Md3ButtonVariant, Md3CommonButton};
    let parent = spawn_parent(app);
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    Md3CommonButton::new("Save")
        .variant(Md3ButtonVariant::Outlined)
        .disabled(true)
        .spawn(&mut commands, parent, &theme)
}

fn spawn_icon_button(app: &mut App) -> Entity {
    use bevy_ui_material::components::actions::Md3IconButton;
    let parent = spawn_parent(app);
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    Md3IconButton::new(Md3IconId::Star)
        .disabled(true)
        .spawn(&mut commands, parent, &theme)
}

fn spawn_toggle_buttons(app: &mut App) -> Entity {
    use bevy_ui_material::components::actions::Md3ToggleButtons;
    let parent = spawn_parent(app);
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    Md3ToggleButtons::new()
        .item("Day")
        .item("Week")
        .selected(0, true)
        .disabled(true)
        .spawn(&mut commands, parent, &theme)
}

fn spawn_segmented(app: &mut App) -> Entity {
    use bevy_ui_material::components::actions::{Md3SegmentedButton, Md3SegmentedButtonState};
    let parent = spawn_parent(app);
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
        .segment("Day")
        .segment("Week")
        .selected([0])
        .disabled(true)
        .spawn(&mut commands, parent, &theme)
}

fn spawn_chip(app: &mut App) -> Entity {
    use bevy_ui_material::components::selection::{Md3Chip, Md3ChipKind};
    let parent = spawn_parent(app);
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    Md3Chip::new("Tag", Md3ChipKind::Filter)
        .disabled()
        .spawn(&mut commands, parent, &theme)
}

// ── Selection toggles (disabled-tint solve, PR #286) ─────────────────

fn spawn_checkbox(app: &mut App) -> Entity {
    use bevy_ui_material::components::selection::Md3Checkbox;
    let parent = spawn_parent(app);
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    Md3Checkbox::checked()
        .disabled()
        .spawn(&mut commands, parent, &theme)
}

fn spawn_switch_on(app: &mut App) -> Entity {
    use bevy_ui_material::components::selection::Md3Switch;
    let parent = spawn_parent(app);
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    Md3Switch::new(true)
        .disabled()
        .spawn(&mut commands, parent, &theme)
}

fn spawn_switch_off(app: &mut App) -> Entity {
    use bevy_ui_material::components::selection::Md3Switch;
    let parent = spawn_parent(app);
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    Md3Switch::new(false)
        .disabled()
        .spawn(&mut commands, parent, &theme)
}

fn spawn_radio(app: &mut App) -> Entity {
    use bevy_ui_material::components::selection::{Md3RadioButton, Md3RadioGroupState};
    let parent = spawn_parent(app);
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    let group = commands
        .spawn((Node::default(), Md3RadioGroupState::new(2)))
        .id();
    Md3RadioButton::new(0)
        .disabled()
        .group(group)
        .spawn(&mut commands, parent, &theme)
}

// ── Text fields / search (disabled-tint solve, PR #286) ──────────────

fn spawn_text_field_filled(app: &mut App) -> Entity {
    use bevy_ui_material::components::text_inputs::Md3TextField;
    spawn_ui(app, |parent, theme| {
        Md3TextField::new("Email")
            .value("a@b.c")
            .disabled(true)
            .spawn(parent, theme)
    })
}

fn spawn_text_field_outlined(app: &mut App) -> Entity {
    use bevy_ui_material::components::text_inputs::{Md3TextField, Md3TextFieldVariant};
    spawn_ui(app, |parent, theme| {
        Md3TextField::new("Email")
            .value("a@b.c")
            .variant(Md3TextFieldVariant::Outlined)
            .disabled(true)
            .spawn(parent, theme)
    })
}

fn spawn_search_bar(app: &mut App) -> Entity {
    use bevy_ui_material::components::text_inputs::Md3Search;
    spawn_ui(app, |parent, theme| {
        Md3Search::new()
            .placeholder("Search")
            .disabled(true)
            .spawn(parent, theme)
    })
}

// ── Slider / menu / dropdowns (remaining-widgets solve) ──────────────

fn spawn_slider_2023(app: &mut App) -> Entity {
    use bevy_ui_material::components::selection::Md3Slider;
    let parent = spawn_parent(app);
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    Md3Slider::new()
        .value(0.25)
        .disabled()
        .spawn(&mut commands, parent, &theme)
}

fn spawn_slider_2024(app: &mut App) -> Entity {
    use bevy_ui_material::components::selection::{Md3Slider, Md3SliderGeneration};
    let parent = spawn_parent(app);
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    Md3Slider::new()
        .value(0.25)
        .generation(Md3SliderGeneration::M2024)
        .disabled()
        .spawn(&mut commands, parent, &theme)
}

fn spawn_menu(app: &mut App) -> Entity {
    use bevy_ui_material::components::selection::{Md3Menu, Md3MenuItem};
    let parent = spawn_parent(app);
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    Md3Menu::new()
        .items([
            Md3MenuItem::new("edit", "Edit"),
            Md3MenuItem::new("delete", "Delete").disabled(),
        ])
        .opened()
        .spawn(&mut commands, parent, &theme)
}

fn spawn_dropdown_menu(app: &mut App) -> Entity {
    use bevy_ui_material::components::selection::{Md3DropdownMenu, Md3MenuItem};
    let parent = spawn_parent(app);
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    Md3DropdownMenu::new("Plain")
        .disabled()
        .items([Md3MenuItem::new("a", "A")])
        .spawn(&mut commands, parent, &theme)
}

fn spawn_dropdown_button(app: &mut App) -> Entity {
    use bevy_ui_material::components::selection::Md3DropdownButton;
    let parent = spawn_parent(app);
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    Md3DropdownButton::new()
        .items(["A"])
        .disabled(true)
        .spawn(&mut commands, parent, &theme)
}

fn spawn_dropdown_form_field(app: &mut App) -> Entity {
    use bevy_ui_material::components::selection::{Md3DropdownMenuFormField, Md3MenuItem};
    let parent = spawn_parent(app);
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    Md3DropdownMenuFormField::new("Locked")
        .items([Md3MenuItem::new("a", "Option A")])
        .selected_index(0)
        .disabled()
        .helper_text("This field cannot be edited")
        .spawn(&mut commands, parent, &theme)
}

// ── Containment (remaining-widgets solve) ────────────────────────────

fn spawn_card(app: &mut App) -> Entity {
    use bevy_ui_material::components::containment::{Md3Card, Md3CardVariant};
    spawn_ui(app, |parent, theme| {
        Md3Card::<()>::new()
            .variant(Md3CardVariant::Outlined)
            .title("Disabled")
            .supporting_text("Not available")
            .disabled(true)
            .spawn(parent, theme)
    })
}

fn spawn_list_item(app: &mut App) -> Entity {
    use bevy_ui_material::components::containment::Md3ListItem;
    spawn_ui(app, |parent, theme| {
        Md3ListItem::<()>::new()
            .headline("Disabled")
            .supporting_text("Not available")
            .disabled(true)
            .spawn(parent, theme)
    })
}

fn spawn_expansion_tile(app: &mut App) -> Entity {
    use bevy_ui_material::components::containment::Md3ExpansionTile;
    spawn_ui(app, |parent, theme| {
        Md3ExpansionTile::new("Disabled")
            .child("Hidden")
            .disabled(true)
            .spawn(parent, theme)
    })
}

fn spawn_stepper(app: &mut App) -> Entity {
    use bevy_ui_material::components::containment::{Md3Step, Md3StepState, Md3Stepper};
    spawn_ui(app, |parent, theme| {
        Md3Stepper::new()
            .step(Md3Step::new("Disabled").state(Md3StepState::Disabled))
            .step(Md3Step::new("Open"))
            .spawn(parent, theme)
    })
}

// ── Communication / actions (remaining-widgets solve) ────────────────

fn spawn_snackbar(app: &mut App) -> Entity {
    use bevy_ui_material::components::communication::feedback::Md3Snackbar;
    spawn_widget_frame(app, |commands, parent, theme| {
        Md3Snackbar::new("Saved")
            .with_action("Undo")
            .action_enabled(false)
            .spawn(commands, parent, theme)
    })
}

fn spawn_fab_menu(app: &mut App) -> Entity {
    use bevy_ui_material::components::actions::Md3FabMenu;
    let parent = spawn_parent(app);
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    Md3FabMenu::new()
        .disabled(true)
        .action(Md3IconId::Edit, "Edit")
        .action(Md3IconId::Delete, "Delete")
        .spawn(&mut commands, parent, &theme)
}

// ── Pickers (remaining-widgets solve) ────────────────────────────────

fn spawn_date_picker(app: &mut App) -> Entity {
    use bevy_ui_material::components::selection::{
        Md3DatePicker, Md3DatePickerMode, Md3DatePickerState,
    };
    use bevy_ui_material::core::events::Md3Date;
    let parent = spawn_parent(app);
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    Md3DatePicker::new(Md3DatePickerState::new_single(
        Md3DatePickerMode::Modal,
        Md3Date::new(2026, 1, 15),
    ))
    .spawn(&mut commands, parent, &theme)
}

fn spawn_time_picker(app: &mut App) -> Entity {
    use bevy_ui_material::components::selection::{Md3TimePicker, Md3TimePickerMode};
    let parent = spawn_parent(app);
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    Md3TimePicker::new(7, 0, true)
        .mode(Md3TimePickerMode::Input)
        .disabled()
        .spawn(&mut commands, parent, &theme)
}

// ── Navigation destinations (remaining-widgets solve) ────────────────

fn disabled_dests() -> Vec<bevy_ui_material::components::navigation::Md3NavigationDestination> {
    let mut dests = destinations(3);
    dests[1] = dests[1].clone().disabled(true);
    dests
}

fn spawn_navigation_bar(app: &mut App) -> Entity {
    use bevy_ui_material::components::navigation::Md3NavigationBar;
    spawn_ui(app, |parent, theme| {
        Md3NavigationBar::new(disabled_dests()).spawn(parent, theme)
    })
}

fn spawn_navigation_rail(app: &mut App) -> Entity {
    use bevy_ui_material::components::navigation::Md3NavigationRail;
    spawn_ui(app, |parent, theme| {
        Md3NavigationRail::new(disabled_dests()).spawn(parent, theme)
    })
}

fn spawn_navigation_drawer(app: &mut App) -> Entity {
    use bevy_ui_material::components::navigation::Md3NavigationDrawer;
    spawn_ui(app, |parent, theme| {
        Md3NavigationDrawer::new(disabled_dests()).spawn(parent, theme)
    })
}

#[test]
fn disabled_widgets_repaint_on_theme_switch() {
    let mut failures = Vec::new();
    // PR #286 widgets.
    check(
        &mut failures,
        "common_button_filled",
        spawn_common_button_filled,
    );
    check(
        &mut failures,
        "common_button_outlined",
        spawn_common_button_outlined,
    );
    check(&mut failures, "icon_button", spawn_icon_button);
    check(&mut failures, "toggle_buttons", spawn_toggle_buttons);
    check(&mut failures, "segmented_button", spawn_segmented);
    check(&mut failures, "chip", spawn_chip);
    check(&mut failures, "checkbox", spawn_checkbox);
    check(&mut failures, "switch_on", spawn_switch_on);
    check(&mut failures, "switch_off", spawn_switch_off);
    check(&mut failures, "radio", spawn_radio);
    check(&mut failures, "text_field_filled", spawn_text_field_filled);
    check(
        &mut failures,
        "text_field_outlined",
        spawn_text_field_outlined,
    );
    check(&mut failures, "search_bar", spawn_search_bar);
    // Remaining widgets.
    check(&mut failures, "slider_2023", spawn_slider_2023);
    check(&mut failures, "slider_2024", spawn_slider_2024);
    check(&mut failures, "menu", spawn_menu);
    check(&mut failures, "dropdown_menu", spawn_dropdown_menu);
    check(&mut failures, "dropdown_button", spawn_dropdown_button);
    check(
        &mut failures,
        "dropdown_form_field",
        spawn_dropdown_form_field,
    );
    check(&mut failures, "card", spawn_card);
    check(&mut failures, "list_item", spawn_list_item);
    check(&mut failures, "expansion_tile", spawn_expansion_tile);
    check(&mut failures, "stepper", spawn_stepper);
    check_theme_switch(
        &mut failures,
        "snackbar",
        test_app_with_communication,
        spawn_snackbar,
    );
    check(&mut failures, "fab_menu", spawn_fab_menu);
    check(&mut failures, "date_picker", spawn_date_picker);
    check(&mut failures, "time_picker", spawn_time_picker);
    check(&mut failures, "navigation_bar", spawn_navigation_bar);
    check(&mut failures, "navigation_rail", spawn_navigation_rail);
    check(&mut failures, "navigation_drawer", spawn_navigation_drawer);
    assert!(
        failures.is_empty(),
        "disabled widgets that did not repaint for the new theme:\n\n{}",
        failures.join("\n\n")
    );
}
