# UiIcon + UiIconRegistry

`UiIcon` renders a semantic icon name as a glyph through a text node, backed by the `UiIconRegistry` resource. Initialize the registry with `app.init_resource::<UiIconRegistry>()` and populate it via `.register_glyph(name, glyph)` and optional `.set_font(Handle<Font>)`; the public `glyphs` map and `font` field are also directly accessible. `resolve(name)` returns the registered glyph or the fallback `FALLBACK_GLYPH` (`•`) when a name is unknown, so missing icons never panic. Construct an icon with `UiIcon::new("save")`, which defaults to a 24 logical-pixel box, white fill, and opacity `1.0`. Chain `.size(px)`, `.color(Color)`, `.opacity(f32)`, `.glyph("literal")`, and `.font(Handle<Font>)` for local overrides, plus variable-font axis methods `.fill(f32)`, `.weight(f32)`, `.grade(f32)`, and `.optical_size(f32)` for `FILL`, `wght`, `GRAD`, and `opsz` when the font supports them.

At spawn the icon creates a Bevy `Text` entity with `TextFont`, `TextColor`, fixed square `Node`, `Pickable::IGNORE`, `UiIconMarker { name }`, and optionally `UiIconGlyphOverride` from `.glyph(...)`. Ensure `sync_ui_icons_system` is registered: it resolves each marker against `UiIconRegistry` and updates the glyph and font face when icons are new, changed, or when the registry changes. A literal glyph override wins over the registry lookup. When the registry sets a font, that font takes precedence for icon rendering; otherwise an explicit per-icon font or the TextFont default applies. Variable-font axes are baked into the entity's font variations and are not cleared by the sync. Icon color uses the configured fill dimmed by opacity; the node itself is ignored by pointer picking.

Because icons are textual glyphs, they depend on the configured font containing those code points; if the font lacks them, a visible missing-glyph box can appear even though the registry resolved a string. The widget adds no semantics label of its own, so pair it with a labeled control or surrounding text when meaning matters. For `<`/`>` style semantic names, register your own glyph mapping or use a literal `.glyph(...)`.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-uiicon-uiiconregistry" title="UiIcon + UiIconRegistry interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-uiicon-uiiconregistry)

## Try it

Use Size to cycle 36, 52, 68, and 84 px, Color to cycle blue, orange, green, and purple, and Name to cycle star, check, heart, play, and unknown on the preview icon; the status line reports the current state. Click Registry glyph to swap the registry's star glyph between ★ and ●, and compare the gallery's unknown fallback and literal `.glyph(...)` override tiles.

## Minimal example

```rust
app.init_resource::<UiIconRegistry>();
app.world_mut()
    .resource_mut::<UiIconRegistry>()
    .register_glyph("check", "\u{2713}");

UiIcon::new("check")
    .size(24.0)
    .color(Color::WHITE)
    .opacity(1.0)
    .glyph("\u{2713}") // optional local override
    .spawn_into(commands, Some(parent));
```
