use super::common::{
    children_of, current_theme, spawn_ui_frame, test_app, test_app_with_step, test_app_with_ui,
};

use super::{advance_frames, click_pointer, observe_activate};

use std::sync::atomic::Ordering;

use std::time::Duration;

use bevy::input_focus::tab_navigation::TabIndex;

use bevy::picking::Pickable;

use bevy::picking::hover::PickingInteraction;
use bevy::prelude::Node;

use bevy::ui::{AlignSelf, BorderRadius, BoxShadow, InteractionDisabled, UiRect, Val};

use bevy::ui_widgets::Button;

use bevy_ui_material::components::containment::{
    Md3BottomSheet, Md3Card, Md3Dialog, Md3Divider, Md3ExpansionTile, Md3ExpansionTileParts,
    Md3ListItem, Md3SideSheet,
};

use bevy_ui_material::core::a11y::Md3FocusRing;

use bevy_ui_material::core::layout::{Md3LayoutSpec, Md3SizeMode};

use bevy_ui_material::core::states::Md3Selected;

use bevy_ui_material::{
    Md3InteractionState, Md3MaxSplashes, Md3RippleState, Md3StackedHighlights, Md3StateLayerFade,
    ThemeElevation,
};

#[test]
fn card_without_interaction_is_inert_while_interactive_cards_activate() {
    // A plain `Md3Card` is layout and a11y metadata only: no `Button`, no
    // ripple, no interaction state (`surfaces.rs:289-333`). An interactive
    // card gets `Button` + ripple and emits `Activate` through the stock
    // button pipeline (`surfaces.rs:316-322`,
    // `bevy_ui_widgets-0.20.1/src/button.rs:60-76`). M3 allows cards to be
    // non-interactive containers.
    let mut app = test_app();
    let plain = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .title("Card")
            .supporting_text("Static")
            .spawn(parent, theme)
    });
    let interactive = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .interactive(true)
            .title("Clickable")
            .spawn(parent, theme)
    });
    let disabled = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .interactive(true)
            .disabled(true)
            .title("Disabled")
            .spawn(parent, theme)
    });

    assert!(app.world().get::<Button>(plain).is_none());
    assert!(app.world().get::<Md3RippleState>(plain).is_none());
    assert!(app.world().get::<Md3InteractionState>(plain).is_none());
    assert!(app.world().get::<TabIndex>(plain).is_none());
    let inert_activations = observe_activate(&mut app, plain);
    click_pointer(&mut app, plain);
    assert_eq!(inert_activations.load(Ordering::SeqCst), 0);

    assert!(app.world().get::<Button>(interactive).is_some());
    assert!(app.world().get::<Md3RippleState>(interactive).is_some());
    assert!(
        app.world()
            .get::<Md3InteractionState>(interactive)
            .is_some()
    );
    assert!(app.world().get::<Md3Selected>(interactive).is_none());
    // Interactive cards are keyboard focusable now: `bevy_input_focus`'s tab
    // traversal only sees `TabIndex` entities
    // (`bevy_input_focus-0.20.1/src/tab_navigation.rs:184`).
    assert!(
        app.world().get::<TabIndex>(interactive).is_some(),
        "interactive cards participate in keyboard focus"
    );
    assert!(app.world().get::<Md3FocusRing>(interactive).is_some());
    let interactive_activations = observe_activate(&mut app, interactive);
    click_pointer(&mut app, interactive);
    assert_eq!(interactive_activations.load(Ordering::SeqCst), 1);

    assert!(app.world().get::<InteractionDisabled>(disabled).is_some());
    assert!(
        app.world().get::<TabIndex>(disabled).is_none(),
        "disabled cards stay out of the tab ring"
    );
    let disabled_activations = observe_activate(&mut app, disabled);
    click_pointer(&mut app, disabled);
    assert_eq!(disabled_activations.load(Ordering::SeqCst), 0);
}

