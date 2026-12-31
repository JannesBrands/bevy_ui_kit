//! Expansion paint/picking tests split from `expansion_tiles.rs`
//! (loc limit): panel tile borders/gap divider, header plain
//! `InkWell` hover/press channels, centre-sliced mid-flight body,
//! panel crossfade fade, and picking-hover publication.

use super::click_pointer;
use super::common::{children_of, spawn_ui_frame, test_app_containment, test_app_with_ui, tick};

use std::time::Duration;

use bevy::ecs::entity::Entity;

use bevy::prelude::{Color, Node, TextColor};

use bevy::ui::{UiRect, UiTransform, Val};

use bevy_ui_material::components::containment::{
    Md3ExpansionPanel, Md3ExpansionPanelList, Md3ExpansionPanelWrapper, Md3ExpansionTile,
    Md3ExpansionTileParts, Md3ExpansionTileState,
};

use bevy_ui_material::Md3RippleState;
use bevy_ui_material::foundations::color::SemanticToken;
use bevy_ui_material::foundations::state_layer::srgb_matched_color;
use bevy_ui_material::foundations::theme::Md3Theme;

/// Panel tiles carry no top/bottom borders of their own — the list
/// draws the inter-panel divider in the closed gap instead
/// (`expansion_panel.dart:486-490`), and paints no divider while a
/// `MaterialGap` is open around an expanded panel.
#[test]
fn expansion_panel_tiles_have_no_borders_and_gap_paints_divider() {
    use bevy_ui_material::components::containment::{Md3ExpansionPanelGap, Md3ExpansionTileConfig};

    let mut app = test_app_containment(Duration::from_millis(16));
    let list = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionPanelList::new()
            .panel(Md3ExpansionPanel::new("One").row("A"))
            .panel(Md3ExpansionPanel::new("Two").row("B"))
            .spawn(parent, theme)
    });
    app.update();

    // Every panel tile opts out of the standalone tile borders.
    let wrappers: Vec<Entity> = children_of(&app, list)
        .into_iter()
        .filter(|entity| {
            app.world()
                .get::<Md3ExpansionPanelWrapper>(*entity)
                .is_some()
        })
        .collect();
    assert_eq!(wrappers.len(), 2);
    for wrapper in &wrappers {
        let tile = children_of(&app, *wrapper)[0];
        let config = app
            .world()
            .get::<Md3ExpansionTileConfig>(tile)
            .expect("panel tile config");
        assert!(!config.show_borders, "panel tiles draw no tile borders");
        assert_eq!(
            app.world().get::<Node>(tile).expect("tile node").border,
            UiRect::ZERO
        );
    }

    // The closed gap between the panels paints the 1 dp divider.
    let gap = children_of(&app, list)
        .into_iter()
        .find(|entity| app.world().get::<Md3ExpansionPanelGap>(*entity).is_some())
        .expect("panel gap");
    assert_eq!(
        app.world().get::<Node>(gap).expect("gap node").height,
        Val::Px(1.0)
    );
    let divider = children_of(&app, gap)[0];
    assert_eq!(
        app.world()
            .get::<Node>(divider)
            .expect("divider node")
            .height,
        Val::Px(1.0)
    );
}

