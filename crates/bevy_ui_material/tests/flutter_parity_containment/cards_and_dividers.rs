use super::common::{children_of, close_enough, spawn_tree, test_app};

use super::text_entries;
use bevy::color::Alpha;

use bevy::ecs::entity::Entity;
use bevy::picking::Pickable;
use bevy::text::TextColor;

use bevy::ui::{BackgroundColor, BorderColor, BorderRadius, Node, UiRect, Val};

use bevy::ui::Overflow;

use bevy_ui_material::components::containment::{
    CARD_CORNER_RADIUS_DP, DIVIDER_INSET_DP, DIVIDER_THICKNESS_DP, Md3Card, Md3CardBorderOverlay,
    Md3CardClipBehavior, Md3CardVariant, Md3Divider, Md3DividerInset, Md3DividerOrientation,
    Md3ListItem,
};

use bevy_ui_material::core::layout::{Md3LayoutSpec, Md3Overflow, Md3SizeMode};

use bevy_ui_material::foundations::state_layer::{disabled_color, srgb_matched_color};
use bevy_ui_material::{
    ElevationLevel, Md3Theme, SemanticToken, ThemeBackgroundColor, ThemeBorderColor, ThemeContext,
    ThemeElevation, ThemeTextColor,
};

/// Expected outer margin of a divider for an orientation/inset pair.
const fn divider_margin(orientation: Md3DividerOrientation, inset: Md3DividerInset) -> UiRect {
    let near = Val::Px(DIVIDER_INSET_DP);
    let none = Val::ZERO;
    if matches!(inset, Md3DividerInset::FullWidth) {
        return UiRect::ZERO;
    }
    match (orientation, inset) {
        (Md3DividerOrientation::Horizontal, Md3DividerInset::Inset) => {
            UiRect::new(near, none, none, none)
        }
        (Md3DividerOrientation::Horizontal, _) => UiRect::new(near, near, none, none),
        (_, Md3DividerInset::Inset) => UiRect::new(none, none, near, none),
        _ => UiRect::new(none, none, near, near),
    }
}

/// Ports `Material3 - Card defaults (Elevated card)` from `test/card_test.dart`.
#[test]
fn card_elevated_matches_flutter_defaults() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut card = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        card = Md3Card::<()>::new().spawn(parent, &theme);
    });

    let node = app.world().get::<Node>(card).expect("card node");
    // Flutter's `Card` sizes to its child (`card.dart:253-270`): the
    // content-sized default asks for neither `width: 100 %` nor a stretch
    // alignment, and the M3 `clipBehavior` defaults to `Clip.none`
    // (`card.dart:304`), so overflowing content paints outside the card.
    assert_eq!(node.width, Val::Auto);
    assert_eq!(node.align_self, bevy::ui::AlignSelf::Auto);
    assert_eq!(node.overflow, Overflow::visible());
    assert_eq!(
        Md3CardClipBehavior::default(),
        Md3CardClipBehavior::Visible,
        "the clip-behaviour default is Flutter's `Clip.none`"
    );
    let spec = app
        .world()
        .get::<Md3LayoutSpec>(card)
        .expect("card layout spec");
    assert_eq!(spec.width, Md3SizeMode::Fit);
    assert_eq!(spec.overflow, Md3Overflow::Visible);
    assert_eq!(node.height, Val::Auto);
    assert_eq!(node.padding, UiRect::all(Val::Px(16.0)));
    assert_eq!(node.row_gap, Val::Px(12.0));
    assert_eq!(
        node.border_radius,
        BorderRadius::all(Val::Px(CARD_CORNER_RADIUS_DP))
    );
    assert_eq!(
        app.world().get::<ThemeContext>(card),
        Some(&ThemeContext::Card)
    );
    assert_eq!(
        app.world().get::<ThemeBackgroundColor>(card),
        Some(&ThemeBackgroundColor::new(
            SemanticToken::SurfaceContainerLow
        ))
    );

    let elevation = app
        .world()
        .get::<ThemeElevation>(card)
        .expect("card elevation");
    assert_eq!(elevation.level, ElevationLevel::Level1);
    assert!(
        close_enough(elevation.dp(), 1.0, 1e-3),
        "Flutter M3 elevated card elevation is 1.0 dp"
    );
}

