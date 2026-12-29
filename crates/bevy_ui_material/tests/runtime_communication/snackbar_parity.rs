//! Snackbar behavior-split parity tests (md-surfaces WP-3): fixed/floating
//! animation mapping, width/margin rules, action overflow, swipe dismiss,
//! and builder overrides. Split from `snackbars.rs` for the LOC limit.

use super::common::{
    assert_close, hit_data, pointer, pump, px, spawn_widget, test_app_with_raised_clamp,
};
use super::{EPS, observe_dismissed, push};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::With;
use bevy::picking::events::{PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::{Node, Val, Vec2};
use bevy::ui::{AlignSelf, ComputedNode, FlexDirection, UiRect};
use bevy_ui_foundation::UiOpacity;

use bevy_ui_material::components::communication::{
    DismissReason, Md3Snackbar, Md3SnackbarActionButton, Md3SnackbarBehavior,
    Md3SnackbarBehaviorTag, Md3SnackbarCloseButton, Md3SnackbarDismissDirection,
    Md3SnackbarTrailingRow, Md3SnackbarTransition, SNACKBAR_TRANSITION_DURATION_SECS,
};

/// Returns the single action button below `snackbar`.
fn action_button(app: &mut App, snackbar: Entity) -> Entity {
    let _ = snackbar;
    let world = app.world_mut();
    let mut query = world.query_filtered::<Entity, With<Md3SnackbarActionButton>>();
    query.iter(world).next().expect("snackbar action button")
}
/// Returns the trailing-controls row below `snackbar`.
fn trailing_row(app: &mut App) -> Entity {
    let world = app.world_mut();
    let mut query = world.query_filtered::<Entity, With<Md3SnackbarTrailingRow>>();
    query.iter(world).next().expect("snackbar trailing row")
}
/// Seeds a fake laid-out size on `entity` (the rig's headless layout trick).
fn seed_computed(app: &mut App, entity: Entity, size: Vec2) {
    app.world_mut().entity_mut(entity).insert(ComputedNode {
        size,
        ..ComputedNode::default()
    });
}

#[test]
fn fixed_snackbar_enter_is_opaque_with_fast_out_slow_in_height() {
    // F23: fixed bars use `fastOutSlowIn` height and no fade-in — painted
    // opacity is 1 from the first frame (`snack_bar.dart:30,867-874`).
    let mut app = test_app_with_raised_clamp();
    let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Saved").spawn(commands, parent, theme)
    });
    assert_eq!(
        app.world().get::<Md3SnackbarBehaviorTag>(snackbar),
        Some(&Md3SnackbarBehaviorTag::new(Md3SnackbarBehavior::Fixed))
    );
    let content = app.world().get::<Children>(snackbar).expect("children")[0];
    seed_computed(&mut app, content, Vec2::new(400.0, 48.0));
    pump(&mut app, SNACKBAR_TRANSITION_DURATION_SECS * 0.2);
    assert_close(
        app.world().get::<UiOpacity>(snackbar).expect("opacity").0,
        1.0,
        EPS,
        "fixed bars never fade in",
    );
    let height = px(app.world().get::<Node>(snackbar).expect("node").height);
    // fastOutSlowIn(0.2) ≈ 0.28 → ≈13 dp of the 48 dp bar (the floating
    // easeInOutQuart(0.2) would paint only ≈1.5 dp).
    assert!(
        height > 5.0 && height < 48.0,
        "fixed height follows fastOutSlowIn, got {height}"
    );
}

#[test]
fn snackbar_width_only_applies_when_floating_and_zeroes_margin() {
    // F27: width is floating-only and mutually exclusive with the margin.
    let mut app = test_app_with_raised_clamp();
    let floating = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Wide")
            .floating()
            .with_width(320.0)
            .spawn(commands, parent, theme)
    });
    // The clip wrapper around the surface carries the width/margin.
    let wrapper_of = |app: &App, surface: Entity| {
        app.world()
            .get::<bevy::ecs::hierarchy::ChildOf>(surface)
            .expect("surface parent")
            .parent()
    };
    let node = app
        .world()
        .get::<Node>(wrapper_of(&app, floating))
        .expect("node");
    assert_eq!(node.width, Val::Px(320.0));
    assert_eq!(node.margin, UiRect::all(Val::Px(0.0)));
    assert_eq!(
        node.padding,
        UiRect::all(Val::Px(0.0)),
        "a set width also zeroes the wrapper inset padding"
    );

    let fixed = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Wide")
            .with_width(320.0)
            .spawn(commands, parent, theme)
    });
    let node = app
        .world()
        .get::<Node>(wrapper_of(&app, fixed))
        .expect("node");
    assert_eq!(node.width, Val::Auto, "width is ignored for fixed bars");
}