#[test]
fn divider_is_inert_and_never_picked_or_activated() {
    // M3 dividers are decorative hairlines. The crate spawns no `Button`, no
    // `TabIndex`, and marks both the container and the hairline
    // `Pickable::IGNORE` (`surfaces.rs:563-644`, also asserted in
    // `components_containment.rs`).
    let mut app = test_app();
    let divider = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Divider::new().spawn(parent, theme)
    });
    let hairline = children_of(&app, divider)
        .into_iter()
        .next()
        .expect("divider hairline");

    assert_eq!(
        app.world().get::<Pickable>(divider),
        Some(&Pickable::IGNORE)
    );
    assert_eq!(
        app.world().get::<Pickable>(hairline),
        Some(&Pickable::IGNORE)
    );
    assert!(app.world().get::<Button>(divider).is_none());
    assert!(app.world().get::<TabIndex>(divider).is_none());
    assert!(app.world().get::<Md3InteractionState>(divider).is_none());

    let activations = observe_activate(&mut app, divider);
    click_pointer(&mut app, divider);
    assert_eq!(activations.load(Ordering::SeqCst), 0);
}

#[test]
fn tonal_surfaces_have_no_drop_shadow_while_cards_keep_their_elevation() {
    // Sheets are tonal-only: the Flutter defaults set
    // `shadowColor => Colors.transparent`
    // (`bottom_sheet_defaults_m3.g.dart`, `drawer_defaults_m3.g.dart`).
    // Basic dialogs bind `ElevationLevel::Level3` (Flutter M3
    // `elevation: 6.0`, `dialog.dart` `_DialogDefaultsM3`) with the
    // transparent M3 shadow colour, so neither dialog paints a shadow;
    // full-screen dialogs pin elevation 0 (`dialog.dart:99`). Raised
    // cards keep their variant elevation.
    let mut app = test_app();
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().title("Tonal").spawn(parent, theme)
    });
    let bottom = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new().title("Tonal").spawn(parent, theme)
    });
    let side = spawn_ui_frame(&mut app, |parent, theme| {
        Md3SideSheet::new().title("Tonal").spawn(parent, theme)
    });
    let full = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .full_screen()
            .title("Full")
            .spawn(parent, theme)
    });
    let card = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new().title("Card").spawn(parent, theme)
    });

    for surface in [bottom, side] {
        assert!(
            app.world().get::<ThemeElevation>(surface).is_none(),
            "tonal surfaces do not bind an elevation level"
        );
        assert!(
            app.world().get::<BoxShadow>(surface).is_none(),
            "tonal surfaces paint no drop shadow"
        );
    }
    assert_eq!(
        app.world().get::<ThemeElevation>(dialog),
        Some(&ThemeElevation::new(
            bevy_ui_material::ElevationLevel::Level3
        )),
        "basic dialogs bind the M3 6 dp elevation level"
    );
    assert_eq!(
        app.world().get::<ThemeElevation>(full),
        Some(&ThemeElevation::new(
            bevy_ui_material::ElevationLevel::Level0
        )),
        "full-screen dialogs pin elevation 0"
    );
    for surface in [dialog, full] {
        assert!(
            app.world().get::<BoxShadow>(surface).is_none(),
            "dialogs paint no drop shadow under the transparent M3 shadow colour"
        );
    }
    assert!(app.world().get::<BoxShadow>(card).is_some());
}

#[test]
fn full_width_card_reserves_its_outer_margin_with_stretch_layout() {
    // An explicit `width: 100 %` plus the 4 dp Material margin must not
    // overflow the parent by 8 dp: the card stretches across the cross
    // axis and lets flexbox subtract the margins (S3). The content-sized
    // `Fit` default never stretches (see
    // `default_card_sizes_to_its_content_in_a_row`).
    let mut app = test_app();
    let card = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .width(Md3SizeMode::Percent(100.0))
            .title("Card")
            .spawn(parent, theme)
    });

    let node = app.world().get::<Node>(card).expect("card node");
    assert_eq!(node.width, Val::Auto);
    assert_eq!(node.align_self, AlignSelf::Stretch);
    assert_eq!(node.margin, UiRect::all(Val::Px(4.0)));
    let spec = app
        .world()
        .get::<Md3LayoutSpec>(card)
        .expect("card layout spec");
    assert_eq!(spec.width, Md3SizeMode::Fit);

    // An explicit non-full width is preserved verbatim.
    let fixed = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .width(Md3SizeMode::Fixed(320.0))
            .spawn(parent, theme)
    });
    let fixed_node = app.world().get::<Node>(fixed).expect("fixed card node");
    assert_eq!(fixed_node.width, Val::Px(320.0));
    assert_eq!(fixed_node.align_self, AlignSelf::Auto);
}

