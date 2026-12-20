# Md3NavigationDrawerHeader

`Md3NavigationDrawerHeader` supplies the top region of a Material Design 3 navigation drawer. Create it with `Md3NavigationDrawerHeader::new()` and chain `.leading(Md3IconId)`, `.title(...)`, `.subtitle(...)`, `.picture(entity)`, `.picture_size_dp(dp)`, `.other_pictures(vec![...])`, `.other_pictures_size_dp(dp)`, `.details(true)`, `.decoration(entity)`, `.child(entity)`, `.background(token)`, `.padding(UiRect)`, `.margin(UiRect)`, `.arrow_color(token)`, `.maintain_top(bool)`, or `.top_inset_dp(dp)` before `.spawn(parent, theme)`. Attach it to a drawer with `Md3NavigationDrawer::header(header)`.

The default block is 161 dp high with an 8 dp bottom margin, 16 dp inline padding, top and bottom padding, a `bodyLarge` title, a `bodyMedium` subtitle, and a 1 dp `outlineVariant` bottom divider. The optional account picture defaults to 72 dp; other account pictures default to 40 dp and are capped at three. Enabling `.details(true)` spawns a focusable arrow button that emits `Md3NavigationDrawerDetailsPressed` on the header entity when activated. `.decoration(entity)` mounts a full-bleed background layer behind the content, while `.child(entity)` replaces the automatic text/picture/details block entirely.

`Md3UserAccountsDrawerHeader` is an alias builder for Flutter's account header: it forwards `.account_name(...)`, `.account_email(...)`, `.picture(...)`, `.details(...)`, `.other_pictures(...)`, size overrides, `.arrow_color(...)`, `.decoration(...)`, and `.margin(...)` into the generic header. The header carries a labelled generic semantic role and the details button is named from localized labels. Known limitations: other-account pictures are stacked above the text block rather than overlaid as in Flutter's `Stack`, extra pictures beyond three are dropped, and the details arrow only emits an event — the host owns any popup or account switcher.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3navigationdrawerheader" title="Md3NavigationDrawerHeader interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3navigationdrawerheader)

## Try it

Compare the Generic header with leading icon (Field Planner / Field planning) and the Account header with pictures (Ada Lovelace / ada@example.com with two other pictures over its decoration); activate the details arrow on either header and read `Generic header details pressed` or `Account header details pressed` in the status pill.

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
