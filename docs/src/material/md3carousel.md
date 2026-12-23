# Md3Carousel

`Md3Carousel` displays a scrollable row of Material Design 3 surfaces. Use it to browse a set of cards or pages sideways.

## Usage

Start with `Md3Carousel::new(Md3CarouselLayout::MultiBrowse)`. Chain `.items(count)` and other options. Finish with `.spawn(parent, theme)`. For your own item content, use `.spawn_with_item_builder` instead.

## Options

| Method | Effect |
|---|---|
| `.items(count)` | Set how many items to show. |
| `.height(240.0)` | Set the carousel height in dp. |
| `.active_index(index)` | Set the starting active item. |
| `.snap(true)` | Enable snapping. |
| `.parallax(amount)` | Set the parallax amount. |
| `.gap(8.0)` | Set the gap between items in dp. |
| `.infinite(true)` | Wrap around at the ends. |
| `.axis(ScrollAxis::Horizontal)` | Set the scroll axis. |
| `.reverse(true)` | Reverse the scroll direction. |
| `.shrink_extent(dp)` | Set the shrink extent in dp. |
| `.lazy(true)` | Spawn only a window of items. |
| `.item_radius`, `.item_color`, `.background_color`, `.padding`, `.theme_data` | Override item styling. |

## Behaviour

Presets: `MultiBrowse` (default), `Uncontained`, `UncontainedMultiAspectRatio`, `Hero`, `CenterAlignedHero`, and `FullScreen`. Each preset chooses item-width percentages, peeking neighbours, and default parallax.

Plain `.spawn` fills items with placeholder surfaces: `28 dp` corners, `surface`. `.spawn_with_item_builder` spawns custom item content. In lazy mode it re-runs for entering items.

`Md3CarouselController` records an initial item. It drives `animate_to_item` or `jump_to_item`. Free functions trigger `Md3CarouselAnimateToItem` over `300 ms` with `Curves.ease` by default. Reduced Motion snaps programmatic moves.

Pointer drags, keyboard input, and item activation update `Md3CarouselState`. They emit `Md3CarouselIndexChanged` and `Md3CarouselItemTapped`. Items are focusable buttons with accessible labels.

## Limitations

- Infinite mode wraps offsets modulo the item cycle. It does not spawn items endlessly.
- Flex-weighted item extents resolve from the nominal `360 dp` viewport at spawn. They do not re-resolve on resize.
- Lazy mode materializes only a ±2 item window, so very large carousels stay bounded.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3carousel" title="Md3Carousel interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3carousel)

## Try it

- Compare the Multi-browse, Uncontained, Hero, and Full-screen specimens.
- Drag or tap items. Watch the active-item and tapped-item status readouts.
- Use `Previous`, `Next`, and `Jump to last`. They animate the Multi-browse carousel. `Jump to last` jumps it to item `4`.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::containment::{Md3Carousel, Md3CarouselLayout};
use bevy_ui_material::Md3Theme;

fn spawn_carousel(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
        .items(5)
        .height(180.0)
        .active_index(1)
        .snap(true)
        .spawn(parent, theme);
}
```
