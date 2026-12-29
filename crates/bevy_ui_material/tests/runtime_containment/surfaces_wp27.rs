//! md-surfaces WP-27-1 acceptance tests (F04–F08).
//!
//! * F04: card `surfaceTintColor` composites over the fill via
//!   `apply_surface_tint`, and `borderOnForeground` moves the outlined
//!   border between the card `Node` and a foreground overlay child.
//! * F05: card/dialog shape clip — the enum variants beyond
//!   `Clip.none` bound the surface and paint foundation corner-cutout
//!   occluders along the shape arc.
//! * F06: dialog min/max width/height constraints land on both the
//!   surface `Node` and its `Md3LayoutSpec`.
//! * F07: dialog `surfaceTintColor`/`clipBehavior`, builder and
//!   `Md3DialogThemeData` alike.
//! * F08: `AlertDialog` section padding overrides plus the
//!   `OverflowBar` configuration (`actionsAlignment`,
//!   `actionsOverflow*`, `buttonPadding`), and `SimpleDialog`
//!   `titlePadding` with dialog passthroughs.

use super::common::{children_of, current_theme, spawn_ui_frame, test_app};
use super::helpers::rect;

use bevy::color::{Alpha, Color};
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::prelude::Node;
use bevy::ui::{BackgroundColor, BorderColor, BorderRadius, Overflow, PositionType, UiRect, Val};
use bevy_ui_foundation::{
    ClipCornerOccluder, MainAxisAlignment, OverflowBarAlignment, OverflowBarNode, VerticalDirection,
};

use bevy_ui_material::Md3IconId;
use bevy_ui_material::components::containment::{
    CARD_CORNER_RADIUS_DP, DIALOG_BARRIER_ALPHA, Md3Card, Md3CardBorderOverlay,
    Md3CardClipBehavior, Md3CardVariant, Md3Dialog, Md3DialogAction, Md3DialogClipBehavior,
    Md3SimpleDialog, Md3SimpleDialogOption, SIMPLE_DIALOG_TITLE_PADDING,
};
use bevy_ui_material::core::layout::{Md3EdgeInsets, Md3LayoutSpec, Md3Overflow};
use bevy_ui_material::foundations::component_themes::{Md3CardThemeData, Md3DialogThemeData};
use bevy_ui_material::foundations::elevation::apply_surface_tint;
use bevy_ui_material::foundations::shape::ShapeSpec;
use bevy_ui_material::{SemanticToken, ThemeBackgroundColor};

const fn insets(top: f32, right: f32, bottom: f32, left: f32) -> Md3EdgeInsets {
    Md3EdgeInsets::new(top, right, bottom, left)
}

fn node_of(app: &bevy::app::App, entity: Entity) -> Node {
    app.world()
        .get::<Node>(entity)
        .expect("entity node")
        .clone()
}

fn background_of(app: &bevy::app::App, entity: Entity) -> Color {
    app.world()
        .get::<BackgroundColor>(entity)
        .expect("background colour")
        .0
}

/// RGB channels of a colour, ignoring alpha: a presented dialog's
/// entry fade propagates `UiOpacity(0)` into its background alpha, so
/// dialog tint assertions compare the painted channels, not alpha.
fn rgb_of(color: Color) -> (f32, f32, f32) {
    let srgba = color.to_srgba();
    (srgba.red, srgba.green, srgba.blue)
}

fn spec_of(app: &bevy::app::App, entity: Entity) -> Md3LayoutSpec {
    *app.world()
        .get::<Md3LayoutSpec>(entity)
        .expect("layout spec")
}

fn border_overlays(app: &bevy::app::App, card: Entity) -> Vec<Entity> {
    children_of(app, card)
        .into_iter()
        .filter(|entity| {
            app.world()
                .entity(*entity)
                .contains::<Md3CardBorderOverlay>()
        })
        .collect()
}

fn corner_occluders(app: &bevy::app::App, surface: Entity) -> Vec<Entity> {
    children_of(app, surface)
        .into_iter()
        .filter(|entity| app.world().entity(*entity).contains::<ClipCornerOccluder>())
        .collect()
}

fn radii_of(app: &bevy::app::App, occluders: &[Entity]) -> Vec<f32> {
    let mut radii: Vec<f32> = occluders
        .iter()
        .map(|entity| {
            app.world()
                .get::<ClipCornerOccluder>(*entity)
                .expect("occluder")
                .radius_px
        })
        .collect();
    radii.sort_by(|a, b| a.partial_cmp(b).expect("finite radius"));
    radii
}

