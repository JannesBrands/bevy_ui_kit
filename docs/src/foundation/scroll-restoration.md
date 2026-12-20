# Scroll Restoration

`ScrollRestorationStore` restores scroll positions across respawns and scene reloads. Key views with `.restoration_id("feed")` and optionally `.restoration_bucket("tab-a")`; without a bucket, entries live in the default `""` bucket. When scrolling ends, the sync pass writes the offset to the store. On the first sync pass of a later view spawned with the same id and bucket, the saved offset is read back before measurement can clamp it and wins over the builder's initial `.offset(...)`. `.keep_scroll_offset(false)` opts a view out of both reading and writing, leaving explicit page requests unaffected. Both `ScrollView` and `CustomScrollView` expose the same restoration builder calls.

The store is a Bevy resource registered by `UiFoundationPlugin`. Inspect or seed it with `saved_offset`, `save`, `remove`, `clear`, and bucket-scoped `saved_offset_bucketed`, `save_bucketed`, `remove_bucketed`, and `clear_bucket`; `len` reports entries. `ScrollViewState` carries `restoration_id`, `restoration_bucket`, and `keep_scroll_offset`, and a one-shot flag ensures lookup runs only once per view. Independent tabs can reuse the same restoration id in different buckets without colliding, while bucket-less ids remain compatible.

The demo shows two side-by-side lists that share the restoration id `"widget-samples-restoration-demo"` and bucket `"tab-a"`: the left view sets `keep_scroll_offset(true)`, while the right sets `keep_scroll_offset(false)` so it neither reads nor writes the store. **Despawn / remount both** toggles the views: the first press despawns both lists and the second respawns them, after which the left view restores its saved offset on the first sync pass while the right always starts at 0. The restored offset flows into the root's AccessKit scroll value. Known limitations: offsets are saved when scrolling ends, not continuously, so despawning mid-gesture may save an older position; there is one offset per bucket/id pair; and `VirtualListView` or `VirtualGridView` roots do not have restoration builder calls, only the scroll views do.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-scroll-restoration" title="Scroll Restoration interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-scroll-restoration)

## Try it

Scroll both lists to distinctive offsets and let them come to rest, then press **Despawn / remount both** once to remove them and again to respawn. The left list returns to its saved offset, while the right list starts back at 0 because `keep_scroll_offset(false)` opts it out. Repeat with different scroll positions to confirm the left list remembers the last settled offset.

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
