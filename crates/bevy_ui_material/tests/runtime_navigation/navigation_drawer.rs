use super::common::{activate, children_of, settle, spawn_ui, test_app_with_keyboard, tick};

use super::{
    destinations, finish_drawer_settle, indicator_of, items_of, navigation_items,
    observe_dismissed, observe_selection, scrims, selected_indicator_count, subtree, text_entity,
};

use bevy::app::App;
use bevy::color::Color;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;

use bevy::picking::Pickable;

use bevy::prelude::Node;

use bevy::ui::{BackgroundColor, BorderRadius, Display, UiRect, UiTransform, Val};

use bevy_ui_material::SemanticToken;
use bevy_ui_material::components::navigation::{
    Md3NavigationDrawer, Md3NavigationDrawerHeader, Md3NavigationDrawerHeaderMarker,
    Md3NavigationDrawerRevealMode, Md3NavigationDrawerVariant, Md3NavigationScrim,
    Md3NavigationState,
};

use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::core::events::DismissReason;

use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeElevation};
use bevy_ui_material::foundations::theme::{
    Md3Theme, ThemeBackgroundColor, ThemeBorderColor, ThemeTextColor,
};

use bevy_ui_material::foundations::typography::{ThemeTypography, TypeScaleToken};
#[test]
fn navigation_drawer_selects_destinations_and_moves_the_active_pill() {
    let mut app = test_app_with_keyboard();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();

    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .selected_index(0)
            .spawn(parent, theme)
    });
    app.update();

    let state = *app
        .world()
        .entity(drawer)
        .get::<Md3NavigationState>()
        .expect("drawer state");
    assert!(state.drawer_open);
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<Node>()
            .expect("drawer node")
            .display,
        Display::Flex
    );

    let items = navigation_items(&mut app);
    assert_eq!(items.len(), 3);
    // Drawer items paint through a scaled pill child behind the row
    // (Flutter's `NavigationIndicator`).
    let first_pill = indicator_of(&app, items[0].0).expect("drawer pill");
    assert_ne!(first_pill, items[0].0);
    assert_eq!(
        app.world()
            .entity(first_pill)
            .get::<BackgroundColor>()
            .expect("active drawer pill")
            .0,
        scheme.secondary_container
    );
    assert_eq!(
        app.world()
            .entity(first_pill)
            .get::<ThemeBackgroundColor>()
            .expect("active drawer token")
            .0,
        SemanticToken::SecondaryContainer
    );

    let selections = observe_selection(&mut app, drawer);
    activate(&mut app, items[2].0);

    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .selected_index,
        2
    );
    assert_eq!(*selections.lock().expect("selection log"), vec![2]);
    assert_eq!(selected_indicator_count(&mut app), 1);
    let incoming_pill = indicator_of(&app, items[2].0).expect("incoming drawer pill");
    // Let the 500 ms selection controller and its 100 ms fade finish:
    // at the frozen flip frame the incoming pill is still transparent.
    finish_drawer_settle(&mut app);
    assert_eq!(
        app.world()
            .entity(incoming_pill)
            .get::<BackgroundColor>()
            .expect("new drawer pill")
            .0,
        scheme.secondary_container
    );
    assert_eq!(
        app.world()
            .entity(first_pill)
            .get::<BackgroundColor>()
            .expect("cleared drawer pill")
            .0,
        Color::NONE
    );
    assert!(
        app.world()
            .entity(first_pill)
            .get::<ThemeBackgroundColor>()
            .is_none()
    );
}

