# Md3Banner

`Md3Banner` is the persistent, non-modal Material message surface shown at the top of a view. Use it for a message with optional actions.

## Usage

Build it with `Md3Banner::new("You are offline")`. Add one action with `.with_action("Retry")`, or several with `.with_actions(["Later", "Update"])`. Prepend a glyph with `.with_leading(material_symbol_glyph(&Md3IconId::Info))`. Finish with `.spawn(commands, parent, theme)`. Spawn returns the banner entity and installs `Md3BannerState`.

## Options

| Method | Effect |
|---|---|
| `.force_actions_below(true)` | Stack actions below the message, even for one action. |
| `.with_elevation(ElevationLevel)` | Override the surface elevation. Default `Level0`. |
| `.with_background_color` | Override the surface colour. Default `SurfaceContainerLow`. |
| `.with_divider_color` | Override the divider colour. Default `OutlineVariant`. |
| `.with_padding(Md3EdgeInsets)` | Set the banner padding. |
| `.with_leading_padding` | Set the leading glyph padding. |
| `.theme_data` | Apply component theme overrides. |

## Behaviour

A single action shares the message row when it fits. Two or more actions stack below the message. The action bar has a `52 dp` minimum height with an `8 dp` gap. On overflow it flips to a column.

The surface paints `SurfaceContainerLow` at `Level0` by default. An `OutlineVariant` divider closes the banner. Content text scale clamps to `BANNER_MAX_CONTENT_TEXT_SCALE` (`1.5`).

`Md3BannerTransition` wraps the banner with a `250 ms` show and dismiss animation. It supports `show`, `begin_exit`, and `dismiss`. Under Reduced Motion, transitions snap. Each action is a stock button. Activation triggers `Md3BannerActionPressed { entity, index, label }` on the banner. The banner is announced as a polite status region.

### In the demo

- One-line, two-line-with-icon, multiple-action, and forced-below banners.
- Clicking actions reports their details.
- `Dismiss first banner` and `Restore first banner` run the show and exit transitions.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3banner" title="Md3Banner interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3banner)

## Try it

- Click any banner action (`Retry`, `Dismiss`, `Later`, `Update`, or `Stay signed in`). The status pill reports its label, index, and prompt.
- Use **Dismiss first banner** and **Restore first banner**. The first banner runs its exit and show transitions.
- Compare the single-action, leading-icon, two-action, and forced-below layouts.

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
