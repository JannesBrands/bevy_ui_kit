//! Gallery section: actions. Owned by one worker; add variants freely.

use super::shared::spawn_caption;
use super::*;

use bevy_ui_material::components::actions::{
    Md3ButtonShape, Md3ExtendedFabSize, Md3FabColor, Md3FabMenu, Md3FabSize, Md3IconAlignment,
    Md3IconButtonVariant, Md3SegmentedButton, Md3SegmentedButtonState,
};

/// One actions-section caption, shrink-wrapped to its text width.
///
/// The Flutter actions column aligns captions to the start, so each
/// caption's rect is its text width; the shared body column would
/// otherwise stretch the `Text` node to the full section width (the same
/// fix `selection.rs` applies with `shrink_wrap_caption`).
fn spawn_action_caption(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    text: &str,
    size_sp: f32,
) -> Entity {
    let caption = spawn_caption(commands, parent, theme, text, size_sp);
    commands.entity(caption).insert(Node {
        align_self: AlignSelf::FlexStart,
        ..default()
    });
    caption
}

/// Spawns every common-button variant on a single row.
fn spawn_common_variants(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "Buttons – Variants", 12.0);
    let row = spawn_row(commands, body);
    let _filled = Md3CommonButton::new("Filled")
        .variant(Md3ButtonVariant::Filled)
        .minimum_height_dp(Md3ButtonSize::Baseline.hit_target_dp())
        .spawn(commands, row, theme);
    let _tonal = Md3CommonButton::new("Tonal")
        .variant(Md3ButtonVariant::Tonal)
        .minimum_height_dp(Md3ButtonSize::Baseline.hit_target_dp())
        .spawn(commands, row, theme);
    let _outlined = Md3CommonButton::new("Outlined")
        .variant(Md3ButtonVariant::Outlined)
        .minimum_height_dp(Md3ButtonSize::Baseline.hit_target_dp())
        .spawn(commands, row, theme);
    let _elevated = Md3CommonButton::new("Elevated")
        .variant(Md3ButtonVariant::Elevated)
        .minimum_height_dp(Md3ButtonSize::Baseline.hit_target_dp())
        .spawn(commands, row, theme);
    let _text = Md3CommonButton::new("Text")
        .variant(Md3ButtonVariant::Text)
        .minimum_height_dp(Md3ButtonSize::Baseline.hit_target_dp())
        .spawn(commands, row, theme);
}

/// Spawns the XS–XL size tiers.
fn spawn_common_sizes(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "Buttons – Sizes", 12.0);
    let row = spawn_row(commands, body);
    for (label, size) in [
        ("XS", Md3ButtonSize::Xs),
        ("S", Md3ButtonSize::Small),
        ("M", Md3ButtonSize::Medium),
        ("L", Md3ButtonSize::Large),
        ("XL", Md3ButtonSize::Xl),
    ] {
        let _button = Md3CommonButton::new(label)
            .variant(Md3ButtonVariant::Filled)
            .size(size)
            .minimum_height_dp(size.hit_target_dp())
            .spawn(commands, row, theme);
    }
}

/// Spawns the XS–XL size tiers with square corners.
///
/// `Md3ButtonShape::Square` is the public selector for the expressive
/// `Md3ActionShape` radii: the builder derives the resting, pressed, and
/// selected corner sets from the size token (`square_corner_dp`,
/// `pressed_corner_dp`, and the square selection radius), so the gallery shows
/// the same morph matrix as the round row above.
fn spawn_common_sizes_square(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "Buttons – Sizes (square)", 12.0);
    let row = spawn_row(commands, body);
    for (label, size) in [
        ("XS", Md3ButtonSize::Xs),
        ("S", Md3ButtonSize::Small),
        ("M", Md3ButtonSize::Medium),
        ("L", Md3ButtonSize::Large),
        ("XL", Md3ButtonSize::Xl),
    ] {
        let _button = Md3CommonButton::new(label)
            .variant(Md3ButtonVariant::Filled)
            .size(size)
            .minimum_height_dp(size.hit_target_dp())
            .shape(Md3ButtonShape::Square)
            .spawn(commands, row, theme);
    }
}

