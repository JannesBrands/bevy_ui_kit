//! The drag cases with hand-built rows: `dismissible_drag` and
//! `carousel_drag` (custom-builder tiles under a touch drag).

use bevy::asset::Handle;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::prelude::*;
use bevy::text::{Font, FontSize, FontSource, LetterSpacing, LineHeight, TextFont};
use bevy::ui::{AlignItems, FlexDirection, JustifyContent, UiRect, Val};
use bevy_ui_material::{Md3Theme, TypeScaleToken};

/// Spawns the `carousel_drag` case under `root`.
pub(crate) fn spawn_carousel_drag(
    commands: &mut Commands<'_, '_>,
    root: Entity,
    theme: &Md3Theme,
    font: &Handle<Font>,
) {
    // Flutter: SizedBox(312x160, child: CarouselView(
    // itemExtent: 200, children: [GestureDetector(onTap,
    // Container(color, Center(Text('Item i')))) x5])).
    // The kit spelling is an Md3Carousel with the same fixed
    // item extent and coloured custom-builder tiles; the touch
    // steps drag the first item (contested by the item tap
    // observers, #390) and mid_drag catches the travel.
    use bevy_ui_material::components::containment::Md3CarouselSizing;
    // The item builder is stored as a `'static` callback, so
    // it captures owned copies of the text parameters.
    let scheme = theme.color_scheme();
    let style = theme.resolved_text_style(TypeScaleToken::BodyLarge);
    let tile_font = font.clone();
    let foreground = scheme.on_surface;
    let font_size = style.size_sp;
    let font_weight = style.font_weight();
    let line_height = style.line_height_sp;
    let tracking = style.tracking_sp;
    commands.entity(root).with_children(|parent| {
        parent
            .spawn(Node {
                width: Val::Px(312.0),
                height: Val::Px(160.0),
                ..default()
            })
            .with_children(|host| {
                let _ = bevy_ui_material::components::containment::Md3Carousel::new(
                    bevy_ui_material::components::containment::Md3CarouselLayout::MultiBrowse,
                )
                .items(5)
                .height(160.0)
                .gap(0.0)
                .snap(false)
                .sizing(Md3CarouselSizing::ItemExtent(200.0))
                .spawn_with_item_builder(host, theme, move |child, index| {
                    let (r, g, b) = [
                        (0xD0_u8, 0xBC_u8, 0xFF_u8),
                        (0xFF, 0xD8, 0xE4),
                        (0xB9, 0xF6, 0xCA),
                        (0xFF, 0xE8, 0xA3),
                        (0xA3, 0xD8, 0xFF),
                    ][index % 5];
                    child
                        .spawn((
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Percent(100.0),
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                ..default()
                            },
                            BackgroundColor(Color::srgba_u8(r, g, b, 0xFF)),
                        ))
                        .with_children(|tile| {
                            tile.spawn((
                                Text::new(format!("Item {index}")),
                                TextFont {
                                    font: FontSource::Handle(tile_font.clone()),
                                    font_size: FontSize::Px(font_size),
                                    weight: font_weight,
                                    ..default()
                                },
                                LineHeight::Px(line_height),
                                LetterSpacing::Px(tracking),
                                TextColor(foreground),
                                Node::default(),
                            ));
                        });
                });
            });
    });
}

/// Spawns the `dismissible_drag` case under `root`.
pub(crate) fn spawn_dismissible_drag(
    commands: &mut Commands<'_, '_>,
    root: Entity,
    theme: &Md3Theme,
    font: &Handle<Font>,
) {
    // Flutter: SizedBox(312x240, child: ListView(children:
    // [Dismissible(startToEnd, child: Container(height 72,
    // padding-left 16, Text('Item i', bodyLarge))) x4])).
    // The kit spelling is a pinned-extent foundation scroll view
    // over hand-built dismissible rows, mirroring the
    // list_tiles_drag construction (#390 contested-drag case: the
    // enclosing vertical list's recognizer competes with the
    // horizontal row drag).
    use bevy_ui_foundation::IntoUiElement as _;
    use bevy_ui_foundation::input::{
        DismissDirection, DismissibleState, on_dismissible_cancel, on_dismissible_drag,
        on_dismissible_drag_end, on_dismissible_drag_start,
    };
    let style = theme.resolved_text_style(TypeScaleToken::BodyLarge);
    let scheme = theme.color_scheme();
    commands.entity(root).with_children(|parent| {
        let list = bevy_ui_foundation::ScrollView::vertical()
            .extents(Vec2::new(312.0, 240.0), Vec2::new(312.0, 288.0))
            .spawn_into(parent.commands_mut(), Some(root));
        parent.commands_mut().queue(move |world: &mut World| {
            if let Some(mut node) = world.get_mut::<Node>(list) {
                node.width = Val::Px(312.0);
                node.height = Val::Px(240.0);
            }
        });
        parent.commands_mut().entity(list).with_children(|list| {
            for i in 1..=4 {
                let row = list
                    .spawn((
                        Node {
                            height: Val::Px(72.0),
                            flex_shrink: 0.0,
                            padding: UiRect::left(Val::Px(16.0)),
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        DismissibleState {
                            direction: DismissDirection::StartToEnd,
                            ..Default::default()
                        },
                    ))
                    .observe(on_dismissible_drag_start)
                    .observe(on_dismissible_drag)
                    .observe(on_dismissible_drag_end)
                    .observe(on_dismissible_cancel)
                    .id();
                list.commands_mut().entity(row).with_children(|row| {
                    row.spawn((
                        Text::new(format!("Item {i}")),
                        TextFont {
                            font: FontSource::Handle(font.clone()),
                            font_size: FontSize::Px(style.size_sp),
                            weight: style.font_weight(),
                            ..default()
                        },
                        LineHeight::Px(style.line_height_sp),
                        LetterSpacing::Px(style.tracking_sp),
                        TextColor(scheme.on_surface),
                        Node::default(),
                    ));
                });
            }
        });
    });
}
