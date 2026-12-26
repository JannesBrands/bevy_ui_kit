//! WP-2 (md-buttons Z-01/B01): the tap-target footprint is a pickable
//! outer `Button` node and the painted surface its centred, non-pickable
//! child — Flutter's painted `Material` inside `_InputPadding`
//! (`button_style_button.dart:578-613,735-749`, `kMinInteractiveDimension`
//! 48 dp). Before WP-2 the footprint was reserved as `Node` margin on the
//! painted node; margin sits outside Bevy's pick rect, so the 4 dp strips
//! around a 40 dp surface were dead click area.

use super::common::{
    assert_close, children_of, current_theme, hit_data, install_test_font, painted_of, pointer_at,
    root, test_app, test_app_with_ui,
};

use super::{hover, observe_activate};

use std::sync::atomic::Ordering;

use bevy::ecs::entity::Entity;
use bevy::picking::Pickable;
use bevy::picking::events::{PointerClick, PointerPress};
use bevy::picking::hover::PickingInteraction;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::{AlignItems, Node, Val, Vec2};
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy::ui_widgets::Button as UiWidgetButton;

use bevy_ui_material::Md3ActionPaintedSurface;
use bevy_ui_material::components::actions::{
    CommonButton, ExtendedFab, Md3ButtonIcon, Md3ButtonVariant, Md3CommonButton, Md3ExtendedFab,
    Md3Fab, Md3FabSize, Md3IconButton, Md3IconButtonVariant, Md3TapTargetSize,
};
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::effects::ripple::{Md3RipplePaintTarget, Md3RipplePhase};

/// Returns `(centre, size)` of an entity's laid-out rect in logical pixels.
fn laid_out_rect(app: &bevy::app::App, entity: Entity) -> (Vec2, Vec2) {
    let world = app.world();
    let computed = world
        .get::<ComputedNode>(entity)
        .expect("entity laid out by UiPlugin");
    let size = computed.size() * computed.inverse_scale_factor();
    let centre = world
        .get::<UiGlobalTransform>(entity)
        .expect("global transform")
        .to_scale_angle_translation()
        .2
        * computed.inverse_scale_factor();
    (centre, size)
}

#[test]
fn wp2_hierarchy_root_carries_interaction_painted_child_carries_visuals() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let common = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Save")
            .variant(Md3ButtonVariant::Filled)
            .icon(Md3IconId::Add)
            .spawn(&mut commands, parent, &theme)
    };
    let icon_button = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite)
            .variant(Md3IconButtonVariant::Filled)
            .spawn(&mut commands, parent, &theme)
    };
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add)
            .size(Md3FabSize::Small)
            .spawn(&mut commands, parent, &theme)
    };
    let extended = {
        let mut commands = app.world_mut().commands();
        Md3ExtendedFab::new(Md3IconId::Add, "Create").spawn(&mut commands, parent, &theme)
    };
    app.update();

    // Every action root carries the redirect marker, the native button,
    // and the interaction state; its only child is the painted surface.
    for root_entity in [common, icon_button, fab, extended] {
        let marker = app
            .world()
            .get::<Md3ActionPaintedSurface>(root_entity)
            .expect("painted-surface marker on the root");
        assert_ne!(marker.painted, root_entity, "painted surface is a child");
        assert_eq!(
            children_of(&app, root_entity),
            vec![marker.painted],
            "the root's only child is the painted surface"
        );
        assert!(
            app.world().get::<UiWidgetButton>(root_entity).is_some(),
            "the pickable footprint root is the native Button"
        );
        assert!(
            app.world()
                .get::<Md3InteractionState>(root_entity)
                .is_some(),
            "interaction state stays on the root"
        );
        assert_eq!(
            app.world()
                .get::<Md3RipplePaintTarget>(root_entity)
                .expect("ripple paint target")
                .0,
            marker.painted,
            "the ripple paints on the inner surface"
        );
        assert_eq!(
            app.world().get::<Pickable>(marker.painted),
            Some(&Pickable::IGNORE),
            "the painted surface never steals pointer input"
        );
        assert!(
            app.world().get::<UiWidgetButton>(marker.painted).is_none(),
            "the painted surface is not a button"
        );
    }

    // Label and icon live under the painted surface, not under the root.
    let painted = painted_of(&app, common);
    let common_children = children_of(&app, painted);
    assert_eq!(common_children.len(), 2, "icon and label under the surface");
    assert!(
        app.world()
            .get::<Md3ButtonIcon>(common_children[0])
            .is_some(),
        "start-aligned icon leads the painted row"
    );

    // The extended FAB's label entity is a painted-surface child too.
    let label = app
        .world()
        .get::<ExtendedFab>(extended)
        .expect("extended fab spec")
        .label_entity;
    assert!(
        children_of(&app, painted_of(&app, extended)).contains(&label),
        "the extended FAB label lives on the painted surface"
    );

    // Painted geometry carries no tap-target margin (WP-2): the 40 dp
    // painted height sits centred inside the footprint root's floored
    // 48 dp border box. The centring offset (4 dp at the painted
    // minimum) comes from layout alignment, not from padding baked
    // into the root from the painted minimum (re-audit B01).
    let painted_node = super::common::node(&app, common);
    assert_eq!(painted_node.min_height, Val::Px(40.0));
    assert_eq!(painted_node.margin, bevy::ui::UiRect::ZERO);
    let root_node = app
        .world()
        .get::<Node>(common)
        .expect("root footprint node");
    assert_eq!(root_node.min_height, Val::Px(48.0));
    assert_eq!(root_node.min_width, Val::Px(64.0));
    assert_eq!(root_node.padding, bevy::ui::UiRect::ZERO);
    assert_eq!(root_node.margin, bevy::ui::UiRect::ZERO);
}