#[test]
fn snackbar_action_overflow_flips_content_to_column() {
    // F24: action wider than 25 % of the content flips the row to a column
    // with the action end-aligned (`snack_bar.dart:735-740`).
    let mut app = test_app_with_raised_clamp();
    let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Saved")
            .floating()
            .with_action("Undo")
            .spawn(commands, parent, theme)
    });
    let content = app.world().get::<Children>(snackbar).expect("children")[0];
    let button = action_button(&mut app, snackbar);
    let trailing = trailing_row(&mut app);
    seed_computed(&mut app, content, Vec2::new(400.0, 48.0));
    seed_computed(&mut app, button, Vec2::new(200.0, 40.0));
    pump(&mut app, 0.0);
    assert_eq!(
        app.world()
            .get::<Node>(content)
            .expect("content")
            .flex_direction,
        FlexDirection::Column
    );
    assert_eq!(
        app.world()
            .get::<Node>(trailing)
            .expect("trailing row")
            .align_self,
        AlignSelf::End,
        "the grouped trailing row end-aligns under the message"
    );

    seed_computed(&mut app, button, Vec2::new(64.0, 40.0));
    pump(&mut app, 0.0);
    assert_eq!(
        app.world()
            .get::<Node>(content)
            .expect("content")
            .flex_direction,
        FlexDirection::Row
    );
    assert_eq!(
        app.world()
            .get::<Node>(trailing)
            .expect("trailing row")
            .align_self,
        AlignSelf::Auto
    );
}

/// Re-audit F12: Flutter's overflow metric combines the action and the
/// close icon (`actionAndIconWidth`, `snack_bar.dart:714-740`), but with
/// Flutter's own terms — action *text* width + `actionHorizontalMargin`
/// (`padding.right / 2` = 8dp floating) and the close icon's fixed 24dp
/// `iconSize` (the `?? 0 + iconHorizontalMargin` term loses by precedence),
/// NOT the laid-out 40dp close button. Both trailing controls sit in one
/// grouped row that end-aligns as a unit when flipped.
#[test]
fn snackbar_overflow_metric_includes_close_icon() {
    let mut app = test_app_with_raised_clamp();
    let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Saved")
            .floating()
            .with_action("Undo")
            .with_close_icon()
            .spawn(commands, parent, theme)
    });
    let content = app.world().get::<Children>(snackbar).expect("children")[0];
    let button = action_button(&mut app, snackbar);
    let close = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<Md3SnackbarCloseButton>>();
        query.iter(world).next().expect("close button")
    };
    let trailing = trailing_row(&mut app);
    // Action and close share the trailing row under the content.
    assert_eq!(
        app.world().get::<bevy::ecs::hierarchy::ChildOf>(button),
        app.world().get::<bevy::ecs::hierarchy::ChildOf>(close),
        "action and close are grouped in one trailing row"
    );
    assert_eq!(
        app.world()
            .get::<bevy::ecs::hierarchy::ChildOf>(button)
            .expect("action parent")
            .parent(),
        trailing
    );
    seed_computed(&mut app, content, Vec2::new(400.0, 48.0));
    // Flutter numerator: (120 - 32dp button padding) + 8dp margin + 24dp
    // icon = 120/400 = 30 % > the 0.25 threshold.
    seed_computed(&mut app, button, Vec2::new(120.0, 40.0));
    seed_computed(&mut app, close, Vec2::new(80.0, 40.0));
    pump(&mut app, 0.0);
    assert_eq!(
        app.world()
            .get::<Node>(content)
            .expect("content")
            .flex_direction,
        FlexDirection::Column,
        "action + close together overflow"
    );
    assert_eq!(
        app.world()
            .get::<Node>(trailing)
            .expect("trailing row")
            .align_self,
        AlignSelf::End,
        "the grouped trailing row end-aligns when flipped"
    );

    // Shrinking the laid-out close button changes nothing (Flutter counts
    // the fixed 24dp icon size); shrinking the action text restores the row:
    // (64 - 32) + 8 + 24 = 64/400 = 16 %.
    seed_computed(&mut app, button, Vec2::new(64.0, 40.0));
    pump(&mut app, 0.0);
    assert_eq!(
        app.world()
            .get::<Node>(content)
            .expect("content")
            .flex_direction,
        FlexDirection::Row,
        "a small action restores the one-line row"
    );
    assert_eq!(
        app.world()
            .get::<Node>(trailing)
            .expect("trailing row")
            .align_self,
        AlignSelf::Auto
    );
}