/// Spawns the round and square corner treatments.
fn spawn_common_shapes(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "Buttons – Shapes", 12.0);
    let row = spawn_row(commands, body);
    for (label, variant, shape) in [
        ("Round", Md3ButtonVariant::Filled, Md3ButtonShape::Round),
        ("Square", Md3ButtonVariant::Filled, Md3ButtonShape::Square),
        (
            "Outlined round",
            Md3ButtonVariant::Outlined,
            Md3ButtonShape::Round,
        ),
        (
            "Outlined square",
            Md3ButtonVariant::Outlined,
            Md3ButtonShape::Square,
        ),
    ] {
        let mut builder = Md3CommonButton::new(label).variant(variant).shape(shape);
        if matches!(shape, Md3ButtonShape::Round) {
            builder = builder.minimum_height_dp(Md3ButtonSize::Baseline.hit_target_dp());
        }
        let _button = builder.spawn(commands, row, theme);
    }
}

/// Spawns every common-button variant with a leading icon.
fn spawn_common_icons(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "Buttons – With icon", 12.0);
    let row = spawn_row(commands, body);
    for (label, variant, icon) in [
        ("Add", Md3ButtonVariant::Filled, Md3IconId::Add),
        ("Edit", Md3ButtonVariant::Tonal, Md3IconId::Edit),
        ("Share", Md3ButtonVariant::Outlined, Md3IconId::Share),
        ("Download", Md3ButtonVariant::Elevated, Md3IconId::Download),
        ("Delete", Md3ButtonVariant::Text, Md3IconId::Delete),
    ] {
        let _button = Md3CommonButton::new(label)
            .variant(variant)
            .icon(icon)
            .minimum_height_dp(Md3ButtonSize::Baseline.hit_target_dp())
            .spawn(commands, row, theme);
    }
}

/// Spawns the same icon button with the leading and trailing icon placement.
fn spawn_common_icon_alignment(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "Buttons – Icon alignment", 12.0);
    let row = spawn_row(commands, body);
    for (label, variant, icon, alignment) in [
        (
            "Start",
            Md3ButtonVariant::Filled,
            Md3IconId::Add,
            Md3IconAlignment::Start,
        ),
        (
            "End",
            Md3ButtonVariant::Filled,
            Md3IconId::Add,
            Md3IconAlignment::End,
        ),
        (
            "Outlined start",
            Md3ButtonVariant::Outlined,
            Md3IconId::Edit,
            Md3IconAlignment::Start,
        ),
        (
            "Outlined end",
            Md3ButtonVariant::Outlined,
            Md3IconId::Edit,
            Md3IconAlignment::End,
        ),
    ] {
        let _button = Md3CommonButton::new(label)
            .variant(variant)
            .icon(icon)
            .icon_alignment(alignment)
            .minimum_height_dp(Md3ButtonSize::Baseline.hit_target_dp())
            .spawn(commands, row, theme);
    }
}

/// Spawns selected and unselected toggle common buttons.
fn spawn_common_toggles(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "Buttons – Toggle", 12.0);
    let row = spawn_row(commands, body);
    for (label, variant, selected, icon) in [
        (
            "Selected",
            Md3ButtonVariant::Outlined,
            true,
            Md3IconId::Check,
        ),
        (
            "Unselected",
            Md3ButtonVariant::Outlined,
            false,
            Md3IconId::Star,
        ),
        (
            "Filled on",
            Md3ButtonVariant::Filled,
            true,
            Md3IconId::Check,
        ),
        ("Tonal off", Md3ButtonVariant::Tonal, false, Md3IconId::Star),
    ] {
        let _button = Md3CommonButton::new(label)
            .variant(variant)
            .toggle(selected)
            .icon(icon)
            .minimum_height_dp(Md3ButtonSize::Baseline.hit_target_dp())
            .spawn(commands, row, theme);
    }
}

