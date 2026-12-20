//! md-surfaces WP-28-2 acceptance tests (F08/F27/F34/F36-Rest).
//!
//! * F08: an explicit `content_padding` override pads a custom
//!   `spawn_with_content` subtree in the `AlertDialog` content wrapper
//!   (`material/dialog.dart:863-878`); the unset path stays unpadded.
//! * F27-Rest: `ExpansionTile.splashColor` reaches both ink channels
//!   (single-layer fade *and* stacked highlights, `expansion_tile.dart:
//!   137-149,653`) and the painted ripple material uses the splash RGB.
//! * F34-Rest: `BoxConstraints(maxWidth: infinity)` is expressible through
//!   `constraints(...)`, `max_width_dp(INFINITY)`, `unbounded_width()` and
//!   the theme slot, replacing the 640 dp M3 default
//!   (`material/bottom_sheet.dart:353-354,414-418`).
//! * F36-Rest: generic typed pop values complete a route receiver exactly
//!   once (`Future<T?>`, `dialog.dart:1621`, `bottom_sheet.dart:1286`), and
//!   the traversal-edge carrier ends on dismiss / reactivates the modal
//!   underneath.

use super::common::{
    current_theme, press_pointer, root, spawn_ui_frame, test_app, test_app_containment, tick,
};
use super::subtree;

use std::time::Duration;

use bevy::app::App;
use bevy::asset::Assets;
use bevy::color::{Color, LinearRgba};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::prelude::Node;
use bevy::ui::{UiRect, Val};
use bevy::ui_render::prelude::MaterialNode;
use bevy_ui_foundation::{BoxConstraints, FocusScopeState};

use bevy_ui_material::components::containment::{
    Md3BottomSheet, Md3Dialog, Md3ExpansionTile, Md3ExpansionTileParts, Md3TraversalEdgeBehavior,
    TraversalEdgeBehavior, open_dialog, show_dialog_with_value, show_dialog_with_value_and_content,
    show_modal_bottom_sheet_with_value, show_modal_bottom_sheet_with_value_and_content,
};
use bevy_ui_material::core::events::{DismissReason, Md3Dismissed};
use bevy_ui_material::core::layout::{Md3EdgeInsets, Md3LayoutSpec};
use bevy_ui_material::effects::{Md3RippleMaterial, Md3StackedHighlights, Md3StateLayerFade};
use bevy_ui_material::{Md3BottomSheetThemeData, Md3RouteValuePopped, pop_route_with_value};

const fn insets(top: f32, right: f32, bottom: f32, left: f32) -> Md3EdgeInsets {
    Md3EdgeInsets::new(top, right, bottom, left)
}

const fn rect(top: f32, right: f32, bottom: f32, left: f32) -> UiRect {
    UiRect::new(Val::Px(left), Val::Px(right), Val::Px(top), Val::Px(bottom))
}

fn node_of(app: &App, entity: Entity) -> Node {
    app.world()
        .get::<Node>(entity)
        .expect("entity node")
        .clone()
}

fn spec_of(app: &App, entity: Entity) -> Md3LayoutSpec {
    *app.world()
        .get::<Md3LayoutSpec>(entity)
        .expect("layout spec")
}

#[derive(Component)]
struct CustomContent;

fn find_custom_content(app: &App, dialog: Entity) -> Entity {
    subtree(app, dialog)
        .into_iter()
        .find(|entity| app.world().entity(*entity).contains::<CustomContent>())
        .expect("custom content entity")
}

fn assert_color_close(got: LinearRgba, want: Color, what: &str) {
    let want = want.to_linear();
    assert!(
        (got.red - want.red).abs() < 1.0e-3
            && (got.green - want.green).abs() < 1.0e-3
            && (got.blue - want.blue).abs() < 1.0e-3,
        "{what}: got ({}, {}, {}), want ({}, {}, {})",
        got.red,
        got.green,
        got.blue,
        want.red,
        want.green,
        want.blue
    );
}

// ---------------------------------------------------------------------------
// F08: content_padding on custom content
// ---------------------------------------------------------------------------

