use super::common::{settle, spawn_ui, test_app_with_keyboard};

use super::{subtree, text_entity};

use bevy::color::Color;

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::With;

use bevy::input_focus::tab_navigation::TabIndex;

use bevy::prelude::Node;
use bevy::prelude::Text;
use bevy::text::TextColor;

use bevy::ui::{BackgroundColor, BoxShadow, UiRect, Val};

use bevy_ui_material::SemanticToken;
use bevy_ui_material::components::navigation::{
    Md3AppBar, Md3AppBarSearchField, Md3AppBarState, Md3AppBarTitleAlignment, Md3AppBarVariant,
};

use bevy_ui_material::core::a11y::{Md3A11yRole, Md3FocusRing};

use bevy_ui_material::core::interaction::Md3InteractionState;

use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeElevation};
use bevy_ui_material::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeTextColor};

use bevy_ui_material::foundations::typography::{ThemeTypography, TypeScaleToken};
#[test]
fn app_bar_insert_observer_applies_the_scrolled_fill_and_elevation() {
    let mut app = test_app_with_keyboard();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();

    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Planning").spawn(parent, theme)
    });
    app.update();

    let state = *app
        .world()
        .entity(bar)
        .get::<Md3AppBarState>()
        .expect("app bar state");
    assert_eq!(state.variant, Md3AppBarVariant::Small);
    assert!(!state.scrolled);
    assert_eq!(state.fill_token(), SemanticToken::Surface);
    assert_eq!(state.height_dp(), 56.0);
    assert!(app.world().entity(bar).get::<BoxShadow>().is_none());
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeElevation>()
            .expect("elevation")
            .level,
        ElevationLevel::Level0
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<BackgroundColor>()
            .expect("background")
            .0,
        scheme.surface
    );

    // Variant heights follow Material (`bars.rs:95-104`).
    assert_eq!(Md3AppBarVariant::MediumFlexible.height_dp(), 112.0);
    assert_eq!(Md3AppBarVariant::LargeFlexible.height_dp(), 152.0);
    assert_eq!(Md3AppBarVariant::SearchAppBar.height_dp(), 56.0);
    assert!(!Md3AppBarVariant::Small.is_flexible());
    assert!(Md3AppBarVariant::LargeFlexible.is_flexible());

    // Replacing the state triggers the `Insert` observer (`bars.rs:410-431`),
    // which rewrites the token and the elevation binding.
    app.world_mut()
        .entity_mut(bar)
        .insert(Md3AppBarState::new(Md3AppBarVariant::Small).with_scrolled(true));
    settle(&mut app);
    app.update();

    // Flutter's scrolled state: `surfaceContainer` with the scheme
    // surface tint composited at the default 3 dp rung, transparent
    // shadow (`app_bar.dart:950-955,1231-1240`).
    assert!(
        app.world()
            .entity(bar)
            .get::<ThemeBackgroundColor>()
            .is_none(),
        "the tinted snapshot replaces the token binding"
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<BackgroundColor>()
            .expect("scrolled background")
            .0,
        bevy_ui_material::foundations::elevation::apply_surface_tint(
            scheme.surface_container,
            Some(scheme.surface_tint()),
            3.0
        )
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeElevation>()
            .expect("scrolled elevation")
            .level,
        ElevationLevel::Level2,
        "M3 scrolled-under elevation defaults to the 3 dp rung"
    );
    // Flutter's `AppBar` sets `shadowColor: Colors.transparent`, so the
    // scrolled-under state paints no drop shadow.
    assert!(
        app.world()
            .entity(bar)
            .get::<BoxShadow>()
            .map_or(true, |shadow| shadow.0.is_empty()),
        "a scrolled-under app bar must not paint a BoxShadow"
    );
    // Reverting restores the resting fill; the bar never acquires a shadow.
    app.world_mut()
        .entity_mut(bar)
        .insert(Md3AppBarState::new(Md3AppBarVariant::Small).with_scrolled(false));
    settle(&mut app);
    app.update();
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeBackgroundColor>()
            .expect("resting token")
            .0,
        SemanticToken::Surface
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeElevation>()
            .expect("resting elevation")
            .level,
        ElevationLevel::Level0
    );
    assert!(
        app.world()
            .entity(bar)
            .get::<BoxShadow>()
            .map_or(true, |shadow| shadow.0.is_empty())
    );
}