/// Regression (browser sample `material-md3snackbar`, 412dp viewport): the
/// floating "Message archived" + Undo + close bar used to flip into a
/// column because the sync measured full painted button widths
/// (52dp action + ~43dp close = ~95/350 = 27 % > 25 %). Flutter's metric
/// for the same bar is text 36dp + 8dp margin + 24dp icon = 68/350 ≈ 19 %,
/// so the one-line row must survive.
#[test]
fn snackbar_sample_width_keeps_one_line_row() {
    let mut app = test_app_with_raised_clamp();
    let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Message archived")
            .floating()
            .with_action("Undo")
            .with_close_icon()
            .spawn(commands, parent, theme)
    });
    let content = app.world().get::<Children>(snackbar).expect("children")[0];
    let button = action_button(&mut app, snackbar);
    let close = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<Md3SnackbarCloseButton>>();
        query.iter(world).next().expect("close button")
    };
    seed_computed(&mut app, content, Vec2::new(350.0, 48.0));
    // Laid-out boxes: action text 36dp + 32dp button padding (16dp per side,
    // floating); close button 40dp + its horizontal margins.
    seed_computed(&mut app, button, Vec2::new(68.0, 40.0));
    seed_computed(&mut app, close, Vec2::new(42.7, 40.0));
    pump(&mut app, 0.0);
    assert_eq!(
        app.world()
            .get::<Node>(content)
            .expect("content")
            .flex_direction,
        FlexDirection::Row,
        "Flutter's metric keeps the sample bar on one line"
    );
}

/// The action is a stock `TextButton` (`snack_bar.dart:206-213`) under a
/// theme padding of the full horizontal padding per side
/// (`snack_bar.dart:746-751`), wrapped in an outer `Padding` of half that
/// (`actionHorizontalMargin`, `snack_bar.dart:695-696,744-745`), with the M3
/// `minimumSize` of 64x40 dp (`text_button.dart:554-555`). Flutter centres
/// the painted 40 dp `Material` inside the padded 48 dp `_InputPadding`
/// tap target (`button_style_button.dart:578-589,735-749`), so the pickable
/// footprint root floors at 48 dp tall with only the horizontal margin
/// outside it, while the painted 64x40 dp surface (minimum size + theme
/// padding) is its centred, non-pickable child carrying the ripple clip.
/// The old single node reserved the vertical 4 dp as margin — outside the
/// pick rect — so the top/bottom 4 dp strips of the tap target (e.g. the
/// parity pointer 4 dp below the bar top) never hovered or pressed.
#[test]
fn snackbar_action_button_matches_text_button_geometry() {
    use bevy::picking::Pickable;
    use bevy_ui_material::effects::ripple::{Md3RipplePaintTarget, Md3RippleState};

    for (floating, padding_dp, margin_dp) in [(false, 24.0, 12.0), (true, 16.0, 8.0)] {
        let mut app = test_app_with_raised_clamp();
        let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
            let builder = Md3Snackbar::new("Saved").with_action("Undo");
            let builder = if floating {
                builder.floating()
            } else {
                builder
            };
            builder.spawn(commands, parent, theme)
        });
        let button = action_button(&mut app, snackbar);
        let node = app.world().get::<Node>(button).expect("action node");
        assert_eq!(
            node.min_width,
            Val::Px(64.0),
            "footprint floors at the TextButton minimum width (floating={floating})"
        );
        assert_eq!(
            node.min_height,
            Val::Px(48.0),
            "padded 48dp tap-target footprint is the pickable border box (floating={floating})"
        );
        assert_eq!(
            node.margin.left,
            Val::Px(margin_dp),
            "actionHorizontalMargin (floating={floating})"
        );
        assert_eq!(node.margin.right, Val::Px(margin_dp));
        assert_eq!(
            node.margin.top,
            Val::ZERO,
            "no vertical margin: it sits outside the pick rect and stays dead"
        );
        assert_eq!(node.margin.bottom, Val::ZERO);
        assert_eq!(
            node.padding,
            UiRect::ZERO,
            "padding paints inside the surface"
        );

        let painted = app
            .world()
            .get::<Children>(button)
            .expect("action children")[0];
        let painted_node = app.world().get::<Node>(painted).expect("painted node");
        assert_eq!(
            painted_node.min_width,
            Val::Px(64.0),
            "TextButton minimumSize width on the painted surface (floating={floating})"
        );
        assert_eq!(
            painted_node.min_height,
            Val::Px(40.0),
            "painted 40dp height"
        );
        assert_eq!(
            painted_node.padding,
            UiRect::horizontal(Val::Px(padding_dp)),
            "TextButtonTheme padding on the painted surface (floating={floating})"
        );
        assert_eq!(
            painted_node.margin,
            UiRect::ZERO,
            "the painted surface never reserves tap-target margin"
        );
        assert_eq!(
            app.world().get::<Pickable>(painted),
            Some(&Pickable::IGNORE),
            "pointer input belongs to the footprint root"
        );
        // The ripple state rides the footprint root (hover/press), but its
        // ink clips to the painted 40dp surface, like Flutter's Material
        // inside `_InputPadding`.
        assert!(
            app.world().get::<Md3RippleState>(button).is_some(),
            "ripple state rides the action button root"
        );
        assert_eq!(
            app.world().get::<Md3RipplePaintTarget>(button),
            Some(&Md3RipplePaintTarget(painted)),
            "ripple paints on the 40dp surface, not the 48dp footprint"
        );
    }

    // The close `IconButton` splits the same way: a 40dp painted circle
    // centred in the 48dp padded footprint, horizontal margin only outside.
    let mut app = test_app_with_raised_clamp();
    let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Saved")
            .with_close_icon()
            .spawn(commands, parent, theme)
    });
    let _ = snackbar;
    let close = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<Md3SnackbarCloseButton>>();
        query.iter(world).next().expect("close button")
    };
    let close_node = app.world().get::<Node>(close).expect("close node");
    assert_eq!(close_node.min_height, Val::Px(48.0), "close tap footprint");
    assert_eq!(close_node.margin.top, Val::ZERO);
    assert_eq!(close_node.margin.bottom, Val::ZERO);
    let close_painted = app.world().get::<Children>(close).expect("close children")[0];
    let painted_node = app
        .world()
        .get::<Node>(close_painted)
        .expect("close painted");
    assert_eq!(painted_node.width, Val::Px(40.0));
    assert_eq!(painted_node.height, Val::Px(40.0));
}