#[test]
fn navigation_drawer_runtime_state_replacement_opens_closes_and_manages_the_scrim() {
    let mut app = test_app_with_keyboard();

    // Builder-driven open/close controls `Node::display` at spawn
    // (`destinations.rs:643-662`).
    let open = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3)).spawn(parent, theme)
    });
    let closed = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(false)
            .spawn(parent, theme)
    });
    app.update();

    assert_eq!(
        app.world()
            .entity(open)
            .get::<Node>()
            .expect("open drawer node")
            .display,
        Display::Flex
    );
    assert_eq!(
        app.world()
            .entity(closed)
            .get::<Node>()
            .expect("closed drawer node")
            .display,
        Display::None
    );
    assert!(
        app.world()
            .entity(closed)
            .get::<Md3NavigationState>()
            .map(|state| !state.drawer_open)
            .expect("closed drawer state")
    );

    // A closed modal drawer spawns no scrim (`destinations.rs:678-680`).
    assert!(scrims(&mut app).is_empty());

    // Replacing `Md3NavigationState` at runtime is the documented open/close
    // contract: `sync_navigation_surface_state_system` mirrors the flag into
    // `Node::display` every frame.
    app.world_mut()
        .entity_mut(open)
        .insert(Md3NavigationState::new(0).with_drawer_open(false));
    settle(&mut app);
    assert!(
        !app.world()
            .entity(open)
            .get::<Md3NavigationState>()
            .expect("replaced drawer state")
            .drawer_open
    );
    // Closing mounts the panel for the whole settle: the frozen first frame
    // still shows it at full progress, and only the completed settle hides it.
    assert_eq!(
        app.world()
            .entity(open)
            .get::<Node>()
            .expect("closing drawer node")
            .display,
        Display::Flex,
        "the panel stays mounted while the close animation runs"
    );
    finish_drawer_settle(&mut app);
    assert_eq!(
        app.world()
            .entity(open)
            .get::<Node>()
            .expect("closed drawer node")
            .display,
        Display::None,
        "the state flag closes the drawer once the settle completes"
    );

    app.world_mut()
        .entity_mut(open)
        .insert(Md3NavigationState::new(0).with_drawer_open(true));
    settle(&mut app);
    assert_eq!(
        app.world()
            .entity(open)
            .get::<Node>()
            .expect("reopened drawer node")
            .display,
        Display::Flex
    );

    // Opening a modal drawer at runtime creates its scrim; dismissing it
    // through the scrim closes the drawer, and reopening restores both.
    app.world_mut()
        .entity_mut(closed)
        .insert(Md3NavigationState::new(0).with_drawer_open(true));
    settle(&mut app);
    assert_eq!(
        app.world()
            .entity(closed)
            .get::<Node>()
            .expect("runtime-open drawer node")
            .display,
        Display::Flex
    );
    let modal_scrims = scrims(&mut app);
    assert_eq!(
        modal_scrims.len(),
        1,
        "the runtime-open drawer gains a scrim"
    );
    let scrim = modal_scrims[0];
    assert_eq!(
        app.world()
            .entity(scrim)
            .get::<Md3NavigationScrim>()
            .expect("runtime scrim")
            .owner,
        closed
    );
    assert_eq!(
        app.world()
            .entity(scrim)
            .get::<Node>()
            .expect("visible scrim node")
            .display,
        Display::Flex
    );

    let dismissals = observe_dismissed(&mut app, closed);
    activate(&mut app, scrim);
    settle(&mut app);
    assert!(
        !app.world()
            .entity(closed)
            .get::<Md3NavigationState>()
            .expect("dismissed drawer state")
            .drawer_open
    );
    assert_eq!(
        app.world()
            .entity(closed)
            .get::<Node>()
            .expect("dismissed drawer node")
            .display,
        Display::None
    );
    assert_eq!(
        app.world()
            .entity(scrim)
            .get::<Node>()
            .expect("hidden scrim node")
            .display,
        Display::None
    );
    assert_eq!(
        app.world().entity(scrim).get::<Pickable>(),
        Some(&Pickable::IGNORE)
    );
    assert_eq!(
        *dismissals.lock().expect("dismiss log"),
        vec![DismissReason::OutsideClick]
    );

    // A programmatic reopen brings the same scrim back.
    app.world_mut()
        .entity_mut(closed)
        .insert(Md3NavigationState::new(0).with_drawer_open(true));
    settle(&mut app);
    assert_eq!(
        app.world()
            .entity(closed)
            .get::<Node>()
            .expect("reopened modal drawer node")
            .display,
        Display::Flex
    );
    assert_eq!(
        app.world()
            .entity(scrim)
            .get::<Node>()
            .expect("re-shown scrim node")
            .display,
        Display::Flex
    );
    assert_eq!(
        app.world().entity(scrim).get::<Pickable>(),
        Some(&Pickable::default())
    );
}

