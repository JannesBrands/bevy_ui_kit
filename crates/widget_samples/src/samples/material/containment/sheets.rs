//! Bottom sheet, side sheet, and carousel samples.

use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query};
use bevy::prelude::*;
use bevy::text::FontSize;
use bevy_ui_material::components::containment::sheets_carousel::{
    Md3SheetDragEnded, Md3SheetOpened, dismiss_sheet, open_sheet,
};
use bevy_ui_material::components::containment::{
    Md3BottomSheet, Md3Carousel, Md3CarouselIndexChanged, Md3CarouselItemTapped, Md3CarouselLayout,
    Md3CarouselState, Md3SideSheet, animate_carousel_to_item, jump_carousel_to_item,
};
use bevy_ui_material::core::events::{Activate, DismissReason, Md3Dismissed};

use super::helpers;
use crate::runtime::SampleContext;

/// Observes a `sheet` to report open, dismiss, and drag-end events in `status` under `label`.
fn observe_sheet_events(
    cx: &mut SampleContext<'_, '_, '_>,
    sheet: Entity,
    status: Entity,
    label: &'static str,
) {
    cx.commands
        .entity(sheet)
        .observe(move |_: On<Md3SheetOpened>, mut texts: Query<&mut Text>| {
            helpers::update_status(&mut texts, status, format!("{label} opened"));
        });
    cx.commands.entity(sheet).observe(
        move |event: On<Md3Dismissed>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "{label} dismissed via {}",
                    helpers::reason_label(event.reason)
                ),
            );
        },
    );
    cx.commands.entity(sheet).observe(
        move |event: On<Md3SheetDragEnded>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "{label}: drag ended ({})",
                    if event.is_closing {
                        "closing"
                    } else {
                        "settled"
                    }
                ),
            );
        },
    );
}

/// Adds Dismiss and Reopen buttons that drive `sheet` and report into `status`.
fn bind_sheet_controls(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    status: Entity,
    sheet: Entity,
    label: &'static str,
) {
    let row = helpers::row(cx, parent);
    let dismiss = helpers::action_button(cx, row, "Dismiss");
    cx.commands.entity(dismiss).observe(
        move |_: On<Activate>, mut commands: Commands, mut texts: Query<&mut Text>| {
            dismiss_sheet(&mut commands, sheet, DismissReason::Programmatic);
            helpers::update_status(&mut texts, status, format!("{label} dismiss requested"));
        },
    );
    let reopen = helpers::action_button(cx, row, "Reopen");
    cx.commands.entity(reopen).observe(
        move |_: On<Activate>, mut commands: Commands, mut texts: Query<&mut Text>| {
            open_sheet(&mut commands, sheet);
            helpers::update_status(&mut texts, status, format!("{label} reopening"));
        },
    );
}

/// Spawns a themed body text entity showing `text` and returns it.
fn sheet_content(cx: &mut SampleContext<'_, '_, '_>, text: &str) -> Entity {
    let theme = cx.md3_theme;
    let scheme = theme.color_scheme();
    cx.commands
        .spawn((
            Text::new(text),
            TextFont {
                font_size: FontSize::Px(theme.scaled_sp(14.0)),
                ..default()
            },
            TextColor(scheme.on_surface_variant),
        ))
        .id()
}

/// MD3-X05: standard and modal bottom sheets with drag handles, swipe
/// dismissal, and dismiss/reopen controls.
pub(super) fn spawn_bottom_sheet(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3BottomSheet",
        "Standard and modal content-sized bottom sheets with drag handles, swipe-to-dismiss, and dismiss/reopen controls.",
    );
    let status = helpers::status(
        cx,
        page,
        "Drag down or activate a sheet handle to dismiss it, then reopen it.",
    );

    let section = helpers::section(cx, page, "Bottom sheets");
    let row = helpers::row(cx, section);
    let theme = cx.md3_theme;
    for (label, modal) in [("Standard sheet", false), ("Modal sheet", true)] {
        let cell = helpers::cell(cx, row, 47.0);
        helpers::caption(cx, cell, label);
        let stage = helpers::stage(cx, cell, 240.0);
        let content = sheet_content(cx, "Swipe down or use the handle to dismiss.");
        let mut sheet = Entity::PLACEHOLDER;
        cx.commands.entity(stage).with_children(|spawner| {
            let builder = Md3BottomSheet::new()
                .title(label)
                .drag_handle(true)
                .content(content);
            sheet = if modal {
                builder.modal().spawn(spawner, theme)
            } else {
                builder.standard().spawn(spawner, theme)
            };
        });
        observe_sheet_events(cx, sheet, status, label);
        bind_sheet_controls(cx, cell, status, sheet, label);
    }
}

/// MD3-X06: leading standard and trailing modal side sheets with drag
/// handles, swipe dismissal, and dismiss/reopen controls.
pub(super) fn spawn_side_sheet(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3SideSheet",
        "Leading standard and trailing modal side sheets with drag handles, swipe dismissal, and dismiss/reopen controls.",
    );
    let status = helpers::status(
        cx,
        page,
        "Drag or activate a side-sheet handle to dismiss it, then reopen it.",
    );

    let section = helpers::section(cx, page, "Side sheets");
    let row = helpers::row(cx, section);
    let theme = cx.md3_theme;
    for (label, trailing, modal) in [
        ("Leading sheet", false, false),
        ("Trailing sheet", true, true),
    ] {
        let cell = helpers::cell(cx, row, 47.0);
        helpers::caption(cx, cell, label);
        let stage = helpers::stage(cx, cell, 240.0);
        let content = sheet_content(cx, "Swipe sideways or use the handle to dismiss.");
        let mut sheet = Entity::PLACEHOLDER;
        cx.commands.entity(stage).with_children(|spawner| {
            let mut builder = Md3SideSheet::new()
                .title(label)
                .width(180.0)
                .drag_handle(true)
                .content(content);
            if trailing {
                builder = builder.trailing();
            }
            sheet = if modal {
                builder.modal().spawn(spawner, theme)
            } else {
                builder.standard().spawn(spawner, theme)
            };
        });
        observe_sheet_events(cx, sheet, status, label);
        bind_sheet_controls(cx, cell, status, sheet, label);
    }
}

