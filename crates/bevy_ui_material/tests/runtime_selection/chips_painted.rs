//! Chip painted-height, label-style, slot, highlight, and snap tests
//! (split out of `chips.rs` for the file-size limit).

use super::super::common::{
    activate, children_of, chip_state, current_theme, root, test_app, tick,
};
use super::click_pointer;

use std::time::Duration;

use bevy::app::App;
use bevy::color::Color;
use bevy::prelude::{Entity, Text};
use bevy::ui::{BackgroundColor, BorderColor, BoxShadow, Node, Pressed, Val};

use bevy_ui_material::components::selection::{Md3Chip, Md3ChipKind, Md3ChipState};
use bevy_ui_material::foundations::color::SemanticToken;

/// Painted chip height follows Flutter's `_RenderChip` sizing
/// (`chip.dart:1946-1975`): max(32, label line height + vertical
/// padding) + densityDy/2 + the ink frame. Standard density paints
/// 38 dp (20 + 16 + 2); compact desktop density (`dy = -8`) paints
/// 34 dp. The padded tap target must not grow the painted chip.
#[test]
fn chip_painted_height_follows_density_and_label_height() {
    use bevy_ui_material::foundations::visual_density::Md3VisualDensity;

    let mut app = test_app();
    let parent = root(&mut app);
    let paint_height = |app: &App, chip: Entity| {
        let paint = children_of(app, chip)[0];
        app.world()
            .get::<Node>(paint)
            .expect("paint node")
            .min_height
    };

    // Standard density (pinned by the harness): 38 dp painted.
    let theme = current_theme(&app);
    let standard = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Calendar", Md3ChipKind::Assist).spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_eq!(paint_height(&app, standard), Val::Px(38.0));

    // Compact density: 34 dp painted (36 - 4 + 2), tap root still floors
    // at the 40 dp compact tap target.
    let compact_theme = {
        let mut theme = current_theme(&app);
        theme.visual_density = Md3VisualDensity::COMPACT;
        theme
    };
    let compact = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Calendar", Md3ChipKind::Assist).spawn(&mut commands, parent, &compact_theme)
    };
    app.update();
    assert_eq!(paint_height(&app, compact), Val::Px(34.0));
}

/// The chip label carries Flutter's `labelLarge` style on the default
/// path: weight 500, 0.1 dp tracking, 14 dp size, bound to the token so
/// theme typography edits reach it (`chip.dart:2506`).
#[test]
fn chip_label_uses_label_large_weight_and_tracking() {
    use bevy::text::{FontWeight, LetterSpacing, TextFont};
    use bevy_ui_material::foundations::typography::{ThemeTypography, TypeScaleToken};

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Calendar", Md3ChipKind::Assist).spawn(&mut commands, parent, &theme)
    };
    app.update();
    let paint = children_of(&app, chip)[0];
    let label = children_of(&app, paint)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Text>(*child)
                .is_some_and(|text| text.0 == "Calendar")
        })
        .expect("chip label");
    let font = app.world().get::<TextFont>(label).expect("label font");
    assert_eq!(font.weight, FontWeight::MEDIUM);
    assert_eq!(font.font_size, bevy::text::FontSize::Px(14.0));
    assert_eq!(
        app.world().get::<LetterSpacing>(label),
        Some(&LetterSpacing::Px(0.1))
    );
    assert_eq!(
        app.world()
            .get::<ThemeTypography>(label)
            .map(|binding| binding.0),
        Some(TypeScaleToken::LabelLarge)
    );
}

/// The checkmark slot is Flutter's `contentSize` box (20 dp at scale 1):
/// a selected slot-capable chip reserves exactly that width behind the
/// 7 dp slot inset, an unselected one reserves 0, and the width animates
/// with the selection transition instead of jumping (`chip.dart:1880`).
#[test]
fn chip_checkmark_slot_width_tracks_selection() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Extras", Md3ChipKind::Filter).spawn(&mut commands, parent, &theme)
    };
    app.update();
    let paint = children_of(&app, chip)[0];
    let checkmark = children_of(&app, paint)[0];
    let width_of = |app: &App| {
        app.world()
            .get::<Node>(checkmark)
            .expect("checkmark node")
            .width
    };

    assert_eq!(width_of(&app), Val::Px(0.0), "dismissed slot is collapsed");
    assert_eq!(
        app.world()
            .get::<Node>(paint)
            .expect("paint node")
            .padding
            .left,
        Val::Px(8.0),
        "slot-capable chips keep the slot inset from spawn"
    );

    activate(&mut app, chip);
    tick(&mut app, Duration::from_millis(100));
    let mid = width_of(&app);
    assert!(
        matches!(mid, Val::Px(px) if px > 0.0 && px < 20.0),
        "mid-selection slot width animates between 0 and 20, got {mid:?}"
    );
    tick(&mut app, Duration::from_millis(200));
    assert_eq!(width_of(&app), Val::Px(20.0), "selected slot is 20 dp wide");
}