#[test]
fn navigation_drawer_rounds_its_trailing_corners() {
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3)).spawn(parent, theme)
    });
    app.update();

    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<Node>()
            .expect("drawer node")
            .border_radius,
        BorderRadius::px(0.0, 16.0, 16.0, 0.0),
        "Flutter's M3 Drawer rounds the trailing corners at 16 dp"
    );
}

#[test]
fn navigation_drawer_slides_over_the_flutter_settle_duration() {
    // Translation opt-in: asserts the slide painting over Flutter's
    // 246 ms settle (the default WidthFactor allocation over the same
    // settle is covered by `md_nav_wp21`).
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(false)
            .reveal_mode(Md3NavigationDrawerRevealMode::Translation)
            .spawn(parent, theme)
    });
    app.update();

    let translation = |app: &App| {
        app.world()
            .entity(drawer)
            .get::<UiTransform>()
            .expect("drawer transform")
            .translation
            .x
    };
    assert_eq!(
        translation(&app),
        Val::Px(-304.0),
        "a closed drawer rests one width off the leading edge"
    );

    app.world_mut()
        .entity_mut(drawer)
        .insert(Md3NavigationState::new(0).with_drawer_open(true));
    // Flutter's fling spring (stiffness 500, `animation_controller.dart:40-43`)
    // reaches about 66 % at 100 ms and its 0.01 distance tolerance at
    // about `_kBaseSettleDuration = 246 ms` (`material/drawer.dart:68`).
    tick(&mut app, Duration::from_millis(100));
    let Val::Px(opening) = translation(&app) else {
        panic!("drawer translation is in pixels");
    };
    assert!(
        opening < -95.0 && opening > -115.0,
        "the open drawer is mid-slide at the stiffness-500 spring's ~66 %          (a faster spring would read about -91), got {opening}"
    );
    for _ in 0..5 {
        tick(&mut app, Duration::from_millis(100));
    }
    assert_eq!(translation(&app), Val::Px(0.0));

    app.world_mut()
        .entity_mut(drawer)
        .insert(Md3NavigationState::new(0).with_drawer_open(false));
    tick(&mut app, Duration::from_millis(100));
    let Val::Px(closing) = translation(&app) else {
        panic!("drawer translation is in pixels");
    };
    assert!(
        closing < -192.0 && closing > -212.0,
        "the closing drawer is at the stiffness-500 spring's ~66 % travelled, got {closing}"
    );
    for _ in 0..5 {
        tick(&mut app, Duration::from_millis(100));
    }
    assert_eq!(translation(&app), Val::Px(-304.0));
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<Node>()
            .expect("closed drawer")
            .display,
        Display::None
    );

    // Reduced Motion snaps the slide in the same frame.
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;
    app.world_mut()
        .entity_mut(drawer)
        .insert(Md3NavigationState::new(0).with_drawer_open(true));
    app.update();
    assert_eq!(translation(&app), Val::Px(0.0));
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = false;
}