#[test]
fn ink_well_surfaces_hover_at_four_percent() {
    // Flutter `ListTile`/`ExpansionTile` pass no `hoverColor`/`overlayColor`
    // into their `InkWell`, so hover falls back to `ThemeData.hoverColor`:
    // `onSurface` at 4 % (`ink_well.dart`, `theme_data.dart:468`). A host
    // `InkWell` inside a `Card` resolves the same fallback (`card.dart`
    // paints no hover itself). M3 buttons keep the 8 % state layer.
    let mut app = test_app_with_step(Duration::from_millis(16));

    let item = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ListItem::<()>::new()
            .headline("Item")
            .spawn(parent, theme)
    });
    let card = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .interactive(true)
            .title("Card")
            .spawn(parent, theme)
    });
    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("Details").spawn(parent, theme)
    });
    let header = app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("expansion parts")
        .header;

    for entity in [item, card, header] {
        assert_eq!(
            app.world()
                .get::<Md3StateLayerFade>(entity)
                .expect("state layer fade")
                .hover_alpha,
            0.04,
            "InkWell surfaces carry the 4 % hover target"
        );
        // Focus resolves the same InkWell fallback chain through
        // ThemeData.focusColor: black/white at 12 % (theme_data.dart:467),
        // not the M3 button focus token (10 %).
        assert_eq!(
            app.world()
                .get::<Md3StateLayerFade>(entity)
                .expect("state layer fade")
                .focus_alpha,
            0.12,
            "InkWell surfaces carry the 12 % focus target"
        );
        // Stacked highlights (WP-6): Flutter paints hover/focus/pressed as
        // separate InkHighlights (ink_well.dart:842-850), so plain surfaces
        // also carry the plain stacked component and can spawn overlapping
        // splash children up to the default cap.
        let stacked = app
            .world()
            .get::<Md3StackedHighlights>(entity)
            .expect("stacked plain highlights");
        assert!(stacked.plain_ink_well);
        assert_eq!(
            app.world().get::<Md3MaxSplashes>(entity).copied(),
            Some(Md3MaxSplashes::DEFAULT),
            "plain surfaces allow overlapping splashes up to the default cap"
        );
        app.world_mut()
            .entity_mut(entity)
            .insert(PickingInteraction::Hovered);
        app.update();
        // 16 ms frames: four frames (64 ms) settle the 50 ms hover fade.
        advance_frames(&mut app, 4);
        let alpha = app
            .world()
            .get::<Md3RippleState>(entity)
            .expect("ripple state")
            .state_alpha;
        assert!(
            (alpha - 0.04).abs() < 1.0e-5,
            "hover settles at 4 %, got {alpha}"
        );
        app.world_mut()
            .entity_mut(entity)
            .insert(PickingInteraction::None);
        app.update();
        advance_frames(&mut app, 4);
        let alpha = app
            .world()
            .get::<Md3RippleState>(entity)
            .expect("ripple state")
            .state_alpha;
        assert!(
            (alpha - 0.0).abs() < 1.0e-5,
            "hover exit settles at 0, got {alpha}"
        );
    }
}

