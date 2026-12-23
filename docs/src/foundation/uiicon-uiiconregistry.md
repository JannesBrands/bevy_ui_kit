# UiIcon + UiIconRegistry

`UiIcon` shows a named icon as a text glyph. Use it when you need a semantic icon by name, such as `"save"`.

`UiIconRegistry` maps names to glyphs. `UiIcon` looks the name up in that registry.

## Usage

Initialize the registry with `app.init_resource::<UiIconRegistry>()`.

Populate it with `.register_glyph(name, glyph)`.

Set the font with `.set_font(Handle<Font>)` if you need one.

The public `glyphs` map and `font` field are also directly accessible.

Create an icon with `UiIcon::new("save")`.

`resolve(name)` returns the registered glyph.

For an unknown name it returns the fallback `FALLBACK_GLYPH` (`•`).

Missing icons never panic.

## Options

`UiIcon::new("save")` defaults to a `24` logical-pixel box, white fill, and opacity `1.0`.

| Method | Effect |
| --- | --- |
| `.size(px)` | Sets the box size. |
| `.color(Color)` | Sets the fill color. |
| `.opacity(f32)` | Sets opacity. |
| `.glyph("literal")` | Uses a literal glyph. |
| `.font(Handle<Font>)` | Sets a local font override. |
| `.fill(f32)` | Sets the `FILL` variable-font axis. |
| `.weight(f32)` | Sets the `wght` variable-font axis. |
| `.grade(f32)` | Sets the `GRAD` variable-font axis. |
| `.optical_size(f32)` | Sets the `opsz` variable-font axis. |

Variable-font axes apply when the font supports them.

## Behaviour

At spawn the icon creates a Bevy `Text` entity.

That entity carries `TextFont`, `TextColor`, a fixed square `Node`, and `Pickable::IGNORE`.

It also carries `UiIconMarker { name }`.

With `.glyph(...)` it also carries `UiIconGlyphOverride`.

Register `sync_ui_icons_system`.

It resolves each marker against `UiIconRegistry`.

It updates the glyph and font face when icons are new, changed, or the registry changes.

A literal glyph override wins over the registry lookup.

When the registry sets a font, that font takes precedence for icon rendering.

Otherwise an explicit per-icon font or the `TextFont` default applies.

Variable-font axes are baked into the entity font variations.

The sync does not clear them.

Icon color uses the configured fill dimmed by opacity.

The node is ignored by pointer picking.

## Accessibility

The widget adds no semantics label of its own.

Pair it with a labeled control or surrounding text when meaning matters.

Icons depend on the configured font containing the glyph code points.

If the font lacks them, a visible missing-glyph box can appear.

This happens even though the registry resolved a string.

## Limitations

For `<`/`>` style semantic names, register your own glyph mapping.

Or use a literal `.glyph(...)`.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-uiicon-uiiconregistry" title="UiIcon + UiIconRegistry interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-uiicon-uiiconregistry)

## Try it

- Use `Size` to cycle `36`, `52`, `68`, and `84` px.
- Use `Color` to cycle blue, orange, green, and purple.
- Use `Name` to cycle star, check, heart, play, and unknown.

The status line reports the current state.

Click `Registry glyph` to swap the registry star glyph between `★` and `●`.

Compare the gallery unknown fallback tile.

Compare the literal `.glyph(...)` override tile.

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