/// Regression (browser sample `material-md3snackbar`): the action ("Undo")
/// and the close button activated but painted no hover/press feedback —
/// they were spawned without the ripple/state-layer runtime that Flutter's
/// `TextButton`/`IconButton` carry (`snack_bar.dart:206-214,700-707`). Both
/// now carry a transparent-base ripple tinted by their foreground role
/// (action `inversePrimary`, close `onInverseSurface`), a state-layer fade
/// and an interaction state; a press starts the splash, a hover raises the
/// state layer, and a disabled action stays inert.
#[test]
fn snackbar_action_and_close_carry_ripple_state_layers() {
    use bevy::ui::Pressed;
    use bevy_ui_material::core::interaction::Md3InteractionState;
    use bevy_ui_material::effects::ripple::{Md3RipplePhase, Md3RippleState};
    use bevy_ui_material::effects::state_layer::Md3StateLayerFade;
    use bevy_ui_material::foundations::color::SemanticToken;

    let mut app = test_app_with_raised_clamp();
    let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Message archived")
            .floating()
            .with_action("Undo")
            .with_close_icon()
            .spawn(commands, parent, theme)
    });
    let button = action_button(&mut app, snackbar);
    let close = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<Md3SnackbarCloseButton>>();
        query.iter(world).next().expect("close button")
    };
    for (entity, token) in [
        (button, SemanticToken::InversePrimary),
        (close, SemanticToken::InverseOnSurface),
    ] {
        let ripple = app
            .world()
            .get::<Md3RippleState>(entity)
            .expect("trailing control carries ripple state");
        assert_eq!(ripple.state_layer_token, token);
        assert_eq!(ripple.base_alpha, 0.0, "ink blends over the bar surface");
        assert!(
            app.world().get::<Md3StateLayerFade>(entity).is_some(),
            "trailing control carries the state-layer fade"
        );
        assert!(
            app.world().get::<Md3InteractionState>(entity).is_some(),
            "trailing control carries the interaction state"
        );

        // Hover raises the state layer through the fade (driven by the
        // picking interaction, like a real pointer).
        app.world_mut()
            .entity_mut(entity)
            .insert(bevy::picking::hover::PickingInteraction::Hovered);
        pump(&mut app, 0.06);
        let hovered_alpha = app
            .world()
            .get::<Md3RippleState>(entity)
            .expect("ripple state")
            .state_alpha;
        assert!(
            hovered_alpha > 0.01,
            "hover paints a state layer, got alpha {hovered_alpha}"
        );
        app.world_mut()
            .entity_mut(entity)
            .insert(bevy::picking::hover::PickingInteraction::default());
        pump(&mut app, 0.06);

        // Press starts the ripple splash.
        app.world_mut()
            .entity_mut(entity)
            .insert((Pressed, bevy::picking::hover::PickingInteraction::Pressed));
        pump(&mut app, 0.03);
        let pressed = app
            .world()
            .get::<Md3RippleState>(entity)
            .expect("ripple state");
        assert_eq!(pressed.phase, Md3RipplePhase::Expanding);
        assert!(pressed.state_alpha > 0.0, "press paints the pressed layer");
        app.world_mut()
            .entity_mut(entity)
            .remove::<Pressed>()
            .insert(bevy::picking::hover::PickingInteraction::default());
        pump(&mut app, 0.25);
    }

    // A disabled action is inert: no ripple runtime at all.
    let mut app = test_app_with_raised_clamp();
    let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Saved")
            .floating()
            .with_action("Undo")
            .action_enabled(false)
            .spawn(commands, parent, theme)
    });
    let button = action_button(&mut app, snackbar);
    assert!(
        app.world().get::<Md3RippleState>(button).is_none(),
        "disabled action carries no ripple"
    );
}