/// The expansion header is a plain `InkWell` surface: hovering it
/// must advance the stacked hover channel and publish a non-zero
/// state-layer alpha to its ripple material (Flutter
/// `ThemeData.hoverColor` at 4 %, `theme_data.dart:468`), and a
/// held press must advance the pressed channel on the 200 ms
/// highlight clock (`ink_well.dart:994-1002`).
#[test]
fn expansion_header_hover_and_press_advance_stacked_channels() {
    use bevy_ui_material::Md3StackedHighlights;
    use bevy_ui_material::core::interaction::Md3InteractionState;

    let mut app = test_app_containment(Duration::from_millis(10));
    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("Details")
            .child("First row")
            .content_height(80.0)
            .spawn(parent, theme)
    });
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("expansion parts");
    let header = parts.header;

    // Hover: settle the hover channel.
    app.world_mut()
        .get_mut::<Md3InteractionState>(header)
        .expect("header interaction state")
        .hovered = true;
    for _ in 0..10 {
        app.update();
    }
    let stacked = app
        .world()
        .get::<Md3StackedHighlights>(header)
        .expect("header stacked highlights");
    assert!(
        (stacked.hover.progress() - 1.0).abs() < 0.01,
        "hover channel should settle at 1.0, got {}",
        stacked.hover.progress()
    );
    let ripple = app
        .world()
        .get::<Md3RippleState>(header)
        .expect("header ripple state");
    assert!(
        ripple.state_alpha > 0.03,
        "hover state alpha should be published to the ripple state, got {}",
        ripple.state_alpha
    );

    // Held press: after 100 ms (10 x 10 ms) the pressed channel is
    // halfway through its 200 ms fade.
    app.world_mut()
        .get_mut::<Md3InteractionState>(header)
        .expect("header interaction state")
        .pressed = true;
    for _ in 0..10 {
        app.update();
    }
    let stacked = app
        .world()
        .get::<Md3StackedHighlights>(header)
        .expect("header stacked highlights");
    assert!(
        (stacked.pressed.progress() - 0.5).abs() < 0.06,
        "pressed channel at 100 ms should be ~0.5, got {}",
        stacked.pressed.progress()
    );
}

/// Mid-flight the clipped body shows the centre slice of the full
/// content (Flutter `ClipRect` + `Align(heightFactor:)` under
/// `Alignment.center`, `expansible.dart:474-475`), not its top: the
/// content node is offset by half the hidden height, reaching zero
/// offset when fully expanded.
#[test]
fn expansion_body_mid_flight_is_centre_aligned() {
    let mut app = test_app_containment(Duration::from_millis(50));
    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("Details")
            .child("First row")
            .content_height(80.0)
            .spawn(parent, theme)
    });
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("expansion parts");
    click_pointer(&mut app, parts.header);
    let state = *app
        .world()
        .get::<Md3ExpansionTileState>(tile)
        .expect("expansion state");
    let factor = state.height_factor();
    assert!(
        factor > 0.0 && factor < 1.0,
        "mid-flight factor was {factor}"
    );
    let offset = app
        .world()
        .get::<UiTransform>(parts.content)
        .expect("content transform")
        .translation
        .y;
    let expected = -(1.0 - factor) * 80.0 * 0.5;
    assert!(
        matches!(offset, Val::Px(value) if (value - expected).abs() < 0.01),
        "centre-aligned offset should be {expected}, got {offset:?}"
    );
    for _ in 0..6 {
        app.update();
    }
    let offset = app
        .world()
        .get::<UiTransform>(parts.content)
        .expect("content transform")
        .translation
        .y;
    assert_eq!(offset, Val::ZERO, "settled expansion has no offset");
}

/// Panel bodies crossfade (`AnimatedCrossFade` second child:
/// `Interval(0.4, 1.0, fastOutSlowIn)` opacity on the controller,
/// `expansion_panel.dart:460-470`): shortly after opening, the
/// body is still (mostly) transparent even though its height has
/// started growing; settled, it is fully opaque.
#[test]
fn expansion_panel_body_fades_in_on_the_crossfade_clock() {
    let mut app = test_app_containment(Duration::from_millis(50));
    let list = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionPanelList::new()
            .panel(Md3ExpansionPanel::new("Shipping").row("Main Street 1"))
            .panel(Md3ExpansionPanel::new("Payment").row("Card"))
            .spawn(parent, theme)
    });
    let wrappers: Vec<Entity> = children_of(&app, list)
        .into_iter()
        .filter(|entity| {
            app.world()
                .get::<Md3ExpansionPanelWrapper>(*entity)
                .is_some()
        })
        .collect();
    let tile = children_of(&app, wrappers[0])[0];
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("first panel parts");
    let icon = parts.icon.expect("first panel icon");
    click_pointer(&mut app, icon);
    let opacity = app
        .world()
        .get::<bevy_ui_foundation::display::UiOpacity>(parts.content)
        .map_or(1.0, |opacity| opacity.0);
    assert!(
        opacity < 0.5,
        "panel body should still be fading in shortly after opening, got opacity {opacity}"
    );
    for _ in 0..8 {
        app.update();
    }
    let opacity = app
        .world()
        .get::<bevy_ui_foundation::display::UiOpacity>(parts.content)
        .expect("panel content opacity after fade-in")
        .0;
    assert!(
        (opacity - 1.0).abs() < 0.01,
        "settled panel body should be opaque, got {opacity}"
    );
}