#[test]
fn search_app_bar_embeds_a_focusable_search_field() {
    let mut app = test_app_with_keyboard();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();

    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Search")
            .variant(Md3AppBarVariant::SearchAppBar)
            .subtitle("Projects, tasks, devices")
            .spawn(parent, theme)
    });
    app.update();

    // Exactly one embedded field (`bars.rs:388-390`, `:829-857`).
    let fields: Vec<Entity> = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<Md3AppBarSearchField>>();
        query.iter(world).collect()
    };
    assert_eq!(fields.len(), 1);
    let field = fields[0];

    let meta = app
        .world()
        .entity(field)
        .get::<bevy_ui_material::core::a11y::Md3A11yMeta>()
        .expect("search field semantics");
    assert_eq!(meta.role, Md3A11yRole::SearchBox);
    assert_eq!(meta.label.as_deref(), Some("Search"));

    // WP-9 (N-07): the field is a real Md3Search root (column); the
    // 56 dp bar container inside it carries the field geometry.
    let node = app
        .world()
        .entity(field)
        .get::<Node>()
        .expect("search field node");
    assert_eq!(node.width, Val::Percent(100.0));
    assert!(
        app.world()
            .entity(field)
            .get::<bevy_ui_material::components::text_inputs::Md3SearchState>()
            .is_some(),
        "embedded field owns search state"
    );
    let bar_container = subtree(&app, field)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<bevy_ui_material::components::text_inputs::Md3SearchBarContainer>()
                .is_some()
        })
        .expect("search bar container");
    assert_eq!(
        app.world()
            .entity(bar_container)
            .get::<Node>()
            .expect("bar node")
            .min_height,
        Val::Px(56.0)
    );
    assert_eq!(
        app.world()
            .entity(bar_container)
            .get::<BackgroundColor>()
            .expect("bar background")
            .0,
        scheme.surface_container_high
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<Node>()
            .expect("search app bar node")
            .min_height,
        Val::Px(128.0),
        "the search app bar reserves the stacked title + search-field height"
    );

    // The embedded field is a first-class focus stop: `TabIndex`, a native
    // button (for pointer/accessibility activation), and
    // `Md3InteractionState` drive the shared a11y system. As a text
    // field it carries no focus ring.
    assert_eq!(
        app.world().entity(field).get::<TabIndex>(),
        Some(&TabIndex(0))
    );
    assert!(
        app.world().entity(field).get::<Md3FocusRing>().is_none(),
        "the app-bar search field carries no focus ring"
    );
    assert!(
        app.world()
            .entity(field)
            .get::<Md3InteractionState>()
            .is_some()
    );

    // WP-9: clicking the embedded query text focuses the search surface
    // through the native text-input path (Md3Search's own click observer).
    let query_text = subtree(&app, field)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<bevy_ui_material::components::text_inputs::Md3SearchQueryText>()
                .is_some()
        })
        .expect("query text");
    super::common::click_pointer(&mut app, query_text);
    settle(&mut app);
    let state = app
        .world()
        .entity(field)
        .get::<bevy_ui_material::components::text_inputs::Md3SearchState>()
        .expect("search state");
    assert!(state.focused, "click focuses the embedded search");
}