/// Drives one complete swipe of `distance` dp on `snackbar` and pumps the
/// foundation movement settle (200 ms, `dismissible.dart:114`) to its end.
fn swipe(app: &mut App, snackbar: Entity, distance: Vec2) {
    app.world_mut().trigger(PointerDragStart {
        entity: snackbar,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.world_mut().trigger(PointerDrag {
        entity: snackbar,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance,
        delta: distance,
    });
    pump(app, 0.0);
    app.world_mut().trigger(PointerDragEnd {
        entity: snackbar,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance,
    });
    pump(app, 0.25);
}

/// Drives one complete downward swipe of `dy` dp on `snackbar`.
fn swipe_down(app: &mut App, snackbar: Entity, dy: f32) {
    swipe(app, snackbar, Vec2::new(0.0, dy));
}

#[test]
fn snackbar_swipe_snaps_back_below_threshold_and_dismisses_above() {
    // F25/WP-13: the foundation `Dismissible` runtime owns the swipe —
    // past 40 % of the bar height it dismisses with
    // `DismissReason::Swipe`; below it the bar settles back and the
    // runtime releases `Node.top` (`snack_bar.dart:834-848`).
    let mut app = test_app_with_raised_clamp();
    let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Saved").spawn(commands, parent, theme)
    });
    seed_computed(&mut app, snackbar, Vec2::new(400.0, 48.0));
    let dismissed = observe_dismissed(&mut app, snackbar);

    swipe_down(&mut app, snackbar, 8.0);
    assert_eq!(
        app.world().get::<Node>(snackbar).expect("node").top,
        Val::Auto,
        "below-threshold swipe settles back and releases the offset"
    );
    assert!(dismissed.lock().expect("dismiss log").is_empty());
    assert!(
        !app.world()
            .get::<Md3SnackbarTransition>(snackbar)
            .expect("transition")
            .exiting
    );

    swipe_down(&mut app, snackbar, 32.0);
    assert_eq!(
        *dismissed.lock().expect("dismiss log"),
        vec![DismissReason::Swipe]
    );
    assert!(
        app.world()
            .get::<Md3SnackbarTransition>(snackbar)
            .expect("transition")
            .exiting,
        "dismissed swipe starts the exit transition"
    );
}

