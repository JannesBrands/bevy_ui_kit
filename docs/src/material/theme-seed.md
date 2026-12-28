# Theme & Seed

`Md3Theme` is the single Material Design 3 resource for themed widgets. Use it to set the seed colour and appearance for the whole UI.

## Usage

Call `color_scheme()` to resolve the full palette. It returns an `Md3ColorScheme` with all 43 semantic roles.

With no seed, variant, or contrast set, the scheme is Flutter's fixed baseline constants (primary `#6750A4`) — exactly what an unseeded Flutter `ThemeData` paints. Setting a seed, `variant`, `contrast`, or the optional continuous `contrast_value` switches to generation from the effective seed (`BASELINE_SEED` when only a variant or contrast was set); even an explicitly set seed `#6750A4` generates (primary `#65558F`). The generation inputs are `Option`s: assign `None` (or the `clear_*` setters) to return to the baseline.

Mutate the resource in place to update widgets. Change tracking detects the mutation. Bound colours then re-resolve without respawning.

## Options

`Md3Theme` drives colour, appearance, density, direction, locale, text scale, and reduced motion.

| Method or value | Effect |
|---|---|
| `Md3Theme::default()` | Flutter's fixed baseline scheme (no generation input set) |
| `Md3Theme::default().with_seed_color(BASELINE_SEED)` | Scheme generated from the baseline purple (primary `#65558F`) |
| `Md3Theme::with_default_seed()` | Brand green (`DEFAULT_SEED`) |
| `ThemeMode::Light` | Light appearance |
| `ThemeMode::Dark` | Dark appearance |
| `ThemeMode::System` | Resolve against the host `system_is_dark` hint |
| `with_color_override` | Pin an individual role colour |
| `clear_color_overrides` | Clear pinned role colours |

## Behaviour

### Colour updates

The system `sync_theme_colors_system` re-resolves bound entities in place. It handles `ThemeBackgroundColor`, `ThemeBorderColor`, `ThemeTextColor`, and `ThemeIconColor`.

It also handles optional `ThemeColorAlpha` multipliers. It handles `ThemeContext` surface-tier escalation.

`Md3SchemeCache` avoids regenerating an unchanged scheme each frame.

### Overrides

Overrides apply after the scheme is chosen (baseline or generated). They survive later appearance, variant, and seed changes, including clearing the seed back to the baseline.

### Generation

Generation runs through the Material tone-plan solver. Standard and high contrast settings keep the documented text and UI contrast floors. Low contrast is intentionally softer.

## Limitations

- Changing the resource snaps to the new scheme. Install an opt-in `Md3ThemeTransition` to animate the change.
- `ThemeMode::System` only follows the OS when the host updates `system_is_dark`.

## Interactive demo

<iframe src="../../demo/material/?sample=material-theme-seed" title="Theme & Seed interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-theme-seed)

## Try it

- Pick one of the four seed swatches: `Baseline`, `Brand`, `Ocean`, or `Rose`.
- Toggle light and dark appearance.
- Cycle variants and contrast levels.
- Watch the status pill and summary readout update.
- Watch the surface panel and role swatches repaint without respawning.
- Read the active appearance, variant, and contrast level and effective value.
- Read the seed hex and primary hex.
- The preview binds `Surface` and `OnSurface` text plus seven role swatches.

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
