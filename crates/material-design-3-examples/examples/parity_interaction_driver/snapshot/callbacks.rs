//! Callback-name canonicalization for snapshot phase callbacks.
//!
//! Split out of `snapshot.rs` to keep that file under the LOC limit;
//! the tables are a pure port of the Flutter driver's
//! `_normalise_expectation_callback` alias/contains chain.

/// Lower-case alphanumeric-only key of a callback name, mirroring the
/// Flutter driver's `_callbackKey`.
pub(crate) fn callback_key(raw: &str) -> String {
    raw.chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .map(|ch| ch.to_ascii_lowercase())
        .collect()
}

/// Canonical callback name for an expect-callback string or a recorded
/// event name.
///
/// Port of the Flutter driver's `_normalise_expectation_callback`
/// alias/contains chain, so both sides filter and name phase callbacks
/// identically.
///
/// `None` means the name has no canonical counterpart (e.g. the internal
/// `state` transition events) and never matches an expect declaration.
pub(crate) fn canonical_callback_name(raw: &str) -> Option<&'static str> {
    let key = callback_key(raw);
    if key.is_empty() {
        return None;
    }
    // Exact alias table (Flutter `_kCallbackAliases`, relevant subset).
    let alias = match key.as_str() {
        "cupertinoactivated"
        | "cupertinodialogactionactivated"
        | "onpressed"
        | "onpress"
        | "onclick"
        | "ontap" => Some("onPressed"),
        "cupertinoswitchchanged"
        | "cupertinocheckboxchanged"
        | "cupertinoradiochanged"
        | "cupertinosliderchanged"
        | "cupertinosegmentedchanged"
        | "cupertinopickerchanged"
        | "cupertinodatetimechanged"
        | "cupertinotextchanged"
        | "onchanged"
        | "onchange" => Some("onChanged"),
        "onlongpress" | "onlongclick" => Some("onLongPress"),
        "onhover" | "onhoverchanged" => Some("onHover"),
        "onselected" | "onselection" => Some("onSelected"),
        "ondismissed" | "ondismiss" => Some("onDismissed"),
        "ondeleted" | "ondelete" => Some("onDeleted"),
        "onexpanded" | "onexpand" => Some("onExpanded"),
        "onsubmitted" | "onsubmit" => Some("onSubmitted"),
        "scrolloffset" | "scrollposition" | "scrollvalue" => Some("Scroll-Offset"),
        "ondoubletap" => Some("onDoubleTap"),
        "onreleased" | "onrelease" => Some("onReleased"),
        "onscroll" => Some("onScroll"),
        _ => None,
    };
    if alias.is_some() {
        return alias;
    }
    for canonical in [
        "onLongPress",
        "onDoubleTap",
        "onDragStart",
        "onDragUpdate",
        "onDragEnd",
        "onDismissed",
        "onSubmitted",
        "onExpanded",
        "onSelected",
        "onPressed",
        "onChanged",
        "onDeleted",
        "onHover",
        "onReleased",
        "onScroll",
    ] {
        if callback_key(canonical) == key {
            return Some(canonical);
        }
    }
    let contains = |needle: &str| key.contains(needle);
    if contains("gesturetapdown") || contains("gesturetapup") {
        return None;
    }
    if (contains("long") && contains("press")) || contains("gesturelongpressed") {
        return Some("onLongPress");
    }
    if contains("gesturetapcancelled") || contains("ontapcancel") {
        return Some("onDismissed");
    }
    if contains("mouseregion") {
        return Some("onHover");
    }
    if contains("scrollable") && contains("scroll") {
        return Some("Scroll-Offset");
    }
    if contains("md3selectionchanged") || contains("md3multiselectionchanged") {
        return Some("onSelected");
    }
    if contains("onselectionchanged") || contains("ondestinationselected") {
        return Some("onSelected");
    }
    if contains("md3expansionchanged") || contains("onexpansionchanged") {
        return Some("onExpanded");
    }
    if contains("onopened") || contains("openview") {
        return Some("onExpanded");
    }
    if contains("closeview") {
        return Some("onDismissed");
    }
    if contains("md3toggled") || (contains("activate") && !contains("activated")) {
        return Some("onPressed");
    }
    if contains("gestureactivated") || (contains("gesturetap") && !contains("cancel")) {
        return Some("onPressed");
    }
    if contains("onsort") || contains("onsteptapped") || contains("onindexchanged") {
        return Some("onSelected");
    }
    if contains("animate") && contains("to") {
        return Some("onSelected");
    }
    if contains("onclosing") || contains("md3dismissed") || contains("dismissibledismissed") {
        return Some("onDismissed");
    }
    if contains("ondismissed") || contains("dismiss") {
        return Some("onDismissed");
    }
    if contains("onpressed") || contains("onclick") || contains("ontap") {
        return Some("onPressed");
    }
    if contains("onchanged") || contains("ondrawerchanged") || contains("ondatechanged") {
        return Some("onChanged");
    }
    if contains("ondelete") || contains("ondeleted") {
        return Some("onDeleted");
    }
    if contains("onselected") {
        return Some("onSelected");
    }
    if contains("onexpanded") {
        return Some("onExpanded");
    }
    if contains("onsubmitted") {
        return Some("onSubmitted");
    }
    if contains("onhover") || contains("tooltip") {
        return Some("onHover");
    }
    if contains("shown") {
        return Some("onExpanded");
    }
    if contains("cancel") {
        return Some("onDismissed");
    }
    None
}