#[test]
fn divider_matches_flutter_space_radius_and_hairline_contract() {
    // Flutter: `height`/`width` defaults to 16 dp, `thickness` 0 draws a
    // one-pixel hairline, `indent`/`endIndent` inset the line, and `radius`
    // rounds it (`divider.dart:70-130, 161-215`).
    let mut app = test_app();
    let theme = current_theme(&app);
    let mut dividers = Vec::new();
    {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        commands.entity(parent).with_children(|children| {
            dividers.push(
                Md3Divider::new()
                    .space(32.0)
                    .radius(2.0)
                    .indent(8.0)
                    .end_indent(4.0)
                    .spawn(children, &theme),
            );
            dividers.push(Md3Divider::new().thickness(0.0).spawn(children, &theme));
        });
    }
    app.world_mut().flush();

    let spaced = dividers[0];
    let node = app.world().get::<Node>(spaced).expect("divider node");
    assert_eq!(node.height, Val::Px(32.0), "height/space override applies");
    assert_eq!(
        node.margin,
        UiRect::new(Val::Px(8.0), Val::Px(4.0), Val::ZERO, Val::ZERO),
        "indent/endIndent become leading and trailing margins"
    );
    let hairline = children_of(&app, spaced)[0];
    let line = app.world().get::<Node>(hairline).expect("hairline");
    assert_eq!(line.height, Val::Px(1.0));
    assert_eq!(
        line.border_radius,
        BorderRadius::all(Val::Px(2.0)),
        "radius rounds the hairline"
    );

    let zero_thickness = dividers[1];
    let hairline = children_of(&app, zero_thickness)[0];
    assert_eq!(
        app.world().get::<Node>(hairline).expect("hairline").height,
        Val::Px(1.0),
        "thickness 0 stays a one-pixel hairline"
    );
    assert_eq!(
        app.world()
            .get::<Node>(zero_thickness)
            .expect("divider node")
            .height,
        Val::Px(16.0),
        "the default divider box stays 16 dp"
    );
}

/// Flutter draws `thickness == 0` as exactly one device pixel
/// (`divider.dart:86-87`). At a simulated UI scale factor of 2.0
/// (`inverse_scale_factor == 0.5`) the runtime hairline sync shrinks the
/// marked line to 0.5 logical pixels; a positive thickness is untouched.
#[test]
fn divider_hairline_syncs_to_one_device_pixel_at_scale_two() {
    use bevy::ui::ComputedNode;
    use bevy_ui_material::components::containment::{
        Md3DividerHairline, divider_hairline_thickness_dp,
    };

    assert_eq!(divider_hairline_thickness_dp(0.5), 0.5);
    assert_eq!(divider_hairline_thickness_dp(1.0), 1.0);
    assert_eq!(divider_hairline_thickness_dp(0.0), 1.0);
    assert_eq!(divider_hairline_thickness_dp(f32::NAN), 1.0);

    let mut app = test_app();
    let theme = current_theme(&app);
    let mut dividers = Vec::new();
    {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        commands.entity(parent).with_children(|children| {
            dividers.push(Md3Divider::new().thickness(0.0).spawn(children, &theme));
            dividers.push(Md3Divider::new().thickness(2.0).spawn(children, &theme));
            dividers.push(
                Md3Divider::new()
                    .thickness(0.0)
                    .orientation(
                        bevy_ui_material::components::containment::Md3DividerOrientation::Vertical,
                    )
                    .spawn(children, &theme),
            );
        });
    }
    app.world_mut().flush();

    let hairline = children_of(&app, dividers[0])[0];
    let thick = children_of(&app, dividers[1])[0];
    let vertical = children_of(&app, dividers[2])[0];
    assert_eq!(
        app.world().get::<Md3DividerHairline>(hairline),
        Some(&Md3DividerHairline { horizontal: true }),
        "thickness 0 marks the hairline for the sync system"
    );
    assert!(
        app.world().get::<Md3DividerHairline>(thick).is_none(),
        "a positive thickness needs no device-pixel sync"
    );
    assert_eq!(
        app.world().get::<Node>(hairline).expect("hairline").height,
        Val::Px(1.0),
        "spawn-time hairline before the first layout"
    );

    // Simulate scale factor 2.0 on every line, then run the sync system.
    for line in [hairline, thick, vertical] {
        app.world_mut().entity_mut(line).insert(ComputedNode {
            inverse_scale_factor: 0.5,
            ..ComputedNode::default()
        });
    }
    app.update();

    assert_eq!(
        app.world().get::<Node>(hairline).expect("hairline").height,
        Val::Px(0.5),
        "one device pixel at scale factor 2.0"
    );
    assert_eq!(
        app.world().get::<Node>(thick).expect("thick line").height,
        Val::Px(2.0),
        "explicit dp thickness is not rescaled"
    );
    assert_eq!(
        app.world()
            .get::<Node>(vertical)
            .expect("vertical hairline")
            .width,
        Val::Px(0.5),
        "vertical hairlines sync their width"
    );
}

