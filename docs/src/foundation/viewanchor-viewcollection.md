# ViewAnchor + ViewCollection

`ViewAnchor` decorates a main child with one or more side views, mirroring Flutter's `ViewAnchor`. Create it with `ViewAnchor::new()` and add the main slot through `.child(...)`; call `.view(impl IntoUiElement)` one or more times to append side-view entries, typically a `View` or a `ViewCollection`. The main child renders into the surrounding view with inherited context unchanged, while each side view renders into its own bound window. Side views spawn as children of the anchor wrapper so the hierarchy preserves the anchor relationship, and `ViewAnchorNode` records how many side-view roots the slot created. Lookups use nearest-wins precedence: `maybe_view_of` on a side-view descendant returns the side view, and `nearest_media_query` resolves the side window's component rather than the surrounding view's, keeping the panes independent.

`ViewCollection` groups sibling `View`s. It is transparent like `Directionality`: no node is spawned, and each child keeps the parent the collection was spawned under while binding its own window. The collection itself binds nothing. Build it with `ViewCollection::new()` and add views through `.child(...)`; for an empty collection a plain node is still returned as a root. Use a collection when multiple views share one parent slot, such as multi-window or multi-pane roots, and an anchor when one main subtree needs an attached side view.

One documented divergence from Flutter: Flutter additionally wraps the anchor slot in a `LookupBoundary`, while this foundation has no lookup-boundary type. Inherited contexts other than view and media query, such as theme and directionality, are therefore not hidden from the side subtree. Each view still brings its own `ViewNode`, media-query component, and focus `TabGroup`; the host remains responsible for assigning each view a distinct window entity and keeping the two panes' sizing sensible.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-viewanchor-viewcollection" title="ViewAnchor + ViewCollection interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-viewanchor-viewcollection)

## Try it

Click **Flip side view** to rebuild the preview with the side `View` labelled Side A or Side B; its color swaps along with View B's color inside the sibling `ViewCollection`. The Anchor child, View A/View B grouping, and sizes stay fixed, and the demo has no overlays, arrangement switch, or simulated window controls.

## Minimal example

```rust
ViewAnchor::new()
    .view(View::new(overlay_window).child(UiText::new("Side view")))
    .child(UiText::new("Main view content"))
    .spawn_into(commands, Some(parent));

ViewCollection::new()
    .child(View::new(primary_window).child(UiText::new("Primary")))
    .child(View::new(secondary_window).child(UiText::new("Secondary")))
    .spawn_into(commands, None);
```
