//! Regression tests for issue #203: dimmed elements, typography colours, menu
//! portals, and the floating action button must not be marked as changed if
//! nothing changes, and dimmed texts must follow a theme change.

#![allow(clippy::expect_used)]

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
use common::{spawn_ui, test_app};

use bevy::app::{App, Last};
use bevy::color::{Alpha as _, Color};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::ecs::query::Changed;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, ResMut};
use bevy::prelude::{BackgroundColor, BorderColor, Node, TextColor};
use bevy::ui::UiTransform;
use bevy::ui::widget::Text;
use bevy_ui_foundation::test_support::entities;
use bevy_ui_foundation::{OverlayPortal, UiOpacity};
use bevy_ui_material::components::navigation::{Md3FabLocation, Md3Scaffold};
use bevy_ui_material::components::selection::{Md3Menu, Md3MenuAnchor, Md3MenuItem};
use bevy_ui_material::foundations::theme::{
    ThemeBackgroundColor, ThemeBorderColor, ThemeMode, ThemeTextColor,
};
use bevy_ui_material::foundations::typography::{ThemeTypography, TypeScaleToken};
use bevy_ui_material::{Md3Theme, SemanticToken};

/// Number of components the last frame marked as changed.
#[derive(Resource, Default)]
struct Marked(usize);

/// Counts every changed `T` of one frame.
fn count<T: Component>(changed: Query<(), Changed<T>>, mut marked: ResMut<Marked>) {
    marked.0 += changed.iter().count();
}

/// Lets the app settle and asserts that an idle frame marks no `T`.
fn assert_idle<T: Component>(mut app: App, name: &str) {
    app.init_resource::<Marked>().add_systems(Last, count::<T>);
    for _ in 0..6 {
        app.update();
    }
    assert!(!entities::<T>(&mut app).is_empty(), "{name}: no component");
    app.world_mut().resource_mut::<Marked>().0 = 0;
    app.update();
    assert_eq!(app.world().resource::<Marked>().0, 0, "{name}");
}

/// Builds an app with a themed box and a themed text inside a parent with
/// half opacity.
fn dimmed_app() -> App {
    let mut app = test_app();
    spawn_ui(&mut app, |parent, _theme| {
        parent
            .spawn((Node::default(), UiOpacity(0.5)))
            .with_children(|parent| {
                parent.spawn((
                    Node::default(),
                    BackgroundColor::default(),
                    BorderColor::default(),
                    ThemeBackgroundColor::new(SemanticToken::Primary),
                    ThemeBorderColor::new(SemanticToken::Outline),
                ));
                parent.spawn((
                    Text::new("Label"),
                    ThemeTextColor::new(SemanticToken::OnSurface),
                ));
            })
            .id()
    });
    app
}

#[test]
fn idle_dimmed_elements_do_not_mark_their_colours() {
    assert_idle::<BackgroundColor>(dimmed_app(), "background");
    assert_idle::<BorderColor>(dimmed_app(), "border");
    assert_idle::<TextColor>(dimmed_app(), "text");
}

/// Spawns a text whose colour comes from its text style, inside a parent with
/// `opacity`.
fn spawn_styled_text(app: &mut App, opacity: f32) -> Entity {
    let mut text = Entity::PLACEHOLDER;
    spawn_ui(app, |parent, _theme| {
        parent
            .spawn((Node::default(), UiOpacity(opacity)))
            .with_children(|parent| {
                text = parent
                    .spawn((
                        Text::new("Label"),
                        ThemeTypography::new(TypeScaleToken::BodyMedium),
                    ))
                    .id();
            })
            .id()
    });
    text
}

#[test]
fn idle_styled_texts_do_not_mark_their_colour() {
    for opacity in [1.0, 0.5] {
        let mut app = test_app();
        spawn_styled_text(&mut app, opacity);
        assert_idle::<TextColor>(app, &format!("opacity {opacity}"));
    }
}

#[test]
fn dimmed_texts_follow_a_theme_change() {
    let mut app = test_app();
    let text = spawn_styled_text(&mut app, 0.5);
    for mode in [ThemeMode::Light, ThemeMode::Dark, ThemeMode::Light] {
        let theme = Md3Theme::default().with_mode(mode);
        let on_surface: Color = theme.color_scheme().on_surface;
        app.insert_resource(theme);
        for _ in 0..4 {
            app.update();
        }
        assert_eq!(
            app.world().get::<TextColor>(text).map(|color| color.0),
            Some(on_surface.with_alpha(0.5)),
            "{mode:?}"
        );
    }
}

#[test]
fn open_menus_do_not_mark_their_portal() {
    let mut app = test_app();
    spawn_ui(&mut app, |parent, theme| {
        let trigger = parent.spawn(Node::default()).id();
        let host = parent.target_entity();
        Md3Menu::new()
            .item(Md3MenuItem::new("open", "Open"))
            .anchor(Md3MenuAnchor::Entity(trigger))
            .opened()
            .spawn(parent.commands_mut(), host, theme)
    });
    assert_idle::<OverlayPortal>(app, "menu");
}

#[test]
fn settled_floating_action_buttons_do_not_mark_their_transform() {
    let mut app = test_app();
    spawn_ui(&mut app, |parent, theme| {
        let empty = |slot: &mut ChildSpawnerCommands<'_>| {
            slot.spawn(Node::default());
        };
        Md3Scaffold::new()
            .fab_location(Md3FabLocation::EndFloat)
            .spawn(parent, theme, empty, empty, empty, Some(empty))
    });
    assert_idle::<UiTransform>(app, "scaffold");
}