/// WP-18/M24 with real Taffy layout: a divider whose thickness (10 dp)
/// exceeds its space (4 dp) keeps the 4 dp layout box, the line keeps
/// its full 10 dp cross size, and the line is centred on the box so it
/// paints 3 dp outside each side — Flutter's `SizedBox(height: height)`
/// with a centred `Container(height: thickness)` child
/// (`divider.dart:196-214`; vertical analogue `divider.dart:324-343`).
#[test]
fn divider_line_thicker_than_space_overflows_centred_at_layout() {
    use bevy::ui::{ComputedNode, FlexDirection, UiGlobalTransform};

    let mut app = test_app_with_ui();
    let theme = current_theme(&app);
    let mut dividers = Vec::new();
    {
        let mut commands = app.world_mut().commands();
        // Horizontal divider in a column: the box height is its space.
        let column = commands
            .spawn(Node {
                width: Val::Px(200.0),
                height: Val::Px(100.0),
                flex_direction: FlexDirection::Column,
                ..Node::default()
            })
            .id();
        commands.entity(column).with_children(|children| {
            dividers.push(
                Md3Divider::new()
                    .space(4.0)
                    .thickness(10.0)
                    .spawn(children, &theme),
            );
        });
        // Vertical divider in a row: the box width is its space.
        let row = commands
            .spawn(Node {
                width: Val::Px(200.0),
                height: Val::Px(100.0),
                flex_direction: FlexDirection::Row,
                ..Node::default()
            })
            .id();
        commands.entity(row).with_children(|children| {
            dividers.push(
                Md3Divider::new()
                    .orientation(
                        bevy_ui_material::components::containment::Md3DividerOrientation::Vertical,
                    )
                    .space(4.0)
                    .thickness(10.0)
                    .spawn(children, &theme),
            );
        });
    }
    app.world_mut().flush();
    for _ in 0..3 {
        app.update();
    }

    // (divider, line, cross axis is vertical?) — computed logical sizes
    // are `size * inverse_scale_factor`, the pattern the card layout
    // tests above use.
    let laid_out = |app: &bevy::app::App, entity: bevy::ecs::entity::Entity| {
        let computed = app.world().get::<ComputedNode>(entity).expect("laid out");
        let size = computed.size() * computed.inverse_scale_factor;
        let centre = app
            .world()
            .get::<UiGlobalTransform>(entity)
            .expect("global transform")
            .to_scale_angle_translation()
            .2
            * computed.inverse_scale_factor;
        (size, centre)
    };

    let (box_size, box_centre) = laid_out(&app, dividers[0]);
    let line = children_of(&app, dividers[0])[0];
    let (line_size, line_centre) = laid_out(&app, line);
    assert!(
        (box_size.y - 4.0).abs() < 1.0,
        "horizontal divider box stays at its 4 dp space, got {}",
        box_size.y
    );
    assert!(
        (line_size.y - 10.0).abs() < 1.0,
        "the line keeps its full 10 dp thickness, got {}",
        line_size.y
    );
    let overflow = (line_centre.y - line_size.y / 2.0) - (box_centre.y - box_size.y / 2.0);
    assert!(
        (overflow + 3.0).abs() < 1.0,
        "the line starts 3 dp above the box (centred paint overflow), got {overflow}"
    );

    let (box_size, box_centre) = laid_out(&app, dividers[1]);
    let line = children_of(&app, dividers[1])[0];
    let (line_size, line_centre) = laid_out(&app, line);
    assert!(
        (box_size.x - 4.0).abs() < 1.0,
        "vertical divider box stays at its 4 dp space, got {}",
        box_size.x
    );
    assert!(
        (line_size.x - 10.0).abs() < 1.0,
        "the vertical line keeps its full 10 dp thickness, got {}",
        line_size.x
    );
    let overflow = (line_centre.x - line_size.x / 2.0) - (box_centre.x - box_size.x / 2.0);
    assert!(
        (overflow + 3.0).abs() < 1.0,
        "the vertical line starts 3 dp left of the box (centred paint overflow), got {overflow}"
    );
}