// ---------------------------------------------------------------------------
// F04: card surfaceTintColor + borderOnForeground
// ---------------------------------------------------------------------------

#[test]
fn card_surface_tint_composites_over_the_fill() {
    // Flutter `Card.surfaceTintColor` (`card.dart:176,261-262`): the
    // tint is composited over the resolved fill at the opacity of the
    // elevation (M3 elevated card = 1.0 dp → 0.05).
    let mut app = test_app();
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let plain_fill = scheme.color(SemanticToken::SurfaceContainerLow);
    let tint = Color::srgb(1.0, 0.0, 0.0);

    let tinted = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .surface_tint_color(tint)
            .spawn(parent, theme)
    });
    assert_eq!(
        background_of(&app, tinted),
        apply_surface_tint(plain_fill, Some(tint), 1.0),
        "elevated card tint composites at the 1 dp elevation opacity"
    );
    assert_ne!(background_of(&app, tinted), plain_fill);
    assert!(
        app.world().get::<ThemeBackgroundColor>(tinted).is_none(),
        "a tinted fill is a spawn snapshot, not an exact-token binding"
    );

    // Builder tint wins over builder theme-data tint; theme-data tint
    // alone still applies (`card_theme.dart:255-256`).
    let blue = Color::srgb(0.0, 0.0, 1.0);
    let themed = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .theme_data(Md3CardThemeData {
                surface_tint_color: Some(blue),
                ..Md3CardThemeData::default()
            })
            .spawn(parent, theme)
    });
    assert_eq!(
        background_of(&app, themed),
        apply_surface_tint(plain_fill, Some(blue), 1.0)
    );
    let widget_wins = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .theme_data(Md3CardThemeData {
                surface_tint_color: Some(blue),
                ..Md3CardThemeData::default()
            })
            .surface_tint_color(tint)
            .spawn(parent, theme)
    });
    assert_eq!(
        background_of(&app, widget_wins),
        apply_surface_tint(plain_fill, Some(tint), 1.0),
        "the widget surfaceTintColor wins over CardThemeData"
    );

    // The transparent tint is Flutter's no-op default (`card.dart:319`):
    // plain fill and the exact-token binding both stay.
    let clear = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .surface_tint_color(Color::NONE)
            .spawn(parent, theme)
    });
    assert_eq!(background_of(&app, clear), plain_fill);
    assert!(app.world().get::<ThemeBackgroundColor>(clear).is_some());
}

#[test]
fn card_border_on_foreground_selects_overlay_vs_node_border() {
    // Flutter `borderOnForeground` defaults to `true`
    // (`card.dart:87,202`): the outlined border paints in front of the
    // content. Here it is the marked overlay child spawned last;
    // `false` keeps the border on the card node behind the children.
    let mut app = test_app();
    let theme = current_theme(&app);
    let outline = theme.color_scheme().color(SemanticToken::OutlineVariant);

    let foreground = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .variant(Md3CardVariant::Outlined)
            .title("Outlined")
            .spawn(parent, theme)
    });
    assert_eq!(node_of(&app, foreground).border, UiRect::ZERO);
    let overlays = border_overlays(&app, foreground);
    assert_eq!(overlays.len(), 1, "exactly one foreground border overlay");
    let overlay = overlays[0];
    assert_eq!(
        children_of(&app, foreground).last().copied(),
        Some(overlay),
        "the overlay is spawned last so it paints above the content"
    );
    let overlay_node = node_of(&app, overlay);
    assert_eq!(overlay_node.border, UiRect::all(Val::Px(1.0)));
    assert_eq!(overlay_node.position_type, PositionType::Absolute);
    assert_eq!(
        overlay_node.border_radius,
        BorderRadius::all(Val::Px(CARD_CORNER_RADIUS_DP))
    );
    assert_eq!(
        app.world().get::<BorderColor>(overlay),
        Some(&BorderColor::all(outline))
    );
    assert!(
        app.world()
            .get::<Pickable>(overlay)
            .is_some_and(|pickable| *pickable == Pickable::IGNORE),
        "the overlay never intercepts picking"
    );

    let behind = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .variant(Md3CardVariant::Outlined)
            .border_on_foreground(false)
            .title("Outlined")
            .spawn(parent, theme)
    });
    assert_eq!(
        node_of(&app, behind).border,
        UiRect::all(Val::Px(1.0)),
        "borderOnForeground=false keeps the Node.border form"
    );
    assert_eq!(
        app.world().get::<BorderColor>(behind),
        Some(&BorderColor::all(outline))
    );
    assert!(border_overlays(&app, behind).is_empty());

    // Borderless variants never grow an overlay either way.
    let elevated = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new().title("Elevated").spawn(parent, theme)
    });
    assert!(border_overlays(&app, elevated).is_empty());
    assert_eq!(node_of(&app, elevated).border, UiRect::ZERO);
}