/// Same hover path through the real picking interaction sync
/// (`UiPlugin` harness): setting `PickingInteraction::Hovered` on
/// the header must mirror into `Md3InteractionState.hovered` and
/// publish the hover state alpha.
#[test]
fn expansion_header_picking_hover_publishes_state_alpha() {
    use bevy::picking::hover::PickingInteraction;
    use bevy_ui_material::core::interaction::Md3InteractionState;

    let mut app = test_app_with_ui();
    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("Details")
            .child("First row")
            .content_height(80.0)
            .spawn(parent, theme)
    });
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("expansion parts");
    let header = parts.header;
    // The label column inside the header must not block the
    // header's picking: a blocking layout node over the tap target
    // keeps the header out of the hover map, so hover/press state
    // never mirrors into `Md3InteractionState`.
    let label_pickable = app
        .world()
        .get::<bevy::picking::Pickable>(parts.header_label)
        .expect("header label pickable");
    assert_eq!(
        *label_pickable,
        bevy::picking::Pickable::IGNORE,
        "header label container must not block header picking"
    );
    app.world_mut()
        .entity_mut(header)
        .insert(PickingInteraction::Hovered);
    for _ in 0..10 {
        tick(&mut app, Duration::from_millis(10));
    }
    let state = app
        .world()
        .get::<Md3InteractionState>(header)
        .expect("header interaction state");
    assert!(
        state.hovered,
        "picking hover must mirror into Md3InteractionState"
    );
    let ripple = app
        .world()
        .get::<Md3RippleState>(header)
        .expect("header ripple state");
    assert!(
        ripple.state_alpha > 0.03,
        "hover state alpha should be published, got {}",
        ripple.state_alpha
    );
}

/// Flutter's `ExpandIcon` paints `Colors.black54` whatever the colour
/// scheme says, open and closed, unless `expandIconColor` is set
/// (`expand_icon.dart` `_iconColor`).
#[test]
fn expansion_panel_expand_icon_is_black54_unless_a_colour_is_set() {
    let chevron_colors = |list: Md3ExpansionPanelList| {
        let mut app = test_app_containment(Duration::from_millis(16));
        let list = spawn_ui_frame(&mut app, |parent, theme| list.spawn(parent, theme));
        app.update();
        app.update();
        children_of(&app, list)
            .into_iter()
            .filter(|entity| {
                app.world()
                    .get::<Md3ExpansionPanelWrapper>(*entity)
                    .is_some()
            })
            .map(|wrapper| {
                let tile = children_of(&app, wrapper)[0];
                let parts = app
                    .world()
                    .get::<Md3ExpansionTileParts>(tile)
                    .expect("tile parts");
                app.world()
                    .get::<TextColor>(parts.icon.expect("chevron"))
                    .expect("chevron colour")
                    .0
            })
            .collect::<Vec<_>>()
    };
    let panels = || {
        Md3ExpansionPanelList::new()
            .panel(Md3ExpansionPanel::new("One").row("A"))
            .panel(Md3ExpansionPanel::new("Two").row("B").expanded(true))
    };
    // Black at Flutter's 54 %, as it lands on the panel's surface.
    let surface = test_app_containment(Duration::from_millis(16))
        .world()
        .resource::<Md3Theme>()
        .color_scheme()
        .color(SemanticToken::Surface);
    let neutral = srgb_matched_color(Color::BLACK, surface, 0.54);
    assert_eq!(chevron_colors(panels()), [neutral, neutral]);
    for color in chevron_colors(panels().expand_icon_color(SemanticToken::Primary)) {
        assert_ne!(color, neutral, "a configured colour wins");
    }
}
