# Icons & Material Symbols

Icons are identified by `Md3IconId`, which provides named variants for the glyphs the built-in widgets need — including `Menu`, `Close`, `Check`, `Add`, `Delete`, `Edit`, `Search`, `ArrowBack`, `Home`, `Settings`, `Person`, `Favorite`, `Star`, `Info`, `Warning`, `CalendarToday`, `Schedule`, and navigation chevrons — plus `Custom(String)` for application-defined names. `Md3IconId::from(&str)` resolves canonical Material Symbols names to their named variants and turns unknown names into `Custom`, while `name()` returns the canonical name. `material_symbol_glyph` looks up the embedded rounded codepoint table and falls back to a neutral bullet for unknown custom identifiers. `MATERIAL_SYMBOL_GLYPHS` exposes the table directly, and `populate_foundation_icon_registry` seeds a foundation `UiIconRegistry`.

`Md3IconRegistry` is a resource that starts empty and maps icon identifiers to either a font glyph (`insert_glyph`) or a texture (`insert_texture`); `resolve` returns `Md3IconResolution::Glyph`, a `Geometric` primitive for essential marks such as checks, dots, rings, chevrons, and close crosses, or `Missing`. With the `default-assets` feature, `Md3IconRegistry::with_default_assets()` preloads the bundled codepoint map, but no font binary is bundled: the host must register a Material Symbols typeface. A font glyph registered for a `Custom` icon is applied to rendered icon text nodes at runtime (`sync_md3_icon_glyphs_system`), so registration after spawn works without respawning; named variants keep their canonical table glyph, and registered textures are not painted by text-based icon slots. Nodes rendering icons carry the `Md3ButtonIcon` marker so the typography sync skips them, and opt-in `Md3IconFontOverride` and `Md3TextFontOverride` resources force icon and text typefaces through `apply_md3_font_overrides_system`. `Md3IconThemeData` exposes size, colour token, fill, weight, grade, optical size, opacity, and text-scaling flags.

The demo displays a grid of 18 named icons plus the custom `rocket` entry with its name, glyph, and resolution label, and provides cycle/toggle controls for icon size, fill, weight, grade, optical size, and opacity, updating the theme, summary readout, and rendered size, weight, and opacity. Registry controls load the default glyph map, clear it to show essential marks resolving to geometric fallbacks and other icons to `Missing`, and register the custom `rocket` glyph using the star codepoint. Unknown icons resolve to `Missing` unless registered, and custom names need a glyph or texture entry.

## Interactive demo

<iframe src="../../demo/material/?sample=material-icons-material-symbols" title="Icons & Material Symbols interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-icons-material-symbols)

## Try it

Browse the icon grid and use the cycle and toggle buttons to vary icon size, fill, weight, grade, optical size, and opacity. Clear the glyph registry to see essential marks fall back to geometric primitives and others report `Missing`, load the default glyph map to restore glyphs, then register the custom `rocket` glyph to see its resolution label change.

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
