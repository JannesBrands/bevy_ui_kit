# Md3Carousel

`Md3Carousel` displays a scrollable row of Material Design 3 surfaces. Start with `Md3Carousel::new(Md3CarouselLayout::MultiBrowse)` and chain `.items(count)`, `.height(240.0)`, `.active_index(index)`, `.snap(true)`, `.parallax(amount)`, `.gap(8.0)`, `.infinite(true)`, `.axis(ScrollAxis::Horizontal)`, `.reverse(true)`, `.shrink_extent(dp)`, or `.lazy(true)` before `.spawn(parent, theme)`. Layout presets cover `MultiBrowse` (the default), `Uncontained`, `UncontainedMultiAspectRatio`, `Hero`, `CenterAlignedHero`, and `FullScreen`; each preset chooses item-width percentages, peeking neighbours, and default parallax.

The plain `.spawn` path fills items with placeholder surfaces (28 dp corners, `surfaceContainerHigh`), while `.spawn_with_item_builder` spawns custom item content and is re-run for entering items in lazy mode. `Md3CarouselController` records an initial item and drives `animate_to_item` or `jump_to_item`; equivalent free functions trigger `Md3CarouselAnimateToItem` over 300 ms with `Curves.ease` by default. Pointer drags, keyboard input, and item activation update `Md3CarouselState` and emit `Md3CarouselIndexChanged` and `Md3CarouselItemTapped`. Item styling can be overridden with `item_radius`, `item_color`, `background_color`, `padding`, and `theme_data`.

Items are focusable buttons with accessible labels, and Reduced Motion snaps programmatic moves. Known limitations: infinite mode wraps offsets modulo the item cycle rather than spawning endlessly, and flex-weighted item extents resolve from the nominal 360 dp viewport at spawn and do not re-resolve on resize. Lazy mode materializes only a ±2 item window, so very large carousels stay bounded.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3carousel" title="Md3Carousel interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3carousel)

## Try it

Compare the Multi-browse, Uncontained, Hero, and Full-screen carousel specimens, drag or tap items to see active-item and tapped-item status readouts, and use Previous, Next, and Jump to last to animate the Multi-browse carousel or jump it to item 4.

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