#[test]
fn snackbar_swipe_directions_map_onto_foundation_dismissible() {
    // WP-13/M17: every non-`None` direction installs a foundation
    // `DismissibleState` on the surface (1:1 mapping, 0.4 threshold,
    // 200 ms movement, no resize — Flutter `Dismissible` defaults
    // `dismissible.dart:112-114` plus SnackBar's `resizeDuration: null`,
    // `snack_bar.dart:837`); `None` installs nothing.
    use bevy_ui_foundation::{DismissDirection, DismissibleState};
    let mut app = test_app_with_raised_clamp();
    for (direction, foundation) in [
        (Md3SnackbarDismissDirection::Down, DismissDirection::Down),
        (Md3SnackbarDismissDirection::Up, DismissDirection::Up),
        (
            Md3SnackbarDismissDirection::Horizontal,
            DismissDirection::Horizontal,
        ),
        (
            Md3SnackbarDismissDirection::Vertical,
            DismissDirection::Vertical,
        ),
    ] {
        assert!(direction.allows_swipe());
        assert_eq!(direction.foundation_direction(), foundation);
        let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
            Md3Snackbar::new("Saved")
                .dismiss_direction(direction)
                .spawn(commands, parent, theme)
        });
        let state = app
            .world()
            .get::<DismissibleState>(snackbar)
            .expect("swipe surface carries the foundation state");
        assert_eq!(state.direction, foundation);
        assert_eq!(state.dismiss_threshold, 0.4);
        assert_eq!(state.movement_duration_ms, 200.0);
        assert_eq!(state.resize_duration_ms, 0.0);
    }
    assert!(!Md3SnackbarDismissDirection::None.allows_swipe());
    let none_snackbar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Saved")
            .dismiss_direction(Md3SnackbarDismissDirection::None)
            .spawn(commands, parent, theme)
    });
    assert!(
        app.world().get::<DismissibleState>(none_snackbar).is_none(),
        "None installs no swipe runtime"
    );
}

#[test]
fn snackbar_swipe_up_and_vertical_dismiss_with_upward_travel() {
    // WP-13/M17: `Up` was previously declared but inert; it now dismisses
    // on upward travel (negative y), and `Vertical` accepts either sign.
    for direction in [
        Md3SnackbarDismissDirection::Up,
        Md3SnackbarDismissDirection::Vertical,
    ] {
        let mut app = test_app_with_raised_clamp();
        let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
            Md3Snackbar::new("Saved")
                .dismiss_direction(direction)
                .spawn(commands, parent, theme)
        });
        seed_computed(&mut app, snackbar, Vec2::new(400.0, 48.0));
        let dismissed = observe_dismissed(&mut app, snackbar);
        swipe(&mut app, snackbar, Vec2::new(0.0, -32.0));
        assert_eq!(
            *dismissed.lock().expect("dismiss log"),
            vec![DismissReason::Swipe],
            "upward swipe dismisses for {direction:?}"
        );
        let node = app.world().get::<Node>(snackbar).expect("node");
        assert_eq!(
            node.top,
            Val::Px(-48.0),
            "dismissal offset travels a full bar height upward for {direction:?}"
        );
    }
}

#[test]
fn snackbar_swipe_horizontal_uses_width_threshold_both_ways() {
    // WP-13/M17: horizontal swipes measure against the bar width (40 % of
    // 400 dp = 160 dp), in both directions.
    let mut app = test_app_with_raised_clamp();
    let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Saved")
            .dismiss_direction(Md3SnackbarDismissDirection::Horizontal)
            .spawn(commands, parent, theme)
    });
    seed_computed(&mut app, snackbar, Vec2::new(400.0, 48.0));
    let dismissed = observe_dismissed(&mut app, snackbar);

    swipe(&mut app, snackbar, Vec2::new(100.0, 0.0));
    assert_eq!(
        app.world().get::<Node>(snackbar).expect("node").left,
        Val::Auto,
        "100 dp is below 40 % of the 400 dp width: snap-back"
    );
    assert!(dismissed.lock().expect("dismiss log").is_empty());

    swipe(&mut app, snackbar, Vec2::new(-200.0, 0.0));
    assert_eq!(
        *dismissed.lock().expect("dismiss log"),
        vec![DismissReason::Swipe],
        "200 dp leftward travel dismisses"
    );
    assert_eq!(
        app.world().get::<Node>(snackbar).expect("node").left,
        Val::Px(-400.0),
        "dismissal offset travels a full bar width"
    );
}