/// Ports `Material3 - Card.filled defaults` and `Material3 - Card.outlined
/// defaults` from `test/card_test.dart`.
#[test]
fn card_filled_and_outlined_match_flutter_defaults() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let scheme = theme.color_scheme();
    let mut cards = Vec::new();
    let _root = spawn_tree(&mut app, |parent| {
        for variant in [Md3CardVariant::Filled, Md3CardVariant::Outlined] {
            cards.push(Md3Card::<()>::new().variant(variant).spawn(parent, &theme));
        }
    });

    let filled = cards[0];
    assert_eq!(
        app.world().get::<Node>(filled).expect("filled node").border,
        UiRect::ZERO
    );
    assert_eq!(
        app.world().get::<ThemeBackgroundColor>(filled),
        Some(&ThemeBackgroundColor::new(
            SemanticToken::SurfaceContainerHighest
        ))
    );
    assert_eq!(
        app.world().get::<ThemeElevation>(filled),
        Some(&ThemeElevation::new(ElevationLevel::Level0))
    );
    assert!(app.world().get::<ThemeBorderColor>(filled).is_none());
    assert_eq!(
        app.world().get::<Node>(filled).expect("filled node").border,
        UiRect::ZERO
    );

    let outlined = cards[1];
    let node = app.world().get::<Node>(outlined).expect("outlined node");
    // WP-27-1/F04: Flutter's `borderOnForeground` defaults to `true`
    // (`card.dart:87,202`), so the 1 dp outline is NOT the card node's
    // own border — it paints from the overlay child spawned last.
    assert_eq!(node.border, UiRect::ZERO);
    assert_eq!(
        node.border_radius,
        BorderRadius::all(Val::Px(CARD_CORNER_RADIUS_DP))
    );
    assert_eq!(
        app.world().get::<ThemeElevation>(outlined),
        Some(&ThemeElevation::new(ElevationLevel::Level0))
    );
    let overlay = *children_of(&app, outlined)
        .last()
        .expect("outlined card border overlay");
    assert!(
        app.world()
            .entity(overlay)
            .contains::<Md3CardBorderOverlay>(),
        "the foreground border is the marked overlay child"
    );
    assert_eq!(
        app.world().get::<ThemeBorderColor>(overlay),
        Some(&ThemeBorderColor::new(SemanticToken::OutlineVariant))
    );
    assert_eq!(
        app.world().get::<BorderColor>(overlay),
        Some(&BorderColor::all(
            scheme.color(SemanticToken::OutlineVariant)
        ))
    );
    assert_eq!(
        app.world()
            .get::<Node>(overlay)
            .expect("overlay node")
            .border,
        UiRect::all(Val::Px(1.0))
    );
    // The card surface itself carries no outline colour (only the
    // overlay does); `BorderColor` exists as a Node required component
    // at its transparent default.
    let surface_border = app
        .world()
        .get::<BorderColor>(outlined)
        .expect("surface border required component");
    assert_eq!(surface_border.top.alpha(), 0.0);
    // WP-21-1/D1: the outlined fill is Flutter's exact `surface`
    // (`card.dart:383`, `_OutlinedCardDefaultsM3.color`), bound through
    // the non-escalating exact path — `ThemeContext::Card` must not raise
    // it to `surfaceContainerHigh` at spawn or in theme sync.
    assert_eq!(
        app.world().get::<ThemeBackgroundColor>(outlined),
        Some(&ThemeBackgroundColor::new(SemanticToken::Surface))
    );
    assert!(
        app.world()
            .get::<bevy_ui_material::ThemeColorExact>(outlined)
            .is_some(),
        "outlined card fill opts out of surface-tier escalation"
    );
    assert_eq!(
        app.world().get::<BackgroundColor>(outlined),
        Some(&BackgroundColor(scheme.color(SemanticToken::Surface)))
    );
    assert_eq!(
        app.world().get::<BackgroundColor>(filled),
        Some(&BackgroundColor(
            scheme.color(SemanticToken::SurfaceContainerHighest)
        ))
    );
}

/// Ports the default `Card` margin from `test/card_test.dart`
/// (`Card margin`), where Flutter wraps the surface in `EdgeInsets.all(4.0)`.
#[test]
fn card_flutter_outer_margin_is_4dp() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut card = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        card = Md3Card::<()>::new().spawn(parent, &theme);
    });

    let node = app.world().get::<Node>(card).expect("card node");
    assert_eq!(node.margin, UiRect::all(Val::Px(4.0)));
}

