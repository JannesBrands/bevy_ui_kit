# Md3NavigationDrawerHeader

`Md3NavigationDrawerHeader` supplies the top region of a Material Design 3 navigation drawer. Use it for the drawer's title, subtitle, and account pictures.

## Usage

Create it with `Md3NavigationDrawerHeader::new()`. Chain the options below. Then call `.spawn(parent, theme)`.

Attach it to a drawer with `Md3NavigationDrawer::header(header)`.

## Options

| Method | Effect |
| --- | --- |
| `.leading(Md3IconId)` | Sets the leading icon. |
| `.title(...)` | Sets the title text. |
| `.subtitle(...)` | Sets the subtitle text. |
| `.picture(entity)` | Sets the account picture. |
| `.picture_size_dp(dp)` | Sets the account picture size. |
| `.other_pictures(vec![...])` | Sets the other account pictures. At most three are kept. |
| `.other_pictures_size_dp(dp)` | Sets the other account pictures size. |
| `.details(true)` | Spawns a focusable arrow button. |
| `.decoration(entity)` | Mounts a full-bleed background layer behind the content. |
| `.child(entity)` | Replaces the automatic text, picture, and details block entirely. |
| `.background(token)` | Sets the background token. |
| `.padding(UiRect)` | Sets the padding. |
| `.margin(UiRect)` | Sets the margin. |
| `.arrow_color(token)` | Sets the details arrow colour. |
| `.maintain_top(bool)` | Sets whether the top is maintained. |
| `.top_inset_dp(dp)` | Sets the top inset. |

## Behaviour

- The default block is `161 dp` high. It has an `8 dp` bottom margin and `16 dp` inline padding. It has top and bottom padding.
- The title uses `bodyLarge`. The subtitle uses `bodyMedium`. A `1 dp` `outlineVariant` divider sits at the bottom.
- The optional account picture defaults to `72 dp`. Other account pictures default to `40 dp`. They are capped at three.
- The details arrow button is focusable. Activating it emits `Md3NavigationDrawerDetailsPressed` on the header entity.
- `.decoration(entity)` mounts a full-bleed background layer behind the content.
- `.child(entity)` replaces the automatic text, picture, and details block entirely.
- `Md3UserAccountsDrawerHeader` is an alias builder for Flutter's account header. It forwards `.account_name(...)`, `.account_email(...)`, `.picture(...)`, `.details(...)`, and `.other_pictures(...)` into the generic header. It also forwards size overrides, `.arrow_color(...)`, `.decoration(...)`, and `.margin(...)`.
- The demo shows a generic header with a leading icon (`Field Planner` / `Field planning`). It also shows an account header with pictures (`Ada Lovelace` / `ada@example.com` with two other pictures over its decoration).
- Activate the details arrow on either header. Read `Generic header details pressed` or `Account header details pressed` in the status pill.

## Accessibility

- The header carries a labelled generic semantic role.
- The details button is named from localized labels.

## Limitations

- Other-account pictures are stacked above the text block. They are not overlaid as in Flutter's `Stack`.
- Extra pictures beyond three are dropped.
- The details arrow only emits an event. The host owns any popup or account switcher.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3navigationdrawerheader" title="Md3NavigationDrawerHeader interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3navigationdrawerheader)

## Try it

- Compare the generic header with leading icon and the account header with pictures.
- Activate the details arrow on the generic header. Read `Generic header details pressed` in the status pill.
- Activate the details arrow on the account header. Read `Account header details pressed` in the status pill.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::navigation::Md3NavigationDrawerHeader;
use bevy_ui_material::{Md3IconId, Md3Theme};

fn spawn_header(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    Md3NavigationDrawerHeader::new()
        .leading(Md3IconId::Home)
        .title("Field Planner")
        .subtitle("Field planning")
        .details(true)
        .spawn(parent, theme);
}
```