#[test]
fn app_bar_scrolled_at_spawn_applies_fill_and_elevation_immediately() {
    let mut app = test_app_with_keyboard();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Planning")
            .scrolled(true)
            .spawn(parent, theme)
    });
    settle(&mut app);

    assert!(
        app.world()
            .entity(bar)
            .get::<Md3AppBarState>()
            .expect("app bar state")
            .scrolled
    );
    assert!(
        app.world()
            .entity(bar)
            .get::<ThemeBackgroundColor>()
            .is_none(),
        "spawn-time scrolled state paints the tinted snapshot"
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeElevation>()
            .expect("scrolled elevation")
            .level,
        ElevationLevel::Level2,
        "spawn-time `.scrolled(true)` applies the 3 dp rung without a shadow"
    );
}

#[test]
fn small_and_center_aligned_app_bars_have_a_fixed_80dp_total_height() {
    // WP-5 (N-03): the framework default is the honest 56 dp toolbar
    // height (`kToolbarHeight`); the gallery's 80 dp is opt-in via
    // `toolbar_height_dp(80)`.
    // Single-row variants pin a fixed border-box height while the
    // flexible and search variants keep their measured sizing.
    let mut app = test_app_with_keyboard();

    let small = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Workspace")
            .subtitle("Navigation app bar")
            .spawn(parent, theme)
    });
    let centered = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Workspace")
            .variant(Md3AppBarVariant::CenterAligned)
            .spawn(parent, theme)
    });
    let medium = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Workspace")
            .variant(Md3AppBarVariant::MediumFlexible)
            .spawn(parent, theme)
    });
    app.update();

    for bar in [small, centered] {
        let node = app.world().entity(bar).get::<Node>().expect("bar node");
        assert_eq!(
            node.height,
            Val::Px(56.0),
            "single-row bars default to the framework 56 dp toolbar height"
        );
        assert_eq!(
            node.min_height,
            Val::Px(56.0),
            "the framework height stays the minimum"
        );
    }
    let medium_node = app.world().entity(medium).get::<Node>().expect("bar node");
    assert_eq!(medium_node.height, Val::Auto);
    assert_eq!(medium_node.min_height, Val::Px(112.0));
}

