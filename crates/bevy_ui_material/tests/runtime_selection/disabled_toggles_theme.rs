use super::common::{current_theme, root, test_app};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::prelude::Node;

use bevy_ui_material::components::selection::{
    Md3Checkbox, Md3RadioButton, Md3RadioGroupState, Md3Switch,
};

/// Depth-first paint signature of a toggle subtree: every concrete colour
/// component in traversal order, so two identically built widgets compare
/// equal regardless of entity ids.
fn paint_signature(app: &App, root: Entity) -> Vec<String> {
    use bevy::ecs::hierarchy::Children;
    use bevy::ui::BackgroundColor;
    use bevy_ui_material::foundations::theme::ThemeBackgroundColor;

    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        let world = app.world();
        let mut parts = Vec::new();
        if let Some(background) = world.get::<BackgroundColor>(entity) {
            parts.push(format!("bg={:?}", background.0));
        }
        if let Some(border) = world.get::<bevy::ui::BorderColor>(entity) {
            parts.push(format!(
                "border={:?}",
                (border.top, border.right, border.bottom, border.left)
            ));
        }
        if let Some(color) = world.get::<bevy::text::TextColor>(entity) {
            parts.push(format!("text={:?}", color.0));
        }
        if let Some(token) = world.get::<ThemeBackgroundColor>(entity) {
            parts.push(format!("theme_bg={:?}", token.0));
        }
        out.push(parts.join(" "));
        if let Some(children) = world.get::<Children>(entity) {
            stack.extend(children.iter().rev());
        }
    }
    out
}

/// Issue #29: disabled checkboxes, switches and radio buttons follow a theme
/// change like enabled ones. Their syncs wrote fixed colours and dropped the
/// theme bindings, but only reacted to widget-state changes, so after a mode
/// switch a disabled control kept the old palette while a freshly spawned
/// one painted the new one.
#[test]
fn disabled_toggles_repaint_after_a_theme_change() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let (checkbox, switch, group, radio) = {
        let mut commands = app.world_mut().commands();
        let checkbox = Md3Checkbox::new()
            .disabled()
            .spawn(&mut commands, parent, &theme);
        let switch = Md3Switch::new(true)
            .disabled()
            .spawn(&mut commands, parent, &theme);
        let group = commands
            .spawn((Node::default(), Md3RadioGroupState::new(2)))
            .id();
        let radio =
            Md3RadioButton::new(0)
                .disabled()
                .group(group)
                .spawn(&mut commands, parent, &theme);
        (checkbox, switch, group, radio)
    };
    app.update();

    // Switch to the dark scheme: the painted disabled palette must follow.
    app.world_mut()
        .resource_mut::<bevy_ui_material::Md3Theme>()
        .system_is_dark = true;
    app.update();
    app.update();

    let theme = current_theme(&app);
    assert!(theme.color_scheme().is_dark, "theme is dark now");
    let (fresh_checkbox, fresh_switch, fresh_group, fresh_radio) = {
        let mut commands = app.world_mut().commands();
        let checkbox = Md3Checkbox::new()
            .disabled()
            .spawn(&mut commands, parent, &theme);
        let switch = Md3Switch::new(true)
            .disabled()
            .spawn(&mut commands, parent, &theme);
        let group = commands
            .spawn((Node::default(), Md3RadioGroupState::new(2)))
            .id();
        let radio =
            Md3RadioButton::new(0)
                .disabled()
                .group(group)
                .spawn(&mut commands, parent, &theme);
        (checkbox, switch, group, radio)
    };
    app.update();
    let _ = (group, fresh_group);

    for (existing, fresh, name) in [
        (checkbox, fresh_checkbox, "checkbox"),
        (switch, fresh_switch, "switch"),
        (radio, fresh_radio, "radio"),
    ] {
        assert_eq!(
            paint_signature(&app, existing),
            paint_signature(&app, fresh),
            "{name}: a disabled control must repaint for the new theme"
        );
    }
}