#[test]
fn dialog_content_padding_wraps_custom_content_when_overridden() {
    // Flutter's `AlertDialog` pads every `content` widget with
    // `effectiveContentPadding` (`dialog.dart:847-878`). On the Bevy side
    // the explicit `content_padding` override applies to the custom
    // `spawn_with_content` subtree too; at text scale 1.0 the override
    // lands verbatim (top/right/bottom/left = 12/22/32/42 dp).
    let mut app = test_app();
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .title("Title")
            .content_padding(insets(12.0, 22.0, 32.0, 42.0))
            .spawn_with_content(parent, theme, |content, _dialog| {
                content.spawn((Node::default(), CustomContent));
            })
    });

    let custom = find_custom_content(&app, dialog);
    let wrapper = app
        .world()
        .get::<ChildOf>(custom)
        .expect("custom content parent")
        .parent();
    let wrapper_node = node_of(&app, wrapper);
    assert_eq!(
        wrapper_node.padding,
        rect(12.0, 22.0, 32.0, 42.0),
        "contentPadding wraps the custom content section"
    );
    assert!(
        (wrapper_node.flex_shrink - 1.0).abs() < 1e-6 && wrapper_node.min_height == Val::Px(0.0),
        "the padded custom-content wrapper stays flexible (Flutter Flexible child)"
    );

    // Scrollable dialogs wrap the custom content the same way inside the
    // scroll viewport.
    let scrollable = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .title("Scrollable")
            .scrollable(true)
            .content_padding(insets(12.0, 22.0, 32.0, 42.0))
            .spawn_with_content(parent, theme, |content, _dialog| {
                content.spawn((Node::default(), CustomContent));
            })
    });
    let custom = find_custom_content(&app, scrollable);
    let wrapper = app
        .world()
        .get::<ChildOf>(custom)
        .expect("scrollable custom content parent")
        .parent();
    assert_eq!(
        node_of(&app, wrapper).padding,
        rect(12.0, 22.0, 32.0, 42.0),
        "scrollable custom content receives the same content padding"
    );

    // Without an override the historical unpadded `Dialog(child:)` path
    // stands (this is also how Md3SimpleDialog carries its own padding).
    let plain = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .title("Plain")
            .spawn_with_content(parent, theme, |content, _dialog| {
                content.spawn((Node::default(), CustomContent));
            })
    });
    let custom = find_custom_content(&app, plain);
    let wrapper = app
        .world()
        .get::<ChildOf>(custom)
        .expect("plain custom content parent")
        .parent();
    assert_eq!(
        node_of(&app, wrapper).padding,
        UiRect::ZERO,
        "unset content_padding keeps custom content unpadded"
    );
}

// ---------------------------------------------------------------------------
// F27-Rest: splash color in Fade + Stacked + Ripple of the header
// ---------------------------------------------------------------------------