#[test]
fn card_clip_color_elevation_and_margin_overrides_apply() {
    // `clip_behavior` (Flutter `Card.clipBehavior`, `card.dart:206-208`)
    // defaults to `Clip.none` for every M3 variant (`card.dart:304,339,374`);
    // `Clip` is the explicit opt-in. Colour token/colour, elevation, and
    // margin override fields mirror `Card`'s per-instance parameters
    // (`card.dart:88-266`); padding default stays 16 dp by verdict.
    use bevy::color::Color;
    use bevy::ui::{BackgroundColor, Overflow};

    use bevy_ui_material::components::containment::Md3CardClipBehavior;
    use bevy_ui_material::{ElevationLevel, SemanticToken};

    let mut app = test_app();
    let theme = current_theme(&app);

    let default_card = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new().title("Default").spawn(parent, theme)
    });
    let node = app.world().get::<Node>(default_card).expect("card node");
    assert_eq!(
        node.overflow,
        Overflow::visible(),
        "the default card paints overflowing content (`Clip.none`)"
    );
    assert_eq!(node.padding, UiRect::all(Val::Px(16.0)));

    let clipped = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .clip_behavior(Md3CardClipBehavior::Clip)
            .title("Clipped")
            .spawn(parent, theme)
    });
    let node = app.world().get::<Node>(clipped).expect("card node");
    assert_eq!(
        node.overflow,
        Overflow::clip(),
        "explicit `Clip` keeps the historical clipped behaviour"
    );

    let visible = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .clip_behavior(Md3CardClipBehavior::Visible)
            .color_token(SemanticToken::PrimaryContainer)
            .elevation(ElevationLevel::Level4)
            .margin_dp(12.0)
            .title("Visible")
            .spawn(parent, theme)
    });
    let node = app.world().get::<Node>(visible).expect("card node");
    assert_eq!(node.overflow, Overflow::visible());
    assert_eq!(node.margin, UiRect::all(Val::Px(12.0)));
    assert_eq!(
        app.world().get::<ThemeElevation>(visible),
        Some(&ThemeElevation::new(ElevationLevel::Level4))
    );
    assert_eq!(
        app.world().get::<BackgroundColor>(visible),
        Some(&BackgroundColor(
            theme.color_scheme().color(SemanticToken::PrimaryContainer)
        ))
    );

    let explicit = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .color(Color::srgb(0.25, 0.5, 0.75))
            .title("Explicit")
            .spawn(parent, theme)
    });
    assert_eq!(
        app.world().get::<BackgroundColor>(explicit),
        Some(&BackgroundColor(Color::srgb(0.25, 0.5, 0.75)))
    );
}

#[test]
fn default_card_sizes_to_its_content_in_a_row() {
    // Flutter's `Card` sizes to its child (`card.dart:253-270`), so a
    // default card in a `Row` takes its content width instead of the
    // row's width; an explicit width still wins.
    use bevy::ui::{ComputedNode, FlexDirection};

    let mut app = test_app_with_ui();
    let theme = current_theme(&app);
    let mut cards = Vec::new();
    {
        let mut commands = app.world_mut().commands();
        // One card per row: in a shared row the default flex shrink would
        // compress the fixed-width card instead of proving its width.
        for fixed in [false, true] {
            let row = commands
                .spawn(Node {
                    width: Val::Px(400.0),
                    height: Val::Px(200.0),
                    flex_direction: FlexDirection::Row,
                    ..Node::default()
                })
                .id();
            commands.entity(row).with_children(|children| {
                let builder = Md3Card::<()>::new().title("Card");
                let builder = if fixed {
                    builder.width(Md3SizeMode::Fixed(320.0))
                } else {
                    builder
                };
                cards.push(builder.spawn(children, &theme));
            });
        }
        // A fixed-size content block wider than the title text, so the
        // content width is known without relying on font metrics.
        commands.entity(cards[0]).with_children(|children| {
            children.spawn(Node {
                width: Val::Px(120.0),
                height: Val::Px(10.0),
                ..Node::default()
            });
        });
    }
    app.world_mut().flush();
    for _ in 0..3 {
        app.update();
    }

    let content_card = app
        .world()
        .get::<ComputedNode>(cards[0])
        .expect("computed content card");
    let content_width = content_card.size().x * content_card.inverse_scale_factor;
    assert!(
        content_width > 120.0,
        "content plus 16 dp padding per side exceeds the 120 dp block, got {content_width}"
    );
    assert!(
        content_width < 200.0,
        "content-sized card stays well below the 400 dp row, got {content_width}"
    );

    let fixed_card = app
        .world()
        .get::<ComputedNode>(cards[1])
        .expect("computed fixed card");
    let fixed_width = fixed_card.size().x * fixed_card.inverse_scale_factor;
    assert!(
        (fixed_width - 320.0).abs() < 1.0,
        "an explicit width still wins, got {fixed_width}"
    );
}