/// Ports `Material3 - Divider control test` from `test/divider_test.dart`.
#[test]
fn divider_defaults_match_flutter() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let scheme = theme.color_scheme();
    let mut divider = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        divider = Md3Divider::new().spawn(parent, &theme);
    });

    let node = app.world().get::<Node>(divider).expect("divider node");
    // Long axis `Auto` + cross-axis stretch so inset margins subtract from
    // the offered space instead of overflowing a tight 100 % box.
    assert_eq!(node.width, Val::Auto);
    assert_eq!(node.align_self, bevy::ui::AlignSelf::Stretch);
    assert_eq!(node.height, Val::Px(16.0));
    assert_eq!(node.margin, UiRect::ZERO);
    assert!(close_enough(node.flex_shrink, 0.0, 1e-3));

    let hairline = children_of(&app, divider)
        .into_iter()
        .next()
        .expect("divider hairline");
    let line = app.world().get::<Node>(hairline).expect("hairline node");
    assert_eq!(line.height, Val::Px(DIVIDER_THICKNESS_DP));
    assert_eq!(
        app.world().get::<BackgroundColor>(hairline),
        Some(&BackgroundColor(
            scheme.color(SemanticToken::OutlineVariant)
        ))
    );
    assert_eq!(
        app.world().get::<ThemeBackgroundColor>(hairline),
        Some(&ThemeBackgroundColor::new(SemanticToken::OutlineVariant))
    );
    assert_eq!(
        app.world().get::<Pickable>(divider),
        Some(&Pickable::IGNORE)
    );
    assert_eq!(
        app.world().get::<Pickable>(hairline),
        Some(&Pickable::IGNORE)
    );
}

/// Ports `Horizontal divider custom indentation`, `Vertical divider custom
/// indentation`, and `Material3 - Vertical Divider Test` from
/// `test/divider_test.dart`.
#[test]
fn divider_insets_match_flutter_indentation() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut dividers = Vec::new();
    let _root = spawn_tree(&mut app, |parent| {
        for orientation in Md3DividerOrientation::ALL {
            for inset in Md3DividerInset::ALL {
                dividers.push(
                    Md3Divider::new()
                        .orientation(orientation)
                        .inset(inset)
                        .spawn(parent, &theme),
                );
            }
        }
    });

    let pairs = Md3DividerOrientation::ALL
        .into_iter()
        .flat_map(|orientation| {
            Md3DividerInset::ALL
                .into_iter()
                .map(move |inset| (orientation, inset))
        });
    for (entity, (orientation, inset)) in dividers.iter().copied().zip(pairs) {
        let node = app.world().get::<Node>(entity).expect("divider node");
        assert_eq!(node.margin, divider_margin(orientation, inset));
        let expected = match orientation {
            Md3DividerOrientation::Horizontal => (Val::Auto, Val::Px(16.0)),
            _ => (Val::Px(16.0), Val::Auto),
        };
        assert_eq!(node.width, expected.0);
        assert_eq!(node.height, expected.1);
    }
}

/// Ports `Material3 - Divider control test` from `test/divider_test.dart`,
/// where the divider occupies a 16 dp box around the 1 dp hairline.
#[test]
fn divider_flutter_reserves_16dp_space() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut divider = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        divider = Md3Divider::new().spawn(parent, &theme);
    });

    let node = app.world().get::<Node>(divider).expect("divider node");
    assert_eq!(node.height, Val::Px(16.0));
}