#[test]
fn navigation_drawer_header_matches_flutter_drawer_header() {
    let mut app = test_app_with_keyboard();
    let header = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawerHeader::new()
            .leading(Md3IconId::Home)
            .title("Workspace")
            .subtitle("Planning")
            .spawn(parent, theme)
    });
    settle(&mut app);

    let node = app
        .world()
        .entity(header)
        .get::<Node>()
        .expect("header node");
    assert_eq!(node.height, Val::Px(161.0), "_kDrawerHeaderHeight");
    assert_eq!(node.margin.bottom, Val::Px(8.0), "DrawerHeader.margin");
    assert_eq!(node.border.bottom, Val::Px(1.0), "bottom divider edge");
    // WP-8 (N-26): a standalone header carries Flutter's full 16 dp inset
    // (inside a drawer it is reduced by the tile padding on attach).
    assert_eq!(
        node.padding,
        UiRect {
            left: Val::Px(16.0),
            right: Val::Px(16.0),
            top: Val::Px(16.0),
            bottom: Val::Px(8.0),
        },
        "standalone DrawerHeader inset is 16 dp (drawer_header.dart)"
    );
    assert_eq!(
        app.world()
            .entity(header)
            .get::<ThemeBorderColor>()
            .expect("divider token")
            .0,
        SemanticToken::OutlineVariant
    );

    let title = text_entity(&mut app, "Workspace");
    assert_eq!(
        app.world()
            .entity(title)
            .get::<ThemeTypography>()
            .expect("header title typography")
            .0,
        TypeScaleToken::BodyLarge,
        "DrawerHeader wraps its child in `bodyLarge`"
    );
    assert_eq!(
        app.world()
            .entity(title)
            .get::<ThemeTextColor>()
            .expect("header title role")
            .0,
        SemanticToken::OnSurface
    );
    let subtitle = text_entity(&mut app, "Planning");
    assert_eq!(
        app.world()
            .entity(subtitle)
            .get::<ThemeTypography>()
            .expect("header subtitle typography")
            .0,
        TypeScaleToken::BodyMedium
    );

    // A drawer places its header above the destinations without changing the
    // destination indices.
    let drawer = spawn_ui(&mut app, |parent, theme| {
        let header = Md3NavigationDrawerHeader::new()
            .title("Account")
            .spawn(parent, theme);
        Md3NavigationDrawer::new(destinations(3))
            .header(header)
            .spawn(parent, theme)
    });
    settle(&mut app);
    let drawer_children = children_of(&app, drawer);
    let header_index = drawer_children
        .iter()
        .position(|child| {
            app.world()
                .entity(*child)
                .get::<Md3NavigationDrawerHeaderMarker>()
                .is_some()
        })
        .expect("header child");
    let items = items_of(&app, drawer);
    assert_eq!(items.len(), 3);
    assert_eq!(items[0].1, 0, "the header does not consume an index");
    // Md-nav WP-3 (NAV-06): destinations live in the scroll wrapper
    // below the header, so locate the wrapper direct child that
    // contains the first item instead of the item itself.
    let list_index = drawer_children
        .iter()
        .position(|child| subtree(&app, *child).contains(&items[0].0))
        .expect("destination scroll wrapper");
    assert!(
        header_index < list_index,
        "the header sits above the destinations"
    );
}

#[test]
fn navigation_drawer_slots_elevation_and_barrier_follow_flutter() {
    let mut app = test_app_with_keyboard();

    let standard = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(2)).spawn(parent, theme)
    });
    settle(&mut app);
    // WP-3 (N-08): the default drawer is tonal-only (Level0); the
    // explicit `.elevation(Level3)` below remains the opt-in shadow.
    assert_eq!(
        app.world()
            .entity(standard)
            .get::<ThemeElevation>()
            .expect("drawer elevation")
            .level,
        ElevationLevel::Level0
    );

    let extra = app.world_mut().spawn(Node::default()).id();
    let footer = app.world_mut().spawn(Node::default()).id();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(2))
            .variant(Md3NavigationDrawerVariant::Modal)
            .child(extra)
            .footer(footer)
            .elevation(ElevationLevel::Level3)
            .indicator(SemanticToken::TertiaryContainer)
            .background(SemanticToken::SurfaceContainerHigh)
            .barrier_dismissible(false)
            .spawn(parent, theme)
    });
    settle(&mut app);

    let kids = children_of(&app, drawer);
    assert_eq!(kids.first(), Some(&extra), "child sits above destinations");
    assert_eq!(kids.last(), Some(&footer), "footer sits below destinations");
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<ThemeElevation>()
            .expect("drawer elevation")
            .level,
        ElevationLevel::Level3
    );
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<ThemeBackgroundColor>()
            .expect("drawer background token")
            .0,
        SemanticToken::SurfaceContainerHigh
    );
    let drawer_items = items_of(&app, drawer);
    assert_eq!(
        app.world()
            .entity(indicator_of(&app, drawer_items[0].0).expect("drawer pill"))
            .get::<ThemeBackgroundColor>()
            .expect("drawer indicator token")
            .0,
        SemanticToken::TertiaryContainer
    );

    let scrim = scrims(&mut app)[0];
    activate(&mut app, scrim);
    assert!(
        app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .drawer_open,
        "a non-dismissible barrier leaves the drawer open"
    );
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<Node>()
            .expect("drawer node")
            .display,
        Display::Flex
    );
}