#[test]
fn app_bar_flexible_variants_expose_the_m3_collapse_metrics() {
    let mut app = test_app_with_keyboard();

    // Flutter's `_MediumScrollUnderFlexibleConfig` collapses 112 → 64 dp and
    // uses `headlineSmall` with 20 dp bottom padding while expanded; the large
    // variant collapses 152 → 64 dp with `headlineMedium` and 28 dp.
    assert_eq!(Md3AppBarVariant::MediumFlexible.height_dp(), 112.0);
    assert_eq!(Md3AppBarVariant::MediumFlexible.collapsed_height_dp(), 64.0);
    assert_eq!(
        Md3AppBarVariant::MediumFlexible.expanded_title_token(),
        TypeScaleToken::HeadlineSmall
    );
    assert_eq!(
        Md3AppBarVariant::MediumFlexible.expanded_title_padding_dp(),
        20.0
    );
    assert_eq!(Md3AppBarVariant::LargeFlexible.height_dp(), 152.0);
    assert_eq!(Md3AppBarVariant::LargeFlexible.collapsed_height_dp(), 64.0);
    assert_eq!(
        Md3AppBarVariant::LargeFlexible.expanded_title_token(),
        TypeScaleToken::HeadlineMedium
    );
    assert_eq!(
        Md3AppBarVariant::LargeFlexible.expanded_title_padding_dp(),
        28.0
    );
    // WP-21-2 (NAV-03): the small sliver collapses to its toolbar
    // height — Flutter's `kToolbarHeight` 56 (`app_bar.dart:1600`)
    // — not to the M3 small-bar height of 64.
    assert_eq!(Md3AppBarVariant::Small.collapsed_height_dp(), 56.0);
    assert_eq!(Md3AppBarVariant::Small.toolbar_height_dp(), 56.0);
    assert_eq!(Md3AppBarVariant::CenterAligned.toolbar_height_dp(), 56.0);
    assert_eq!(Md3AppBarVariant::CenterAligned.collapsed_height_dp(), 56.0);
    assert_eq!(Md3AppBarVariant::SearchAppBar.toolbar_height_dp(), 56.0);
    assert_eq!(Md3AppBarVariant::MediumFlexible.toolbar_height_dp(), 64.0);
    assert_eq!(Md3AppBarVariant::LargeFlexible.toolbar_height_dp(), 64.0);
    assert_eq!(Md3AppBarVariant::Small.height_dp(), 56.0);
    assert_eq!(
        Md3AppBarVariant::SearchAppBar.collapsed_height_dp(),
        56.0,
        "the search bar rests at its own height"
    );
    assert_eq!(
        Md3AppBarVariant::Small.expanded_title_token(),
        TypeScaleToken::TitleLarge
    );

    // The default bar keeps Flutter's `titleLarge` and the centred gallery
    // anatomy; a bottom-aligned flexible bar adopts the M3 expanded title.
    let medium = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Workspace")
            .variant(Md3AppBarVariant::MediumFlexible)
            .title_alignment(Md3AppBarTitleAlignment::Bottom)
            .title_style(TypeScaleToken::HeadlineSmall)
            .spawn(parent, theme)
    });
    settle(&mut app);
    let title = text_entity(&mut app, "Workspace");
    assert_eq!(
        app.world()
            .entity(title)
            .get::<ThemeTypography>()
            .expect("flexible title typography")
            .0,
        TypeScaleToken::HeadlineSmall
    );
    let body = app
        .world()
        .entity(title)
        .get::<ChildOf>()
        .expect("title parent")
        .parent();
    let body_node = app.world().entity(body).get::<Node>().expect("body node");
    assert_eq!(body_node.justify_content, bevy::ui::JustifyContent::FlexEnd);
    // Effective padding: the 32 dp headlineSmall line plus the 20 dp
    // padding overflow the 48 dp flexible region by 4 dp, which
    // Flutter's `_RenderExpandedTitleBox` clamp eats from the padding.
    assert_eq!(body_node.padding.bottom, Val::Px(16.0));
    assert_eq!(
        body_node.height,
        Val::Percent(100.0),
        "a bottom-aligned title fills the bar so `FlexEnd` reaches its edge"
    );
    let medium_bar = app
        .world()
        .entity(medium)
        .get::<Node>()
        .expect("medium bar");
    assert_eq!(medium_bar.min_height, Val::Px(112.0));
    // WP-5: the padding lives on the toolbar row (root is now a column).
    let medium_row = app
        .world()
        .entity(body)
        .get::<ChildOf>()
        .expect("row parent")
        .parent();
    assert_eq!(
        app.world()
            .entity(medium_row)
            .get::<Node>()
            .expect("medium row")
            .padding,
        UiRect::axes(Val::Px(0.0), Val::Px(0.0)),
        "the bottom-aligned bar drops the centred 12 dp inset"
    );

    // The default still centres `titleLarge`.
    let small = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Account").spawn(parent, theme)
    });
    settle(&mut app);
    let centred = text_entity(&mut app, "Account");
    assert_eq!(
        app.world()
            .entity(centred)
            .get::<ThemeTypography>()
            .expect("small title typography")
            .0,
        TypeScaleToken::TitleLarge
    );
    let centred_body = app
        .world()
        .entity(centred)
        .get::<ChildOf>()
        .expect("title parent")
        .parent();
    assert_eq!(
        app.world()
            .entity(centred_body)
            .get::<Node>()
            .expect("centred body")
            .justify_content,
        bevy::ui::JustifyContent::Center
    );
    // WP-5: the toolbar row carries the 16 dp vertical inset (root is a
    // column whose first child is the row).
    let small_row = app
        .world()
        .entity(centred_body)
        .get::<ChildOf>()
        .expect("row parent")
        .parent();
    assert_eq!(
        app.world()
            .entity(small_row)
            .get::<Node>()
            .expect("small row")
            .padding,
        UiRect::axes(Val::Px(0.0), Val::Px(16.0))
    );
    assert!(small != medium);
}

