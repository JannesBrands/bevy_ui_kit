# Icons & Material Symbols

Icons are identified by `Md3IconId`. Use named variants for built-in glyphs. Use `Custom(String)` for your own names.

## Usage

`Md3IconId` provides named variants for the glyphs the built-in widgets need. They include `Menu`, `Close`, `Check`, `Add`, `Delete`, `Edit`, `Search`, `ArrowBack`, and `Home`. They include `Settings`, `Person`, `Favorite`, `Star`, `Info`, `Warning`, `CalendarToday`, `Schedule`, and navigation chevrons. `Custom(String)` covers application-defined names.

`Md3IconRegistry` is a resource that starts empty. It maps icon identifiers to a font glyph or a texture.

`Md3IconThemeData` exposes size and colour token. It also exposes fill, weight, grade, optical size, opacity, and text-scaling flags.

## Options

| Method | Effect |
| --- | --- |
| `Md3IconId::from(&str)` | Resolves canonical names; unknown becomes `Custom` |
| `name()` | Returns the canonical name |
| `material_symbol_glyph` | Looks up the embedded rounded codepoint table |
| `insert_glyph` | Maps an identifier to a font glyph |
| `insert_texture` | Maps an identifier to a texture |
| `resolve` | Returns `Glyph`, `Geometric`, or `Missing` |
| `Md3IconRegistry::with_default_assets()` | Preloads the bundled codepoint map |
| `populate_foundation_icon_registry` | Seeds a foundation `UiIconRegistry` |

`material_symbol_glyph` falls back to a neutral bullet for unknown custom identifiers. `MATERIAL_SYMBOL_GLYPHS` exposes the table directly.

`resolve` returns `Md3IconResolution::Glyph`. It returns a `Geometric` primitive for essential marks. Examples are checks, dots, rings, chevrons, and close crosses. Otherwise it returns `Missing`.

## Behaviour

With the `default-assets` feature, `Md3IconRegistry::with_default_assets()` preloads the bundled codepoint map. No font binary is bundled. The host must register a Material Symbols typeface.

A font glyph registered for a `Custom` icon is applied to rendered icon text nodes at runtime. The system is `sync_md3_icon_glyphs_system`. Registration after spawn therefore works without respawning. Named variants keep their canonical table glyph.

Nodes rendering icons carry the `Md3ButtonIcon` marker. The typography sync skips them. Opt-in `Md3IconFontOverride` and `Md3TextFontOverride` resources force icon and text typefaces. They act through `apply_md3_font_overrides_system`.

### Demo

The demo displays a grid of 18 named icons. It adds the custom `rocket` entry with its name, glyph, and resolution label. Cycle and toggle controls vary icon size, fill, weight, grade, optical size, and opacity. They update the theme, summary readout, and rendered size, weight, and opacity.

Registry controls load the default glyph map. Clearing it shows essential marks resolving to geometric fallbacks. Other icons resolve to `Missing`. A control registers the custom `rocket` glyph using the star codepoint.

## Limitations

- Registered textures are not painted by text-based icon slots.
- Unknown icons resolve to `Missing` unless registered. Custom names need a glyph or texture entry.

## Interactive demo

<iframe src="../../demo/material/?sample=material-icons-material-symbols" title="Icons & Material Symbols interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-icons-material-symbols)

## Try it

1. Browse the icon grid. Use the cycle and toggle buttons to vary icon size, fill, weight, grade, optical size, and opacity.
2. Clear the glyph registry. See essential marks fall back to geometric primitives. Others report `Missing`.
3. Load the default glyph map to restore glyphs.
4. Register the custom `rocket` glyph. See its resolution label change.

## Minimal example

```rust
use bevy_ui_material::{
    material_symbol_glyph, Md3ButtonIcon, Md3IconId, Md3IconRegistry,
};

let icon = Md3IconId::Add;
let mut registry = Md3IconRegistry::new();
registry.insert_glyph(icon.clone(), '\u{E145}');

let _glyph = material_symbol_glyph(&Md3IconId::Home);
let _slot = Md3ButtonIcon { icon };
let _ = registry;
```
