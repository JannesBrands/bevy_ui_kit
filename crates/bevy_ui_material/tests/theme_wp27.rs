//! WP-27-1/MAT-01-Rest + MAT-12 tests: the complete
//! `InputDecorationThemeData` (per-state borders, text styles,
//! layout slots), the per-type theme subsets (Radio/Slider/Icon),
//! and the runtime geometry sync that re-derives density/tap-target
//! extents on bound entities and button surfaces when the effective
//! theme changes — all against Flutter reference values
//! (`input_decorator.dart:4899-5376,2358-2365`,
//! `radio_theme.dart:44-107`, `slider_theme.dart:279-660`,
//! `icon_theme_data.dart:50-59`, `theme_data.dart:3307-3345`).

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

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
use common::{
    children_of, painted_of, spawn_ui, spawn_widget, test_app, text_field_container, tick,
};

use bevy::color::Alpha as _;
use bevy::ecs::hierarchy::ChildOf;
use bevy::prelude::Node;
use bevy::ui::{BorderColor, UiRect, Val};

use bevy_ui_material::components::selection::Md3SliderState;
use bevy_ui_material::foundations::input_decoration_theme::{
    Md3InputBorderSpec, Md3InputDecorationConstraints, Md3InputDecorationThemeData,
};
use bevy_ui_material::foundations::shape::ShapeSpec;
use bevy_ui_material::foundations::state_layer::srgb_matched_color;
use bevy_ui_material::foundations::state_property::{
    Md3RadioThemeData, Md3SliderThemeData, Md3StateProperty,
};
use bevy_ui_material::foundations::visual_density::{Md3MaterialTapTargetSize, Md3VisualDensity};
use bevy_ui_material::{
    Md3CommonButton, Md3ComponentThemeLerp, Md3IconThemeData, Md3RadioButton, Md3Slider,
    Md3TextField, Md3Theme, Md3ThemeGeometryBinding, PartialTypeStyle, SemanticToken, ThemeScope,
};

const fn token_property(token: SemanticToken) -> Md3StateProperty<SemanticToken> {
    Md3StateProperty::constant(token)
}

const fn spec(width_dp: f32) -> Md3InputBorderSpec {
    Md3InputBorderSpec::new().with_width_dp(width_dp)
}

#[test]
fn input_decoration_border_for_matches_flutter_state_selection() {
    // Flutter selection (`input_decorator.dart:2358-2365`): disabled
    // picks errorBorder when erroring else disabledBorder; focused
    // picks focusedErrorBorder/focusedBorder; blurred picks
    // errorBorder/enabledBorder.
    let theme_data = Md3InputDecorationThemeData {
        enabled_border: Some(spec(1.0)),
        disabled_border: Some(spec(2.0)),
        focused_border: Some(spec(3.0)),
        error_border: Some(spec(4.0)),
        focused_error_border: Some(spec(5.0)),
        border: Some(spec(9.0)),
        ..Md3InputDecorationThemeData::default()
    };
    let width = |disabled: bool, focused: bool, error: bool| {
        theme_data
            .border_for(disabled, focused, error)
            .expect("border spec")
            .width_dp
    };
    assert_eq!(width(false, false, false), Some(1.0), "enabled+blurred");
    assert_eq!(width(true, false, false), Some(2.0), "disabled");
    assert_eq!(width(false, true, false), Some(3.0), "focused");
    assert_eq!(width(false, false, true), Some(4.0), "blurred error");
    assert_eq!(width(false, true, true), Some(5.0), "focused error");
    assert_eq!(
        width(true, true, true),
        Some(4.0),
        "disabled+error picks errorBorder (2359)"
    );

    // The generic border is the fallback when the state slot is unset.
    let generic_only = Md3InputDecorationThemeData {
        border: Some(spec(9.0)),
        ..Md3InputDecorationThemeData::default()
    };
    assert_eq!(
        generic_only
            .border_for(false, true, true)
            .expect("generic fallback")
            .width_dp,
        Some(9.0)
    );
    assert!(
        Md3InputDecorationThemeData::default()
            .border_for(false, false, false)
            .is_none(),
        "no slots at all stays unset (builder M3 default governs)"
    );
}

