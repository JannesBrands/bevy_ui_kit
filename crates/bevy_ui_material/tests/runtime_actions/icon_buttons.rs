use super::common::shared::icon_fill_variations;
use super::common::{children_of, current_theme, painted_of, root, test_app, tick};

use super::{background_color, click_pointer, custom_child, top_left_radius};

use bevy::app::App;
use bevy::color::Alpha;
use bevy::ecs::entity::Entity;
use std::time::Duration;

use bevy::prelude::{Children, Node, Text, Val, With};

use bevy::text::{FontVariations, TextColor, TextFont};
use bevy::ui::{BackgroundColor, UiRect};

use bevy_ui_material::components::actions::{
    IconButton, Md3ButtonIcon, Md3ButtonShape, Md3ButtonSize, Md3IconButton, Md3IconButtonVariant,
    Md3SegmentItem, Md3SegmentedButton, Md3SegmentedButtonState, SegmentedButton,
};

use bevy::color::Color;
use bevy_ui_foundation::display::BaseBackgroundColor;
use bevy_ui_material::components::communication::{Md3TooltipState, Md3TooltipSurface};
use bevy_ui_material::components::selection::{Md3MenuItem, Md3PopupMenuButton};
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::effects::{Md3StackedHighlights, Md3StateLayerFade};
use bevy_ui_material::foundations::state_layer::srgb_matched_alpha;

use bevy_ui_material::effects::{ACTION_PALETTE_TRANSITION_SECS, Md3ActionPaletteTransition};

use bevy_ui_material::foundations::theme::{
    ThemeBackgroundColor, ThemeBorderColor, ThemeIconColor,
};

use bevy_ui_material::SemanticToken;

/// Returns the `FILL` variation coordinates painted on `icon_child`.
fn icon_fill_of(app: &App, icon_child: Entity) -> FontVariations {
    app.world()
        .get::<TextFont>(icon_child)
        .expect("icon font")
        .font_variations
        .clone()
}

#[test]
fn icon_button_swaps_its_selected_glyph_and_keeps_the_disabled_selected_tint() {
    // Flutter `IconButton.selectedIcon` replaces the glyph while selected.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Star)
            .toggle(false)
            .selected_icon(Md3IconId::Check)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let icon_child = children_of(&app, painted_of(&app, button))
        .into_iter()
        .find(|child| app.world().get::<Md3ButtonIcon>(*child).is_some())
        .expect("icon child");
    assert_eq!(
        app.world()
            .get::<Md3ButtonIcon>(icon_child)
            .expect("icon")
            .icon,
        Md3IconId::Star
    );
    assert_eq!(
        icon_fill_of(&app, icon_child),
        icon_fill_variations(false),
        "the resting glyph paints the outline (`FILL 0`) design"
    );

    click_pointer(&mut app, button);
    assert_eq!(
        app.world()
            .get::<Md3ButtonIcon>(icon_child)
            .expect("icon")
            .icon,
        Md3IconId::Check,
        "selection swaps to selectedIcon"
    );
    assert_eq!(
        app.world().get::<Text>(icon_child).expect("glyph").0,
        "\u{E5CA}",
        "the visible glyph follows the selected icon"
    );
    assert_eq!(
        icon_fill_of(&app, icon_child),
        icon_fill_variations(true),
        "Flutter's `selectedIcon` is the filled counterpart codepoint; in \
         Material Symbols that design is `FILL 1` of the same codepoint"
    );

    click_pointer(&mut app, button);
    assert_eq!(
        app.world()
            .get::<Md3ButtonIcon>(icon_child)
            .expect("icon")
            .icon,
        Md3IconId::Star,
        "deselection restores the base icon"
    );
    assert_eq!(
        icon_fill_of(&app, icon_child),
        icon_fill_variations(false),
        "deselection restores the outline design too"
    );

    // A disabled *selected* outlined toggle keeps the 12 % `onSurface`
    // container but drops the outline (`_OutlinedIconButtonDefaultsM3`).
    let disabled = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Star)
            .variant(Md3IconButtonVariant::Outlined)
            .selected(true)
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let background = app
        .world()
        .get::<BackgroundColor>(painted_of(&app, disabled))
        .expect("disabled container")
        .0;
    let scheme = theme.color_scheme();
    assert!(
        (background.alpha() - srgb_matched_alpha(scheme.on_surface, scheme.surface, 0.12)).abs()
            < 1.0e-3
    );
    assert_eq!(super::common::node(&app, disabled).border, UiRect::ZERO);
}

