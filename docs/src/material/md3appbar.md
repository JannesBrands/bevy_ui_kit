# Md3AppBar

`Md3AppBar` is the top app bar for Material Design 3 screens. Start with `Md3AppBar::new("Workspace")`, then select `.variant(Md3AppBarVariant::{Small, MediumFlexible, LargeFlexible, CenterAligned, SearchAppBar})` and chain `.subtitle(...)`, `.scrolled(true)`, `.title_alignment(Md3AppBarTitleAlignment::{Center, Bottom})`, `.leading(entity)`, `.trailing(entity)`, `.bottom(entity, height_dp)`, or `.spawn(parent, theme)`. Small and centre-aligned bars are 64 dp tall, medium flexible is 112 dp, large flexible is 152 dp, and the search bar stacks to 128 dp with an editable `Md3Search` field configured through `.search_hint(...)`, `.search_query(...)`, and clear-button options.

`Md3AppBarState` drives the tonal scrolled-under fill (`surface` to `surfaceContainer`) and elevation changes. Flexible bars can be driven by `Md3AppBarCollapse` (host-owned fraction from 0.0 expanded to 1.0 collapsed), while `.sliver_link(scroll, Md3SliverLinkOptions)` couples the bar to a scroll entity using `pinned`, `floating`, `snap`, `stretch`, and height overrides; the scrolled-under fill is derived from the same offset. Auto leading reads an ancestor `Md3AppBarLeadingContext` and spawns a drawer, back, or close button when the leading slot is empty.

Leading and trailing widgets are caller-spawned entities, so their focus order and labels remain under host control. The bar carries a generic semantic role and accessible title. Known limitations: flexible title cross-fades are an endpoint swap at fraction 0.5 rather than a full `FlexibleSpaceBar` animation, end-drawer trailing implication is not automatic, and a linked sliver bar is single-writer so hosts must not also drive its collapse or scrolled state.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3appbar" title="Md3AppBar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3appbar)

## Try it

Compare the Small, Medium flexible, Large flexible, Center-aligned, and Search bars, activate the Menu and More actions icon buttons where present to see `<label> activated`, and use Toggle medium bar scrolled to switch the Medium flexible bar's scrolled-under state and read `Medium app bar scrolled under: true` or `false`.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::navigation::{
    Md3AppBar, Md3AppBarTitleAlignment, Md3AppBarVariant, Md3SliverLinkOptions,
};
use bevy_ui_material::Md3Theme;

fn spawn_app_bar(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    scroll: Entity,
) {
    Md3AppBar::new("Workspace")
        .variant(Md3AppBarVariant::MediumFlexible)
        .title_alignment(Md3AppBarTitleAlignment::Bottom)
        .title_style(Md3AppBarVariant::MediumFlexible.expanded_title_token())
        .sliver_link(
            scroll,
            Md3SliverLinkOptions::for_variant(Md3AppBarVariant::MediumFlexible),
        )
        .spawn(parent, theme);
}
```