#[test]
fn effective_input_decoration_theme_merges_canonical_over_legacy_subset() {
    // WP-24-5 hosts set `input_border_theme`; WP-27-1 hosts set the
    // canonical `input_decoration_theme`. The canonical field wins
    // per field, the legacy slot fills the rest.
    let mut theme = Md3Theme::default();
    theme.input_decoration_theme = Some(Md3InputDecorationThemeData {
        filled: Some(true),
        ..Md3InputDecorationThemeData::default()
    });
    theme.input_border_theme = Some(Md3InputDecorationThemeData {
        is_dense: Some(true),
        border_color: Some(token_property(SemanticToken::Error)),
        ..Md3InputDecorationThemeData::default()
    });
    let effective = theme
        .effective_input_decoration_theme()
        .expect("effective input theme");
    assert_eq!(effective.filled, Some(true), "canonical field wins");
    assert_eq!(effective.is_dense, Some(true), "legacy slot fills gaps");
    assert_eq!(
        effective.border_color,
        Some(token_property(SemanticToken::Error))
    );

    // Legacy-only hosts keep working unchanged.
    let mut legacy_only = Md3Theme::default();
    legacy_only.input_border_theme = Some(Md3InputDecorationThemeData {
        fill_color: Some(token_property(SemanticToken::Tertiary)),
        ..Md3InputDecorationThemeData::default()
    });
    assert_eq!(
        legacy_only
            .effective_input_decoration_theme()
            .expect("legacy effective")
            .fill_color,
        Some(token_property(SemanticToken::Tertiary))
    );
}

#[test]
fn input_decoration_theme_lerp_blends_specs_and_styles_flips_discrete() {
    // `InputDecorationThemeData.lerp` (via `ThemeData.lerp`): border
    // side widths and text-style sizes blend linearly, discrete
    // slots (filled, one-sided dense) flip at the midpoint.
    let from = Md3InputDecorationThemeData {
        filled: Some(false),
        focused_border: Some(
            Md3InputBorderSpec::new()
                .with_color(SemanticToken::Primary)
                .with_width_dp(1.0),
        ),
        label_style: Some(PartialTypeStyle::new().with_size_sp(12.0)),
        ..Md3InputDecorationThemeData::default()
    };
    let to = Md3InputDecorationThemeData {
        filled: Some(true),
        is_dense: Some(true),
        focused_border: Some(
            Md3InputBorderSpec::new()
                .with_color(SemanticToken::Error)
                .with_width_dp(3.0),
        ),
        label_style: Some(PartialTypeStyle::new().with_size_sp(16.0)),
        ..Md3InputDecorationThemeData::default()
    };
    let mid = from.clone().lerp_theme(to.clone(), 0.5);
    let focused = mid.focused_border.expect("focused spec");
    assert_eq!(focused.width_dp, Some(2.0), "side width lerps linearly");
    assert_eq!(
        focused.color,
        Some(SemanticToken::Error),
        "token colour flips at the midpoint"
    );
    assert_eq!(mid.filled, Some(true), "discrete bool flips at t=0.5");
    assert_eq!(
        mid.is_dense,
        Some(true),
        "one-sided slot flips in at the midpoint"
    );
    assert_eq!(
        mid.label_style.expect("label style").size_sp,
        Some(14.0),
        "text-style size lerps (12 -> 16)"
    );

    // Endpoints stay verbatim through the theme-level helper.
    let start = bevy_ui_material::lerp_component_theme(Some(from.clone()), Some(to.clone()), 0.0);
    let end = bevy_ui_material::lerp_component_theme(Some(from), Some(to), 1.0);
    assert_eq!(
        start
            .expect("start")
            .focused_border
            .expect("start spec")
            .width_dp,
        Some(1.0),
        "t=0 keeps the source spec verbatim"
    );
    assert_eq!(
        end.expect("end").filled,
        Some(true),
        "t=1 keeps the target verbatim"
    );
}

#[test]
fn radio_theme_lerp_matches_flutter_midpoint_rules() {
    // `RadioThemeData.lerp` (`radio_theme.dart:155-180`): splash
    // radius blends, colours and visualDensity flip at t=0.5.
    let from = Md3RadioThemeData {
        overlay_color: Some(token_property(SemanticToken::Primary)),
        splash_radius_dp: Some(10.0),
        visual_density: Some(Md3VisualDensity::STANDARD),
        ..Md3RadioThemeData::default()
    };
    let to = Md3RadioThemeData {
        overlay_color: Some(token_property(SemanticToken::Error)),
        splash_radius_dp: Some(20.0),
        visual_density: Some(Md3VisualDensity::COMPACT),
        ..Md3RadioThemeData::default()
    };
    let mid = from.lerp_theme(to, 0.5);
    assert_eq!(mid.splash_radius_dp, Some(15.0));
    assert_eq!(
        mid.overlay_color,
        Some(token_property(SemanticToken::Error)),
        "overlay flips at the midpoint"
    );
    assert_eq!(
        mid.visual_density,
        Some(Md3VisualDensity::COMPACT),
        "visualDensity flips at the midpoint (radio_theme.dart:170)"
    );
}