// ---------------------------------------------------------------------------
// F05: card shape clip
// ---------------------------------------------------------------------------

#[test]
fn card_clip_behaviors_paint_shape_corner_occluders() {
    // Flutter `Card.clipBehavior` (`card.dart:206-208`) defaults to
    // `Clip.none`; the clipping variants here keep the rectangular
    // overflow bound and cut the corners along the 12 dp arc with the
    // foundation occluders.
    let mut app = test_app();
    let theme = current_theme(&app);
    let surface = theme.color_scheme().color(SemanticToken::Surface);

    let visible = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new().title("Visible").spawn(parent, theme)
    });
    assert_eq!(node_of(&app, visible).overflow, Overflow::visible());
    assert!(corner_occluders(&app, visible).is_empty());

    for behavior in [
        Md3CardClipBehavior::HardEdge,
        Md3CardClipBehavior::AntiAlias,
        Md3CardClipBehavior::Clip,
    ] {
        assert!(behavior.clips(), "{behavior:?} clips to the shape");
        let clipped = spawn_ui_frame(&mut app, |parent, theme| {
            Md3Card::<()>::new()
                .clip_behavior(behavior)
                .title("Clipped")
                .spawn(parent, theme)
        });
        assert_eq!(node_of(&app, clipped).overflow, Overflow::clip());
        assert_eq!(spec_of(&app, clipped).overflow, Md3Overflow::Clip);
        let occluders = corner_occluders(&app, clipped);
        assert_eq!(
            occluders.len(),
            4,
            "{behavior:?} spawns one occluder per corner"
        );
        assert_eq!(
            radii_of(&app, &occluders),
            vec![
                CARD_CORNER_RADIUS_DP,
                CARD_CORNER_RADIUS_DP,
                CARD_CORNER_RADIUS_DP,
                CARD_CORNER_RADIUS_DP
            ]
        );
        for entity in &occluders {
            let occluder = app
                .world()
                .get::<ClipCornerOccluder>(*entity)
                .expect("occluder");
            assert_eq!(
                occluder.color,
                surface.to_linear(),
                "the default backdrop is the scheme surface fill"
            );
        }
    }

    // A host-supplied backdrop tints the corner cut, and asymmetric
    // shapes cut each corner at its own radius.
    let backdrop = Color::srgb(0.1, 0.2, 0.3);
    let custom = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .shape(ShapeSpec::corners([4.0, 8.0, 12.0, 16.0]))
            .clip_behavior(Md3CardClipBehavior::HardEdge)
            .clip_backdrop_color(backdrop)
            .title("Custom")
            .spawn(parent, theme)
    });
    let occluders = corner_occluders(&app, custom);
    assert_eq!(radii_of(&app, &occluders), vec![4.0, 8.0, 12.0, 16.0]);
    for entity in &occluders {
        assert_eq!(
            app.world()
                .get::<ClipCornerOccluder>(*entity)
                .expect("occluder")
                .color,
            backdrop.to_linear()
        );
    }
}

