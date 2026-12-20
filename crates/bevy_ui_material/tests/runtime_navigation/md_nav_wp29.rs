//! md-nav WP-29-1 acceptance tests (re-audit-11):
//! - NAV-12: disabled destination labels keep their 38 % dim under a
//!   coloured host `text_theme` / `typography` theme
//!   (`navigation_bar.dart:1453-1454, 1473-1474`).
//! - NAV-03: dedicated `Md3BottomAppBar` builder with direct
//!   height/color/shape/clipBehavior setters, 4 dp notch margin, and
//!   four-corner shape radii (`bottom_app_bar.dart:79-84, 318-319`).

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::unwrap_used
)]

use super::common::{activate, children_of, color_close, destinations, settle, spawn_ui, test_app};
use super::subtree;

use bevy::app::App;
use bevy::color::{Alpha, Color};
use bevy::ecs::entity::Entity;
use bevy::prelude::{Node, Text};
use bevy::text::TextColor;
use bevy::ui::{BackgroundColor, BorderRadius, Overflow, PositionType, UiRect, Val};

use bevy_ui_material::components::navigation::{
    Md3NavigationBar, Md3NavigationDrawer, Md3NavigationIcon, Md3NavigationItem,
    Md3NavigationLabelBehavior, Md3NavigationRail,
};
use bevy_ui_material::foundations::elevation::ThemeElevation;
use bevy_ui_material::foundations::shape::ShapeSpec;
use bevy_ui_material::foundations::theme::{
    Md3Theme, ThemeBackgroundColor, ThemeColorAlpha, ThemeTextColor,
};
use bevy_ui_material::{
    BOTTOM_APP_BAR_NOTCH_MARGIN_DP, Md3BottomAppBar, Md3BottomAppBarClipBehavior, Md3TextTheme,
    Md3Typography, PartialTypeStyle, SemanticToken,
};

fn item_of(app: &App, root: Entity, index: usize) -> Entity {
    subtree(app, root)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Md3NavigationItem>(*entity)
                .is_some_and(|item| item.index == index)
        })
        .expect("navigation item")
}

fn label_of(app: &App, item: Entity, text: &str) -> Entity {
    subtree(app, item)
        .into_iter()
        .find(|entity| {
            app.world().get::<Md3NavigationIcon>(*entity).is_none()
                && app
                    .world()
                    .get::<Text>(*entity)
                    .is_some_and(|label| label.0 == text)
        })
        .expect("destination label")
}

fn assert_disabled_label_binding(
    app: &App,
    label: Entity,
    role: SemanticToken,
    expected: Color,
    context: &str,
) {
    assert_eq!(
        app.world()
            .get::<ThemeTextColor>(label)
            .unwrap_or_else(|| panic!("{context}: ThemeTextColor binding"))
            .0,
        role,
        "{context}: disabled role token"
    );
    assert_eq!(
        app.world()
            .get::<ThemeColorAlpha>(label)
            .unwrap_or_else(|| panic!("{context}: ThemeColorAlpha binding"))
            .get(),
        0.38,
        "{context}: disabled alpha stays 38 %"
    );
    let color = app
        .world()
        .get::<TextColor>(label)
        .unwrap_or_else(|| panic!("{context}: TextColor"))
        .0;
    assert!(
        (color.to_srgba().alpha - 0.38).abs() < 0.001,
        "{context}: painted alpha is 38 %, got {}",
        color.to_srgba().alpha
    );
    assert!(
        color_close(color, expected),
        "{context}: painted colour {color:?} matches disabled role {expected:?}"
    );
}

