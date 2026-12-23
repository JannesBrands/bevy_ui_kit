# ViewAnchor + ViewCollection

`ViewAnchor` attaches side views to a main child. `ViewCollection` groups sibling `View`s under one parent.

Use `ViewAnchor` when one main subtree needs an attached side view.

Use `ViewCollection` when multiple views share one parent slot, such as multi-window or multi-pane roots.

Both mirror Flutter concepts.

## Usage

### ViewAnchor

Create it with `ViewAnchor::new()`.

Add the main slot through `.child(...)`.

Call `.view(impl IntoUiElement)` one or more times to append side-view entries.

Side views are typically a `View` or a `ViewCollection`.

The main child renders into the surrounding view with inherited context unchanged.

Each side view renders into its own bound window.

Side views spawn as children of the anchor wrapper.

So the hierarchy preserves the anchor relationship.

`ViewAnchorNode` records how many side-view roots the slot created.

Lookups use nearest-wins precedence.

- `maybe_view_of` on a side-view descendant returns the side view.
- `nearest_media_query` resolves the side window component, not the surrounding view.

This keeps the panes independent.

### ViewCollection

Build it with `ViewCollection::new()`.

Add views through `.child(...)`.

For an empty collection a plain node is still returned as a root.

## Behaviour

`ViewCollection` is transparent like `Directionality`.

No node is spawned.

Each child keeps the parent the collection was spawned under.

Each child binds its own window.

The collection itself binds nothing.

## Limitations

Flutter additionally wraps the anchor slot in a `LookupBoundary`.

This foundation has no lookup-boundary type.

Inherited contexts other than view and media query are therefore not hidden from the side subtree.

That includes theme and directionality.

Each view still brings its own `ViewNode`, media-query component, and focus `TabGroup`.

The host remains responsible for assigning each view a distinct window entity.

The host also keeps the two panes sizing sensible.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-viewanchor-viewcollection" title="ViewAnchor + ViewCollection interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-viewanchor-viewcollection)

## Try it

- Click **Flip side view** to rebuild the preview with the side `View` labelled Side A or Side B.
- Watch its color swap along with View B color inside the sibling `ViewCollection`.

The Anchor child, View A/View B grouping, and sizes stay fixed.

The demo has no overlays, arrangement switch, or simulated window controls.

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