#[test]
fn card_margin_is_directional_and_semantic_container_projects() {
    // Flutter `Card.margin` is an `EdgeInsetsGeometry` (`card.dart:210-217`):
    // directional edges resolve against the theme direction, so an RTL
    // start margin lands on the physical right. `semanticContainer`
    // (`card.dart:91,253-267`) projects onto the foundation
    // `SemanticsProperties::container` flag.
    use bevy_ui_material::LayoutDirection;
    use bevy_ui_material::core::a11y::Md3A11yMeta;
    use bevy_ui_material::core::layout::Md3EdgeInsets;

    let mut app = test_app();
    let ltr_theme = current_theme(&app);
    let mut rtl_theme = ltr_theme.clone();
    rtl_theme.set_direction(LayoutDirection::Rtl);
    // top 1, right (end) 2, bottom 3, left (start) 4.
    let margin = Md3EdgeInsets::new(1.0, 2.0, 3.0, 4.0);
    let mut cards = Vec::new();
    {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        commands.entity(parent).with_children(|children| {
            cards.push(
                Md3Card::<()>::new()
                    .margin(margin)
                    .title("LTR")
                    .spawn(children, &ltr_theme),
            );
            cards.push(
                Md3Card::<()>::new()
                    .margin(margin)
                    .semantic_container(false)
                    .title("RTL")
                    .spawn(children, &rtl_theme),
            );
        });
    }
    app.world_mut().flush();
    app.update();
    app.update();

    let ltr_node = app.world().get::<Node>(cards[0]).expect("ltr card node");
    assert_eq!(
        ltr_node.margin,
        UiRect::new(Val::Px(4.0), Val::Px(2.0), Val::Px(1.0), Val::Px(3.0)),
        "LTR: the start margin is the physical left margin"
    );
    let rtl_node = app.world().get::<Node>(cards[1]).expect("rtl card node");
    assert_eq!(
        rtl_node.margin,
        UiRect::new(Val::Px(2.0), Val::Px(4.0), Val::Px(1.0), Val::Px(3.0)),
        "RTL: the start margin is the physical right margin"
    );

    let ltr_meta = app.world().get::<Md3A11yMeta>(cards[0]).expect("ltr meta");
    assert_eq!(
        ltr_meta.semantic_container,
        Some(true),
        "cards record Flutter's default `semanticContainer = true`"
    );
    let rtl_meta = app.world().get::<Md3A11yMeta>(cards[1]).expect("rtl meta");
    assert_eq!(rtl_meta.semantic_container, Some(false));

    let ltr_properties = app
        .world()
        .get::<bevy_ui_foundation::SemanticsProperties>(cards[0])
        .expect("projected ltr properties");
    assert!(
        ltr_properties.container,
        "the default card is a semantic container"
    );
    let rtl_properties = app
        .world()
        .get::<bevy_ui_foundation::SemanticsProperties>(cards[1])
        .expect("projected rtl properties");
    assert!(
        !rtl_properties.container,
        "`semantic_container(false)` projects to `container = false`"
    );
}
