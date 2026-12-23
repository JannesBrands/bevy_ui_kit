# Md3AppBar

`Md3AppBar` is the top app bar for Material Design 3 screens. Use it for the title bar at the top of a screen, with optional leading and trailing actions.

## Usage

Start with `Md3AppBar::new("Workspace")`. Pick a variant with `.variant(...)`. Add leading and trailing entities with `.leading(entity)` and `.trailing(entity)`. Finish with `.spawn(parent, theme)`.

## Options

| Method | Effect |
|---|---|
| `.variant(...)` | Pick `Small`, `MediumFlexible`, `LargeFlexible`, `CenterAligned`, or `SearchAppBar`. |
| `.subtitle(...)` | Set the subtitle text. |
| `.scrolled(true)` | Set the scrolled-under state. |
| `.title_alignment(...)` | Place the title: `Center` or `Bottom`. |
| `.leading(entity)` | Set the leading widget entity. |
| `.trailing(entity)` | Set the trailing widget entity. |
| `.bottom(entity, height_dp)` | Attach a bottom slot with its height in dp. |
| `.search_hint(...)`, `.search_query(...)` | Set the search field hint and query. |
| `.search_clear_button(...)` | Configure the search clear button. |

## Behaviour

Small and centre-aligned bars are `64 dp` tall. Medium flexible is `112 dp`. Large flexible is `152 dp`. The search bar stacks to `128 dp`. It holds an editable `Md3Search` field.

`Md3AppBarState` drives the tonal scrolled-under fill, from `surface` to `surfaceContainer`. It also drives elevation changes.

Drive a flexible bar with `Md3AppBarCollapse`. The host owns the fraction. `0.0` means expanded. `1.0` means collapsed.

`.sliver_link(scroll, Md3SliverLinkOptions)` couples the bar to a scroll entity. Options cover `pinned`, `floating`, `snap`, `stretch`, and height overrides. The scrolled-under fill comes from the same scroll offset.

Auto leading reads an ancestor `Md3AppBarLeadingContext`. If the leading slot is empty, it spawns a drawer, back, or close button.

## Accessibility

Leading and trailing widgets are caller-spawned entities. Their focus order and labels stay under host control. The bar itself carries a generic semantic role and an accessible title.

## Limitations

- Flexible title cross-fades swap endpoints at fraction `0.5`. There is no full `FlexibleSpaceBar` animation.
- End-drawer trailing implication is not automatic.
- A linked sliver bar is single-writer. Do not also drive its collapse or scrolled state from host code.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3appbar" title="Md3AppBar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3appbar)

## Try it

- Compare the Small, Medium flexible, Large flexible, Center-aligned, and Search bars.
- Where present, activate the `Menu` and `More actions` icon buttons. The status shows `<label> activated`.
- Use `Toggle medium bar scrolled`. The Medium flexible bar switches its scrolled-under state. Read `Medium app bar scrolled under: true` or `false`.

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