#[test]
fn app_bar_icon_themes_apply_to_leading_and_actions() {
    let mut app = test_app_with_keyboard();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let root = app.world_mut().spawn(Node::default()).id();
    let leading_text = app
        .world_mut()
        .spawn((Text::new("menu"), TextColor(Color::WHITE)))
        .id();
    let leading = app
        .world_mut()
        .spawn((Node::default(), ChildOf(root)))
        .add_child(leading_text)
        .id();
    let trailing_text = app
        .world_mut()
        .spawn((Text::new("more"), TextColor(Color::WHITE)))
        .id();
    let trailing = app
        .world_mut()
        .spawn((Node::default(), ChildOf(root)))
        .add_child(trailing_text)
        .id();

    spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Title")
            .leading(leading)
            .trailing(trailing)
            .icon_theme(SemanticToken::Error)
            .actions_icon_theme(SemanticToken::Primary)
            .spawn(parent, theme)
    });
    settle(&mut app);

    assert_eq!(
        app.world()
            .entity(leading_text)
            .get::<TextColor>()
            .expect("leading icon colour")
            .0,
        scheme.error
    );
    assert_eq!(
        app.world()
            .entity(leading_text)
            .get::<ThemeTextColor>()
            .expect("leading icon token")
            .0,
        SemanticToken::Error
    );
    assert_eq!(
        app.world()
            .entity(trailing_text)
            .get::<TextColor>()
            .expect("action icon colour")
            .0,
        scheme.primary
    );
    assert_eq!(
        app.world()
            .entity(trailing_text)
            .get::<ThemeTextColor>()
            .expect("action icon token")
            .0,
        SemanticToken::Primary
    );
}

#[test]
fn app_bar_icon_defaults_follow_flutter_icon_themes() {
    // `_AppBarDefaultsM3`: leading icons resolve to `onSurface`,
    // actions to `onSurfaceVariant`, even with no icon theme set
    // (`app_bar.dart` icon resolution). Real icon buttons prove the
    // role survives the button content sync, which repaints glyphs
    // from the spec on its first frames: the app-bar slot stamps the
    // role into the spec's explicit colour slot.
    use bevy::app::App;

    use bevy_ui_material::components::actions::{IconButton, Md3ButtonIcon, Md3IconButton};
    use bevy_ui_material::core::assets::Md3IconId;

    let mut app = test_app_with_keyboard();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let theme = app.world().resource::<Md3Theme>().clone();
    let root = app.world_mut().spawn(Node::default()).id();
    let (leading, trailing) = {
        let mut commands = app.world_mut().commands();
        let leading = Md3IconButton::new(Md3IconId::Menu).spawn(&mut commands, root, &theme);
        let trailing = Md3IconButton::new(Md3IconId::Favorite).spawn(&mut commands, root, &theme);
        (leading, trailing)
    };
    app.world_mut().flush();

    spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Title")
            .leading(leading)
            .trailing(trailing)
            .spawn(parent, theme)
    });
    settle(&mut app);
    app.update();

    // With an explicit spec colour the glyph paints the resolved
    // `TextColor` directly (no `ThemeTextColor` binding is stamped).
    let glyph_color = |app: &App, button: Entity| {
        let glyph = subtree(app, button)
            .into_iter()
            .find(|entity| app.world().entity(*entity).get::<Md3ButtonIcon>().is_some())
            .expect("icon glyph");
        app.world()
            .entity(glyph)
            .get::<TextColor>()
            .expect("glyph colour")
            .0
    };
    assert_eq!(
        app.world()
            .entity(leading)
            .get::<IconButton>()
            .expect("leading spec")
            .color,
        Some(scheme.color(SemanticToken::OnSurface)),
        "the leading role is stamped into the button spec"
    );
    assert_eq!(
        glyph_color(&app, leading),
        scheme.color(SemanticToken::OnSurface)
    );
    assert_eq!(
        glyph_color(&app, trailing),
        scheme.color(SemanticToken::OnSurfaceVariant)
    );
}