#[test]
fn drawer_header_hosts_a_picture_and_reports_details_activation() {
    use bevy_ui_material::components::navigation::Md3NavigationDrawerDetailsPressed;
    use bevy_ui_material::core::a11y::Md3A11yMeta;

    let mut app = test_app_with_keyboard();
    let picture = app.world_mut().spawn(Node::default()).id();
    let header = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawerHeader::new()
            .title("Account")
            .subtitle("account@example.com")
            .picture(picture)
            .details(true)
            .spawn(parent, theme)
    });
    settle(&mut app);

    // `UserAccountsDrawerHeader.currentAccountPicture` is a 72 dp square.
    let picture_box = app
        .world()
        .entity(picture)
        .get::<ChildOf>()
        .expect("picture parent")
        .parent();
    let picture_node = app
        .world()
        .entity(picture_box)
        .get::<Node>()
        .expect("picture box node");
    assert_eq!(picture_node.width, Val::Px(72.0));
    assert_eq!(picture_node.height, Val::Px(72.0));

    let pressed = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&pressed);
    app.world_mut().entity_mut(header).observe(
        move |event: On<Md3NavigationDrawerDetailsPressed>| {
            sink.lock().expect("details log").push(event.entity);
        },
    );
    let details = subtree(&app, header)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3A11yMeta>()
                .is_some_and(|meta| meta.label.as_deref() == Some("Account details"))
        })
        .expect("details button");
    activate(&mut app, details);
    settle(&mut app);
    assert_eq!(*pressed.lock().expect("details log"), vec![header]);
}

#[test]
fn drawer_close_stays_mounted_and_reopen_continues_from_current_progress() {
    // Translation opt-in: translation is the progress proxy here; the
    // mount/progress-continuity semantics are mode-agnostic (the
    // default WidthFactor close/reopen is covered by `md_nav_wp21`).
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(true)
            .reveal_mode(Md3NavigationDrawerRevealMode::Translation)
            .spawn(parent, theme)
    });
    app.update();
    let scrim = scrims(&mut app)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3NavigationScrim>()
                .is_some_and(|scrim| scrim.owner == drawer)
        })
        .expect("modal scrim");
    let translation_x = |app: &App| match app
        .world()
        .entity(drawer)
        .get::<UiTransform>()
        .expect("drawer transform")
        .translation
        .x
    {
        Val::Px(x) => x,
        other => panic!("translation in pixels, got {other:?}"),
    };

    app.world_mut()
        .entity_mut(drawer)
        .get_mut::<Md3NavigationState>()
        .expect("drawer state")
        .set_drawer_open(false);
    tick(&mut app, Duration::from_millis(100));
    let closing = translation_x(&app);
    assert!(
        closing < -100.0 && closing > -304.0,
        "mid-close the panel is part-way out, got {closing}"
    );
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<Node>()
            .expect("closing drawer node")
            .display,
        Display::Flex,
        "mid-close the panel is still mounted (progress < 1)"
    );
    assert_eq!(
        app.world()
            .entity(scrim)
            .get::<Node>()
            .expect("closing scrim node")
            .display,
        Display::Flex,
        "mid-close the scrim is still mounted"
    );
    let scrim_alpha = app
        .world()
        .entity(scrim)
        .get::<BackgroundColor>()
        .expect("scrim fill")
        .0
        .to_srgba()
        .alpha;
    assert!(
        scrim_alpha > 0.02 && scrim_alpha < NAVIGATION_SCRIM_ALPHA_FOR_TEST,
        "the scrim alpha follows the settle progress, got {scrim_alpha}"
    );

    // Reopen mid-close: the settle continues from the current progress
    // instead of restarting at the closed edge.
    app.world_mut()
        .entity_mut(drawer)
        .get_mut::<Md3NavigationState>()
        .expect("drawer state")
        .set_drawer_open(true);
    tick(&mut app, Duration::from_millis(100));
    let reopening = translation_x(&app);
    assert!(
        reopening > closing && reopening > -150.0 && reopening < 0.0,
        "reopening continues mid-flight, got {reopening} after {closing}"
    );

    finish_drawer_settle(&mut app);
    assert_eq!(translation_x(&app), 0.0);

    app.world_mut()
        .entity_mut(drawer)
        .get_mut::<Md3NavigationState>()
        .expect("drawer state")
        .set_drawer_open(false);
    finish_drawer_settle(&mut app);
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<Node>()
            .expect("closed drawer node")
            .display,
        Display::None,
        "the panel hides only when the settle reaches zero"
    );
    assert_eq!(
        app.world()
            .entity(scrim)
            .get::<Node>()
            .expect("closed scrim node")
            .display,
        Display::None
    );
}