/// MD3-X07: all four carousel layouts, tap/index events, and programmatic
/// animate/jump controls for the first carousel.
pub(super) fn spawn_carousel(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3Carousel",
        "Multi-browse, uncontained, hero, and full-screen carousel layouts with tap/index events and programmatic navigation controls.",
    );
    let status = helpers::status(
        cx,
        page,
        "Drag or tap a carousel item, or use the controls to move the multi-browse carousel.",
    );

    let section = helpers::section(cx, page, "Carousel layouts");
    let row = helpers::row(cx, section);
    let theme = cx.md3_theme;
    let tile_scheme = theme.color_scheme();
    let tile_colors = [
        (
            tile_scheme.primary_container,
            tile_scheme.on_primary_container,
        ),
        (
            tile_scheme.secondary_container,
            tile_scheme.on_secondary_container,
        ),
        (
            tile_scheme.tertiary_container,
            tile_scheme.on_tertiary_container,
        ),
        (
            tile_scheme.surface_container_high,
            tile_scheme.on_surface_variant,
        ),
    ];
    let mut primary = Entity::PLACEHOLDER;
    for (index, (label, layout)) in [
        ("Multi-browse", Md3CarouselLayout::MultiBrowse),
        ("Uncontained", Md3CarouselLayout::Uncontained),
        ("Hero", Md3CarouselLayout::Hero),
        ("Full-screen", Md3CarouselLayout::FullScreen),
    ]
    .into_iter()
    .enumerate()
    {
        let cell = helpers::cell(cx, row, 47.0);
        helpers::caption(cx, cell, label);
        let stage = helpers::stage(cx, cell, 160.0);
        cx.commands.entity(stage).with_children(|spawner| {
            let builder_theme = theme.clone();
            let carousel = Md3Carousel::new(layout)
                .items(5)
                .height(150.0)
                .snap(true)
                .spawn_with_item_builder(spawner, theme, move |child, index| {
                    // A full-size centered tile (the Flutter gallery's
                    // `Center` + label pattern): bare text would land in
                    // the surface's top-left corner, where the 28 dp item
                    // radius clips its first glyphs. The per-index fills
                    // keep neighbouring items distinguishable at a glance.
                    let (fill, foreground) = tile_colors[index % tile_colors.len()];
                    child
                        .spawn((
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Percent(100.0),
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                padding: UiRect::all(Val::Px(16.0)),
                                ..default()
                            },
                            BackgroundColor(fill),
                        ))
                        .with_children(|tile| {
                            tile.spawn((
                                Text::new(format!("Item {index}")),
                                TextFont {
                                    font_size: FontSize::Px(builder_theme.scaled_sp(16.0)),
                                    ..default()
                                },
                                TextColor(foreground),
                            ));
                        });
                });
            if index == 0 {
                primary = carousel;
            }
            spawner.commands().entity(carousel).observe(
                move |event: On<Md3CarouselIndexChanged>, mut texts: Query<&mut Text>| {
                    helpers::update_status(
                        &mut texts,
                        status,
                        format!("{label}: active item {}", event.index),
                    );
                },
            );
            spawner.commands().entity(carousel).observe(
                move |event: On<Md3CarouselItemTapped>, mut texts: Query<&mut Text>| {
                    helpers::update_status(
                        &mut texts,
                        status,
                        format!("{label}: tapped item {}", event.index),
                    );
                },
            );
        });
    }

    let controls = helpers::section(cx, page, "Controls");
    let row = helpers::row(cx, controls);
    let previous = helpers::action_button(cx, row, "Previous");
    cx.commands.entity(previous).observe(
        move |_: On<Activate>,
              mut commands: Commands,
              states: Query<&Md3CarouselState>,
              mut texts: Query<&mut Text>| {
            let current = states.get(primary).map_or(0, |state| state.active_index);
            let target = (current + 4) % 5;
            animate_carousel_to_item(&mut commands, primary, target);
            helpers::update_status(
                &mut texts,
                status,
                format!("Animating multi-browse carousel to item {target}"),
            );
        },
    );
    let next = helpers::action_button(cx, row, "Next");
    cx.commands.entity(next).observe(
        move |_: On<Activate>,
              mut commands: Commands,
              states: Query<&Md3CarouselState>,
              mut texts: Query<&mut Text>| {
            let current = states.get(primary).map_or(0, |state| state.active_index);
            let target = (current + 1) % 5;
            animate_carousel_to_item(&mut commands, primary, target);
            helpers::update_status(
                &mut texts,
                status,
                format!("Animating multi-browse carousel to item {target}"),
            );
        },
    );
    let jump = helpers::action_button(cx, row, "Jump to last");
    cx.commands.entity(jump).observe(
        move |_: On<Activate>, mut commands: Commands, mut texts: Query<&mut Text>| {
            jump_carousel_to_item(&mut commands, primary, 4);
            helpers::update_status(&mut texts, status, "Jumped to item 4");
        },
    );
}