#[test]
fn app_bar_flexible_variants_default_to_the_expanded_bottom_title() {
    // `SliverAppBar.medium`/`.large` rest fully expanded: the title
    // anchors at the bottom in the expanded token with the variant's
    // bottom padding, and the actions sit in the top 64 dp toolbar
    // row (`app_bar.dart:2580-2625`). No builder opt-in is needed;
    // an explicit centre alignment keeps the centred `titleLarge`.
    use bevy::ecs::hierarchy::Children;
    use bevy::ui::{AlignSelf, JustifyContent};

    for (variant, token, padding_bottom) in [
        (
            Md3AppBarVariant::MediumFlexible,
            TypeScaleToken::HeadlineSmall,
            // 32 dp line + 20 dp padding exceed the 48 dp flexible
            // region, so Flutter's clamp eats 4 dp of the padding.
            16.0,
        ),
        (
            Md3AppBarVariant::LargeFlexible,
            TypeScaleToken::HeadlineMedium,
            28.0,
        ),
    ] {
        let mut app = test_app_with_keyboard();
        let root = app.world_mut().spawn(Node::default()).id();
        let leading = app.world_mut().spawn((Node::default(), ChildOf(root))).id();
        let trailing = app.world_mut().spawn((Node::default(), ChildOf(root))).id();
        let bar = spawn_ui(&mut app, |parent, theme| {
            Md3AppBar::new("Workspace")
                .variant(variant)
                .leading(leading)
                .trailing(trailing)
                .spawn(parent, theme)
        });
        settle(&mut app);

        let title = text_entity(&mut app, "Workspace");
        assert_eq!(
            app.world()
                .entity(title)
                .get::<ThemeTypography>()
                .expect("flexible title typography")
                .0,
            token,
            "{variant:?} defaults to its expanded token"
        );
        let body = app
            .world()
            .entity(title)
            .get::<ChildOf>()
            .expect("title parent")
            .parent();
        let body_node = app.world().entity(body).get::<Node>().expect("body node");
        assert_eq!(body_node.justify_content, JustifyContent::FlexEnd);
        assert_eq!(body_node.padding.bottom, Val::Px(padding_bottom));
        assert_eq!(body_node.height, Val::Percent(100.0));
        assert_eq!(
            body_node.margin.left,
            Val::Px(16.0 - 56.0),
            "the expanded title spans under the leading slot at the 16 dp inset"
        );

        let row = app
            .world()
            .entity(body)
            .get::<ChildOf>()
            .expect("row parent")
            .parent();
        let row_children: Vec<Entity> = app
            .world()
            .entity(row)
            .get::<Children>()
            .expect("row children")
            .iter()
            .copied()
            .collect();
        assert_eq!(row_children.len(), 3, "leading, body, trailing");
        for slot in [row_children[0], row_children[2]] {
            let slot_node = app.world().entity(slot).get::<Node>().expect("slot node");
            assert_eq!(
                slot_node.height,
                Val::Px(64.0),
                "{variant:?} actions sit in the top toolbar row"
            );
            assert_eq!(slot_node.align_self, AlignSelf::FlexStart);
        }
        let leading_node = app
            .world()
            .entity(row_children[0])
            .get::<Node>()
            .expect("leading slot node");
        assert_eq!(
            leading_node.justify_content,
            JustifyContent::Center,
            "the leading button centres in its 56 dp slot"
        );
        let _ = bar;
    }

    // Explicit centre alignment opts out of the expanded presentation.
    let mut app = test_app_with_keyboard();
    spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Workspace")
            .variant(Md3AppBarVariant::MediumFlexible)
            .title_alignment(Md3AppBarTitleAlignment::Center)
            .spawn(parent, theme)
    });
    settle(&mut app);
    let title = text_entity(&mut app, "Workspace");
    assert_eq!(
        app.world()
            .entity(title)
            .get::<ThemeTypography>()
            .expect("centred flexible title")
            .0,
        TypeScaleToken::TitleLarge
    );
}