#[test]
fn selected_icon_button_paints_filled_glyph_with_flutter_selected_palette() {
    // Flutter baseline M3 defaults (`material_ui` ›
    // `icon_button_defaults_m3.g.dart`, `filled_icon_button_defaults_m3.g.dart`,
    // `filled_tonal_icon_button_defaults_m3.g.dart`,
    // `outlined_icon_button_defaults_m3.g.dart`; the gallery theme leaves
    // `IconButtonTheme.variant` unset, i.e. `StyleVariant.material3`):
    //
    // | variant  | selected container / icon        | unselected toggle container / icon |
    // |----------|----------------------------------|------------------------------------|
    // | standard | transparent / primary            | transparent / onSurfaceVariant     |
    // | filled   | primary / onPrimary              | surfaceContainerHighest / primary  |
    // | tonal    | secondaryContainer /             | surfaceContainerHighest /          |
    // |          |   onSecondaryContainer           |   onSurfaceVariant                 |
    // | outlined | inverseSurface / inverseOnSurface| transparent / onSurfaceVariant     |
    // |          |   (no border)                    |   + outline border                 |
    //
    // The container/icon *roles* already matched this table; the inverted
    // cell was the glyph design: Flutter's selected `check_box` codepoint is
    // a filled square (the check is a cut-out showing the container), while
    // Bevy painted the Material Symbols outline at `FILL 0`. The selected
    // glyph must therefore carry `FILL 1`, in every variant, while the
    // unselected outline glyph keeps `FILL 0`.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    // (variant, selected container, selected icon, unselected-toggle
    // container, unselected-toggle icon); `None` container = transparent.
    let table: [(Md3IconButtonVariant, Option<SemanticToken>); 4] = [
        (Md3IconButtonVariant::Standard, None),
        (Md3IconButtonVariant::Filled, Some(SemanticToken::Primary)),
        (
            Md3IconButtonVariant::Tonal,
            Some(SemanticToken::SecondaryContainer),
        ),
        (
            Md3IconButtonVariant::Outlined,
            Some(SemanticToken::InverseSurface),
        ),
    ];
    let selected_icon_tokens = [
        SemanticToken::Primary,
        SemanticToken::OnPrimary,
        SemanticToken::OnSecondaryContainer,
        SemanticToken::InverseOnSurface,
    ];
    let unselected_containers = [
        None,
        Some(SemanticToken::SurfaceContainerHighest),
        Some(SemanticToken::SurfaceContainerHighest),
        None,
    ];
    let unselected_icon_tokens = [
        SemanticToken::OnSurfaceVariant,
        SemanticToken::Primary,
        SemanticToken::OnSurfaceVariant,
        SemanticToken::OnSurfaceVariant,
    ];

    let container_token = |app: &App, root: Entity| {
        app.world()
            .get::<ThemeBackgroundColor>(painted_of(app, root))
            .map(|token| token.0)
    };
    let border_token = |app: &App, root: Entity| {
        app.world()
            .get::<ThemeBorderColor>(painted_of(app, root))
            .map(|token| token.0)
    };

    for (index, (variant, selected_container)) in table.iter().enumerate() {
        for selected in [true, false] {
            let button = {
                let mut commands = app.world_mut().commands();
                Md3IconButton::new(Md3IconId::CheckBoxOutlineBlank)
                    .variant(*variant)
                    .size(Md3ButtonSize::Medium)
                    .selected_icon(Md3IconId::CheckBox)
                    .toggle(selected)
                    .spawn(&mut commands, parent, &theme)
            };
            app.update();
            let icon_child = children_of(&app, painted_of(&app, button))
                .into_iter()
                .find(|child| app.world().get::<Md3ButtonIcon>(*child).is_some())
                .expect("icon child");

            let (want_container, want_icon, want_filled, want_glyph) = if selected {
                (
                    *selected_container,
                    selected_icon_tokens[index],
                    true,
                    "\u{E834}",
                )
            } else {
                (
                    unselected_containers[index],
                    unselected_icon_tokens[index],
                    false,
                    "\u{E835}",
                )
            };
            assert_eq!(
                container_token(&app, button),
                want_container,
                "{variant:?} selected={selected} container role"
            );
            assert_eq!(
                app.world()
                    .get::<ThemeIconColor>(icon_child)
                    .expect("icon colour role")
                    .0,
                want_icon,
                "{variant:?} selected={selected} icon role"
            );
            assert_eq!(
                app.world().get::<Text>(icon_child).expect("glyph").0,
                want_glyph,
                "{variant:?} selected={selected} swaps to the selectedIcon glyph"
            );
            assert_eq!(
                icon_fill_of(&app, icon_child),
                icon_fill_variations(want_filled),
                "{variant:?} selected={selected} paints the {} design",
                if want_filled { "filled" } else { "outline" }
            );
            // Only the unselected outlined toggle paints an outline border;
            // the selected one inverts to `inverseSurface` without a border.
            let want_border = if !selected && matches!(variant, Md3IconButtonVariant::Outlined) {
                Some(SemanticToken::Outline)
            } else {
                None
            };
            assert_eq!(
                border_token(&app, button),
                want_border,
                "{variant:?} selected={selected} border role"
            );
        }
    }

    // A disabled *selected* button still shows the filled glyph (Flutter's
    // disabled-selected `check_box` is a solid `onSurface` 38 % square).
    let disabled_selected = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::CheckBoxOutlineBlank)
            .variant(Md3IconButtonVariant::Standard)
            .selected_icon(Md3IconId::CheckBox)
            .toggle(true)
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let disabled_child = children_of(&app, painted_of(&app, disabled_selected))
        .into_iter()
        .find(|child| app.world().get::<Md3ButtonIcon>(*child).is_some())
        .expect("icon child");
    assert_eq!(
        icon_fill_of(&app, disabled_child),
        icon_fill_variations(true),
        "disabled-selected keeps the filled selectedIcon design"
    );

    // Selection alone does not fill: a toggle without a `selected_icon`
    // keeps its resting outline glyph while selected, like the gallery's
    // "Star selected" specimen (`Icons.star_border` in both states).
    let star = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Star)
            .variant(Md3IconButtonVariant::Filled)
            .toggle(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let star_child = children_of(&app, painted_of(&app, star))
        .into_iter()
        .find(|child| app.world().get::<Md3ButtonIcon>(*child).is_some())
        .expect("icon child");
    assert_eq!(
        icon_fill_of(&app, star_child),
        icon_fill_variations(false),
        "no `selected_icon` means no filled swap while selected"
    );
}