#[test]
fn icon_theme_fallback_values_and_lerp() {
    // `IconThemeData.fallback()` (`icon_theme_data.dart:50-59`).
    let fallback = Md3IconThemeData::fallback();
    assert_eq!(fallback.size_dp, Some(24.0));
    assert_eq!(fallback.fill, Some(0.0));
    assert_eq!(fallback.weight, Some(400.0));
    assert_eq!(fallback.grade, Some(0.0));
    assert_eq!(fallback.optical_size_dp, Some(48.0));
    assert_eq!(fallback.opacity, Some(1.0));
    assert_eq!(fallback.apply_text_scaling, Some(false));
    assert_eq!(fallback.color, None);
    assert_eq!(fallback.size_dp_or(24.0), 24.0);
    assert_eq!(
        Md3IconThemeData {
            size_dp: Some(f32::NAN),
            ..Md3IconThemeData::default()
        }
        .size_dp_or(24.0),
        24.0,
        "invalid sizes repair to the caller default"
    );

    let from = Md3IconThemeData {
        size_dp: Some(20.0),
        apply_text_scaling: Some(false),
        ..Md3IconThemeData::default()
    };
    let to = Md3IconThemeData {
        size_dp: Some(28.0),
        apply_text_scaling: Some(true),
        ..Md3IconThemeData::default()
    };
    let mid = from.lerp_theme(to, 0.5);
    assert_eq!(mid.size_dp, Some(24.0), "size lerps linearly");
    assert_eq!(
        mid.apply_text_scaling,
        Some(true),
        "applyTextScaling flips at the midpoint (icon_theme_data.dart:198)"
    );
}

#[test]
fn runtime_geometry_binding_follows_density_tap_target_and_scope() {
    // MAT-12: a bound standalone Node re-derives its minima/padding
    // from the effective theme (48 dp standard tap target;
    // compact -8 dp deltas, `theme_data.dart:3307-3314`).
    let mut app = test_app();
    let entity = app
        .world_mut()
        .spawn((
            Node::default(),
            Md3ThemeGeometryBinding::new(64.0, 40.0, [24.0, 8.0, 24.0, 8.0]),
        ))
        .id();
    app.update();
    let node = app.world().entity(entity).get::<Node>().expect("node");
    assert_eq!(node.min_width, Val::Px(64.0));
    assert_eq!(
        node.min_height,
        Val::Px(48.0),
        "padded standard tap target floors the 40 dp base at 48"
    );
    assert_eq!(node.padding.top, Val::Px(8.0));

    // Compact density: bases drop by 8 dp, tap floor drops to 40,
    // vertical padding drops by 8 (clamped at zero).
    app.world_mut().resource_mut::<Md3Theme>().visual_density = Md3VisualDensity::COMPACT;
    app.update();
    let node = app.world().entity(entity).get::<Node>().expect("node");
    assert_eq!(node.min_width, Val::Px(56.0), "64 - 8");
    assert_eq!(node.min_height, Val::Px(40.0), "max(40 - 8, 40 tap floor)");
    assert_eq!(node.padding.top, Val::Px(0.0), "8 - 8 clamped");
    assert_eq!(node.padding.bottom, Val::Px(0.0));

    // Shrink-wrap drops the tap floor entirely: 40 - 8 = 32.
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .material_tap_target_size = Md3MaterialTapTargetSize::ShrinkWrap;
    app.update();
    let node = app.world().entity(entity).get::<Node>().expect("node");
    assert_eq!(
        node.min_height,
        Val::Px(32.0),
        "shrinkWrap imposes no minimum"
    );

    // Back to standard/padded globally, then a ThemeScope with a
    // compact density wins for its subtree in the same frame.
    {
        let mut theme = app.world_mut().resource_mut::<Md3Theme>();
        theme.visual_density = Md3VisualDensity::STANDARD;
        theme.material_tap_target_size = Md3MaterialTapTargetSize::Padded;
    }
    app.update();
    let node = app.world().entity(entity).get::<Node>().expect("node");
    assert_eq!(node.min_width, Val::Px(64.0), "standard restored");

    let mut scoped_theme = Md3Theme::default();
    scoped_theme.visual_density = Md3VisualDensity::COMPACT;
    scoped_theme.material_tap_target_size = Md3MaterialTapTargetSize::Padded;
    let scope_root = app.world_mut().spawn(ThemeScope::new(scoped_theme)).id();
    app.world_mut()
        .entity_mut(entity)
        .insert(ChildOf(scope_root));
    app.update();
    let node = app.world().entity(entity).get::<Node>().expect("node");
    assert_eq!(
        node.min_width,
        Val::Px(56.0),
        "scoped compact wins over global standard"
    );
    assert_eq!(node.min_height, Val::Px(40.0));

    app.world_mut()
        .entity_mut(scope_root)
        .remove::<ThemeScope>();
    app.update();
    let node = app.world().entity(entity).get::<Node>().expect("node");
    assert_eq!(
        node.min_width,
        Val::Px(64.0),
        "scope removal falls back to global"
    );
}

