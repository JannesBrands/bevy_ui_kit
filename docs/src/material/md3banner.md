# Md3Banner

`Md3Banner` is the persistent, non-modal Material message surface shown at the top of a view. Build it with `Md3Banner::new("You are offline")`, add one action via `.with_action("Retry")` or several via `.with_actions(["Later", "Update"])`, and optionally prepend a glyph with `.with_leading(material_symbol_glyph(&Md3IconId::Info))`. By default a single action shares the message row when it fits; two or more actions stack below the message, and `.force_actions_below(true)` forces that layout even for one action. The action bar has a 52 dp minimum height with an 8 dp gap and flips to a column on overflow.

The surface paints `SurfaceContainerLow` at elevation `Level0` by default with a closing `OutlineVariant` divider, and can be overridden with `.with_elevation(ElevationLevel)`, `.with_background_color`, `.with_divider_color`, `.with_padding(Md3EdgeInsets)`, `.with_leading_padding`, or `.theme_data`. Content text scale clamps to `BANNER_MAX_CONTENT_TEXT_SCALE` (1.5). `spawn(commands, parent, theme)` returns the banner entity, installs an `Md3BannerState`, and wraps it in a 250 ms show/dismiss `Md3BannerTransition` that supports `show`, `begin_exit`, and `dismiss` and snaps under Reduced Motion. Each action is a stock button whose activation triggers `Md3BannerActionPressed { entity, index, label }` on the banner. The banner is announced as a polite status region.

The demo shows one-line, two-line-with-icon, multiple-action, and forced-below banners. Clicking actions reports their details, while Dismiss first banner and Restore first banner exercise the show and exit transitions.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3banner" title="Md3Banner interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3banner)

## Try it

Click any banner action (Retry, Dismiss, Later, Update, or Stay signed in) to see its action label, index, and prompt reported in the status pill. Use **Dismiss first banner** and **Restore first banner** to run the first banner's exit and show transitions, and compare the single-action, leading-icon, two-action, and forced-below layouts.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::communication::Md3Banner;
use bevy_ui_material::material_symbol_glyph;
use bevy_ui_material::Md3IconId;

fn spawn_banner(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    Md3Banner::new("You are offline")
        .with_leading(material_symbol_glyph(&Md3IconId::Info))
        .with_action("Retry")
        .spawn(commands, parent, theme);
}
```