/// Scrim opacity ceiling used by the drawer mid-close assertion above
/// (Flutter's drawer barrier defaults to `Colors.black54` = 0.54,
/// `drawer.dart:694`; md-nav WP-21-1, NAV-02).
const NAVIGATION_SCRIM_ALPHA_FOR_TEST: f32 = 0.54;

use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole};
use bevy_ui_material::core::events::RequestClose;

/// A modal navigation drawer traps tab focus (modal `TabGroup` + stock
/// `Dialog`/`ModalDialog` on the panel, Dialog a11y role), and an Escape
/// `RequestClose` from its scrim barrier closes it.
#[test]
fn modal_drawer_traps_tab_and_escape_closes() {
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(true)
            .spawn(parent, theme)
    });
    app.update();

    let group = app
        .world()
        .get::<bevy::input_focus::tab_navigation::TabGroup>(drawer)
        .expect("modal drawer panel tab group");
    assert!(group.modal, "tab focus is trapped inside the modal drawer");
    assert!(
        app.world()
            .get::<bevy::ui_widgets::Dialog>(drawer)
            .is_some()
    );
    assert!(
        app.world()
            .get::<bevy::ui_widgets::ModalDialog>(drawer)
            .is_some()
    );
    let meta = app
        .world()
        .get::<Md3A11yMeta>(drawer)
        .expect("drawer a11y meta");
    assert_eq!(
        meta.role,
        Md3A11yRole::Dialog,
        "the modal panel carries the Dialog role"
    );

    let scrim = scrims(&mut app)
        .into_iter()
        .next()
        .expect("modal drawer scrim");
    let dismissals = observe_dismissed(&mut app, drawer);
    app.world_mut().trigger(RequestClose { source: scrim });
    app.update();

    assert!(
        !app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .drawer_open,
        "Escape (RequestClose) closes the modal drawer"
    );
    assert_eq!(
        *dismissals.lock().expect("dismiss log"),
        vec![DismissReason::Escape]
    );
}

/// Smoke: `md_navigation_drawer` and `md_navigation_drawer_header` spawn
/// their root state/marker.
#[test]
fn md_navigation_drawer_wrappers_spawn_root_state() {
    use bevy_ui_material::components::navigation::{
        Md3NavigationDrawerHeaderMarker, md_navigation_drawer, md_navigation_drawer_header,
    };

    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        md_navigation_drawer(parent, theme, destinations(3))
    });
    let header = spawn_ui(&mut app, |parent, theme| {
        md_navigation_drawer_header(parent, theme, "Workspace")
    });
    app.update();

    let state = *app
        .world()
        .entity(drawer)
        .get::<Md3NavigationState>()
        .expect("md_navigation_drawer root state");
    assert_eq!(state.selected_index, 0);
    assert!(
        app.world()
            .entity(header)
            .get::<Md3NavigationDrawerHeaderMarker>()
            .is_some(),
        "md_navigation_drawer_header root marker"
    );
    let _ = text_entity(&mut app, "Workspace");
}