#[test]
fn segmented_button_honors_a_custom_selected_icon() {
    // `segmented_button_defaults_m3.g.dart` › `selectedIcon` defaults to a
    // check; callers may override it through `SegmentedButton.selectedIcon`.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let segmented = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("A")
            .segment("B")
            .selected([0])
            .selected_icon(Md3IconId::Done)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let item = app
        .world()
        .entity(segmented)
        .get::<SegmentedButton>()
        .expect("segmented")
        .items[0];
    let checkmark = app
        .world()
        .get::<Md3SegmentItem>(item)
        .expect("segment")
        .checkmark
        .expect("checkmark");
    assert_eq!(
        app.world()
            .get::<Md3ButtonIcon>(checkmark)
            .expect("icon")
            .icon,
        Md3IconId::Done
    );
}

#[test]
fn icon_button_accepts_an_arbitrary_child_entity() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let custom = custom_child(&mut app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Star)
            .child(custom)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert_eq!(children_of(&app, painted_of(&app, button)), vec![custom]);
    assert!(app.world().get::<Md3ButtonIcon>(custom).is_none());
}

#[test]
fn selected_icon_button_keeps_its_resting_circle_shape() {
    // Flutter's `IconButton` keeps a constant shape for `selectedIcon`
    // (the gallery uses the fixed-size circle `IconButton.filledTonal`
    // constructors), so selection must not morph an icon button onto the
    // expressive selected radius the way common toggle buttons do
    // (`pressing_keeps_the_button_outline_and_toggling_morphs`).
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    // Medium round resting radius: hit target 56 dp / 2 = 28 dp (a circle);
    // the selected round radius would be 16 dp.
    let selected = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite)
            .size(Md3ButtonSize::Medium)
            .shape(Md3ButtonShape::Round)
            .toggle(true)
            .spawn(&mut commands, parent, &theme)
    };
    let toggle = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Add)
            .size(Md3ButtonSize::Medium)
            .shape(Md3ButtonShape::Round)
            .toggle(false)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert_eq!(
        top_left_radius(&app, selected),
        Val::Px(28.0),
        "a selected round icon button stays circular"
    );
    assert_eq!(top_left_radius(&app, toggle), Val::Px(28.0));

    click_pointer(&mut app, toggle);
    assert_eq!(
        top_left_radius(&app, toggle),
        Val::Px(28.0),
        "toggling an icon button does not morph its outline"
    );
}