#[test]
fn wp29_disabled_destination_labels_keep_38_percent_under_colored_typography_theme() {
    // Flutter's `WidgetState.disabled` overrides the TextTheme colour
    // with `onSurfaceVariant.withOpacity(0.38)` / `onSurface` rail role
    // (`navigation_bar.dart:1453-1454, 1473-1474`; `navigation_rail.dart:716-726`).
    let mut app = test_app();
    let mut theme = app.world().resource::<Md3Theme>().clone();
    theme.text_theme = Some(
        Md3TextTheme::new()
            .with_label_medium(PartialTypeStyle::new().with_color(Color::srgb_u8(255, 0, 0)))
            .with_label_large(PartialTypeStyle::new().with_color(Color::srgb_u8(0, 255, 0))),
    );
    theme.typography = Some(Md3Typography::material_2021());
    let scheme = theme.color_scheme();
    app.insert_resource(theme);

    let make_dests = |count: usize| {
        let mut dests = destinations(count);
        dests[1] = dests[1].clone().disabled(true);
        dests
    };

    // Bar: `onSurfaceVariant` at 38 %.
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(make_dests(3)).spawn(parent, theme)
    });
    settle(&mut app);
    let bar_disabled = item_of(&app, bar, 1);
    let bar_label = label_of(&app, bar_disabled, "Destination 1");
    let expected_bar = scheme
        .color(SemanticToken::OnSurfaceVariant)
        .with_alpha(0.38);
    assert_disabled_label_binding(
        &app,
        bar_label,
        SemanticToken::OnSurfaceVariant,
        expected_bar,
        "bar",
    );

    // Selecting another destination repaints siblings, but must keep the
    // disabled label's role and 38 % dim intact.
    let bar_enabled = item_of(&app, bar, 2);
    activate(&mut app, bar_enabled);
    settle(&mut app);
    assert_disabled_label_binding(
        &app,
        bar_label,
        SemanticToken::OnSurfaceVariant,
        expected_bar,
        "bar after selection",
    );

    // Rail: `onSurface` at 38 %.
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(make_dests(3)).spawn(parent, theme)
    });
    settle(&mut app);
    let rail_label = label_of(&app, item_of(&app, rail, 1), "Destination 1");
    let expected_rail = scheme.color(SemanticToken::OnSurface).with_alpha(0.38);
    assert_disabled_label_binding(
        &app,
        rail_label,
        SemanticToken::OnSurface,
        expected_rail,
        "rail",
    );

    // Drawer: `onSurfaceVariant` at 38 %.
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(make_dests(3)).spawn(parent, theme)
    });
    settle(&mut app);
    let drawer_label = label_of(&app, item_of(&app, drawer, 1), "Destination 1");
    assert_disabled_label_binding(
        &app,
        drawer_label,
        SemanticToken::OnSurfaceVariant,
        expected_bar,
        "drawer",
    );
}

#[test]
fn wp29_disabled_only_show_selected_label_keeps_38_percent_alpha() {
    // The bar's `onlyShowSelected` fade multiplies with the disabled
    // 38 % dim instead of overwriting its `ThemeColorAlpha`.
    let mut app = test_app();
    let mut dests = destinations(3);
    dests[1] = dests[1].clone().disabled(true);
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(dests)
            .selected_index(1)
            .label_behavior(Md3NavigationLabelBehavior::OnlyShowSelected)
            .spawn(parent, theme)
    });
    settle(&mut app);
    let label = label_of(&app, item_of(&app, bar, 1), "Destination 1");
    assert_eq!(
        app.world()
            .get::<ThemeColorAlpha>(label)
            .expect("disabled fade alpha")
            .get(),
        0.38,
        "selected disabled label keeps the 38 % dim under onlyShowSelected"
    );
}

fn node(app: &App, entity: Entity) -> Node {
    app.world().get::<Node>(entity).expect("node").clone()
}

