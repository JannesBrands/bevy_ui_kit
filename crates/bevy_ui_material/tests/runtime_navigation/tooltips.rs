use super::common::{current_theme, test_app_with_keyboard};

use super::subtree;

use bevy::prelude::Node;

use bevy::ui::Val;

use bevy_ui_material::core::a11y::Md3A11yRole;

use bevy_ui_material::core::assets::Md3IconId;

#[test]
fn back_and_close_buttons_mirror_flutter_tooltips() {
    use bevy_ui_material::components::actions::{IconButton, Md3ButtonIcon, Md3ButtonSize};
    use bevy_ui_material::components::navigation::{Md3BackButton, Md3CloseButton};
    use bevy_ui_material::core::a11y::Md3A11yMeta;

    let mut app = test_app_with_keyboard();
    let theme = current_theme(&app);
    let parent = app.world_mut().spawn(Node::default()).id();
    let back = {
        let mut commands = app.world_mut().commands();
        Md3BackButton::new().spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();

    // Flutter's `BackButton` is an `IconButton` with `Icons.arrow_back` and the
    // localized `backButtonTooltip`. Its M3 defaults are a 40 dp visual
    // surface inside the 48 dp tap target
    // (`icon_button_defaults_m3.g.dart` › `minimumSize`), not the 56 dp
    // `Medium` icon-button surface.
    let meta = app
        .world()
        .entity(back)
        .get::<Md3A11yMeta>()
        .expect("back button semantics");
    assert_eq!(meta.role, Md3A11yRole::Button);
    assert_eq!(meta.label.as_deref(), Some("Back"));
    assert_eq!(
        app.world()
            .entity(back)
            .get::<IconButton>()
            .expect("back button spec")
            .size,
        Md3ButtonSize::Baseline
    );
    // Since md-buttons WP-2 the 40 dp visual surface is the painted
    // inner child; the pickable root carries only the 48 dp footprint.
    let painted = app
        .world()
        .entity(back)
        .get::<bevy_ui_material::Md3ActionPaintedSurface>()
        .expect("back button painted surface")
        .painted;
    let back_node = app
        .world()
        .entity(painted)
        .get::<Node>()
        .expect("painted node");
    assert_eq!(back_node.height, Val::Auto);
    assert_eq!(back_node.min_height, Val::Px(40.0));
    assert_eq!(back_node.width, Val::Px(40.0));
    let root_node = app.world().entity(back).get::<Node>().expect("back node");
    assert_eq!(root_node.min_height, Val::Px(48.0));
    assert_eq!(root_node.min_width, Val::Px(48.0));
    assert!(
        subtree(&app, back).into_iter().any(|entity| {
            app.world()
                .entity(entity)
                .get::<Md3ButtonIcon>()
                .is_some_and(|icon| icon.icon == Md3IconId::ArrowBack)
        }),
        "the back button paints the arrow_back glyph"
    );

    let close = {
        let mut commands = app.world_mut().commands();
        Md3CloseButton::new().spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    let meta = app
        .world()
        .entity(close)
        .get::<Md3A11yMeta>()
        .expect("close button semantics");
    assert_eq!(meta.label.as_deref(), Some("Close"));
    assert_eq!(
        app.world()
            .entity(close)
            .get::<IconButton>()
            .expect("close button spec")
            .size,
        Md3ButtonSize::Baseline
    );
    assert!(
        subtree(&app, close).into_iter().any(|entity| {
            app.world()
                .entity(entity)
                .get::<Md3ButtonIcon>()
                .is_some_and(|icon| icon.icon == Md3IconId::Close)
        }),
        "the close button paints the close glyph"
    );
}

#[test]
fn drawer_and_end_drawer_buttons_mirror_flutter_tooltips() {
    use bevy_ui_material::components::actions::{IconButton, Md3ButtonIcon, Md3ButtonSize};
    use bevy_ui_material::components::navigation::{
        Md3DrawerButton, Md3EndDrawerButton, drawer_button_tooltip,
    };
    use bevy_ui_material::core::a11y::Md3A11yMeta;

    // Flutter's `DrawerButtonIcon` paints `Icons.menu` and its buttons use
    // `MaterialLocalizations.openAppDrawerTooltip`.
    assert_eq!(
        drawer_button_tooltip(&bevy_ui_foundation::date::Locale::default()),
        "Open navigation menu"
    );

    let mut app = test_app_with_keyboard();
    let theme = current_theme(&app);
    let parent = app.world_mut().spawn(Node::default()).id();
    let drawer = {
        let mut commands = app.world_mut().commands();
        Md3DrawerButton::new().spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();

    let meta = app
        .world()
        .entity(drawer)
        .get::<Md3A11yMeta>()
        .expect("drawer button semantics");
    assert_eq!(meta.role, Md3A11yRole::Button);
    assert_eq!(
        meta.label.as_deref(),
        Some(drawer_button_tooltip(
            &bevy_ui_foundation::date::Locale::default()
        ))
    );
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<IconButton>()
            .expect("drawer button spec")
            .size,
        Md3ButtonSize::Baseline
    );
    assert!(
        subtree(&app, drawer).into_iter().any(|entity| {
            app.world()
                .entity(entity)
                .get::<Md3ButtonIcon>()
                .is_some_and(|icon| icon.icon == Md3IconId::Menu)
        }),
        "the drawer button paints the menu glyph"
    );

    let end = {
        let mut commands = app.world_mut().commands();
        Md3EndDrawerButton::new().spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    let meta = app
        .world()
        .entity(end)
        .get::<Md3A11yMeta>()
        .expect("end drawer button semantics");
    assert_eq!(
        meta.label.as_deref(),
        Some(drawer_button_tooltip(
            &bevy_ui_foundation::date::Locale::default()
        ))
    );
    assert!(
        subtree(&app, end).into_iter().any(|entity| {
            app.world()
                .entity(entity)
                .get::<Md3ButtonIcon>()
                .is_some_and(|icon| icon.icon == Md3IconId::Menu)
        }),
        "the end-drawer button paints the menu glyph"
    );
}