#[test]
fn icon_button_default_size_matches_the_48_dp_m3_target() {
    // `icon_button.dart` › `_IconButtonDefaultsM3`: 8 dp padding, 40x40
    // minimum size, 24 dp glyph, padded to the 48 dp tap target.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite).spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert_eq!(
        app.world().get::<IconButton>(button).expect("spec").size,
        Md3ButtonSize::Small
    );
    let node = super::common::node(&app, button);
    // The standard variant paints the 40 dp surface inside the 48 dp tap
    // target (the WP-2 outer footprint node centres it with 4 dp padding).
    assert_eq!(node.width, Val::Px(40.0));
    assert_eq!(node.height, Val::Auto);
    assert_eq!(node.min_height, Val::Px(40.0));
    assert_eq!(node.min_width, Val::Px(40.0));
    assert_eq!(node.padding.left, Val::Px(8.0));
    assert_eq!(node.padding.right, Val::Px(8.0));

    let icon_child = children_of(&app, painted_of(&app, button))
        .into_iter()
        .find(|child| app.world().get::<Md3ButtonIcon>(*child).is_some())
        .expect("icon child");
    let glyph = app.world().get::<Node>(icon_child).expect("glyph node");
    assert_eq!(glyph.width, Val::Px(24.0));
}