#[test]
fn card_theme_data_clip_and_tint_fill_under_the_widget() {
    // `CardThemeData.clipBehavior`/`surfaceTintColor`
    // (`card_theme.dart:246-256`) resolve under the widget parameters.
    let mut app = test_app();
    let theme = current_theme(&app);
    let plain_fill = theme
        .color_scheme()
        .color(SemanticToken::SurfaceContainerLow);
    let tint = Color::srgb(0.0, 1.0, 0.0);

    let themed = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .theme_data(Md3CardThemeData {
                surface_tint_color: Some(tint),
                clip_behavior: Some(Md3CardClipBehavior::HardEdge),
                ..Md3CardThemeData::default()
            })
            .title("Themed")
            .spawn(parent, theme)
    });
    assert_eq!(
        background_of(&app, themed),
        apply_surface_tint(plain_fill, Some(tint), 1.0)
    );
    assert_eq!(corner_occluders(&app, themed).len(), 4);

    let widget_wins = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .theme_data(Md3CardThemeData {
                clip_behavior: Some(Md3CardClipBehavior::HardEdge),
                ..Md3CardThemeData::default()
            })
            .clip_behavior(Md3CardClipBehavior::Visible)
            .title("Widget")
            .spawn(parent, theme)
    });
    assert_eq!(node_of(&app, widget_wins).overflow, Overflow::visible());
    assert!(corner_occluders(&app, widget_wins).is_empty());
}

// ---------------------------------------------------------------------------
// F06: dialog height/width constraints
// ---------------------------------------------------------------------------

#[test]
fn dialog_constraints_land_on_node_and_layout_spec() {
    // Flutter `Dialog.constraints` defaults to
    // `BoxConstraints(minWidth: 280)` (`dialog.dart:275`); explicit
    // min/max height (and min width) write through to the surface
    // node and its `Md3LayoutSpec` (WP-27-1/F06).
    let mut app = test_app();

    let plain = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().title("Plain").spawn(parent, theme)
    });
    let node = node_of(&app, plain);
    assert_eq!(node.min_width, Val::Px(280.0));
    assert_eq!(node.min_height, Val::Px(0.0), "internal shrink floor");
    assert_eq!(node.max_height, Val::Percent(100.0), "internal scrim cap");
    let spec = spec_of(&app, plain);
    assert_eq!(spec.min_width, Some(280.0));
    assert_eq!(spec.min_height, None);
    assert_eq!(spec.max_height, None);

    let constrained = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .min_width_dp(320.0)
            .min_height_dp(200.0)
            .max_height_dp(400.0)
            .title("Sized")
            .spawn(parent, theme)
    });
    let node = node_of(&app, constrained);
    assert_eq!(node.min_width, Val::Px(320.0));
    assert_eq!(node.min_height, Val::Px(200.0));
    assert_eq!(node.max_height, Val::Px(400.0));
    let spec = spec_of(&app, constrained);
    assert_eq!(spec.min_width, Some(320.0));
    assert_eq!(spec.min_height, Some(200.0));
    assert_eq!(spec.max_height, Some(400.0));

    // Theme constraints fill underneath; the widget wins over them.
    let themed = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .theme_data(Md3DialogThemeData {
                min_height_dp: Some(120.0),
                max_height_dp: Some(240.0),
                ..Md3DialogThemeData::default()
            })
            .title("Themed")
            .spawn(parent, theme)
    });
    assert_eq!(node_of(&app, themed).min_height, Val::Px(120.0));
    assert_eq!(node_of(&app, themed).max_height, Val::Px(240.0));
    let widget_wins = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .theme_data(Md3DialogThemeData {
                max_height_dp: Some(240.0),
                ..Md3DialogThemeData::default()
            })
            .max_height_dp(480.0)
            .title("Widget")
            .spawn(parent, theme)
    });
    assert_eq!(node_of(&app, widget_wins).max_height, Val::Px(480.0));

    // Full-screen dialogs fill the viewport regardless of constraints,
    // like Flutter's fullscreen constructor (`dialog.dart:99-106`).
    let fullscreen = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .full_screen()
            .min_width_dp(320.0)
            .min_height_dp(200.0)
            .max_height_dp(400.0)
            .title("Full")
            .spawn(parent, theme)
    });
    let node = node_of(&app, fullscreen);
    assert_eq!(node.min_width, Val::Auto);
    assert_eq!(node.min_height, Val::Auto);
    assert_eq!(node.max_height, Val::Auto);
    let spec = spec_of(&app, fullscreen);
    assert_eq!(spec.min_width, None);
    assert_eq!(spec.min_height, None);
    assert_eq!(spec.max_height, None);
}

// ---------------------------------------------------------------------------
// F07: dialog surfaceTintColor + clipBehavior
// ---------------------------------------------------------------------------

