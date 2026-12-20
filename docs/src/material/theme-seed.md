# Theme & Seed

`Md3Theme` is the single Material Design 3 resource that drives colour, appearance, density, direction, locale, text scale, and reduced motion for every themed widget. Its `seed_color` is expanded into a full palette set by `color_scheme()`, which returns an `Md3ColorScheme` with all 43 semantic roles. `ThemeMode` selects `Light`, `Dark`, or `System`; the latter is resolved against the host-provided `system_is_dark` hint. `Md3Theme::default()` uses the stock Material baseline purple (`BASELINE_SEED`), while `Md3Theme::with_default_seed()` restores the crate's brand green (`DEFAULT_SEED`). The scheme `variant`, `contrast`, and optional continuous `contrast_value` all participate in generation.

Mutating the resource is detected by change tracking, and `sync_theme_colors_system` re-resolves every entity carrying `ThemeBackgroundColor`, `ThemeBorderColor`, `ThemeTextColor`, or `ThemeIconColor` in place, including optional `ThemeColorAlpha` multipliers and `ThemeContext` surface-tier escalation. `Md3SchemeCache` avoids regenerating an unchanged scheme each frame. Individual roles can be pinned with `with_color_override` and cleared again with `clear_color_overrides`; overrides are applied after seed generation, so they survive later appearance or variant changes.

The demo offers four seed swatches (`Baseline`, `Brand`, `Ocean`, and `Rose`), toggles light and dark appearance, and cycles scheme variants and contrast levels while bound previews repaint live. A readout reports the active appearance, variant, contrast level and effective value, seed hex, and primary hex, and the preview panel binds `Surface`/`OnSurface` text plus seven role swatches. Because generation runs through the Material tone-plan solver, standard and high contrast settings keep the documented text and UI contrast floors; low contrast is intentionally softer. Changing the resource snaps to the new scheme unless you install an opt-in `Md3ThemeTransition`, and `ThemeMode::System` only follows the OS when the host updates `system_is_dark`.

## Interactive demo

<iframe src="../../demo/material/?sample=material-theme-seed" title="Theme & Seed interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-theme-seed)

## Try it

Pick one of the four seed swatches (`Baseline`, `Brand`, `Ocean`, or `Rose`), toggle light and dark appearance, then cycle variants and contrast levels. Watch the status pill and summary readout update and the surface panel and role swatches repaint without respawning the sample.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::{ContrastLevel, Md3Theme, SchemeVariant, ThemeMode};

fn install_theme(mut commands: Commands) {
    let theme = Md3Theme::default()
        .with_mode(ThemeMode::Dark)
        .with_seed_color(Color::srgb_u8(0x00, 0x60, 0xAC))
        .with_variant(SchemeVariant::Vibrant)
        .with_contrast(ContrastLevel::Medium);
    let _scheme = theme.color_scheme();
    commands.insert_resource(theme);
}
```