#[test]
fn filled_icon_button_paints_its_minimum_size_inside_the_tap_target() {
    // Flutter M3 icon buttons paint their `minimumSize` surface and pad the
    // 48 dp tap target outside it (`button_style_button.dart` ›
    // `_InputPadding`): `Size(40, 40)` at Small/Baseline
    // (`icon_button_defaults_m3.g.dart` › `minimumSize`, the same in the
    // filled/tonal/outlined defaults), and the expressive
    // `32/40/56/96/136` dp heights, square at the standard width
    // (`icon_button_defaults_m3e.g.dart` › `minimumSize`). Before this pin,
    // the surface variants painted the full hit-target box (48 dp at Small).
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let mut small_surfaces = Vec::new();
    for variant in [
        Md3IconButtonVariant::Filled,
        Md3IconButtonVariant::Tonal,
        Md3IconButtonVariant::Outlined,
    ] {
        let entity = {
            let mut commands = app.world_mut().commands();
            Md3IconButton::new(Md3IconId::Favorite)
                .variant(variant)
                .spawn(&mut commands, parent, &theme)
        };
        small_surfaces.push(entity);
    }
    let mut tiered = Vec::new();
    for size in Md3ButtonSize::ALL {
        let entity = {
            let mut commands = app.world_mut().commands();
            Md3IconButton::new(Md3IconId::Favorite)
                .variant(Md3IconButtonVariant::Filled)
                .size(size)
                .spawn(&mut commands, parent, &theme)
        };
        tiered.push((entity, size));
    }
    // A painted-height override fills the hit box (the gallery's
    // `_iconButtonStyle` `fixedSize` mirror); the width follows it.
    let overridden = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite)
            .variant(Md3IconButtonVariant::Filled)
            .painted_height_dp(48.0)
            .spawn(&mut commands, parent, &theme)
    };
    // The gallery's Medium demo fixes `Size(48, 56)`: explicit width wins.
    let gallery_medium = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite)
            .variant(Md3IconButtonVariant::Filled)
            .size(Md3ButtonSize::Medium)
            .painted_height_dp(Md3ButtonSize::Medium.hit_target_dp())
            .painted_width_dp(48.0)
            .spawn(&mut commands, parent, &theme)
    };
    // The standard variant honours the painted overrides too: its ink
    // surface is the 40 dp minimum-size box (see
    // `icon_button_default_size_matches_the_48_dp_m3_target`).
    let standard_override = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite)
            .painted_height_dp(40.0)
            .painted_width_dp(40.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let px = |value: Val| match value {
        Val::Px(px) => px,
        other => panic!("expected a pixel value, got {other:?}"),
    };
    for entity in &small_surfaces {
        let node = super::common::node(&app, *entity);
        assert_eq!(node.width, Val::Px(40.0), "{entity:?} painted width");
        assert_eq!(node.height, Val::Auto, "{entity:?} painted height");
        assert_eq!(node.min_width, Val::Px(40.0));
        assert_eq!(node.min_height, Val::Px(40.0));
        // Footprint, not margin (md-buttons WP-2): the painted surface
        // carries no margin; the outer root floors at the 48 dp pick
        // rect and centres the painted surface in it by alignment
        // (no padding inset baked from the painted minimum, B01).
        assert_eq!(px(node.margin.top), 0.0);
        assert_eq!(px(node.margin.bottom), 0.0);
        assert_eq!(px(node.margin.left), 0.0);
        assert_eq!(px(node.margin.right), 0.0);
        let outer = app.world().get::<Node>(*entity).expect("root node");
        assert_eq!(outer.padding, UiRect::ZERO, "{entity:?} no baked inset");
        assert_eq!(
            outer.align_items,
            bevy::ui::AlignItems::Center,
            "{entity:?} centred on the cross axis"
        );
        assert_eq!(
            outer.justify_content,
            bevy::ui::JustifyContent::Center,
            "{entity:?} centred on the main axis"
        );
        assert_eq!(px(outer.min_height), 48.0, "{entity:?} footprint height");
        assert_eq!(px(outer.min_width), 48.0, "{entity:?} footprint width");
        assert_eq!(
            top_left_radius(&app, *entity),
            Val::Px(20.0),
            "{entity:?} filled circle radius follows the painted height"
        );
    }
    for (entity, size) in &tiered {
        let painted = size.height_dp();
        let node = super::common::node(&app, *entity);
        assert_eq!(node.width, Val::Px(painted), "{size:?} painted width");
        assert_eq!(node.height, Val::Auto, "{size:?} painted height");
        assert_eq!(node.min_height, Val::Px(painted));
        assert_eq!(
            top_left_radius(&app, *entity),
            Val::Px(painted * 0.5),
            "{size:?} painted radius"
        );
        let outer = app.world().get::<Node>(*entity).expect("root node");
        assert_eq!(
            px(outer.min_height),
            painted.max(48.0),
            "{size:?} tap-target footprint height"
        );
    }
    let node = super::common::node(&app, overridden);
    assert_eq!(node.width, Val::Px(48.0), "the override width follows");
    assert_eq!(node.height, Val::Auto);
    assert_eq!(node.min_height, Val::Px(48.0));
    assert_eq!(top_left_radius(&app, overridden), Val::Px(24.0));

    let node = super::common::node(&app, gallery_medium);
    assert_eq!(node.width, Val::Px(48.0));
    assert_eq!(node.height, Val::Auto);
    assert_eq!(node.min_height, Val::Px(56.0));
    assert_eq!(top_left_radius(&app, gallery_medium), Val::Px(28.0));

    let node = super::common::node(&app, standard_override);
    assert_eq!(node.width, Val::Px(40.0), "standard honours the override");
    assert_eq!(node.height, Val::Auto);
    assert_eq!(node.min_height, Val::Px(40.0));
}