#[test]
fn dialog_surface_tint_composites_at_dialog_elevation() {
    // Flutter `Dialog.surfaceTintColor` (`dialog.dart:185,293-297`)
    // resolves widget > theme > transparent default; a basic dialog
    // composites at its 6 dp M3 elevation.
    let mut app = test_app();
    let theme = current_theme(&app);
    let plain_fill = theme
        .color_scheme()
        .color(SemanticToken::SurfaceContainerHigh);
    let tint = Color::srgb(1.0, 0.0, 0.0);

    let plain = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().title("Plain").spawn(parent, theme)
    });
    assert_eq!(rgb_of(background_of(&app, plain)), rgb_of(plain_fill));
    assert!(app.world().get::<ThemeBackgroundColor>(plain).is_some());

    let tinted = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .surface_tint_color(tint)
            .title("Tinted")
            .spawn(parent, theme)
    });
    assert_eq!(
        rgb_of(background_of(&app, tinted)),
        rgb_of(apply_surface_tint(plain_fill, Some(tint), 6.0)),
        "6 dp is the basic dialog's M3 elevation (`_DialogDefaultsM3.elevation`)"
    );
    assert!(app.world().get::<ThemeBackgroundColor>(tinted).is_none());

    let blue = Color::srgb(0.0, 0.0, 1.0);
    let themed = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .theme_data(Md3DialogThemeData {
                surface_tint_color: Some(blue),
                ..Md3DialogThemeData::default()
            })
            .title("Themed")
            .spawn(parent, theme)
    });
    assert_eq!(
        rgb_of(background_of(&app, themed)),
        rgb_of(apply_surface_tint(plain_fill, Some(blue), 6.0))
    );
    let widget_wins = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .theme_data(Md3DialogThemeData {
                surface_tint_color: Some(blue),
                ..Md3DialogThemeData::default()
            })
            .surface_tint_color(tint)
            .title("Widget")
            .spawn(parent, theme)
    });
    assert_eq!(
        rgb_of(background_of(&app, widget_wins)),
        rgb_of(apply_surface_tint(plain_fill, Some(tint), 6.0))
    );
}

#[test]
fn dialog_clip_behavior_cuts_corners_against_the_scrim() {
    // Flutter `Dialog.clipBehavior` (`dialog.dart:223,297`) defaults
    // to `Clip.none`; clipping variants cut along the 28 dp arc
    // against the resolved barrier colour (default `black54`).
    let mut app = test_app();

    let plain = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().title("Plain").spawn(parent, theme)
    });
    assert_eq!(node_of(&app, plain).overflow, Overflow::visible());
    assert_eq!(spec_of(&app, plain).overflow, Md3Overflow::Visible);
    assert!(corner_occluders(&app, plain).is_empty());

    let clip_scheme = current_theme(&app).color_scheme();
    let scrim = clip_scheme
        .color(SemanticToken::Scrim)
        .with_alpha(
            bevy_ui_material::foundations::state_layer::srgb_matched_alpha(
                clip_scheme.color(SemanticToken::Scrim),
                clip_scheme.surface,
                DIALOG_BARRIER_ALPHA,
            ),
        )
        .to_linear();
    for behavior in [
        Md3DialogClipBehavior::HardEdge,
        Md3DialogClipBehavior::AntiAlias,
    ] {
        assert!(behavior.clips());
        let clipped = spawn_ui_frame(&mut app, |parent, theme| {
            Md3Dialog::new()
                .clip_behavior(behavior)
                .title("Clipped")
                .spawn(parent, theme)
        });
        assert_eq!(node_of(&app, clipped).overflow, Overflow::clip());
        assert_eq!(spec_of(&app, clipped).overflow, Md3Overflow::Clip);
        let occluders = corner_occluders(&app, clipped);
        assert_eq!(
            occluders.len(),
            4,
            "{behavior:?} spawns one occluder per corner"
        );
        assert_eq!(radii_of(&app, &occluders), vec![28.0, 28.0, 28.0, 28.0]);
        for entity in &occluders {
            assert_eq!(
                app.world()
                    .get::<ClipCornerOccluder>(*entity)
                    .expect("occluder")
                    .color,
                scrim,
                "the dialog occluders paint the barrier colour outside the arc"
            );
        }
    }

    // Theme clip fills underneath; an explicit widget `Visible` wins.
    let themed = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .theme_data(Md3DialogThemeData {
                clip_behavior: Some(Md3DialogClipBehavior::HardEdge),
                ..Md3DialogThemeData::default()
            })
            .title("Themed")
            .spawn(parent, theme)
    });
    assert_eq!(corner_occluders(&app, themed).len(), 4);
    let widget_wins = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .theme_data(Md3DialogThemeData {
                clip_behavior: Some(Md3DialogClipBehavior::HardEdge),
                ..Md3DialogThemeData::default()
            })
            .clip_behavior(Md3DialogClipBehavior::Visible)
            .title("Widget")
            .spawn(parent, theme)
    });
    assert!(corner_occluders(&app, widget_wins).is_empty());
}