#[test]
fn wp2_layout_root_footprint_at_least_48dp_painted_surface_keeps_tier_size() {
    // Real Taffy layout through `UiPlugin`: a 40 dp painted surface is
    // centred in the >= 48 dp pickable footprint
    // (`button_style_button.dart:578-589` › `_InputPadding`).
    let mut app = test_app_with_ui();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let icon_button = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite)
            .variant(Md3IconButtonVariant::Filled)
            .spawn(&mut commands, parent, &theme)
    };
    let common = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Save")
            .variant(Md3ButtonVariant::Filled)
            .spawn(&mut commands, parent, &theme)
    };
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add)
            .size(Md3FabSize::Small)
            .spawn(&mut commands, parent, &theme)
    };
    // The shrink-wrap button gets its own non-stretching parent: in the
    // shared row above, the default cross-axis stretch would pull its
    // root up to the 48 dp height of its padded siblings and mask the
    // hug property asserted below.
    let shrink_parent = app
        .world_mut()
        .spawn(Node {
            align_items: AlignItems::FlexStart,
            ..Node::default()
        })
        .id();
    let shrink_wrap = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Save")
            .tap_target_size(Md3TapTargetSize::ShrinkWrap)
            .spawn(&mut commands, shrink_parent, &theme)
    };
    app.update();
    app.update();

    // Icon button: 40x40 painted inside the 48x48 footprint.
    let (root_centre, root_size) = laid_out_rect(&app, icon_button);
    let (painted_centre, painted_size) = laid_out_rect(&app, painted_of(&app, icon_button));
    assert_close(root_size.x, 48.0, 0.01, "icon footprint width");
    assert_close(root_size.y, 48.0, 0.01, "icon footprint height");
    assert_close(painted_size.x, 40.0, 0.01, "icon painted width");
    assert_close(painted_size.y, 40.0, 0.01, "icon painted height");
    assert_close(painted_centre.x, root_centre.x, 0.01, "painted centred (x)");
    assert_close(painted_centre.y, root_centre.y, 0.01, "painted centred (y)");

    // Baseline common button: 40 dp painted height in the 48 dp footprint;
    // the 64 dp painted minimum width already exceeds the footprint.
    let (_, common_root) = laid_out_rect(&app, common);
    let (_, common_painted) = laid_out_rect(&app, painted_of(&app, common));
    assert_close(common_root.y, 48.0, 0.01, "common footprint height");
    assert_close(common_painted.y, 40.0, 0.01, "common painted height");
    assert_close(
        common_root.x,
        common_painted.x,
        0.01,
        "common widths coincide",
    );

    // Small FAB: 40 dp painted diameter inside the 48 dp footprint.
    let (_, fab_root) = laid_out_rect(&app, fab);
    let (_, fab_painted) = laid_out_rect(&app, painted_of(&app, fab));
    assert_close(fab_root.x, 48.0, 0.01, "small FAB footprint width");
    assert_close(fab_root.y, 48.0, 0.01, "small FAB footprint height");
    assert_close(fab_painted.x, 40.0, 0.01, "small FAB painted width");
    assert_close(fab_painted.y, 40.0, 0.01, "small FAB painted height");

    // Shrink-wrap: footprint collapses onto the painted surface (zero
    // inset) — `tap_footprint_dp` 0 must not be re-inflated to 48 dp by
    // the outer node, and the laid-out root hugs the painted surface on
    // both axes (in its own non-stretching parent, see above).
    let (wrap_root_centre, wrap_root) = laid_out_rect(&app, shrink_wrap);
    let (wrap_painted_centre, wrap_painted) = laid_out_rect(&app, painted_of(&app, shrink_wrap));
    assert_close(wrap_painted.y, 40.0, 0.01, "shrink-wrap painted height");
    assert_close(
        wrap_root.y,
        wrap_painted.y,
        0.01,
        "shrink-wrap root hugs painted height",
    );
    assert_close(
        wrap_root.x,
        wrap_painted.x,
        0.01,
        "shrink-wrap root hugs painted width",
    );
    assert_close(
        wrap_painted_centre.x,
        wrap_root_centre.x,
        0.01,
        "shrink-wrap painted centred (x)",
    );
    assert_close(
        wrap_painted_centre.y,
        wrap_root_centre.y,
        0.01,
        "shrink-wrap painted centred (y)",
    );
    let wrap_outer = app
        .world()
        .get::<Node>(shrink_wrap)
        .expect("shrink-wrap root node");
    assert_eq!(wrap_outer.min_height, Val::Px(40.0));
    assert_eq!(wrap_outer.padding, bevy::ui::UiRect::ZERO);
}