/// Chip highlights are plain-`InkWell` theme ink colours (the chip
/// `InkWell` sets no `overlayColor`, `chip.dart:1411-1428`): hover is
/// black at 4 % and the pressed highlight is the grey theme highlight
/// fading in over 200 ms — not the M3 `on*` 8 %/10 % tokens. The enabled
/// transparent background paints the opaque surface canvas so the press
/// elevation shadow stays outside the chip interior.
#[test]
fn chip_highlights_use_theme_ink_and_opaque_canvas() {
    use bevy_ui_material::effects::Md3StackedHighlights;
    use bevy_ui_material::effects::ripple::Md3RippleState;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Calendar", Md3ChipKind::Assist).spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert!(
        app.world()
            .get::<Md3StackedHighlights>(chip)
            .is_some_and(|stacked| stacked.plain_ink_well),
        "chip root carries plain InkWell highlights"
    );
    let paint = children_of(&app, chip)[0];
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(paint)
            .expect("paint bg")
            .0,
        current_theme(&app)
            .color_scheme()
            .color(SemanticToken::Surface),
        "enabled transparent chip paints the surface canvas"
    );

    // Hover settles at the 4 % theme hover alpha.
    {
        let mut interaction = app
            .world_mut()
            .get_mut::<bevy_ui_material::core::interaction::Md3InteractionState>(chip)
            .expect("interaction");
        interaction.hovered = true;
    }
    for _ in 0..6 {
        tick(&mut app, Duration::from_millis(10));
    }
    let hover_alpha = app
        .world()
        .get::<Md3RippleState>(chip)
        .expect("ripple state")
        .state_alpha;
    assert!(
        (hover_alpha - 0.04).abs() < 0.01,
        "hover alpha is the theme 4 % token, got {hover_alpha}"
    );

    // Pressing stacks the grey pressed highlight (40 % token, halfway
    // through its 200 ms fade at 100 ms) over the hover wash.
    app.world_mut().entity_mut(chip).insert(Pressed);
    for _ in 0..10 {
        tick(&mut app, Duration::from_millis(10));
    }
    let press_alpha = app
        .world()
        .get::<Md3RippleState>(chip)
        .expect("ripple state")
        .state_alpha;
    assert!(
        (0.18..0.28).contains(&press_alpha),
        "hovered press composes theme hover + fading highlight, got {press_alpha}"
    );
}

/// A framework-default chip's background snaps at the toggle: Flutter's
/// tween endpoints both resolve to the new state's colour
/// (`chip.dart:1189-1194,1519-1542`), so no palette transition runs and
/// the painted colours are the target colours immediately.
#[test]
fn chip_selection_snaps_background_without_palette_transition() {
    use bevy_ui_material::effects::state_layer::Md3ActionPaletteTransition;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Extras", Md3ChipKind::Filter).spawn(&mut commands, parent, &theme)
    };
    app.update();
    let paint = children_of(&app, chip)[0];
    let scheme = current_theme(&app).color_scheme();

    app.world_mut()
        .get_mut::<Md3ChipState>(chip)
        .expect("chip state")
        .selected = true;
    app.update();
    assert!(
        app.world()
            .get::<Md3ActionPaletteTransition>(chip)
            .is_none(),
        "framework-default selection starts no palette blend"
    );
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(paint)
            .expect("paint bg")
            .0,
        scheme.color(SemanticToken::SecondaryContainer)
    );

    app.world_mut()
        .get_mut::<Md3ChipState>(chip)
        .expect("chip state")
        .selected = false;
    app.update();
    assert!(
        app.world()
            .get::<Md3ActionPaletteTransition>(chip)
            .is_none(),
        "framework-default deselection starts no palette blend"
    );
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(paint)
            .expect("paint bg")
            .0,
        scheme.color(SemanticToken::Surface)
    );
}

/// Flat chips cast no shadow at any elevation: Flutter's flat defaults
/// resolve `shadowColor` to transparent (`action_chip.dart:309-311`,
/// `filter_chip.dart:364-366`, `choice_chip.dart:331-333`;
/// `input_chip.dart:314` always), while the elevated variants use the
/// scheme shadow role. The press elevation *value* still animates.
#[test]
fn flat_chip_press_paints_no_shadow_elevated_chip_does() {
    use bevy_ui_material::foundations::elevation::ThemeShadowColor;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let flat = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Flat", Md3ChipKind::Assist).spawn(&mut commands, parent, &theme)
    };
    let elevated = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Lifted", Md3ChipKind::Assist)
            .elevated()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let flat_paint = children_of(&app, flat)[0];
    let elevated_paint = children_of(&app, elevated)[0];

    assert!(
        app.world()
            .get::<ThemeShadowColor>(flat_paint)
            .is_some_and(|color| color.is_transparent()),
        "flat chip binds a transparent shadow colour"
    );
    assert!(
        app.world()
            .get::<ThemeShadowColor>(elevated_paint)
            .is_none()
            || !app
                .world()
                .get::<ThemeShadowColor>(elevated_paint)
                .is_some_and(|color| color.is_transparent()),
        "elevated chip keeps the scheme shadow role"
    );
    assert!(
        app.world().get::<BoxShadow>(elevated_paint).is_some(),
        "elevated chip rests at level 1 with a shadow"
    );

    // Press both and run through the 100 ms elevation transition: the
    // flat chip must never gain a BoxShadow, the elevated one keeps its.
    app.world_mut().entity_mut(flat).insert(Pressed);
    app.world_mut().entity_mut(elevated).insert(Pressed);
    for _ in 0..10 {
        tick(&mut app, Duration::from_millis(10));
    }
    assert!(
        app.world().get::<BoxShadow>(flat_paint).is_none(),
        "pressed flat chip paints no shadow"
    );
    assert!(
        app.world().get::<BoxShadow>(elevated_paint).is_some(),
        "pressed elevated chip keeps its shadow"
    );
}

