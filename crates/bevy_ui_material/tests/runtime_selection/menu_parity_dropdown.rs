//! Dropdown-menu parity tests split out of `menu_parity` for the LOC
//! limit: intrinsic field width, the field-tap focus model, and the
//! popup trigger tooltip dismiss on press.

use super::common::shared::seed_rect;
use super::common::{
    activate, children_of, current_theme, hit_data, pointer, press_pointer, root, test_app,
    test_app_with_step,
};
use super::descendants;

use std::time::Duration;

use bevy::color::Alpha as _;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::{Node, Vec2};
use bevy::ui::Val;
use bevy_ui_material::core::assets::Md3ButtonIcon;

use bevy_ui_material::MenuItem as UiMenuItem;
use bevy_ui_material::components::selection::{
    Md3DropdownMenu, Md3DropdownMenuState, Md3MenuItem, Md3MenuState, Md3PopupMenuButton,
};

#[test]
fn dropdown_menu_intrinsic_width_measures_strip_plus_icons() {
    // Flutter `width: null` sizes the field intrinsically: widest
    // entry/label + trailing icon box (56) + leading box (16), floored
    // at 112 dp. An explicit builder width keeps winning.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Fruit")
            .items([
                Md3MenuItem::new("apple", "Apple"),
                Md3MenuItem::new("banana", "Banana"),
                Md3MenuItem::new("cherry", "Cherry"),
            ])
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    let strip = children_of(&app, dropdown)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<bevy::prelude::Visibility>(*entity)
                .is_some_and(|visibility| *visibility == bevy::prelude::Visibility::Hidden)
        })
        .expect("hidden measure strip");
    seed_rect(&mut app, strip, Vec2::new(0.0, 0.0), Vec2::new(90.0, 10.0));
    app.update();
    assert_eq!(
        app.world().get::<Node>(dropdown).expect("root node").width,
        Val::Px(90.0 + 56.0 + 16.0),
        "widest measured content + trailing 56 + leading 16"
    );

    // The 112 dp floor wins for a tiny strip.
    seed_rect(&mut app, strip, Vec2::new(0.0, 0.0), Vec2::new(10.0, 10.0));
    app.update();
    assert_eq!(
        app.world().get::<Node>(dropdown).expect("root node").width,
        Val::Px(112.0),
        "Flutter's _kMinimumWidth floor"
    );

    // An explicit width spawns no strip and keeps the given width.
    let explicit = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Fruit")
            .width(240.0)
            .items([Md3MenuItem::new("apple", "Apple")])
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    app.update();
    assert_eq!(
        app.world().get::<Node>(explicit).expect("root node").width,
        Val::Px(240.0),
        "explicit width wins and is never re-measured"
    );
    assert!(
        !children_of(&app, explicit).iter().any(|entity| {
            app.world()
                .get::<bevy::prelude::Visibility>(*entity)
                .is_some_and(|visibility| *visibility == bevy::prelude::Visibility::Hidden)
        }),
        "no measure strip for an explicit width"
    );
}

#[test]
fn dropdown_field_pointer_down_unfocuses_and_tap_focuses_row() {
    // Flutter focuses its dropdown field on tap (not pointer-down)
    // and the menu scope takes focus as it opens: a held press paints
    // the hover border, and after the tap focus sits on a menu row.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Fruit")
            .items([
                Md3MenuItem::new("apple", "Apple"),
                Md3MenuItem::new("banana", "Banana"),
            ])
            .selected_index(1)
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    let state = app
        .world()
        .get::<Md3DropdownMenuState>(dropdown)
        .expect("dropdown state");
    let (field, menu) = (state.field, state.menu);

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Pressed);
    press_pointer(&mut app, field);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        None,
        "a held press on the closed field leaves nothing focused \
         (the field's own press focus is dropped again)"
    );

    app.world_mut()
        .trigger(bevy_ui_material::components::text_inputs::Md3TextFieldTapped { entity: field });
    app.update();
    assert!(
        app.world()
            .get::<Md3MenuState>(menu)
            .expect("menu state")
            .is_open(),
        "the tap opens the menu"
    );
    let focused = app
        .world()
        .resource::<InputFocus>()
        .get()
        .expect("focus moved into the menu");
    assert_ne!(focused, field, "focus left the field on open");
    assert!(
        children_of(&app, menu)
            .iter()
            .any(|child| app.world().get::<UiMenuItem>(*child).is_some() && *child == focused),
        "focus sits on a menu row"
    );
}