// ---------------------------------------------------------------------------
// F08: AlertDialog paddings + actions configuration, SimpleDialog
// ---------------------------------------------------------------------------

fn actions_row(app: &bevy::app::App, dialog: Entity) -> Entity {
    children_of(app, dialog)
        .into_iter()
        .find(|entity| app.world().entity(*entity).contains::<OverflowBarNode>())
        .expect("dialog actions row")
}

#[test]
fn dialog_section_padding_overrides_replace_every_default() {
    // Flutter `AlertDialog` section paddings (`dialog.dart:428-442,
    // 798-895`): each override replaces its computed default before
    // the `_scalePadding` rule; at text scale 1.0 they land verbatim.
    let mut app = test_app();
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .icon(Md3IconId::Info)
            .icon_padding(insets(10.0, 20.0, 30.0, 40.0))
            .title("Title")
            .title_padding(insets(5.0, 15.0, 25.0, 35.0))
            .supporting_text("Body")
            .content_padding(insets(12.0, 22.0, 32.0, 42.0))
            .actions_padding(insets(4.0, 8.0, 12.0, 16.0))
            .actions([
                Md3DialogAction::new("Cancel"),
                Md3DialogAction::new("Delete"),
            ])
            .spawn(parent, theme)
    });

    let children = children_of(&app, dialog);
    assert_eq!(children.len(), 4, "icon, title, content, actions sections");
    assert_eq!(
        node_of(&app, children[0]).padding,
        rect(10.0, 20.0, 30.0, 40.0),
        "iconPadding (top/right/bottom/left = 10/20/30/40 dp)"
    );
    assert_eq!(
        node_of(&app, children[1]).padding,
        rect(5.0, 15.0, 25.0, 35.0),
        "titlePadding"
    );
    assert_eq!(
        node_of(&app, children[2]).padding,
        rect(12.0, 22.0, 32.0, 42.0),
        "contentPadding"
    );
    assert_eq!(
        node_of(&app, children[3]).padding,
        rect(4.0, 8.0, 12.0, 16.0),
        "actionsPadding"
    );
}

#[test]
fn dialog_actions_configuration_reaches_the_overflow_bar() {
    // Flutter `AlertDialog` actions wiring (`dialog.dart:438-442,
    // 882-895`): alignment/overflow slots default to
    // end/end/down/0 and the row spacing to `(buttonPadding.horizontal
    // ?? 16) / 2`.
    let mut app = test_app();
    let plain = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .title("Plain")
            .supporting_text("Body")
            .actions([
                Md3DialogAction::new("Cancel"),
                Md3DialogAction::new("Delete"),
            ])
            .spawn(parent, theme)
    });
    let row = actions_row(&app, plain);
    let config = *app
        .world()
        .get::<OverflowBarNode>(row)
        .expect("overflow bar config");
    assert_eq!(config.alignment, Some(MainAxisAlignment::End));
    assert_eq!(config.overflow_alignment, OverflowBarAlignment::End);
    assert_eq!(config.overflow_direction, VerticalDirection::Down);
    assert_eq!(config.overflow_spacing, 0.0);
    assert_eq!(config.spacing, 8.0, "(16 dp buttonPadding.horizontal) / 2");
    assert_eq!(
        node_of(&app, row).padding,
        rect(0.0, 24.0, 24.0, 24.0),
        "M3 actionsPadding is L/R/B 24 (`dialog.dart:1993`)"
    );

    let configured = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .title("Configured")
            .supporting_text("Body")
            .button_padding(insets(0.0, 28.0, 0.0, 12.0))
            .actions_alignment(MainAxisAlignment::Start)
            .actions_overflow_alignment(OverflowBarAlignment::Center)
            .actions_overflow_direction(VerticalDirection::Up)
            .actions_overflow_button_spacing_dp(6.0)
            .actions([
                Md3DialogAction::new("Cancel"),
                Md3DialogAction::new("Delete"),
            ])
            .spawn(parent, theme)
    });
    let row = actions_row(&app, configured);
    let config = *app
        .world()
        .get::<OverflowBarNode>(row)
        .expect("overflow bar config");
    assert_eq!(config.alignment, Some(MainAxisAlignment::Start));
    assert_eq!(config.overflow_alignment, OverflowBarAlignment::Center);
    assert_eq!(config.overflow_direction, VerticalDirection::Up);
    assert_eq!(config.overflow_spacing, 6.0);
    assert_eq!(
        config.spacing, 20.0,
        "(buttonPadding left 12 + right 28) / 2 (`dialog.dart:882`)"
    );

    // The theme's actionsPadding fills underneath the widget override
    // (`DialogThemeData.actionsPadding`, `dialog_theme.dart:381`).
    let themed = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .theme_data(Md3DialogThemeData {
                actions_padding: Some(insets(2.0, 4.0, 6.0, 8.0)),
                ..Md3DialogThemeData::default()
            })
            .title("Themed")
            .actions([Md3DialogAction::new("Ok")])
            .spawn(parent, theme)
    });
    assert_eq!(
        node_of(&app, actions_row(&app, themed)).padding,
        rect(2.0, 4.0, 6.0, 8.0)
    );
}