#[test]
fn common_button_extents_follow_theme_density_at_runtime() {
    // MAT-12 button extents: baseline painted minima are 64x40
    // (`Size(64, 40)`, elevated_button defaults M3); a compact theme
    // edit re-derives painted minima (-8/+0..) and the footprint
    // floor (40 dp, `48 + dy`) without a respawn.
    let mut app = test_app();
    let button = spawn_widget(&mut app, |commands, parent, theme| {
        Md3CommonButton::new("Go").spawn(commands, parent, theme)
    });
    app.update();
    let painted = painted_of(&app, button);
    let painted_node = app
        .world()
        .entity(painted)
        .get::<Node>()
        .expect("painted node");
    assert_eq!(painted_node.min_width, Val::Px(64.0));
    assert_eq!(painted_node.min_height, Val::Px(40.0));
    let outer = app
        .world()
        .entity(button)
        .get::<Node>()
        .expect("outer node");
    assert_eq!(outer.min_height, Val::Px(48.0), "standard padded footprint");
    assert!(
        app.world()
            .entity(button)
            .get::<Md3ThemeGeometryBinding>()
            .is_some(),
        "the button root carries the runtime geometry binding"
    );

    app.world_mut().resource_mut::<Md3Theme>().visual_density = Md3VisualDensity::COMPACT;
    app.update();
    let painted_node = app
        .world()
        .entity(painted)
        .get::<Node>()
        .expect("painted node");
    assert_eq!(
        painted_node.min_width,
        Val::Px(56.0),
        "64 + compact dx (-8)"
    );
    assert_eq!(
        painted_node.min_height,
        Val::Px(32.0),
        "40 + compact dy (-8)"
    );
    let outer = app
        .world()
        .entity(button)
        .get::<Node>()
        .expect("outer node");
    assert_eq!(
        outer.min_height,
        Val::Px(40.0),
        "compact padded footprint floor is 40 dp (48 + dy)"
    );
    assert_eq!(outer.min_width, Val::Px(56.0));
}