/// Ports WP-18/M24: Flutter sizes a divider with `SizedBox(height:
/// height)` and centres a `Container(height: thickness)` inside it
/// (`divider.dart:196-214`; vertical: `SizedBox(width: width)` +
/// `Center`, `divider.dart:324-343`). A thickness larger than the space
/// therefore overflows the *paint* symmetrically instead of growing the
/// layout box — the extent is the space verbatim, never
/// `max(space, thickness)`.
#[test]
fn divider_thickness_above_space_overflows_paint_without_growing_box() {
    // Pure extent resolution: thickness never raises the extent.
    assert_eq!(
        Md3Divider::new()
            .space(4.0)
            .thickness(10.0)
            .resolved_extent_dp(),
        4.0,
        "thickness 10 in a 4 dp space keeps the 4 dp extent"
    );
    assert_eq!(
        Md3Divider::new().thickness(20.0).resolved_extent_dp(),
        16.0,
        "thickness 20 in the default 16 dp space keeps the 16 dp extent"
    );
    assert_eq!(
        Md3Divider::new()
            .space(32.0)
            .thickness(1.0)
            .resolved_extent_dp(),
        32.0,
        "a thinner line does not shrink the requested space"
    );
    assert_eq!(
        Md3Divider::new()
            .space(0.0)
            .thickness(1.0)
            .resolved_extent_dp(),
        0.0,
        "even a zero space stays zero; the line paints the overflow"
    );
    assert_eq!(
        Md3Divider::new()
            .orientation(Md3DividerOrientation::Vertical)
            .space(4.0)
            .thickness(10.0)
            .resolved_extent_dp(),
        4.0,
        "vertical dividers share the paint-overflow extent rule"
    );

    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut dividers = Vec::new();
    let _root = spawn_tree(&mut app, |parent| {
        dividers.push(
            Md3Divider::new()
                .space(4.0)
                .thickness(10.0)
                .spawn(parent, &theme),
        );
        dividers.push(
            Md3Divider::new()
                .orientation(Md3DividerOrientation::Vertical)
                .space(4.0)
                .thickness(10.0)
                .spawn(parent, &theme),
        );
    });

    // Horizontal: box height is the 4 dp space, line height the 10 dp
    // thickness, and the box must not clip the overflow.
    let horizontal = dividers[0];
    let node = app.world().get::<Node>(horizontal).expect("divider node");
    assert_eq!(node.height, Val::Px(4.0));
    assert_eq!(
        node.overflow,
        Overflow::visible(),
        "the thicker line paints outside the box (Flutter `Center`)"
    );
    let spec = app
        .world()
        .get::<Md3LayoutSpec>(horizontal)
        .expect("divider spec");
    assert_eq!(spec.height, Md3SizeMode::Fixed(4.0));
    assert_eq!(spec.overflow, Md3Overflow::Visible);
    let line = children_of(&app, horizontal)[0];
    assert_eq!(
        app.world().get::<Node>(line).expect("hairline node").height,
        Val::Px(10.0),
        "the line keeps its full 10 dp thickness"
    );

    // Vertical: symmetric on the width axis.
    let vertical = dividers[1];
    let node = app.world().get::<Node>(vertical).expect("vertical node");
    assert_eq!(node.width, Val::Px(4.0));
    assert_eq!(node.overflow, Overflow::visible());
    let spec = app
        .world()
        .get::<Md3LayoutSpec>(vertical)
        .expect("vertical spec");
    assert_eq!(spec.width, Md3SizeMode::Fixed(4.0));
    assert_eq!(spec.overflow, Md3Overflow::Visible);
    let line = children_of(&app, vertical)[0];
    assert_eq!(
        app.world()
            .get::<Node>(line)
            .expect("vertical hairline")
            .width,
        Val::Px(10.0)
    );
}

/// Ports F24 (explicit colour): Flutter's `Divider.color` /
/// `VerticalDivider.color` (`divider.dart:133,305`) wins over the theme
/// token (`divider.dart:173` `color ?? dividerTheme?.color ?? defaults`).
/// `with_color` replaces the token paint and drops the theme binding;
/// selecting a token afterwards (`color`) restores the token paint.
#[test]
fn divider_explicit_color_wins_over_token_until_token_is_reselected() {
    use bevy::color::Color;

    let explicit = Color::srgb(0.9, 0.2, 0.1);
    let mut app = test_app();
    let theme = Md3Theme::default();
    let scheme = theme.color_scheme();
    let mut dividers = Vec::new();
    let _root = spawn_tree(&mut app, |parent| {
        dividers.push(Md3Divider::new().with_color(explicit).spawn(parent, &theme));
        dividers.push(
            Md3Divider::new()
                .color(SemanticToken::Primary)
                .with_color(explicit)
                .spawn(parent, &theme),
        );
        dividers.push(
            Md3Divider::new()
                .with_color(explicit)
                .color(SemanticToken::Primary)
                .spawn(parent, &theme),
        );
    });

    for (index, divider) in dividers.iter().copied().enumerate() {
        let line = children_of(&app, divider)[0];
        let background = app
            .world()
            .get::<BackgroundColor>(line)
            .expect("divider line paint");
        let binding = app.world().get::<ThemeBackgroundColor>(line);
        if index == 2 {
            assert_eq!(
                *background,
                BackgroundColor(scheme.color(SemanticToken::Primary)),
                "reselecting a token restores the token paint"
            );
            assert_eq!(
                binding,
                Some(&ThemeBackgroundColor::new(SemanticToken::Primary)),
                "the token path rebinds theme sync"
            );
        } else {
            assert_eq!(
                *background,
                BackgroundColor(explicit),
                "an explicit colour wins over the token (divider {index})"
            );
            assert!(
                binding.is_none(),
                "explicit paint carries no theme binding to overwrite it"
            );
        }
    }
}