/// Spawns disabled common buttons in every variant.
fn spawn_common_disabled(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "Buttons – Disabled", 12.0);
    let row = spawn_row(commands, body);
    for (label, variant) in [
        ("Filled", Md3ButtonVariant::Filled),
        ("Tonal", Md3ButtonVariant::Tonal),
        ("Outlined", Md3ButtonVariant::Outlined),
        ("Elevated", Md3ButtonVariant::Elevated),
        ("Text", Md3ButtonVariant::Text),
    ] {
        let _button = Md3CommonButton::new(label)
            .variant(variant)
            .disabled(true)
            .minimum_height_dp(Md3ButtonSize::Baseline.hit_target_dp())
            .spawn(commands, row, theme);
    }
}

/// Spawns the contained variants that raise their shadow on hover.
///
/// Filled and tonal buttons carry an `Md3HoverElevation` binding (`0 → 1 dp`),
/// elevated buttons rest at `1 dp` and rise to the level-2 token (`3 dp`);
/// hovering the row makes the elevation transition visible
/// (`sync_action_hover_elevations_system`).
fn spawn_common_hover_elevation(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "Buttons – Hover elevation", 12.0);
    let row = spawn_row(commands, body);
    for (label, variant) in [
        ("Filled hover", Md3ButtonVariant::Filled),
        ("Tonal hover", Md3ButtonVariant::Tonal),
        ("Elevated hover", Md3ButtonVariant::Elevated),
    ] {
        let _button = Md3CommonButton::new(label)
            .variant(variant)
            .minimum_height_dp(Md3ButtonSize::Baseline.hit_target_dp())
            .spawn(commands, row, theme);
    }
}

/// Spawns outlined buttons that can be reached with `Tab`.
///
/// `sync_outlined_button_focus_borders_system` swaps the 1 dp `outline` side
/// for `primary` while one of these buttons holds focus and restores the token
/// afterwards, mirroring the Flutter gallery's focus-border demo.
fn spawn_common_outlined_focus(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "Buttons – Outlined focus", 12.0);
    let row = spawn_row(commands, body);
    for label in ["Focus A", "Focus B", "Focus C"] {
        let _button = Md3CommonButton::new(label)
            .variant(Md3ButtonVariant::Outlined)
            .minimum_height_dp(Md3ButtonSize::Baseline.hit_target_dp())
            .spawn(commands, row, theme);
    }
}

/// Spawns every icon-button variant.
fn spawn_icon_variants(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "Icon buttons – Variants", 12.0);
    let row = spawn_row(commands, body);
    for (icon, variant, label) in [
        (
            Md3IconId::Favorite,
            Md3IconButtonVariant::Standard,
            "Favourite",
        ),
        (Md3IconId::Add, Md3IconButtonVariant::Filled, "Add"),
        (Md3IconId::Edit, Md3IconButtonVariant::Tonal, "Edit"),
        (Md3IconId::Delete, Md3IconButtonVariant::Outlined, "Delete"),
    ] {
        // Flutter's `_iconButton` defaults to `_ActionSize.medium`, i.e. the
        // 48x56 dp expressive icon button; the crate's own default is the
        // 48 dp M3 baseline target. The painted overrides mirror the Dart
        // gallery's `_iconButtonStyle` `fixedSize: Size(48, iconHeight)`, so
        // surface variants fill the hit box here instead of painting at the
        // framework `minimumSize` the crate defaults to (the standard
        // variant's box already is the hit box, so it is unaffected).
        let _button = Md3IconButton::new(icon)
            .variant(variant)
            .size(Md3ButtonSize::Medium)
            .painted_height_dp(Md3ButtonSize::Medium.hit_target_dp())
            .painted_width_dp(48.0)
            .label(label)
            .tooltip(label)
            .padding_dp(0.0)
            .spawn(commands, row, theme);
    }
}