#[test]
fn expansion_tile_splash_color_reaches_fade_stacked_and_ripple() {
    // Flutter `ExpansionTile.splashColor` is forwarded to the header
    // ListTile's InkWell splash (`expansion_tile.dart:137-149,653`,
    // `list_tile.dart:991`, `ink_well.dart:1095-1096`). The crate's ink
    // model feeds both the single-layer fade and the stacked highlights,
    // and the ripple shader reads the composed state-layer RGB, so the
    // splash color must reach all three.
    let mut app = test_app_containment(Duration::from_millis(50));
    app.init_resource::<Assets<Md3RippleMaterial>>();
    let splash = Color::srgb(1.0, 0.25, 0.5);
    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("Details")
            .splash_color(splash)
            .spawn(parent, theme)
    });
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("tile parts");

    let fade = app
        .world()
        .get::<Md3StateLayerFade>(parts.header)
        .expect("header fade");
    assert_eq!(
        fade.pressed_tint,
        Some(splash),
        "splashColor reaches the fade pressed channel"
    );

    let stacked = *app
        .world()
        .get::<Md3StackedHighlights>(parts.header)
        .expect("header stacked highlights");
    assert!(stacked.plain_ink_well);
    assert_eq!(
        stacked.pressed_tint,
        Some(splash),
        "splashColor reaches the stacked pressed channel (button/FAB precedent)"
    );

    // Plain-InkWell pressed composition: the splash RGB at Flutter's
    // light `ThemeData.highlightColor` alpha (0x66BCBCBC → 0x66/255 =
    // 102/255) above the pressed-pointer hover layer (4 % black,
    // `interaction_flags`: a pressed pointer also counts as hovered).
    let theme = current_theme(&app);
    let highlight_alpha = theme.ink_colors().highlight.to_srgba().alpha;
    assert!((highlight_alpha - 102.0 / 255.0).abs() < 1e-6);
    let hover_alpha = 0.04;
    let mut pressed_only = stacked;
    pressed_only.advance(false, false, true, false, 0.2, false);
    let pressed_color = pressed_only.composed(Some(&theme), Color::BLACK).to_srgba();
    assert!((pressed_color.alpha - highlight_alpha).abs() < 1e-6);
    assert!((pressed_color.red - 1.0).abs() < 1e-3);
    assert!((pressed_color.green - 0.25).abs() < 1e-3);
    assert!((pressed_color.blue - 0.5).abs() < 1e-3);

    let mut hovered_pressed = stacked;
    hovered_pressed.advance(true, false, true, false, 0.2, false);
    let stacked_alpha = 1.0 - (1.0 - hover_alpha) * (1.0 - highlight_alpha);
    let stacked_color = hovered_pressed
        .composed(Some(&theme), Color::BLACK)
        .to_srgba();
    assert!((stacked_color.alpha - stacked_alpha).abs() < 1e-6);
    // Hover black sits under the opaque-ish pressed layer, so the
    // composed RGB is the splash sRGB scaled by highlight/stack alpha.
    let splash_srgb = splash.to_srgba();
    let kept = highlight_alpha / stacked_alpha;
    assert!((stacked_color.red - splash_srgb.red * kept).abs() < 1e-4);
    assert!((stacked_color.green - splash_srgb.green * kept).abs() < 1e-4);
    assert!((stacked_color.blue - splash_srgb.blue * kept).abs() < 1e-4);

    // Pressing the header paints the splash colour through the ripple
    // material's state-layer colour (stacked hover under pressed splash)
    // and the composed pressed alpha through `state_alpha`.
    press_pointer(&mut app, parts.header);
    tick(&mut app, Duration::from_secs_f32(0.2));
    let handle = app
        .world()
        .get::<MaterialNode<Md3RippleMaterial>>(parts.header)
        .expect("header ripple material")
        .0
        .id();
    let material = app
        .world()
        .resource::<Assets<Md3RippleMaterial>>()
        .get(handle)
        .expect("material asset");
    assert_color_close(
        material.state_layer_color,
        hovered_pressed.composed(Some(&theme), Color::BLACK),
        "ripple material state_layer_color follows splashColor",
    );
    assert!(
        (material.state_alpha - stacked_alpha).abs() < 1e-4,
        "pressed stack alpha {}, want {stacked_alpha}",
        material.state_alpha
    );
}

// ---------------------------------------------------------------------------
// F34-Rest: unbounded bottom-sheet width
// ---------------------------------------------------------------------------