#[test]
fn snackbar_horizontal_swipe_yields_to_perpendicular_drag() {
    // WP-13 step 5: the foundation arena rule rejects a
    // perpendicular-dominant drag before acceptance, so a vertical drag
    // on a horizontal snackbar belongs to the enclosing scroll view and
    // never offsets the bar.
    let mut app = test_app_with_raised_clamp();
    let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Saved")
            .dismiss_direction(Md3SnackbarDismissDirection::Horizontal)
            .spawn(commands, parent, theme)
    });
    seed_computed(&mut app, snackbar, Vec2::new(400.0, 48.0));
    let dismissed = observe_dismissed(&mut app, snackbar);

    swipe(&mut app, snackbar, Vec2::new(10.0, 80.0));
    let node = app.world().get::<Node>(snackbar).expect("node");
    assert_eq!(node.left, Val::Auto, "perpendicular drag never offsets");
    assert_eq!(node.top, Val::Auto, "perpendicular drag never offsets");
    assert!(dismissed.lock().expect("dismiss log").is_empty());
}

#[test]
fn snackbar_swipe_dismiss_advances_queue_exactly_once() {
    // WP-13: the translated dismissal drops the queue entry and reports
    // `Md3Dismissed(Swipe)` exactly once; the next entry becomes current.
    use bevy_ui_material::components::communication::Md3SnackbarQueue;
    let mut app = test_app_with_raised_clamp();
    let first_listener = app.world_mut().spawn(Node::default()).id();
    let second_listener = app.world_mut().spawn(Node::default()).id();
    let first_dismissed = observe_dismissed(&mut app, first_listener);
    let second_dismissed = observe_dismissed(&mut app, second_listener);
    {
        let mut queue = app.world_mut().resource_mut::<Md3SnackbarQueue>();
        let _ = queue.push(
            Md3Snackbar::new("First")
                .persistent()
                .for_entity(first_listener),
        );
        let _ = queue.push(
            Md3Snackbar::new("Second")
                .persistent()
                .for_entity(second_listener),
        );
    }
    let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("First").spawn(commands, parent, theme)
    });
    seed_computed(&mut app, snackbar, Vec2::new(400.0, 48.0));

    swipe_down(&mut app, snackbar, 32.0);
    pump(&mut app, 0.5);
    assert_eq!(
        *first_dismissed.lock().expect("dismiss log"),
        vec![DismissReason::Swipe],
        "swipe dismissal reported once"
    );
    assert!(second_dismissed.lock().expect("dismiss log").is_empty());
    let queue = app.world().resource::<Md3SnackbarQueue>();
    assert_eq!(queue.len(), 1);
    assert_eq!(
        queue.current().expect("second is current").message,
        "Second"
    );
}

#[test]
fn snackbar_swipe_horizontal_rtl_still_dismisses() {
    // WP-13: RTL mirroring inside the foundation runtime keeps a
    // horizontal swipe dismissible (the bar travels with the drag sign).
    use bevy_ui_foundation::DismissibleState;
    let mut app = test_app_with_raised_clamp();
    let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Saved")
            .dismiss_direction(Md3SnackbarDismissDirection::Horizontal)
            .spawn(commands, parent, theme)
    });
    seed_computed(&mut app, snackbar, Vec2::new(400.0, 48.0));
    if let Some(mut state) = app.world_mut().get_mut::<DismissibleState>(snackbar) {
        state.rtl = true;
    }
    let dismissed = observe_dismissed(&mut app, snackbar);
    swipe(&mut app, snackbar, Vec2::new(-200.0, 0.0));
    assert_eq!(
        *dismissed.lock().expect("dismiss log"),
        vec![DismissReason::Swipe]
    );
}

#[test]
fn fixed_snackbar_exit_has_no_fade_only_height() {
    // Re-audit F02: fixed M3 bars are wrapped in no fade transition in
    // Flutter (`snack_bar.dart:867-874`); the exit is the height curve
    // alone, so painted opacity stays 1 while the height collapses.
    let mut app = test_app_with_raised_clamp();
    let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Saved").spawn(commands, parent, theme)
    });
    let content = app.world().get::<Children>(snackbar).expect("children")[0];
    seed_computed(&mut app, content, Vec2::new(400.0, 48.0));
    pump(&mut app, SNACKBAR_TRANSITION_DURATION_SECS);
    app.world_mut()
        .get_mut::<Md3SnackbarTransition>(snackbar)
        .expect("transition")
        .begin_exit();
    pump(&mut app, SNACKBAR_TRANSITION_DURATION_SECS * 0.5);
    assert_close(
        app.world().get::<UiOpacity>(snackbar).expect("opacity").0,
        1.0,
        EPS,
        "fixed bars never fade out in M3",
    );
    let transition = app
        .world()
        .get::<Md3SnackbarTransition>(snackbar)
        .expect("transition");
    assert_close(transition.exit, 0.5, EPS, "half of the exit");
    let height = px(app.world().get::<Node>(snackbar).expect("node").height);
    assert!(
        height > 0.0 && height < 48.0,
        "fixed exit collapses the height, got {height}"
    );
}

