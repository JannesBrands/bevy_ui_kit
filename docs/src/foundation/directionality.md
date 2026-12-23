# Directionality

`Directionality` establishes the ambient text direction for its children. It is equivalent to Flutter's inherited `Directionality`.

## Usage

Create a scope with `Directionality::ltr()`, `Directionality::rtl()`, or `Directionality::new(TextDirection::Rtl)`. Add children through `.child(...)`.

The widget is transparent. It spawns no node of its own. Children attach to the unchanged parent. The returned entity is the first child root. When empty, it is a plain node.

## Options

| Method | Effect |
| --- | --- |
| `.text_direction()` | Reports the scope's value. |
| `Directionality::current()` | Exposes the ambient spawn direction, like a `maybeOf` lookup. It returns `Option<TextDirection>`. |

## Behaviour

Nested scopes shadow outer ones for their own subtree. An explicit `.text_direction(...)` on a direction-sensitive widget always wins over the ambient scope. With neither, the fallback is `TextDirection::Ltr`. There is no assertion. Standalone spawns stay valid.

### Spawn time

Directionality is primarily a spawn-time context. It is pushed onto a thread-local stack during synchronous `spawn_into` recursion. Direction-sensitive widgets read the closest enclosing scope when spawned:

- `Row`, `Column`, and `Flex` inline direction.
- `Wrap` axis flips.
- `Padding::directional` start/end insets.
- `Stack` and `IndexedStack` directional alignment.
- `Positioned::start`/`end`.
- `Table` column order.
- `OverflowBar` start/end alignment.
- `UiText` logical `Start`/`End` alignment.

### Live updates

Two runtime paths re-resolve live without respawning:

1. Layout widgets through `UiDirectionality`.
   - `UiDirectionality` is an ECS component. Insert, change, or remove it on an ancestor live.
   - `sync_layout_direction_system` is registered in `UiSystems::PostLayout`. It re-resolves every existing direction-sensitive widget root under the ancestor when the resolved direction differs from the applied one.
   - Affected widgets:
     - `Row`/`Column`/`Flex` inline direction.
     - `Wrap` axis flips.
     - `Stack`/`IndexedStack` directional alignment.
     - `OverflowBar` start/end alignment.
     - `Table` column order.
     - `Padding::directional` start/end insets.
     - `Positioned::start`/`end`.
   - An explicit per-widget `.text_direction(...)` still wins over the ambient component.
2. Text and deferred builders.
   - `UiText` style sync re-resolves alignment through the nearest `UiDirectionality` without respawning.
   - Deferred builders such as `LayoutBuilder`, `OrientationBuilder`, and `DeviceOrientationBuilder` resolve direction from that ancestor per pass. They fall back to their spawn-captured direction.

A host can use `UiDirectionality` to toggle RTL live when using those paths.

## Limitations

- There is no inherited-widget rebuild notification. Changing the direction of an existing subtree normally means respawning it. This is comparable to a Flutter rebuild.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-directionality" title="Directionality interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-directionality)

## Try it

- Click **Toggle LTR / RTL**. The Directionality subtree rebuilds in the opposite direction.
- Watch the `A`, `B`, and `C` tiles reflow as the `Row` direction changes. The directional padding's `22 px` start inset switches sides. Its `4 px` end inset moves opposite.
- The demo respawns the subtree. It has no live `UiDirectionality` switch or ambient `Directionality::current()` readout.

## Minimal example

```rust
Directionality::rtl()
    .child(
        Row::new()
            .spacing(8.0)
            .child(UiIcon::new("arrow_back"))
            .child(UiText::new("Right to left")),
    )
    .spawn_into(commands, Some(parent));
```