#[test]
fn bottom_sheet_unbounded_width_is_expressible() {
    // Flutter `BottomSheet.constraints` replaces the 640 dp M3 default
    // when passed `BoxConstraints(maxWidth: infinity)`
    // (`bottom_sheet.dart:353-354,414-418`); the Bevy builder exposes the
    // same explicit-unbounded state through `constraints(...)`,
    // `max_width_dp(INFINITY)`, `unbounded_width()` and the theme slot.
    let mut app = test_app();

    let boxed = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .constraints(BoxConstraints::new(0.0, f32::INFINITY, 0.0, f32::INFINITY))
            .title("Boxed unbounded")
            .spawn(parent, theme)
    });
    let node = node_of(&app, boxed);
    assert_eq!(
        node.max_width,
        Val::Auto,
        "BoxConstraints(maxWidth: infinity) removes the width cap"
    );
    assert_eq!(node.width, Val::Percent(100.0));
    assert_eq!(spec_of(&app, boxed).max_width, None);

    let direct = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .max_width_dp(f32::INFINITY)
            .title("Direct unbounded")
            .spawn(parent, theme)
    });
    assert_eq!(node_of(&app, direct).max_width, Val::Auto);
    assert_eq!(spec_of(&app, direct).max_width, None);

    let method = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .unbounded_width()
            .title("Method unbounded")
            .spawn(parent, theme)
    });
    assert_eq!(node_of(&app, method).max_width, Val::Auto);
    assert_eq!(spec_of(&app, method).max_width, None);

    // A width floor stays while the upper bound is unbounded.
    let floored = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .min_width_dp(200.0)
            .constraints(BoxConstraints::new(0.0, f32::INFINITY, 0.0, f32::INFINITY))
            .title("Floored unbounded")
            .spawn(parent, theme)
    });
    let node = node_of(&app, floored);
    assert_eq!(node.min_width, Val::Px(200.0));
    assert_eq!(node.max_width, Val::Auto);
    let spec = spec_of(&app, floored);
    assert_eq!(spec.min_width, Some(200.0));
    assert_eq!(spec.max_width, None);

    // Theme tri-state: `Some(INFINITY)` means explicitly unbounded, wins
    // under a finite widget cap only when unset, and a widget finite cap
    // still beats an unbounded theme.
    let themed = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .theme_data(Md3BottomSheetThemeData {
                max_width_dp: Some(f32::INFINITY),
                ..Md3BottomSheetThemeData::default()
            })
            .title("Theme unbounded")
            .spawn(parent, theme)
    });
    assert_eq!(node_of(&app, themed).max_width, Val::Auto);
    assert_eq!(spec_of(&app, themed).max_width, None);

    let widget_wins = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .theme_data(Md3BottomSheetThemeData {
                max_width_dp: Some(f32::INFINITY),
                ..Md3BottomSheetThemeData::default()
            })
            .max_width_dp(500.0)
            .title("Widget cap")
            .spawn(parent, theme)
    });
    assert_eq!(node_of(&app, widget_wins).max_width, Val::Px(500.0));
    assert_eq!(spec_of(&app, widget_wins).max_width, Some(500.0));

    let unbounded_wins = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .theme_data(Md3BottomSheetThemeData {
                max_width_dp: Some(480.0),
                ..Md3BottomSheetThemeData::default()
            })
            .unbounded_width()
            .title("Widget unbounded")
            .spawn(parent, theme)
    });
    assert_eq!(node_of(&app, unbounded_wins).max_width, Val::Auto);
    assert_eq!(spec_of(&app, unbounded_wins).max_width, None);
}

// ---------------------------------------------------------------------------
// F36-Rest: typed pop value + traversal carrier lifecycle
// ---------------------------------------------------------------------------

#[derive(Debug, PartialEq, Eq)]
struct Choice {
    id: u32,
    label: String,
}