/// Spawns toggle and disabled icon-button states.
fn spawn_icon_states(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "Icon buttons – Toggle", 12.0);
    let row = spawn_row(commands, body);
    for (label, variant, selected) in [
        ("Star selected", Md3IconButtonVariant::Standard, true),
        ("Star unselected", Md3IconButtonVariant::Standard, false),
        ("Filled selected", Md3IconButtonVariant::Filled, true),
        ("Outlined unselected", Md3IconButtonVariant::Outlined, false),
    ] {
        let _button = Md3IconButton::new(Md3IconId::Star)
            .variant(variant)
            .size(Md3ButtonSize::Medium)
            .painted_height_dp(Md3ButtonSize::Medium.hit_target_dp())
            .painted_width_dp(48.0)
            .label(label)
            .tooltip(label)
            .padding_dp(0.0)
            .toggle(selected)
            .spawn(commands, row, theme);
    }
    let _disabled = Md3IconButton::new(Md3IconId::Favorite)
        .size(Md3ButtonSize::Medium)
        .painted_height_dp(Md3ButtonSize::Medium.hit_target_dp())
        .painted_width_dp(48.0)
        .label("Favourite disabled")
        .disabled(true)
        .spawn(commands, row, theme);
}

/// Spawns the XS–XL icon-button size tiers.
fn spawn_icon_sizes(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "Icon buttons – Sizes", 12.0);
    let row = spawn_row(commands, body);
    for (label, size) in [
        ("XS", Md3ButtonSize::Xs),
        ("S", Md3ButtonSize::Small),
        ("M", Md3ButtonSize::Medium),
        ("L", Md3ButtonSize::Large),
        ("XL", Md3ButtonSize::Xl),
    ] {
        let _button = Md3IconButton::new(Md3IconId::Star)
            .size(size)
            .painted_height_dp(size.hit_target_dp())
            .painted_width_dp(48.0)
            .label(label)
            .tooltip(label)
            .padding_dp(0.0)
            .spawn(commands, row, theme);
    }
}

/// Spawns the XS–XL icon-button size tiers with square corners.
fn spawn_icon_sizes_square(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "Icon buttons – Sizes (square)", 12.0);
    let row = spawn_row(commands, body);
    for (label, size) in [
        ("XS", Md3ButtonSize::Xs),
        ("S", Md3ButtonSize::Small),
        ("M", Md3ButtonSize::Medium),
        ("L", Md3ButtonSize::Large),
        ("XL", Md3ButtonSize::Xl),
    ] {
        let _button = Md3IconButton::new(Md3IconId::Star)
            .size(size)
            .shape(Md3ButtonShape::Square)
            .painted_height_dp(size.hit_target_dp())
            .painted_width_dp(48.0)
            .label(label)
            .tooltip(label)
            .padding_dp(0.0)
            .spawn(commands, row, theme);
    }
}

/// Spawns the round and square icon-button corner treatments.
fn spawn_icon_shapes(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "Icon buttons – Shapes", 12.0);
    let row = spawn_row(commands, body);
    for (label, shape) in [
        ("Round", Md3ButtonShape::Round),
        ("Square", Md3ButtonShape::Square),
    ] {
        let _button = Md3IconButton::new(Md3IconId::Star)
            .shape(shape)
            .size(Md3ButtonSize::Medium)
            .painted_height_dp(Md3ButtonSize::Medium.hit_target_dp())
            .painted_width_dp(48.0)
            .label(label)
            .tooltip(label)
            .padding_dp(0.0)
            .spawn(commands, row, theme);
    }
}