#[test]
fn icon_toggle_palette_and_radii_tween_over_200ms() {
    // Flutter `Material` rebuilds animate colour/shape/elevation over
    // 200 ms with `Curves.fastOutSlowIn` (`material.dart`); theme token
    // mirrors move instantly while the painted colours and radii blend.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let icon = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite)
            .variant(Md3IconButtonVariant::Filled)
            .size(Md3ButtonSize::Medium)
            .toggle(false)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let from_container = background_color(&app, icon);
    let to_container = scheme.color(SemanticToken::Primary);
    assert_ne!(from_container, to_container);
    let icon_child = children_of(&app, painted_of(&app, icon))
        .into_iter()
        .find(|child| app.world().get::<Md3ButtonIcon>(*child).is_some())
        .expect("icon child");

    click_pointer(&mut app, icon);

    // Token mirrors already name the target palette; the painted colours
    // still show the start of the blend and the radii have not moved yet.
    assert_eq!(
        app.world()
            .entity(painted_of(&app, icon))
            .get::<ThemeBackgroundColor>()
            .expect("container token")
            .0,
        SemanticToken::Primary
    );
    assert_eq!(
        background_color(&app, icon),
        from_container,
        "palette starts from the previous container colour"
    );
    assert_eq!(top_left_radius(&app, icon), Val::Px(28.0));
    assert!(
        app.world()
            .get::<Md3ActionPaletteTransition>(icon)
            .is_some(),
        "the toggle attaches a palette transition"
    );

    tick(
        &mut app,
        Duration::from_secs_f32(ACTION_PALETTE_TRANSITION_SECS / 2.0),
    );
    let mid = background_color(&app, icon).to_srgba();
    let from = from_container.to_srgba();
    let to = to_container.to_srgba();
    assert!(
        mid != from && mid != to,
        "container colour is mid-lerp at 100 ms: {mid:?}"
    );
    let channels = [
        (mid.red, from.red, to.red),
        (mid.green, from.green, to.green),
        (mid.blue, from.blue, to.blue),
    ];
    assert!(
        channels
            .iter()
            .any(|(mid, from, to)| (mid - from).abs() > 1.0e-4
                && (mid - from).abs() < (to - from).abs()),
        "container is part-way between the palettes: {mid:?}"
    );
    let icon_mid = app
        .world()
        .entity(icon_child)
        .get::<TextColor>()
        .expect("icon colour")
        .0
        .to_srgba();
    assert!(
        icon_mid != scheme.color(SemanticToken::Primary).to_srgba()
            && icon_mid != scheme.color(SemanticToken::OnPrimary).to_srgba(),
        "icon colour is mid-lerp at 100 ms: {icon_mid:?}"
    );
    let Val::Px(mid_radius) = top_left_radius(&app, icon) else {
        panic!("mid radius is not in pixels");
    };
    // Icon buttons keep their resting circle shape when selected (Flutter
    // `IconButton.selectedIcon` does not morph radii); only the palette
    // tweens. The common toggle-button morph lives on Md3CommonButton.
    assert_eq!(
        mid_radius, 28.0,
        "icon-button radii stay at the resting circle: {mid_radius}"
    );

    tick(
        &mut app,
        Duration::from_secs_f32(ACTION_PALETTE_TRANSITION_SECS / 2.0),
    );
    assert_eq!(background_color(&app, icon), to_container);
    assert_eq!(
        app.world()
            .entity(icon_child)
            .get::<TextColor>()
            .expect("icon colour")
            .0,
        scheme.color(SemanticToken::OnPrimary)
    );
    assert_eq!(top_left_radius(&app, icon), Val::Px(28.0));
    assert!(
        app.world()
            .get::<Md3ActionPaletteTransition>(icon)
            .is_none(),
        "the settled transition is removed"
    );
}