#[test]
fn popup_button_press_dismisses_its_tooltip() {
    // Flutter hides the trigger tooltip on press (tap-to-dismiss):
    // a pointer-down must end the hover show for this hover.
    use bevy_ui_material::components::communication::Md3TooltipState;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let (button, _menu) = {
        let mut commands = app.world_mut().commands();
        Md3PopupMenuButton::new()
            .items([Md3MenuItem::new("a", "Alpha")])
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    // Prime the hover first (the drive system latches its hover edge
    // per entity), then mark the tooltip shown by that hover.
    app.world_mut()
        .entity_mut(button)
        .insert(bevy::picking::hover::Hovered(true));
    app.update();
    app.world_mut()
        .get_mut::<Md3TooltipState>(button)
        .expect("tooltip state on the popup trigger")
        .visible = true;

    // Trigger the press event directly (no PickingInteraction::Pressed
    // insert): the drive system's own press-edge dismissal cannot fire
    // from picking state here, so only the popup button's press
    // observer can dismiss — that is the behaviour under test.
    use bevy::picking::events::PointerPress;
    use bevy::picking::pointer::PointerButton;
    app.world_mut().trigger(PointerPress {
        entity: button,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    app.update();
    let tooltip = app
        .world()
        .get::<Md3TooltipState>(button)
        .expect("tooltip state");
    assert!(!tooltip.visible, "press hides the tooltip");
    assert!(
        tooltip.hover_dismissed,
        "the dismissal latches for the rest of the hover"
    );
}

#[test]
fn popup_button_icon_uses_on_surface_and_tooltip_uses_touch_sizes_on_android() {
    // Flutter `PopupMenuButton` paints its icon in the ambient
    // `IconTheme` colour (onSurface, `popup_menu.dart:1821`), not the
    // icon-button variant foreground; and the tooltip takes the
    // platform sizes for the theme's target platform (Android:
    // 32 dp height, 16 dp horizontal padding, 14 sp text —
    // `tooltip.dart:492-516`).
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<bevy_ui_material::Md3Theme>()
        .platform = Some(bevy_ui_material::Md3TargetPlatform::Android);
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let (button, _menu) = {
        let mut commands = app.world_mut().commands();
        Md3PopupMenuButton::new()
            .items([Md3MenuItem::new("a", "Alpha")])
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();

    let scheme = theme.color_scheme();
    let glyph = descendants(&app, button)
        .into_iter()
        .find(|entity| app.world().get::<Md3ButtonIcon>(*entity).is_some())
        .expect("popup button glyph");
    let glyph_color = app
        .world()
        .get::<bevy::prelude::TextColor>(glyph)
        .expect("glyph color")
        .0;
    assert_eq!(
        glyph_color, scheme.on_surface,
        "more_vert paints onSurface (iconTheme.color), not onSurfaceVariant"
    );

    let bubble = descendants(&app, button)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Node>(*entity)
                .is_some_and(|node| node.min_height == Val::Px(32.0))
        })
        .expect("touch-height tooltip bubble");
    let bubble_node = app.world().get::<Node>(bubble).expect("bubble node");
    assert_eq!(
        bubble_node.padding.left,
        Val::Px(16.0),
        "touch horizontal padding"
    );
    let bubble_text = descendants(&app, bubble)
        .into_iter()
        .find_map(|entity| {
            app.world()
                .get::<bevy::text::TextFont>(entity)
                .map(|font| font.font_size)
        })
        .expect("tooltip text");
    assert_eq!(
        bubble_text,
        bevy::text::FontSize::Px(14.0),
        "touch tooltip text size"
    );
}

#[test]
fn popup_opening_fades_the_panel_shadow_with_the_surface() {
    // Flutter fades the whole popup Material — shadow included — over
    // the 300 ms route (`popup_menu.dart:772-778`): mid-opening the
    // elevation shadow alpha scales with the panel opacity instead
    // of staying fully dark behind the translucent panel.
    let mut app = test_app_with_step(Duration::from_millis(10));
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let (button, menu) = {
        let mut commands = app.world_mut().commands();
        Md3PopupMenuButton::new()
            .items([
                Md3MenuItem::new("a", "Alpha"),
                Md3MenuItem::new("b", "Beta"),
                Md3MenuItem::new("c", "Gamma"),
            ])
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    app.update();
    app.update();
    let settled_alpha = app
        .world()
        .get::<bevy::ui::BoxShadow>(menu)
        .and_then(|shadow| shadow.0.first())
        .map_or(0.0, |style| style.color.alpha());
    assert!(
        settled_alpha > 0.0,
        "settled panel carries an elevation shadow"
    );

    activate(&mut app, button);
    for _ in 0..5 {
        app.update();
    }
    let fading_alpha = app
        .world()
        .get::<bevy::ui::BoxShadow>(menu)
        .expect("panel shadow while opening")
        .0
        .first()
        .expect("shadow style")
        .color
        .alpha();
    assert!(
        fading_alpha > 0.0 && fading_alpha < settled_alpha * 0.75,
        "shadow alpha fades with the panel ({fading_alpha} against settled {settled_alpha})"
    );
}