#[test]
fn radio_theme_drives_overlay_splash_and_side_at_spawn() {
    // WP-27-1 subsets: `overlayColor` paints the reaction disc,
    // `splashRadius` its radius, `side` (colour + width) the
    // ring while the dot keeps `fillColor`.
    let mut app = test_app();
    {
        let mut theme = app.world_mut().resource_mut::<Md3Theme>();
        theme.radio_theme = Some(Md3RadioThemeData {
            fill_color: Some(token_property(SemanticToken::Primary)),
            overlay_color: Some(token_property(SemanticToken::Error)),
            splash_radius_dp: Some(30.0),
            side_color: Some(token_property(SemanticToken::Tertiary)),
            side_width_dp: Some(4.0),
            ..Md3RadioThemeData::default()
        });
    }
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let radio = spawn_widget(&mut app, |commands, parent, theme| {
        Md3RadioButton::new(0).spawn(commands, parent, theme)
    });
    // The themed overlay token and splash radius drive the plain
    // reaction disc: hovered, it paints the error token at 8 % over
    // the surface at 60 dp diameter (2 x the 30 dp splash radius).
    app.world_mut()
        .entity_mut(radio)
        .insert(bevy::picking::hover::PickingInteraction::Hovered);
    for _ in 0..10 {
        tick(&mut app, std::time::Duration::from_millis(10));
    }
    let disc = children_of(&app, radio)[1];
    let disc_node = app.world().entity(disc).get::<Node>().expect("disc node");
    assert_eq!(disc_node.width, Val::Px(60.0), "themed splash radius disc");
    assert_eq!(
        app.world()
            .entity(disc)
            .get::<bevy::ui::BackgroundColor>()
            .expect("disc background")
            .0,
        srgb_matched_color(
            scheme.color(SemanticToken::Error).with_alpha(0.08),
            scheme.surface,
            0.08
        ),
        "themed overlay token paints the hover disc"
    );

    let ring = children_of(&app, radio)[0];
    let ring_node = app.world().entity(ring).get::<Node>().expect("ring node");
    assert_eq!(
        ring_node.border,
        UiRect::all(Val::Px(4.0)),
        "themed side width"
    );
    assert_eq!(
        app.world()
            .entity(ring)
            .get::<BorderColor>()
            .expect("ring border")
            .top,
        scheme.color(SemanticToken::Tertiary),
        "themed side colour paints the ring"
    );
}

#[test]
fn slider_theme_geometry_lands_on_the_state() {
    // WP-27-1 subsets: `trackHeight`/`thumbSize` from
    // `Md3Theme.slider_theme` govern the state geometry methods
    // (2023 defaults would be 4 dp / 20x20).
    let mut app = test_app();
    {
        let mut theme = app.world_mut().resource_mut::<Md3Theme>();
        theme.slider_theme = Some(Md3SliderThemeData {
            track_height_dp: Some(10.0),
            thumb_size_dp: Some([6.0, 36.0]),
            min_thumb_separation_dp: Some(12.0),
            track_shape: Some(ShapeSpec::symmetrical(3.0)),
            ..Md3SliderThemeData::default()
        });
    }
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Slider::new().value(0.5).spawn(commands, parent, theme)
    });
    let state = app
        .world()
        .entity(slider)
        .get::<Md3SliderState>()
        .expect("slider state");
    assert_eq!(state.track_thickness_dp(), 10.0);
    assert_eq!(state.handle_size_dp(), (6.0, 36.0));
    assert_eq!(
        state.handle_size_dp_for_interaction(true),
        (6.0, 36.0),
        "themed thumb size wins over the pressed narrowing"
    );
    assert_eq!(state.track_height_dp, Some(10.0));
}

#[test]
fn text_field_input_theme_drives_padding_dense_and_constraints() {
    // WP-27-1: `contentPadding`/`isDense`/`constraints` from the
    // input-decoration theme resolve at spawn under the builder.
    let mut app = test_app();
    {
        let mut theme = app.world_mut().resource_mut::<Md3Theme>();
        theme.input_decoration_theme = Some(Md3InputDecorationThemeData {
            is_dense: Some(true),
            content_padding: Some(UiRect::all(Val::Px(7.0))),
            constraints: Some(Md3InputDecorationConstraints {
                min_width_dp: Some(123.0),
                ..Md3InputDecorationConstraints::default()
            }),
            ..Md3InputDecorationThemeData::default()
        });
    }
    let field = spawn_ui(&mut app, |child, theme| {
        Md3TextField::new("Name").spawn(child, theme)
    });
    let node = app.world().entity(field).get::<Node>().expect("shell node");
    // B25-01: themed padding paints on the decorated container
    // child; min-width/min-height constraints stay on the wrapper.
    let container = text_field_container(&app, field);
    let shell = app
        .world()
        .entity(container)
        .get::<Node>()
        .expect("container node");
    // Themed padding is measured from the outer edge; the bottom
    // gives back the focused 2 dp indicator inside Bevy's box.
    assert_eq!(
        shell.padding,
        UiRect::new(Val::Px(7.0), Val::Px(7.0), Val::Px(7.0), Val::Px(5.0)),
        "themed contentPadding"
    );
    assert_eq!(
        node.min_width,
        Val::Px(123.0),
        "themed constraints min width"
    );
    assert_eq!(
        node.min_height,
        Val::Auto,
        "themed dense drops the height floor"
    );
}
