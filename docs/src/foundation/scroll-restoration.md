# Scroll Restoration

`ScrollRestorationStore` restores scroll positions across respawns and scene reloads. Use it when a view should reopen at its last settled offset.

## Usage

Key views with `.restoration_id("feed")`. Optionally scope the key with `.restoration_bucket("tab-a")`. Without a bucket, entries live in the default `""` bucket.

Both `ScrollView` and `CustomScrollView` expose the same restoration builder calls.

`ScrollViewState` carries `restoration_id`, `restoration_bucket`, and `keep_scroll_offset`. A one-shot flag ensures lookup runs only once per view.

## Options

| Method | Effect |
| --- | --- |
| `.restoration_id("feed")` | Key this view's offset in the store |
| `.restoration_bucket("tab-a")` | Scope the key into a named bucket |
| `.keep_scroll_offset(false)` | Opt out of both reading and writing |

The store is a Bevy resource registered by `UiFoundationPlugin`. Inspect or seed it with `saved_offset`, `save`, `remove`, and `clear`. Bucket-scoped forms are `saved_offset_bucketed`, `save_bucketed`, `remove_bucketed`, and `clear_bucket`. `len` reports entries.

## Behaviour

When scrolling ends, the sync pass writes the offset to the store. On the first sync pass of a later view with the same id and bucket, the saved offset is read back. That happens before measurement can clamp it. The saved offset wins over the builder's initial `.offset(...)`.

`.keep_scroll_offset(false)` opts a view out of both reading and writing. Explicit page requests are unaffected.

Independent tabs can reuse the same restoration id in different buckets without colliding. Bucket-less ids remain compatible.

In the demo, two side-by-side lists share the restoration id `"widget-samples-restoration-demo"` and bucket `"tab-a"`. The left view sets `keep_scroll_offset(true)`. The right sets `keep_scroll_offset(false)`, so it neither reads nor writes the store.

**Despawn / remount both** toggles the views. The first press despawns both lists. The second respawns them. The left view then restores its saved offset on the first sync pass. The right always starts at `0`.

## Accessibility

The restored offset flows into the root's AccessKit scroll value.

## Limitations

Offsets are saved when scrolling ends, not continuously. Despawning mid-gesture may save an older position.

There is one offset per bucket/id pair.

`VirtualListView` or `VirtualGridView` roots do not have restoration builder calls. Only the scroll views do.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-scroll-restoration" title="Scroll Restoration interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-scroll-restoration)

## Try it

- Scroll both lists to distinctive offsets and let them come to rest.
- Press **Despawn / remount both** once to remove them. Press it again to respawn.
- The left list returns to its saved offset. The right list starts back at `0`, because `keep_scroll_offset(false)` opts it out.
- Repeat with different scroll positions to confirm the left list remembers the last settled offset.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::*;

fn spawn_restorable_list(mut commands: Commands) {
    let _view = ScrollView::vertical()
        .restoration_id("feed")
        .restoration_bucket("tab-a")
        .keep_scroll_offset(true)
        .offset(Vec2::new(0.0, 120.0))
        .child(SizedBox::from_size(320.0, 1200.0))
        .spawn_into(&mut commands, None);
}

fn read_store(store: Res<ScrollRestorationStore>) {
    let _saved = store.saved_offset_bucketed("tab-a", "feed");
}
```