#[test]
fn typed_route_value_delivers_exactly_once() {
    // Flutter's `showDialog<T>` / `showModalBottomSheet<T>` complete
    // `Future<T?>` exactly once with the `Navigator.pop(value)` payload
    // (`dialog.dart:1621-1665`, `bottom_sheet.dart:1286-1333`).
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let (dialog, mut receiver) = {
        let mut commands = app.world_mut().commands();
        show_dialog_with_value::<Choice>(
            &mut commands,
            parent,
            &theme,
            Md3Dialog::new().title("Choose"),
        )
    };
    app.update();
    assert_eq!(receiver.try_take(), None, "pending before the pop");

    let chosen = Choice {
        id: 7,
        label: "seven".to_owned(),
    };
    {
        let mut commands = app.world_mut().commands();
        pop_route_with_value(&mut commands, dialog, chosen);
    }
    app.update();
    let popped = receiver
        .try_take()
        .expect("route completed")
        .expect("typed pop value present");
    assert_eq!(
        popped,
        Choice {
            id: 7,
            label: "seven".to_owned(),
        }
    );
    assert_eq!(receiver.try_take(), None, "drained after one completion");

    app.world_mut().trigger(Md3Dismissed {
        entity: dialog,
        reason: DismissReason::Escape,
    });
    app.update();
    assert_eq!(
        receiver.try_take(),
        None,
        "a second dismissal cannot deliver a second outcome"
    );

    // A dismissal without a value completes with `None` (Flutter's
    // `null`), also exactly once.
    let (barrier, mut barrier_receiver) = {
        let mut commands = app.world_mut().commands();
        show_dialog_with_value::<u32>(
            &mut commands,
            parent,
            &theme,
            Md3Dialog::new().title("Barrier"),
        )
    };
    app.update();
    app.world_mut().trigger(Md3Dismissed {
        entity: barrier,
        reason: DismissReason::OutsideClick,
    });
    app.update();
    assert_eq!(barrier_receiver.try_take(), Some(None));
    app.world_mut().trigger(Md3Dismissed {
        entity: barrier,
        reason: DismissReason::Escape,
    });
    app.update();
    assert_eq!(barrier_receiver.try_take(), None);

    // The content variant mounts the host subtree and carries the same
    // typed channel; the explicit value event + dismissal pair works too.
    let mut content_slot = None;
    let (dialog, mut content_receiver) = {
        let mut commands = app.world_mut().commands();
        show_dialog_with_value_and_content::<String, _>(
            &mut commands,
            parent,
            &theme,
            Md3Dialog::new().title("Content"),
            |content, _surface| {
                content_slot = Some(content.spawn(Node::default()).id());
            },
        )
    };
    app.update();
    assert!(content_slot.is_some(), "content closure ran");
    app.world_mut().trigger(Md3RouteValuePopped {
        entity: dialog,
        value: Some("dialog-value".to_owned()),
    });
    app.world_mut().trigger(Md3Dismissed {
        entity: dialog,
        reason: DismissReason::Programmatic,
    });
    app.update();
    assert_eq!(
        content_receiver.try_take(),
        Some(Some("dialog-value".to_owned()))
    );
    assert_eq!(content_receiver.try_take(), None);

    // Sheet routes expose the same generic value channel, including the
    // content-and-value variant.
    let mut sheet_content_slot = None;
    let (sheet, mut sheet_receiver) = {
        let mut commands = app.world_mut().commands();
        show_modal_bottom_sheet_with_value_and_content::<String, _>(
            &mut commands,
            parent,
            &theme,
            Md3BottomSheet::new().title("Sheet"),
            |content, _surface| {
                sheet_content_slot = Some(content.spawn(Node::default()).id());
            },
        )
    };
    app.update();
    assert!(sheet_content_slot.is_some(), "sheet content closure ran");
    {
        let mut commands = app.world_mut().commands();
        pop_route_with_value(&mut commands, sheet, "sheet-value".to_owned());
    }
    app.update();
    assert_eq!(
        sheet_receiver.try_take(),
        Some(Some("sheet-value".to_owned()))
    );
    app.world_mut().trigger(Md3Dismissed {
        entity: sheet,
        reason: DismissReason::Swipe,
    });
    app.update();
    assert_eq!(sheet_receiver.try_take(), None);

    let (plain_sheet, mut plain_sheet_receiver) = {
        let mut commands = app.world_mut().commands();
        show_modal_bottom_sheet_with_value::<u32>(
            &mut commands,
            parent,
            &theme,
            Md3BottomSheet::new().title("Plain sheet"),
        )
    };
    app.update();
    app.world_mut().trigger(Md3Dismissed {
        entity: plain_sheet,
        reason: DismissReason::OutsideClick,
    });
    app.update();
    assert_eq!(plain_sheet_receiver.try_take(), Some(None));
}