/// Spawns toggle icon buttons that swap an explicit `selected_icon`.
///
/// Every emphasis (standard, filled, tonal, outlined) is shown unselected,
/// selected, disabled, and disabled-selected. The crate has no outline glyph
/// variants, so the gallery uses the semantically equivalent box pair
/// (`CheckBoxOutlineBlank` → `CheckBox`), which Flutter renders with the same
/// Material Icons codepoints.
fn spawn_icon_selected_icons(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "Icon buttons – Selected icon", 12.0);
    let row = spawn_row(commands, body);
    for (variant_label, variant) in [
        ("Std", Md3IconButtonVariant::Standard),
        ("Filled", Md3IconButtonVariant::Filled),
        ("Tonal", Md3IconButtonVariant::Tonal),
        ("Outlined", Md3IconButtonVariant::Outlined),
    ] {
        for (state_label, selected, disabled) in [
            ("off", false, false),
            ("sel", true, false),
            ("disabled", false, true),
            ("disabled sel", true, true),
        ] {
            let label = format!("{variant_label} {state_label}");
            let _button = Md3IconButton::new(Md3IconId::CheckBoxOutlineBlank)
                .selected_icon(Md3IconId::CheckBox)
                .variant(variant)
                .size(Md3ButtonSize::Medium)
                .painted_height_dp(Md3ButtonSize::Medium.hit_target_dp())
                .painted_width_dp(48.0)
                .toggle(selected)
                .disabled(disabled)
                .label(label.clone())
                .tooltip(label)
                .padding_dp(0.0)
                .spawn(commands, row, theme);
        }
    }
}

/// Spawns the small, regular, and large FAB tiers.
fn spawn_fab_sizes(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "FAB – Sizes", 12.0);
    let row = spawn_row(commands, body);
    for (label, size) in [
        ("Small", Md3FabSize::Small),
        ("Regular", Md3FabSize::Standard),
        ("Medium", Md3FabSize::Medium),
        ("Large", Md3FabSize::Large),
    ] {
        let mut builder = Md3Fab::new(Md3IconId::Add)
            .size(size)
            .label(label)
            .tooltip(label);
        if matches!(size, Md3FabSize::Small) {
            builder = builder.diameter_dp(48.0);
        }
        let _fab = builder.spawn(commands, row, theme);
    }
}

/// Spawns the primary, secondary, tertiary, and surface FAB colour roles.
fn spawn_fab_colors(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "FAB – Colors", 12.0);
    let row = spawn_row(commands, body);
    for (label, color) in [
        ("Primary", Md3FabColor::Primary),
        ("Secondary", Md3FabColor::Secondary),
        ("Tertiary", Md3FabColor::Tertiary),
        ("Surface", Md3FabColor::Surface),
    ] {
        let _fab = Md3Fab::new(Md3IconId::Add)
            .color(color)
            .label(label)
            .tooltip(label)
            .spawn(commands, row, theme);
    }
}

/// Spawns the lowered and disabled FAB states.
fn spawn_fab_states(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "FAB – States", 12.0);
    let row = spawn_row(commands, body);
    let _lowered = Md3Fab::new(Md3IconId::Add)
        .lowered(true)
        .label("Lowered")
        .spawn(commands, row, theme);
    let _disabled = Md3Fab::new(Md3IconId::Add)
        .disabled(true)
        .label("Disabled")
        .spawn(commands, row, theme);
}

/// Spawns the small, medium, and large extended FAB tiers plus a disabled one.
fn spawn_extended_fab_sizes(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "Extended FAB – Sizes", 12.0);
    let row = spawn_row(commands, body);
    for (label, size) in [
        ("Small", Md3ExtendedFabSize::Small),
        ("Medium", Md3ExtendedFabSize::Medium),
        ("Large", Md3ExtendedFabSize::Large),
    ] {
        let _fab = Md3ExtendedFab::new(Md3IconId::Edit, label)
            .size(size)
            .spawn(commands, row, theme);
    }
    let _disabled = Md3ExtendedFab::new(Md3IconId::Edit, "Disabled")
        .size(Md3ExtendedFabSize::Medium)
        .disabled(true)
        .spawn(commands, row, theme);
}

