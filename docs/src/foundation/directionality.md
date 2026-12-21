# Directionality

`Directionality` establishes the ambient text direction for its children, equivalent to Flutter's inherited `Directionality`. Create a scope with `Directionality::ltr()`, `Directionality::rtl()`, or `Directionality::new(TextDirection::Rtl)` and add children through `.child(...)`; `.text_direction()` reports the scope's value. The widget is transparent: it spawns no node of its own, children attach to the unchanged parent, and the returned entity is the first child root (or a plain node when empty). Nested scopes shadow outer ones for their own subtree. An explicit `.text_direction(...)` on a direction-sensitive widget always wins over the ambient scope, and with neither the fallback is `TextDirection::Ltr` with no assertion, so standalone spawns stay valid.

In this kit, directionality is primarily a spawn-time context pushed onto a thread-local stack during synchronous `spawn_into` recursion. Direction-sensitive widgets read the closest enclosing scope when spawned: `Row`, `Column`, and `Flex` inline direction, `Wrap` axis flips, `Padding::directional` start/end insets, `Stack` and `IndexedStack` directional alignment, `Positioned::start`/`end`, `Table` column order, `OverflowBar` start/end alignment, and `UiText` logical `Start`/`End` alignment. `Directionality::current()` exposes the ambient spawn direction like a `maybeOf` lookup, returning `Option<TextDirection>`.

Because there is no inherited-widget rebuild notification, changing the direction of an existing subtree normally means respawning it, comparable to a Flutter rebuild. Two runtime paths re-resolve live without respawning. First, `UiDirectionality` is an ECS component that can be inserted, changed, or removed on an ancestor live: `sync_layout_direction_system`, registered in `UiSystems::PostLayout`, re-resolves every existing direction-sensitive widget root under it whenever the resolved direction differs from the applied one — `Row`/`Column`/`Flex` inline direction, `Wrap` axis flips, `Stack`/`IndexedStack` directional alignment, `OverflowBar` start/end alignment, `Table` column order, `Padding::directional` start/end insets, and `Positioned::start`/`end` — with an explicit per-widget `.text_direction(...)` still winning over the ambient component. Second, `UiText` style sync re-resolves alignment through the nearest `UiDirectionality` without respawning, and deferred builders such as `LayoutBuilder`, `OrientationBuilder`, and `DeviceOrientationBuilder` resolve direction from that ancestor per pass, falling back to their spawn-captured direction. A host can use `UiDirectionality` to toggle RTL live when using those paths.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-directionality" title="Directionality interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-directionality)

## Try it

Click **Toggle LTR / RTL** to rebuild the Directionality subtree in the opposite direction; the A, B, and C tiles reflow as the Row direction changes and the directional padding's 22 px start inset switches sides while its 4 px end inset moves opposite. The demo respawns the subtree and has no live `UiDirectionality` switch or ambient `Directionality::current()` readout.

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