#[test]
fn app_bar_flexible_variants_keep_square_corners_when_scrolled() {
    // Stock Flutter leaves `shape` null on `AppBar` and
    // `SliverAppBar.medium`/`.large`, so every variant's container is
    // rectangular (`app_bar.dart:1243`) — including scrolled-under,
    // where the surfaceContainer fill makes a rounded corner visible
    // against the canvas.
    for variant in [
        Md3AppBarVariant::MediumFlexible,
        Md3AppBarVariant::LargeFlexible,
    ] {
        assert_eq!(variant.bottom_radius_dp(), 0.0, "{variant:?}");
        let mut app = test_app_with_keyboard();
        let bar = spawn_ui(&mut app, |parent, theme| {
            Md3AppBar::new("Workspace")
                .variant(variant)
                .scrolled(true)
                .spawn(parent, theme)
        });
        settle(&mut app);
        let node = app.world().entity(bar).get::<Node>().expect("bar node");
        assert_eq!(
            node.border_radius,
            bevy::ui::BorderRadius::px(0.0, 0.0, 0.0, 0.0),
            "{variant:?} scrolled-under container stays rectangular"
        );
    }
}

/// Smoke coverage for the `md_*` navigation-bar wrappers: each spawns its
/// root component/state under a parent.
#[test]
fn md_navigation_bar_wrappers_spawn_root_state() {
    use bevy_ui_material::components::navigation::{
        Md3ToolbarMarker, md_app_bar, md_back_button, md_close_button, md_drawer_button,
        md_end_drawer_button, md_toolbar,
    };

    let mut app = test_app_with_keyboard();
    let bar = spawn_ui(&mut app, |parent, theme| {
        md_app_bar(parent, theme, "Planning")
    });
    let toolbar = spawn_ui(&mut app, md_toolbar);
    app.update();

    let state = app
        .world()
        .entity(bar)
        .get::<Md3AppBarState>()
        .expect("md_app_bar root state");
    assert_eq!(state.variant, Md3AppBarVariant::Small);
    assert!(
        app.world()
            .entity(toolbar)
            .get::<Md3ToolbarMarker>()
            .is_some(),
        "md_toolbar root marker"
    );
    assert!(app.world().entity(toolbar).get::<Node>().is_some());

    // The icon-button wrappers spawn under an explicit parent entity.
    let parent = app.world_mut().spawn(Node::default()).id();
    let theme = app.world().resource::<Md3Theme>().clone();
    let mut commands = app.world_mut().commands();
    let back = md_back_button(&mut commands, parent, &theme);
    let close = md_close_button(&mut commands, parent, &theme);
    let drawer = md_drawer_button(&mut commands, parent, &theme);
    let end_drawer = md_end_drawer_button(&mut commands, parent, &theme);
    app.world_mut().flush();
    app.update();
    for entity in [back, close, drawer, end_drawer] {
        assert_ne!(entity, Entity::PLACEHOLDER);
        assert!(
            app.world().entity(entity).get::<Node>().is_some(),
            "icon-button wrapper {entity:?} spawns a node"
        );
        assert!(
            app.world()
                .entity(entity)
                .get::<bevy_ui_material::core::a11y::Md3A11yMeta>()
                .is_some_and(|meta| meta.role == Md3A11yRole::Button),
            "icon-button wrapper {entity:?} carries the Button a11y role"
        );
    }
}