#[test]
fn wp2_press_in_the_4dp_inset_zone_fires_on_the_root() {
    // The 4 dp strips around a 40 dp surface are inside the root's pick
    // rect (WP-2) but outside the painted rect: hover/press/activate must
    // fire there, exactly like Flutter's hit-test redirect onto the child
    // (`button_style_button.dart:736-748`). Before WP-2 those strips were
    // margin — outside the pick rect entirely.
    let mut app = test_app_with_ui();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let icon_button = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite)
            .variant(Md3IconButtonVariant::Filled)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();

    let (centre, root_size) = laid_out_rect(&app, icon_button);
    let (_, painted_size) = laid_out_rect(&app, painted_of(&app, icon_button));
    assert_close(root_size.x, 48.0, 0.01, "footprint width");
    assert_close(painted_size.x, 40.0, 0.01, "painted width");

    // 2 dp inside the footprint edge, 2 dp outside the painted edge.
    let zone_point = centre + Vec2::new(-22.0, -22.0);
    let offset = (zone_point - centre).abs();
    assert!(
        offset.x < root_size.x * 0.5 && offset.y < root_size.y * 0.5,
        "zone point {zone_point:?} is inside the footprint rect {root_size:?}"
    );
    assert!(
        offset.x > painted_size.x * 0.5 || offset.y > painted_size.y * 0.5,
        "zone point {zone_point:?} is outside the painted rect {painted_size:?}"
    );

    let activations = observe_activate(&mut app, icon_button);

    // Hover reaches the root through the synthetic pointer path.
    hover(&mut app, icon_button, true);
    assert!(
        super::common::interaction(&app, icon_button).hovered,
        "hover in the inset zone marks the root hovered"
    );

    // A press at the zone point starts the ripple on the root.
    app.world_mut()
        .entity_mut(icon_button)
        .insert(PickingInteraction::Pressed);
    app.world_mut().trigger(PointerPress {
        entity: icon_button,
        pointer: pointer_at(zone_point),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    app.update();
    assert!(
        super::common::interaction(&app, icon_button).pressed,
        "press in the inset zone marks the root pressed"
    );
    assert_ne!(
        super::common::ripple(&app, icon_button).phase,
        Md3RipplePhase::Idle,
        "the press starts the ripple from the footprint zone"
    );

    // Clicking at the zone point activates the button exactly once (the
    // synthetic press → click → release pipeline the suite drives, here
    // with the pointer located in the inset strip).
    app.world_mut().trigger(PointerClick {
        entity: icon_button,
        pointer: pointer_at(zone_point),
        button: PointerButton::Primary,
        hit: hit_data(),
        duration: std::time::Duration::ZERO,
        count: 1,
    });
    app.update();
    app.world_mut()
        .entity_mut(icon_button)
        .insert(PickingInteraction::Hovered);
    app.world_mut()
        .trigger(bevy::picking::events::PointerRelease {
            entity: icon_button,
            pointer: pointer_at(zone_point),
            button: PointerButton::Primary,
            hit: hit_data(),
        });
    app.update();
    app.update();
    assert_eq!(
        activations.load(Ordering::SeqCst),
        1,
        "activation fires for a press in the 4 dp inset zone"
    );

    // The painted surface itself stayed non-pickable throughout.
    assert_eq!(
        app.world().get::<Pickable>(painted_of(&app, icon_button)),
        Some(&Pickable::IGNORE)
    );
}

#[test]
fn wp2_small_explicit_minimum_width_does_not_inflate_the_footprint() {
    // Re-audit B01, second clause: the footprint inset must not be
    // derived from the painted *minimum* width. With an explicit small
    // `minimum_width_dp` (20 dp), the actual painted surface is wider
    // than that minimum (filled-button content padding alone is
    // 24 + 24 dp, before any label width), and Flutter's
    // `_RenderInputPadding` sizes the layout box at
    // `max(childSize, minSize)` and centres the child
    // (`button_style_button.dart:695-725`) — the root hugs the actual
    // painted surface. A padding inset baked from the 20 dp minimum
    // would add 28 dp (14 per side) of phantom footprint around it.
    let mut app = test_app_with_ui();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Save changes")
            .variant(Md3ButtonVariant::Filled)
            .minimum_width_dp(20.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();

    let painted_node = super::common::node(&app, button);
    assert_eq!(
        painted_node.min_width,
        Val::Px(20.0),
        "the explicit small painted minimum is honoured"
    );

    let (root_centre, root_size) = laid_out_rect(&app, button);
    let (painted_centre, painted_size) = laid_out_rect(&app, painted_of(&app, button));
    assert!(
        painted_size.x >= 48.0 - 0.01,
        "the painted surface (content padding alone is 48 dp) must \
         outgrow the explicit 20 dp minimum for this regression to \
         bite, painted width is {}",
        painted_size.x
    );
    assert_close(
        root_size.x,
        painted_size.x,
        0.01,
        "footprint hugs the actual painted width, no stale inset",
    );
    assert_close(painted_centre.x, root_centre.x, 0.01, "painted centred (x)");
    // Vertically the painted minimum (40 dp) is still floored to the
    // 48 dp footprint with the painted surface centred.
    assert_close(root_size.y, 48.0, 0.01, "footprint height floors at 48");
    assert_close(painted_size.y, 40.0, 0.01, "painted height stays 40");
}

/// Issue #240: a common button in a stretched column (Flutter's
/// `Column(crossAxisAlignment: stretch)` / `SizedBox(width: double.infinity)`
/// around a `FilledButton`) fills the width — the *painted* surface follows
/// the root width, not just the transparent tap target. Without a width
/// preset the surface keeps its Flutter intrinsic size (the hug assertions
/// in the WP-2 layout test above), and the 48 dp footprint still centres
/// the 40 dp painted height vertically.
#[test]
fn common_button_painted_surface_follows_the_root_width() {
    use bevy::prelude::FlexDirection;

    let mut app = test_app_with_ui();
    install_test_font(&mut app);
    let theme = current_theme(&app);

    // A 280 dp panel column that stretches its children, like a Flutter
    // `Column(crossAxisAlignment: CrossAxisAlignment.stretch)`.
    let panel = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(280.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            ..Node::default()
        })
        .id();
    let stretched = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Save")
            .icon(Md3IconId::Add)
            .spawn(&mut commands, panel, &theme)
    };
    // A non-stretching panel where the host sets the root width itself
    // (issue #240: `Node.width = Val::Percent(100.0)` on the spawned root).
    let percent_panel = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(280.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            ..Node::default()
        })
        .id();
    let percent = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Save").spawn(&mut commands, percent_panel, &theme)
    };
    let capped = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Capped")
            .maximum_width_dp(200.0)
            .spawn(&mut commands, panel, &theme)
    };
    app.world_mut().flush();
    app.world_mut()
        .get_mut::<Node>(percent)
        .expect("percent root node")
        .width = Val::Percent(100.0);
    app.update();
    app.update();

    // Stretched column: root and painted surface both span the panel,
    // the painted height stays the 40 dp tier inside the 48 dp footprint.
    for (entity, expected_width, name) in [
        (stretched, 280.0, "stretched"),
        (percent, 280.0, "percent-100 root"),
        (capped, 200.0, "maximum-width-capped"),
    ] {
        let (root_centre, root_size) = laid_out_rect(&app, entity);
        let (painted_centre, painted_size) = laid_out_rect(&app, painted_of(&app, entity));
        assert_close(root_size.x, 280.0, 0.01, &format!("{name} root width"));
        assert_close(
            painted_size.x,
            expected_width,
            0.01,
            &format!("{name} painted width"),
        );
        assert_close(
            painted_size.y,
            40.0,
            0.01,
            &format!("{name} painted height"),
        );
        assert_close(root_size.y, 48.0, 0.01, &format!("{name} footprint height"));
        assert_close(
            painted_centre.x,
            root_centre.x,
            0.01,
            &format!("{name} painted centred (x)"),
        );
        assert_close(
            painted_centre.y,
            root_centre.y,
            0.01,
            &format!("{name} painted centred (y)"),
        );
    }

    // The label-only button's label stays centred in the widened surface
    // (the painted row already centres its content; widening must not
    // left-anchor it).
    let percent_painted = painted_of(&app, percent);
    let (painted_centre, _) = laid_out_rect(&app, percent_painted);
    let label = children_of(&app, percent_painted)[0];
    let (label_centre, label_size) = laid_out_rect(&app, label);
    assert!(
        label_size.x > 1.0,
        "label has a real laid-out width, got {}",
        label_size.x
    );
    assert_close(
        label_centre.x,
        painted_centre.x,
        0.01,
        "label centred in the full-width surface",
    );

    // A later spec mutation re-runs `sync_common_button_system`, which
    // rewrites the painted width/min/max — the surface must keep filling
    // the root afterwards (issue #240: the sync used to undo manual
    // widening of the painted child).
    app.world_mut()
        .get_mut::<CommonButton>(percent)
        .expect("percent spec")
        .label = Some("Save changes".to_owned());
    app.update();
    app.update();
    let (_, painted_size) = laid_out_rect(&app, percent_painted);
    assert_close(
        painted_size.x,
        280.0,
        0.01,
        "painted surface still fills the root after a spec mutation",
    );
    assert_eq!(
        app.world()
            .get::<Node>(percent_painted)
            .expect("painted node")
            .flex_grow,
        1.0,
        "the painted surface grows along the root's row axis"
    );

    // Without any width preset on the root or its parent (a plain row),
    // flex-grow has no free space to distribute: the button hugs its
    // painted surface exactly as before.
    let parent = root(&mut app);
    let plain = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Save").spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();
    let (_, root_size) = laid_out_rect(&app, plain);
    let (_, painted_size) = laid_out_rect(&app, painted_of(&app, plain));
    assert_close(
        painted_size.x,
        root_size.x,
        0.01,
        "unconstrained button: painted surface hugs the root as before",
    );
    assert!(
        painted_size.x < 280.0,
        "unconstrained button does not invent width, got {}",
        painted_size.x
    );
}