/// Spawns the extended FAB colour roles.
fn spawn_extended_fab_colors(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "Extended FAB – Colors", 12.0);
    let row = spawn_row(commands, body);
    for (label, color) in [
        ("Primary", Md3FabColor::Primary),
        ("Secondary", Md3FabColor::Secondary),
        ("Tertiary", Md3FabColor::Tertiary),
        ("Surface", Md3FabColor::Surface),
    ] {
        let _fab = Md3ExtendedFab::new(Md3IconId::Edit, label)
            .color(color)
            .spawn(commands, row, theme);
    }
}

/// Spawns the closed, open, and disabled FAB menu states.
fn spawn_fab_menu(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "FAB menu", 12.0);
    let row = spawn_row(commands, body);
    for (open, disabled) in [(false, false), (true, false), (false, true)] {
        let menu = Md3FabMenu::new()
            .trigger_icon(Md3IconId::Add)
            .action(Md3IconId::Edit, "Edit")
            .action(Md3IconId::Share, "Share")
            .open(open)
            .disabled(disabled);
        let _menu = menu.spawn(commands, row, theme);
    }
}

/// Spawns split buttons in every emphasis and a disabled state.
fn spawn_split_buttons(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "Split button – Variants", 12.0);
    let row = spawn_row(commands, body);
    for (label, variant) in [
        ("Split", Md3ButtonVariant::Filled),
        ("Split", Md3ButtonVariant::Tonal),
        ("Split", Md3ButtonVariant::Outlined),
        ("Split", Md3ButtonVariant::Elevated),
        ("Split", Md3ButtonVariant::Text),
    ] {
        let _split = Md3SplitButton::new(label)
            .variant(variant)
            .spawn(commands, row, theme);
    }
    let _disabled = Md3SplitButton::new("Disabled")
        .variant(Md3ButtonVariant::Outlined)
        .disabled(true)
        .spawn(commands, row, theme);
}

/// Spawns the small, medium, and large split-button size tiers.
fn spawn_split_sizes(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "Split button – Sizes", 12.0);
    let row = spawn_row(commands, body);
    for (label, size) in [
        ("Small", Md3ButtonSize::Small),
        ("Medium", Md3ButtonSize::Medium),
        ("Large", Md3ButtonSize::Large),
    ] {
        let _split = Md3SplitButton::new(label)
            .size(size)
            .minimum_height_dp(size.hit_target_dp())
            .spawn(commands, row, theme);
    }
}

/// Spawns the standard and connected button-group layouts.
fn spawn_button_groups(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "Button groups – Standard", 12.0);
    let standard = spawn_row(commands, body);
    let mut group = Md3ButtonGroup::new(Md3ButtonGroupState::Standard).size(Md3ButtonSize::Small);
    group = group.button(
        Md3CommonButton::new("Cut")
            .variant(Md3ButtonVariant::Outlined)
            .minimum_height_dp(Md3ButtonSize::Small.hit_target_dp()),
    );
    group = group.button(
        Md3CommonButton::new("Copy")
            .variant(Md3ButtonVariant::Tonal)
            .minimum_height_dp(Md3ButtonSize::Small.hit_target_dp())
            .icon(Md3IconId::Check),
    );
    group = group.button(
        Md3CommonButton::new("Paste")
            .variant(Md3ButtonVariant::Outlined)
            .minimum_height_dp(Md3ButtonSize::Small.hit_target_dp()),
    );
    let _group = group.spawn(commands, standard, theme);

    spawn_action_caption(commands, body, theme, "Button groups – Connected", 12.0);
    let connected = spawn_row(commands, body);
    let mut group = Md3ButtonGroup::new(Md3ButtonGroupState::Connected).size(Md3ButtonSize::Small);
    group = group.button(
        Md3CommonButton::new("Cut")
            .variant(Md3ButtonVariant::Outlined)
            .minimum_height_dp(Md3ButtonSize::Small.hit_target_dp()),
    );
    group = group.button(
        Md3CommonButton::new("Copy")
            .variant(Md3ButtonVariant::Tonal)
            .minimum_height_dp(Md3ButtonSize::Small.hit_target_dp()),
    );
    group = group.button(
        Md3CommonButton::new("Paste")
            .variant(Md3ButtonVariant::Outlined)
            .minimum_height_dp(Md3ButtonSize::Small.hit_target_dp()),
    );
    let _group = group.spawn(commands, connected, theme);
}