#[test]
fn snackbar_overrides_and_disabled_action_apply() {
    // M06/F26/F27: padding, elevation, shape radius, dismiss direction and
    // bottom inset overrides land on the surface; a disabled action is
    // inert (no tab stop, disabled marker).
    use bevy_ui_material::core::layout::Md3EdgeInsets;
    use bevy_ui_material::{ElevationLevel, Md3Disabled, ThemeElevation};

    let mut app = test_app_with_raised_clamp();
    let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Saved")
            .floating()
            .with_action("Undo")
            .action_enabled(false)
            .padding_override(Md3EdgeInsets::all(10.0))
            .elevation(ElevationLevel::Level5)
            .shape_radius_override(12.0)
            .dismiss_direction(Md3SnackbarDismissDirection::None)
            .bottom_inset_dp(6.0)
            .spawn(commands, parent, theme)
    });
    let node = app.world().get::<Node>(snackbar).expect("node");
    assert_eq!(node.border_radius.top_left.x, Val::Px(12.0));
    assert_eq!(
        app.world().get::<ThemeElevation>(snackbar),
        Some(&ThemeElevation::new(ElevationLevel::Level5))
    );
    // Floating bottom inset 10 + standalone bottom inset 6, carried as the
    // clip wrapper's padding (Flutter's `Padding(padding: margin, …)` inside
    // the `ClipRect`): Bevy's overflow clip ends at the padding box, so as a
    // margin the inset would sit outside the clip rect and the floating
    // bar's shadow would be clipped off entirely. This assertion fails on
    // the margin placement.
    let wrapper = app
        .world()
        .get::<bevy::ecs::hierarchy::ChildOf>(snackbar)
        .expect("surface parent")
        .parent();
    let wrapper_node = app.world().get::<Node>(wrapper).expect("wrapper node");
    assert_eq!(wrapper_node.padding.bottom, Val::Px(16.0));
    assert_eq!(wrapper_node.margin.bottom, Val::Px(0.0));

    let content = app.world().get::<Children>(snackbar).expect("children")[0];
    let content_node = app.world().get::<Node>(content).expect("content");
    assert_eq!(content_node.padding.left, Val::Px(10.0));

    let button = action_button(&mut app, snackbar);
    assert!(
        app.world().get::<Md3Disabled>(button).is_some(),
        "disabled action carries the disabled marker"
    );
    assert!(
        app.world()
            .get::<bevy_ui_material::core::a11y::Md3A11yMeta>(button)
            .is_some_and(|meta| meta.disabled),
        "disabled action reports disabled a11y"
    );
}

/// Re-audit F12: the visibility timer starts only after the entrance
/// completes (Flutter creates it on animation completion,
/// `material/scaffold.dart:407-412`), so a hosted surface's first
/// 250 ms frame does not consume the display duration.
#[test]
fn snackbar_queue_timer_waits_for_the_entrance() {
    use bevy_ui_material::components::communication::Md3SnackbarQueue;
    let mut app = test_app_with_raised_clamp();
    let listener = app.world_mut().spawn(Node::default()).id();
    let dismissed = observe_dismissed(&mut app, listener);

    // The pushed entry (id 0) and the spawned surface (entry id 0) are
    // the same hosted snackbar.
    let id = push(
        &mut app,
        Md3Snackbar::new("Saved")
            .with_duration(1.0)
            .for_entity(listener),
    );
    assert_eq!(id, 0);
    let _surface = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Saved").spawn(commands, parent, theme)
    });

    pump(&mut app, 0.5);
    assert_eq!(
        app.world().resource::<Md3SnackbarQueue>().len(),
        1,
        "the entrance frame does not feed the timer"
    );
    assert!(dismissed.lock().expect("dismiss log").is_empty());

    pump(&mut app, 0.5);
    assert_eq!(
        app.world().resource::<Md3SnackbarQueue>().len(),
        1,
        "only half of the duration has run since the entrance"
    );
    assert!(dismissed.lock().expect("dismiss log").is_empty());

    pump(&mut app, 0.5);
    assert!(app.world().resource::<Md3SnackbarQueue>().is_empty());
    assert_eq!(
        *dismissed.lock().expect("dismiss log"),
        vec![DismissReason::Programmatic]
    );
}