/// Rows whose frame border is transparent (selected, elevated, disabled
/// selected) paint the container colour into the paint node's 1 dp
/// border ring: Bevy's background fills only the padding box, so a
/// transparent ring would show the backdrop 1 dp inside the painted
/// edge where Flutter fills the whole shape under its border. Rows
/// with a drawn side keep the paint border transparent (the overlay
/// paints the side exactly once).
#[test]
fn chip_transparent_border_row_paints_fill_to_the_edge() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let spawn = |app: &mut App, chip: Md3Chip| {
        let mut commands = app.world_mut().commands();
        chip.spawn(&mut commands, parent, &theme)
    };
    let selected = spawn(
        &mut app,
        Md3Chip::new("Extras", Md3ChipKind::Filter).selected(true),
    );
    let flat_unselected = spawn(&mut app, Md3Chip::new("Extras", Md3ChipKind::Filter));
    let disabled_selected = spawn(
        &mut app,
        Md3Chip::new("Extras", Md3ChipKind::Filter)
            .selected(true)
            .disabled(),
    );
    let elevated = spawn(
        &mut app,
        Md3Chip::new("Lifted", Md3ChipKind::Filter).elevated(),
    );
    app.update();

    let paint_border = |app: &App, chip: Entity| {
        let paint = children_of(app, chip)[0];
        (
            app.world()
                .get::<BackgroundColor>(paint)
                .expect("paint bg")
                .0,
            app.world()
                .get::<BorderColor>(paint)
                .expect("paint border")
                .top,
        )
    };
    for (label, chip) in [
        ("selected", selected),
        ("disabled selected", disabled_selected),
        ("elevated", elevated),
    ] {
        let (fill, ring) = paint_border(&app, chip);
        assert_eq!(ring, fill, "{label} chip ring paints the fill colour");
    }
    let (_, ring) = paint_border(&app, flat_unselected);
    assert_eq!(
        ring,
        Color::NONE,
        "a drawn side leaves the paint ring transparent for the overlay"
    );
}

#[test]
fn deselecting_a_selected_flat_chip_fades_its_shadow_out() {
    use bevy::color::{Alpha as _, Color};
    use bevy_ui_material::foundations::elevation::ThemeShadowColor;

    // A selected flat filter chip casts the default shadow while it
    // press-elevates (`selectedShadowColor` resolves to the Material
    // default, chip.dart:1406). Deselecting must not drop it in one
    // frame: suppression waits until the 75 ms elevation transition
    // has run back to 0 (Flutter lerps elevation and shadow colour
    // together, chip.dart:999,1408).
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Shadow", Md3ChipKind::Filter)
            .selected(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let paint = children_of(&app, chip)[0];
    let suppressed = |app: &App| {
        app.world()
            .get::<ThemeShadowColor>(paint)
            .is_some_and(|over| over.0 == Color::NONE)
    };
    assert!(!suppressed(&app), "selected flat chip casts at spawn");

    app.world_mut().entity_mut(chip).insert(Pressed);
    tick(&mut app, Duration::from_millis(100));
    assert!(!suppressed(&app), "pressed selected chip casts its shadow");

    click_pointer(&mut app, chip);
    assert!(!chip_state(&app, chip).selected);
    assert!(
        !suppressed(&app),
        "deselect does not suppress the shadow in the toggle frame"
    );
    tick(&mut app, Duration::from_millis(30));
    assert!(
        !suppressed(&app),
        "shadow still casts while elevation runs back to 0"
    );
    let faded_alpha = app
        .world()
        .get::<ThemeShadowColor>(paint)
        .map_or(1.0, |over| over.0.alpha());
    assert!(
        faded_alpha > 0.05 && faded_alpha < 0.95,
        "shadow colour fades with the elevation ({faded_alpha})"
    );
    tick(&mut app, Duration::from_millis(100));
    assert!(
        suppressed(&app),
        "suppression lands once elevation settles at 0"
    );

    // Opposite direction: an unselected flat chip never casts, even
    // while press-elevated.
    let plain = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Plain", Md3ChipKind::Filter).spawn(&mut commands, parent, &theme)
    };
    app.update();
    let plain_paint = children_of(&app, plain)[0];
    app.world_mut().entity_mut(plain).insert(Pressed);
    tick(&mut app, Duration::from_millis(100));
    assert!(
        app.world()
            .get::<ThemeShadowColor>(plain_paint)
            .is_some_and(|over| over.0 == Color::NONE),
        "unselected flat chip suppresses its shadow while pressed"
    );
}