/// Spawns single-select and multi-select segmented buttons.
fn spawn_segmented_buttons(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "Segmented buttons – Single", 12.0);
    let single = spawn_row(commands, body);
    let _single = Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
        .segment("Day")
        .segment("Week")
        .segment_selected(true)
        .segment("Month")
        .spawn(commands, single, theme);

    spawn_action_caption(commands, body, theme, "Segmented buttons – Multiple", 12.0);
    let multiple = spawn_row(commands, body);
    let _multiple = Md3SegmentedButton::new(Md3SegmentedButtonState::Multi)
        .segment("Bold")
        .segment_selected(true)
        .segment("Italic")
        .segment("Underline")
        .segment_selected(true)
        .spawn(commands, multiple, theme);
}

/// Spawns a single-select segmented button with a custom selected glyph.
///
/// `Md3SegmentedButton::selected_icon` mirrors Flutter's
/// `SegmentedButton.selectedIcon`; the crate paints it in the reserved trailing
/// checkmark slot, and the Flutter gallery does the same so both engines show
/// the star in the same position.
fn spawn_segmented_selected_icon(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(
        commands,
        body,
        theme,
        "Segmented buttons – Selected icon",
        12.0,
    );
    let row = spawn_row(commands, body);
    let _custom = Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
        .segment("Bold")
        .segment_selected(true)
        .segment("Italic")
        .segment("Underline")
        .selected_icon(Md3IconId::Star)
        .spawn(commands, row, theme);
}

/// Spawns the disabled segmented button.
fn spawn_segmented_disabled(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_action_caption(commands, body, theme, "Segmented buttons – Disabled", 12.0);
    let disabled = spawn_row(commands, body);
    let _disabled = Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
        .segment("Day")
        .segment_selected(true)
        .segment("Week")
        .segment("Month")
        .disabled(true)
        .spawn(commands, disabled, theme);
}

/// Spawns the Actions section with every button, icon-button, FAB,
/// split-button, button-group and segmented-button demo.
pub(super) fn spawn_actions_section(commands: &mut Commands, grid: Entity, theme: &Md3Theme) {
    let section = spawn_section(commands, grid, "Actions", theme);
    let body = spawn_column(commands, section);

    spawn_common_variants(commands, body, theme);
    spawn_common_sizes(commands, body, theme);
    spawn_common_sizes_square(commands, body, theme);
    spawn_common_shapes(commands, body, theme);
    spawn_common_icons(commands, body, theme);
    spawn_common_icon_alignment(commands, body, theme);
    spawn_common_toggles(commands, body, theme);
    spawn_common_disabled(commands, body, theme);
    spawn_common_hover_elevation(commands, body, theme);
    spawn_common_outlined_focus(commands, body, theme);

    spawn_icon_variants(commands, body, theme);
    spawn_icon_states(commands, body, theme);
    spawn_icon_sizes(commands, body, theme);
    spawn_icon_sizes_square(commands, body, theme);
    spawn_icon_shapes(commands, body, theme);
    spawn_icon_selected_icons(commands, body, theme);

    spawn_fab_sizes(commands, body, theme);
    spawn_fab_colors(commands, body, theme);
    spawn_fab_states(commands, body, theme);
    spawn_extended_fab_sizes(commands, body, theme);
    spawn_extended_fab_colors(commands, body, theme);
    spawn_fab_menu(commands, body, theme);

    spawn_split_buttons(commands, body, theme);
    spawn_split_sizes(commands, body, theme);
    spawn_button_groups(commands, body, theme);
    spawn_segmented_buttons(commands, body, theme);
    spawn_segmented_selected_icon(commands, body, theme);
    spawn_segmented_disabled(commands, body, theme);
}