/// Issue #10: the toolbar title stays on one line and ends in an
/// ellipsis instead of wrapping inside the fixed-height bar.
#[test]
fn app_bar_title_carries_one_line_ellipsis_limits() {
    use bevy::text::{LineBreak, TextLayout};
    use bevy_ui_foundation::{UiTextLimits, UiTextOverflow};
    use bevy_ui_material::components::navigation::Md3AppBarTitle;

    let mut app = test_app_with_keyboard();
    let _bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("A very long title that cannot possibly fit into a narrow bar")
            .spawn(parent, theme)
    });
    app.update();

    let title = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<Md3AppBarTitle>>();
        query.iter(world).next().expect("app bar title entity")
    };
    assert_eq!(
        app.world().entity(title).get::<UiTextLimits>(),
        Some(&UiTextLimits {
            max_lines: Some(1),
            overflow: UiTextOverflow::Ellipsis,
        }),
        "app bar title must carry one-line ellipsis limits"
    );
    assert_eq!(
        app.world()
            .entity(title)
            .get::<TextLayout>()
            .map(|layout| layout.linebreak),
        Some(LineBreak::NoWrap),
        "app bar title must not wrap"
    );
    let node = app.world().entity(title).get::<Node>().expect("title node");
    assert_eq!(
        node.flex_shrink, 1.0,
        "title shrinks within the toolbar row"
    );
    assert_eq!(
        node.min_width,
        Val::Px(0.0),
        "title may shrink below its text width"
    );
}

/// Issue #10 behavioral half: in a 200 dp parent the long title is
/// truncated to one ellipsis-terminated line inside the bar.
#[test]
fn long_app_bar_title_truncates_with_ellipsis() {
    use bevy::asset::AssetId;
    use bevy::text::Font;
    use bevy::ui::ComputedNode;
    use bevy_ui_material::components::navigation::Md3AppBarTitle;

    let mut app = super::common::test_app_with_ui();
    // Install the bundled font synchronously (as the sample runtime
    // does) so the title shapes and measures in this harness.
    {
        let bytes = include_bytes!("../../../../assets/fonts/Inter-Variable.ttf").to_vec();
        let _ = app
            .world_mut()
            .resource_mut::<bevy::asset::Assets<Font>>()
            .insert(AssetId::default(), Font::from_bytes(bytes.clone()));
        let inter = app
            .world_mut()
            .resource_mut::<bevy::asset::Assets<Font>>()
            .add(Font::from_bytes(bytes));
        app.world_mut()
            .insert_resource(bevy_ui_material::Md3TextFontOverride::new(inter.clone()));
        // The typography sync rewrites token-bound text (the title) to
        // the registry family handle; point both roles at the loaded
        // font so shaping measures real advances in this harness.
        let family = bevy_ui_material::core::assets::Md3FontFamily::new()
            .with_regular(inter.clone())
            .with_medium(inter.clone())
            .with_bold(inter);
        app.world_mut().insert_resource(
            bevy_ui_material::core::assets::Md3FontRegistry::new()
                .with_plain(family.clone())
                .with_brand(family),
        );
    }
    app.update();
    let theme = app.world().resource::<Md3Theme>().clone();
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(200.0),
            height: Val::Px(64.0),
            ..Default::default()
        })
        .id();
    let mut bar = Entity::PLACEHOLDER;
    let mut commands = app.world_mut().commands();
    commands.entity(parent).with_children(|spawner| {
        bar = Md3AppBar::new("A very long title that cannot possibly fit into a narrow bar")
            .spawn(spawner, &theme);
    });
    let _ = bar;
    app.world_mut().flush();
    for _ in 0..20 {
        app.update();
    }

    let title = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<Md3AppBarTitle>>();
        query.iter(world).next().expect("app bar title entity")
    };
    let applied = app
        .world()
        .entity(title)
        .get::<Text>()
        .expect("title text")
        .0
        .clone();
    assert!(
        applied.ends_with('\u{2026}'),
        "long app bar title must end in an ellipsis, got {applied:?}"
    );
    let title_width = app
        .world()
        .entity(title)
        .get::<ComputedNode>()
        .map_or(0.0, |computed| {
            computed.size().x * computed.inverse_scale_factor
        });
    assert!(
        title_width <= 200.0,
        "truncated title must fit the 200dp bar, laid out {title_width}px"
    );
}