/// WP-8: toggleable icon buttons expose `selected` without a checked
/// (`toggled`) state, and the tooltip is the accessible-name fallback.
#[test]
fn icon_button_meta_has_no_toggled_and_tooltip_labels() {
    use bevy_ui_material::core::a11y::Md3A11yMeta;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let toggle = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite)
            .toggle(true)
            .tooltip("Favourite")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let meta = app.world().get::<Md3A11yMeta>(toggle).expect("meta");
    assert!(meta.selected);
    assert!(meta.toggled.is_none(), "icon toggles never expose checked");
    assert_eq!(meta.label.as_deref(), Some("Favourite"));
}

/// The tooltip bubble has one owner for its colour: the tooltip sync, which
/// paints the same colour as `Md3Tooltip` (issue #140).
#[test]
fn tooltip_bubble_keeps_the_plain_tooltip_colour() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    {
        let mut commands = app.world_mut().commands();
        let _ = Md3IconButton::new(Md3IconId::Settings)
            .tooltip("Settings")
            .spawn(&mut commands, parent, &theme);
    }
    let expected = Md3TooltipState::plain_background_color(&theme.color_scheme());
    for frame in 0..4 {
        app.update();
        let world = app.world_mut();
        let bubble = world
            .query_filtered::<&Children, With<Md3TooltipSurface>>()
            .single(world)
            .expect("one tooltip")[0];
        assert_eq!(
            world.get::<BaseBackgroundColor>(bubble).map(|base| base.0),
            Some(expected),
            "frame {frame}"
        );
    }
}

#[test]
fn popup_menu_button_hover_wash_uses_ambient_icon_theme_rgb() {
    // Issue #367: Flutter's `PopupMenuButton` passes the ambient
    // `IconTheme` colour as the internal `IconButton.color`
    // (`popup_menu.dart:1783`), and `IconButton.styleFrom` turns that
    // colour into the overlay fallback (`icon_button.dart:674-685`), so
    // the hover disc washes in black RGB at 8 % -- (233,228,235) over the
    // light surface -- instead of one stacked layer. A plain icon button
    // without an explicit colour keeps the M3 default token wash
    // (`onSurfaceVariant`, (239,233,241)); an explicit `color` feeds the
    // wash in its own RGB, like `styleFrom`'s fallback.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let (popup_button, _menu) = {
        let mut commands = app.world_mut().commands();
        Md3PopupMenuButton::new()
            .items([Md3MenuItem::new("a", "Alpha")])
            .spawn(&mut commands, parent, &theme)
    };
    let plain_button = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite).spawn(&mut commands, parent, &theme)
    };
    let tinted = Color::srgb_u8(0x12, 0x34, 0x56);
    let coloured_button = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite)
            .color(tinted)
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    app.update();

    let hover_tints = |app: &App, entity: Entity| {
        let fade = app.world().get::<Md3StateLayerFade>(entity).expect("fade");
        let stacked = app
            .world()
            .get::<Md3StackedHighlights>(entity)
            .expect("stacked highlights");
        (fade.hover_tint, stacked.hover_tint)
    };
    assert_eq!(
        hover_tints(&app, popup_button),
        (Some(Color::BLACK), Some(Color::BLACK)),
        "popup trigger hover wash is the ambient IconTheme black, not the variant token"
    );
    assert_eq!(
        hover_tints(&app, plain_button),
        (None, None),
        "a plain icon button keeps the onSurfaceVariant token wash"
    );
    assert_eq!(
        hover_tints(&app, coloured_button),
        (Some(tinted), Some(tinted)),
        "an explicit icon colour feeds the hover wash RGB (styleFrom fallback)"
    );
}