#[test]
fn wp29_bottom_app_bar_defaults_and_direct_setters_follow_flutter() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();

    // Flutter `_BottomAppBarDefaultsM3`: 80 dp height, surfaceContainer
    // fill, 16/12 padding, rectangular shape, Clip.none, notchMargin 4
    // (`bottom_app_bar.dart:79-84, 318-333`).
    let fab = app.world_mut().spawn(Node::default()).id();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3BottomAppBar::new().fab(fab).spawn(parent, theme)
    });
    app.update();
    let bar_node = node(&app, bar);
    assert_eq!(bar_node.width, Val::Percent(100.0));
    assert_eq!(bar_node.height, Val::Px(80.0));
    assert_eq!(bar_node.padding, UiRect::axes(Val::Px(16.0), Val::Px(12.0)));
    assert_eq!(bar_node.border_radius, BorderRadius::all(Val::Px(0.0)));
    assert_eq!(bar_node.overflow, Overflow::visible());
    assert_eq!(BOTTOM_APP_BAR_NOTCH_MARGIN_DP, 4.0);
    assert_eq!(
        app.world()
            .get::<ThemeBackgroundColor>(bar)
            .expect("default fill token")
            .0,
        SemanticToken::SurfaceContainer
    );
    assert!(color_close(
        app.world()
            .get::<BackgroundColor>(bar)
            .expect("default fill")
            .0,
        scheme.color(SemanticToken::SurfaceContainer)
    ));
    let slot = app
        .world()
        .get::<bevy::ecs::hierarchy::ChildOf>(fab)
        .expect("fab slot parent")
        .parent();
    let slot_node = node(&app, slot);
    assert_eq!(slot_node.position_type, PositionType::Absolute);
    assert_eq!(
        slot_node.right,
        Val::Px(16.0),
        "docked FAB keeps Flutter's 16 dp end margin (kFloatingActionButtonMargin)"
    );
    assert_eq!(slot_node.bottom, Val::Px(52.0));

    // Direct widget setters win over the theme/default path.
    let fab = app.world_mut().spawn(Node::default()).id();
    let custom = spawn_ui(&mut app, |parent, theme| {
        Md3BottomAppBar::new()
            .fab(fab)
            .height_dp(64.0)
            .color(SemanticToken::Primary)
            .shape(ShapeSpec::corners([4.0, 6.0, 8.0, 10.0]))
            .clip_behavior(Md3BottomAppBarClipBehavior::HardEdge)
            .notch_margin_dp(10.0)
            .spawn(parent, theme)
    });
    app.update();
    let custom_node = node(&app, custom);
    assert_eq!(custom_node.height, Val::Px(64.0));
    assert_eq!(
        custom_node.border_radius,
        BorderRadius::px(4.0, 6.0, 8.0, 10.0),
        "all four shape radii map to the bar corners"
    );
    assert_eq!(custom_node.overflow, Overflow::clip());
    assert_eq!(
        app.world()
            .get::<ThemeBackgroundColor>(custom)
            .expect("direct fill token")
            .0,
        SemanticToken::Primary
    );
    assert!(color_close(
        app.world()
            .get::<BackgroundColor>(custom)
            .expect("direct fill")
            .0,
        scheme.color(SemanticToken::Primary)
    ));
    let slot = app
        .world()
        .get::<bevy::ecs::hierarchy::ChildOf>(fab)
        .expect("fab slot parent")
        .parent();
    let slot_node = node(&app, slot);
    assert_eq!(
        slot_node.right,
        Val::Px(16.0),
        "notchMargin is not the FAB docking margin; endDocked keeps 16 dp"
    );
    assert_eq!(
        slot_node.bottom,
        Val::Px(36.0),
        "fab slot follows the direct 64 dp bar height"
    );

    // `shape_radius_dp`, `background` alias, `child`, and `Overflow`
    // conversion.
    let child = app.world_mut().spawn(Node::default()).id();
    let themed = spawn_ui(&mut app, |parent, theme| {
        Md3BottomAppBar::new()
            .shape_radius_dp(12.0)
            .background(SemanticToken::Error)
            .clip_behavior(Overflow::clip())
            .child(child)
            .spawn(parent, theme)
    });
    app.update();
    let themed_node = node(&app, themed);
    assert_eq!(themed_node.border_radius, BorderRadius::all(Val::Px(12.0)));
    assert_eq!(themed_node.overflow, Overflow::clip());
    assert_eq!(
        app.world()
            .get::<ThemeBackgroundColor>(themed)
            .expect("background alias token")
            .0,
        SemanticToken::Error
    );
    assert_eq!(
        children_of(&app, themed),
        vec![child],
        "child entity is mounted in the bar"
    );
    assert!(
        app.world().get::<ThemeElevation>(themed).is_some(),
        "docked bottom app bar keeps its tonal elevation binding"
    );

    // Direct `elevation` still routes through the existing elevation path.
    let elevated = spawn_ui(&mut app, |parent, theme| {
        Md3BottomAppBar::new()
            .elevation(bevy_ui_material::ElevationLevel::Level2)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(
        app.world()
            .get::<ThemeElevation>(elevated)
            .expect("direct elevation")
            .level,
        bevy_ui_material::ElevationLevel::Level2
    );
}