/// M3 disabled cards/list items use `onSurface` tints: container 12 %,
/// content 38 %, both re-solved so Bevy's linear blend lands on
/// Flutter's sRGB blend (card content over the card fill).
///
/// Sources: m3.material.io/components/cards/specs › Disabled and
/// m3.material.io/components/lists/specs › Disabled; Flutter's `ListTile`
/// disabled labels use `ThemeData.disabledColor` (`list_tile.dart`), which M3
/// resolves to `onSurface` at 38 %.
#[test]
fn disabled_card_and_list_item_use_m3_opacity_tokens() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let scheme = theme.color_scheme();

    let mut card = Entity::PLACEHOLDER;
    let mut item = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        card = Md3Card::<()>::new()
            .variant(Md3CardVariant::Outlined)
            .title("Disabled")
            .supporting_text("Not available")
            .disabled(true)
            .spawn(parent, &theme);
        item = Md3ListItem::<()>::new()
            .headline("Disabled")
            .supporting_text("Not available")
            .disabled(true)
            .spawn(parent, &theme);
    });

    let card_background = app
        .world()
        .get::<BackgroundColor>(card)
        .expect("card background")
        .0;
    let expected_container = disabled_color(&scheme, 0.12);
    assert!(
        (card_background.alpha() - expected_container.alpha()).abs() < 1e-3,
        "card container {} vs solved {}",
        card_background.alpha(),
        expected_container.alpha()
    );
    assert_eq!(
        card_background.to_srgba().red,
        scheme.on_surface.to_srgba().red
    );
    assert!(app.world().get::<ThemeBackgroundColor>(card).is_none());
    // The disabled outline paints from the foreground overlay child
    // (WP-27-1/F04) at the same 12 % `onSurface` opacity.
    let overlay = children_of(&app, card)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .contains::<Md3CardBorderOverlay>()
        })
        .expect("disabled card border overlay");
    let card_border = app
        .world()
        .get::<BorderColor>(overlay)
        .expect("card border")
        .top;
    assert!((card_border.alpha() - expected_container.alpha()).abs() < 1e-3);
    assert!(app.world().get::<ThemeBorderColor>(overlay).is_none());
    assert!(app.world().get::<ThemeBorderColor>(card).is_none());
    let expected_card_text = srgb_matched_color(scheme.on_surface, expected_container, 0.38);
    for (entity, text, _) in text_entries(&app, card) {
        let color = app.world().get::<TextColor>(entity).expect("card text").0;
        assert!(
            (color.alpha() - expected_card_text.alpha()).abs() < 1e-3,
            "card text {text}: {} vs solved {}",
            color.alpha(),
            expected_card_text.alpha()
        );
        assert!(app.world().get::<ThemeTextColor>(entity).is_none());
    }

    // A disabled ListTile keeps `tileColor = Colors.transparent`; only its
    // content dims to `onSurface` at 38 %.
    let item_background = app
        .world()
        .get::<BackgroundColor>(item)
        .expect("item background")
        .0;
    assert_eq!(item_background.alpha(), 0.0);
    assert!(app.world().get::<ThemeBackgroundColor>(item).is_none());
    let expected_item_text = disabled_color(&scheme, 0.38);
    for (entity, text, _) in text_entries(&app, item) {
        let color = app.world().get::<TextColor>(entity).expect("item text").0;
        assert!(
            (color.alpha() - expected_item_text.alpha()).abs() < 1e-3,
            "item text {text}: {} vs solved {}",
            color.alpha(),
            expected_item_text.alpha()
        );
    }
}