#[test]
fn traversal_edge_behavior_carrier_ends_on_dismiss_and_stack_restores() {
    // WP-28-2/F36: the route traversal carrier lives with the open modal
    // lifecycle — a dismissed surface keeps its exit transition but must
    // stop publishing its edge policy; dismissing the top route restores
    // the underlying open route's carrier, and reopening restores its own.
    let mut app = test_app();
    assert_eq!(
        app.world().resource::<FocusScopeState>().edge_behavior,
        TraversalEdgeBehavior::ClosedLoop
    );

    let bottom = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .title("Bottom")
            .traversal_edge_behavior(TraversalEdgeBehavior::Stop)
            .spawn(parent, theme)
    });
    assert_eq!(
        app.world().resource::<FocusScopeState>().edge_behavior,
        TraversalEdgeBehavior::Stop
    );

    let top = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .title("Top")
            .traversal_edge_behavior(TraversalEdgeBehavior::Leave)
            .spawn(parent, theme)
    });
    assert_eq!(
        app.world().resource::<FocusScopeState>().edge_behavior,
        TraversalEdgeBehavior::Leave,
        "the most recently opened route wins"
    );

    app.world_mut().trigger(Md3Dismissed {
        entity: top,
        reason: DismissReason::OutsideClick,
    });
    app.update();
    assert!(
        app.world().get::<Md3TraversalEdgeBehavior>(top).is_none(),
        "the dismissed surface drops its traversal carrier"
    );
    assert_eq!(
        app.world().resource::<FocusScopeState>().edge_behavior,
        TraversalEdgeBehavior::Stop,
        "dismissing the top route reactivates the open route beneath it"
    );

    app.world_mut().trigger(Md3Dismissed {
        entity: bottom,
        reason: DismissReason::Programmatic,
    });
    app.update();
    assert!(
        app.world()
            .get::<Md3TraversalEdgeBehavior>(bottom)
            .is_none()
    );
    assert_eq!(
        app.world().resource::<FocusScopeState>().edge_behavior,
        TraversalEdgeBehavior::ClosedLoop,
        "the last carrier ending restores Flutter's closedLoop default"
    );

    // A closed spawn publishes no carrier; reopening restores it from the
    // stash.
    let closed = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .open(false)
            .title("Reopens")
            .traversal_edge_behavior(TraversalEdgeBehavior::Leave)
            .spawn(parent, theme)
    });
    assert!(
        app.world()
            .get::<Md3TraversalEdgeBehavior>(closed)
            .is_none(),
        "a closed dialog does not publish a carrier"
    );
    assert_eq!(
        app.world().resource::<FocusScopeState>().edge_behavior,
        TraversalEdgeBehavior::ClosedLoop
    );
    {
        let mut commands = app.world_mut().commands();
        open_dialog(&mut commands, closed);
    }
    app.update();
    app.update();
    assert_eq!(
        app.world()
            .get::<Md3TraversalEdgeBehavior>(closed)
            .map(|carrier| carrier.0),
        Some(TraversalEdgeBehavior::Leave),
        "reopening restores the authored carrier"
    );
    assert_eq!(
        app.world().resource::<FocusScopeState>().edge_behavior,
        TraversalEdgeBehavior::Leave
    );

    // Sheets share the same lifecycle.
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .title("Sheet")
            .traversal_edge_behavior(TraversalEdgeBehavior::Stop)
            .spawn(parent, theme)
    });
    assert_eq!(
        app.world().resource::<FocusScopeState>().edge_behavior,
        TraversalEdgeBehavior::Stop
    );
    app.world_mut().trigger(Md3Dismissed {
        entity: sheet,
        reason: DismissReason::Swipe,
    });
    app.update();
    assert!(
        app.world().get::<Md3TraversalEdgeBehavior>(sheet).is_none(),
        "a dismissed sheet drops its traversal carrier"
    );
    assert_eq!(
        app.world().resource::<FocusScopeState>().edge_behavior,
        TraversalEdgeBehavior::Leave,
        "the reopened dialog's carrier remains the active stack top"
    );
}