#[test]
fn simple_dialog_title_padding_and_dialog_passthroughs() {
    // Flutter `SimpleDialog.titlePadding` defaults to
    // `EdgeInsets.fromLTRB(24, 24, 24, 0)` (`dialog.dart:1168`) and
    // `contentPadding` to `fromLTRB(0, 12, 0, 16)` (`dialog.dart:1171`).
    assert_eq!(SIMPLE_DIALOG_TITLE_PADDING, insets(24.0, 24.0, 0.0, 24.0));

    let mut app = test_app();
    let theme = current_theme(&app);
    let plain_fill = theme
        .color_scheme()
        .color(SemanticToken::SurfaceContainerHigh);
    let option = || Md3SimpleDialogOption::new("one", "One");

    let plain = spawn_ui_frame(&mut app, |parent, theme| {
        Md3SimpleDialog::new()
            .title("Choose")
            .options([option()])
            .spawn(parent, theme)
    });
    let title_wrapper = children_of(&app, plain)[0];
    assert_eq!(
        node_of(&app, title_wrapper).padding,
        rect(24.0, 24.0, 0.0, 24.0),
        "the default SimpleDialog title padding (top/right/bottom/left)"
    );

    let tint = Color::srgb(1.0, 0.0, 0.0);
    let configured = spawn_ui_frame(&mut app, |parent, theme| {
        Md3SimpleDialog::new()
            .title("Choose")
            .title_padding(insets(10.0, 20.0, 30.0, 40.0))
            .surface_tint_color(tint)
            .clip_behavior(Md3DialogClipBehavior::HardEdge)
            .min_height_dp(180.0)
            .max_height_dp(320.0)
            .options([option()])
            .spawn(parent, theme)
    });
    let title_wrapper = children_of(&app, configured)[0];
    assert_eq!(
        node_of(&app, title_wrapper).padding,
        rect(10.0, 20.0, 30.0, 40.0),
        "the titlePadding override lands on the title section"
    );
    assert_eq!(
        rgb_of(background_of(&app, configured)),
        rgb_of(apply_surface_tint(plain_fill, Some(tint), 6.0)),
        "the tint passthrough reaches the shared dialog surface"
    );
    assert_eq!(node_of(&app, configured).overflow, Overflow::clip());
    assert_eq!(corner_occluders(&app, configured).len(), 4);
    assert_eq!(node_of(&app, configured).min_height, Val::Px(180.0));
    assert_eq!(node_of(&app, configured).max_height, Val::Px(320.0));
    let spec = spec_of(&app, configured);
    assert_eq!(spec.min_height, Some(180.0));
    assert_eq!(spec.max_height, Some(320.0));
    // The occluder centres stay inside the surface bounds they cut.
    for entity in corner_occluders(&app, configured) {
        let occluder = app
            .world()
            .get::<ClipCornerOccluder>(entity)
            .expect("occluder");
        assert!(occluder.corner_center.cmple(Vec2::splat(28.0)).all());
    }
}
