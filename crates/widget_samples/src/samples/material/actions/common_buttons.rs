//! Common button and icon button samples (MD3-A01, MD3-A02).

use bevy::prelude::{
    AlignItems, BackgroundColor, BorderColor, ChildOf, FlexDirection, Node, UiRect, Val,
};
use bevy_ui_material::Md3IconId;
use bevy_ui_material::components::actions::{
    Md3ButtonShape, Md3ButtonSize, Md3ButtonVariant, Md3CommonButton, Md3IconAlignment,
    Md3IconButton, Md3IconButtonVariant,
};

use super::helpers;
use crate::runtime::SampleContext;

/// MD3-A01: Material 3 common buttons across variants, sizes, shapes, icons,
/// toggle states, and disabled states.
pub(super) fn spawn_common_button(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3CommonButton",
        "Filled, tonal, outlined, elevated, and text buttons with expressive sizes, shapes, icons, and toggle states.",
    );
    let status = helpers::status(cx, page, "Click a button to see its activation event here.");

    let variants = helpers::section(cx, page, "Variants");
    let row = helpers::row(cx, variants);
    for (label, variant) in [
        ("Filled", Md3ButtonVariant::Filled),
        ("Tonal", Md3ButtonVariant::Tonal),
        ("Outlined", Md3ButtonVariant::Outlined),
        ("Elevated", Md3ButtonVariant::Elevated),
        ("Text", Md3ButtonVariant::Text),
    ] {
        let button = Md3CommonButton::new(label)
            .variant(variant)
            .minimum_height_dp(Md3ButtonSize::Baseline.hit_target_dp())
            .spawn(cx.commands, row, cx.md3_theme);
        helpers::observe_activate(cx, button, status, label);
    }

    let sizes = helpers::section(cx, page, "Sizes");
    let row = helpers::row(cx, sizes);
    for (label, size) in [
        ("XS", Md3ButtonSize::Xs),
        ("S", Md3ButtonSize::Small),
        ("M", Md3ButtonSize::Medium),
        ("L", Md3ButtonSize::Large),
        ("XL", Md3ButtonSize::Xl),
    ] {
        let button = Md3CommonButton::new(label)
            .variant(Md3ButtonVariant::Filled)
            .size(size)
            .minimum_height_dp(size.hit_target_dp())
            .spawn(cx.commands, row, cx.md3_theme);
        helpers::observe_activate(cx, button, status, label);
    }

    let shapes = helpers::section(cx, page, "Shapes and icons");
    let row = helpers::row(cx, shapes);
    for (label, variant, shape, icon, alignment) in [
        (
            "Round",
            Md3ButtonVariant::Filled,
            Md3ButtonShape::Round,
            Md3IconId::Add,
            Md3IconAlignment::Start,
        ),
        (
            "Square",
            Md3ButtonVariant::Filled,
            Md3ButtonShape::Square,
            Md3IconId::Star,
            Md3IconAlignment::Start,
        ),
        (
            "Outlined",
            Md3ButtonVariant::Outlined,
            Md3ButtonShape::Round,
            Md3IconId::Edit,
            Md3IconAlignment::End,
        ),
        (
            "Tonal",
            Md3ButtonVariant::Tonal,
            Md3ButtonShape::Square,
            Md3IconId::Share,
            Md3IconAlignment::Start,
        ),
        (
            "Elevated",
            Md3ButtonVariant::Elevated,
            Md3ButtonShape::Round,
            Md3IconId::Download,
            Md3IconAlignment::End,
        ),
    ] {
        let button = Md3CommonButton::new(label)
            .variant(variant)
            .shape(shape)
            .icon(icon)
            .icon_alignment(alignment)
            .minimum_height_dp(Md3ButtonSize::Baseline.hit_target_dp())
            .spawn(cx.commands, row, cx.md3_theme);
        helpers::observe_activate(cx, button, status, label);
    }

    let toggles = helpers::section(cx, page, "Toggle and disabled states");
    let row = helpers::row(cx, toggles);
    for (label, selected, width) in [("Star on", true, 140.0), ("Star off", false, 148.0)] {
        let button = Md3CommonButton::new(label)
            .variant(Md3ButtonVariant::Outlined)
            .icon(Md3IconId::Star)
            .toggle(selected)
            .minimum_width_dp(width)
            .minimum_height_dp(Md3ButtonSize::Baseline.hit_target_dp())
            .spawn(cx.commands, row, cx.md3_theme);
        helpers::observe_toggled(cx, button, status, label);
    }
    for (label, variant, width) in [
        ("Disabled filled", Md3ButtonVariant::Filled, 164.0),
        ("Disabled outlined", Md3ButtonVariant::Outlined, 172.0),
    ] {
        let _button = Md3CommonButton::new(label)
            .variant(variant)
            .disabled(true)
            .minimum_width_dp(width)
            .minimum_height_dp(Md3ButtonSize::Baseline.hit_target_dp())
            .spawn(cx.commands, row, cx.md3_theme);
    }

    // Full width (issue #240): in a stretched panel column the painted
    // surface fills the root width, like Flutter's `FilledButton` in a
    // `Column(crossAxisAlignment: stretch)` or a
    // `SizedBox(width: double.infinity)` — no button-side flag needed.
    // The icon+label group stays centred in the widened surface.
    let full_width = helpers::section(cx, page, "Full width");
    let _caption = helpers::caption(
        cx,
        full_width,
        "The painted surface follows the stretched panel width.",
    );
    let scheme = cx.md3_theme.color_scheme();
    let panel = cx
        .commands
        .spawn((
            Node {
                width: Val::Px(280.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                row_gap: Val::Px(8.0),
                padding: UiRect::all(Val::Px(12.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..Node::default()
            },
            BackgroundColor(scheme.surface_container_low),
            BorderColor::all(scheme.outline_variant),
            ChildOf(full_width),
        ))
        .id();
    let save = Md3CommonButton::new("Save changes")
        .variant(Md3ButtonVariant::Filled)
        .icon(Md3IconId::Add)
        .minimum_height_dp(Md3ButtonSize::Baseline.hit_target_dp())
        .spawn(cx.commands, panel, cx.md3_theme);
    helpers::observe_activate(cx, save, status, "Save changes");
    let cancel = Md3CommonButton::new("Cancel")
        .variant(Md3ButtonVariant::Outlined)
        .minimum_height_dp(Md3ButtonSize::Baseline.hit_target_dp())
        .spawn(cx.commands, panel, cx.md3_theme);
    helpers::observe_activate(cx, cancel, status, "Cancel");
}

/// MD3-A02: Material 3 icon buttons across variants, toggle states, sizes,
/// shapes, and disabled states.
pub(super) fn spawn_icon_button(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3IconButton",
        "Standard, filled, tonal, and outlined icon buttons with toggle selection, expressive sizes, and round or square shapes.",
    );
    let status = helpers::status(cx, page, "Click an icon button to see its event here.");

    let variants = helpers::section(cx, page, "Variants");
    let row = helpers::row(cx, variants);
    for (label, icon, variant) in [
        (
            "Favourite",
            Md3IconId::Favorite,
            Md3IconButtonVariant::Standard,
        ),
        ("Add", Md3IconId::Add, Md3IconButtonVariant::Filled),
        ("Edit", Md3IconId::Edit, Md3IconButtonVariant::Tonal),
        ("Delete", Md3IconId::Delete, Md3IconButtonVariant::Outlined),
    ] {
        let button = Md3IconButton::new(icon)
            .variant(variant)
            .label(label)
            .tooltip(label)
            .spawn(cx.commands, row, cx.md3_theme);
        helpers::observe_activate(cx, button, status, label);
    }
    let _disabled = Md3IconButton::new(Md3IconId::Favorite)
        .variant(Md3IconButtonVariant::Outlined)
        .label("Favourite disabled")
        .disabled(true)
        .spawn(cx.commands, row, cx.md3_theme);

    let toggles = helpers::section(cx, page, "Toggle selection");
    let row = helpers::row(cx, toggles);
    for (label, variant, selected) in [
        ("Standard on", Md3IconButtonVariant::Standard, true),
        ("Standard off", Md3IconButtonVariant::Standard, false),
        ("Filled on", Md3IconButtonVariant::Filled, true),
        ("Tonal off", Md3IconButtonVariant::Tonal, false),
        ("Outlined off", Md3IconButtonVariant::Outlined, false),
    ] {
        let button = Md3IconButton::new(Md3IconId::CheckBoxOutlineBlank)
            .selected_icon(Md3IconId::CheckBox)
            .variant(variant)
            .toggle(selected)
            .label(label)
            .tooltip(label)
            .spawn(cx.commands, row, cx.md3_theme);
        helpers::observe_toggled(cx, button, status, label);
    }

    let sizes = helpers::section(cx, page, "Sizes and shapes");
    let row = helpers::row(cx, sizes);
    for (label, size) in [
        ("XS", Md3ButtonSize::Xs),
        ("S", Md3ButtonSize::Small),
        ("M", Md3ButtonSize::Medium),
        ("L", Md3ButtonSize::Large),
        ("XL", Md3ButtonSize::Xl),
    ] {
        let button = Md3IconButton::new(Md3IconId::Star)
            .variant(Md3IconButtonVariant::Tonal)
            .size(size)
            .label(label)
            .tooltip(label)
            .spawn(cx.commands, row, cx.md3_theme);
        helpers::observe_activate(cx, button, status, label);
    }
    for (label, shape) in [
        ("Round", Md3ButtonShape::Round),
        ("Square", Md3ButtonShape::Square),
    ] {
        let button = Md3IconButton::new(Md3IconId::Share)
            .variant(Md3IconButtonVariant::Filled)
            .shape(shape)
            .label(label)
            .tooltip(label)
            .spawn(cx.commands, row, cx.md3_theme);
        helpers::observe_activate(cx, button, status, label);
    }
}
