//! Extended Flutter `SemanticsProperties` fields and their AccessKit
//! mapping (WP-28-1/SEM-04).
//!
//! Flutter's `SemanticsProperties` exposes more fields than AccessKit
//! 0.24 has dedicated carriers for. The split implemented here is:
//!
//! * **Portable through role / AccessKit properties:**
//!   * `button: true` forces [`Role::Button`] (AccessKit carries the
//!     Flutter `isButton` flag as the role).
//!   * `header: true` forces [`Role::Header`] (`SemanticsFlag.isHeader`).
//!   * `image: true` forces [`Role::Image`] (`SemanticsFlag.isImage`).
//!   * `obscured: true` forces [`Role::PasswordInput`] and masks the
//!     published value (one `•` per grapheme, Flutter's default
//!     obscuring character), so a secret never reaches the node even if
//!     the host wrote the raw value into [`SemanticsProperties::value`].
//!   * `multiline: true` forces [`Role::MultilineTextInput`]
//!     (`SemanticsFlag.isMultiline`).
//!   * `input_type` forces the matching AccessKit input role
//!     ([`SemanticsInputType`] mirrors Flutter's `ui.SemanticsInputType`).
//!   * `toggled` publishes through AccessKit's `Toggled` property
//!     separately from Flutter's tri-state `checked` (`checked` keeps
//!     its `mixed` capability and wins if both are set; `button: true`
//!     plus `toggled` is a toggle button, matching Flutter's independent
//!     `isButton` and `hasToggledState`/`isToggled` flags).
//!   * `identifier` publishes through AccessKit's `author_id` test
//!     identifier (Flutter's `SemanticsNode.identifier`; empty strings
//!     are dropped). Like Flutter, a non-empty identifier also makes
//!     the node a semantic boundary even with `container: false`.
//!   * `on_tap_hint` / `on_long_press_hint` map onto the same
//!     `state_description` slot as `hint` (AccessKit 0.24 has no
//!     per-action hint carrier; `hint` wins, then `on_tap_hint`, then
//!     `on_long_press_hint`, documented deviation).
//!
//! * **Data-only (retained, merged, and preserved across rewrites, but
//!   never written onto the node):** these fields are **not published
//!   to AccessKit 0.24 because no carrier exists** for them in that
//!   version.
//!
//!   They are portable data for custom a11y adapters and parity tests
//!   until an AccessKit upgrade (or a custom action payload) provides
//!   a carrier — screen readers using the pinned AccessKit 0.24 node
//!   never announce them, and no node property should be read as
//!   carrying them.
//!   * `keyboard_key` — AccessKit has no keyboard-key flag/role
//!     (`Role::Keyboard` is a keyboard container, not a key).
//!   * `scopes_route` / `names_route` — no AccessKit route-scope /
//!     route-name carrier; the labels still publish normally.
//!   * `traversal_parent_identifier` / `traversal_child_identifier` —
//!     no AccessKit traversal-graft carrier (the `owns` relation needs
//!     `NodeId` resolution; deferred with `sortKey` per WP-16/SEM-05).
//!   * `sort_key` — AccessKit 0.24 has no sort-key carrier
//!     (`SortDirection` is `aria-sort`); the sequential-focus anchor
//!     (`SemanticsProperties::sequential_focus_anchor`) remains the
//!     Action-based substitute.
//!   * `increased_value` / `decreased_value` — AccessKit 0.24 has no
//!     before/after-increment value carrier, so the neighbour values
//!     a slider/picker would announce on increment/decrement are
//!     never published to AccessKit nodes (INT-01); they remain
//!     portable data on [`SemanticsProperties`] for custom a11y
//!     adapters/tests until AccessKit upgrades.
//!   * `attributed_label` / `attributed_value` / `attributed_hint` and
//!     the increased/decreased attributed variants — AccessKit carries
//!     plain strings only; the plain label/value/hint fields remain the
//!     published text.
//!
//! Role-forcing precedence is deterministic and documented on
//! [`SemanticsProperties::effective_role`]: slider, obscured, multiline,
//! input type, text field, button, header, image, then the explicit
//! `role`.

use super::semantics::SemanticsProperties;
use crate::text::{grapheme_byte_lengths, grapheme_count};
use accesskit::{Node, Role, TextDirection, Toggled};

/// Unicode RIGHT-TO-LEFT EMBEDDING (`RLE`), Flutter's `Unicode.RLE`.
pub(crate) const UNICODE_RLE: &str = "\u{202B}";
/// Unicode LEFT-TO-RIGHT EMBEDDING (`LRE`), Flutter's `Unicode.LRE`.
pub(crate) const UNICODE_LRE: &str = "\u{202A}";
/// Unicode POP DIRECTIONAL FORMATTING (`PDF`), Flutter's `Unicode.PDF`.
pub(crate) const UNICODE_PDF: &str = "\u{202C}";

/// Directional embedding prefix Flutter's `_concatAttributedString`
/// prepends to the appended part (`semantics.dart:7235-7262`): when the
/// appended part's direction differs from the accumulated direction, RTL
/// parts get `RLE … PDF` and LTR parts `LRE … PDF`.
///
/// `None` means the appended part is not wrapped.
#[must_use]
pub(crate) fn direction_embedding_prefix(
    accumulated_direction: Option<TextDirection>,
    appended_direction: Option<TextDirection>,
) -> Option<&'static str> {
    let direction = appended_direction?;
    if accumulated_direction == Some(direction) {
        return None;
    }
    Some(if direction == TextDirection::RightToLeft {
        UNICODE_RLE
    } else {
        UNICODE_LRE
    })
}

/// Flutter's `ui.SemanticsInputType` (`dart:ui` `semantics.dart`).
///
/// Mapped onto AccessKit's dedicated input roles by
/// [`SemanticsProperties::effective_role`] (except [`Self::None`], which
/// leaves the role untouched). Flutter's `EditableText` derives this
/// from `keyboardType`: phone, url, email, and text (`editable_text.dart`
/// semantics configuration); search fields set `search` explicitly.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SemanticsInputType {
    /// No input-type override (Flutter `SemanticsInputType.none`).
    #[default]
    None,
    /// Generic text input -> [`Role::TextInput`].
    Text,
    /// URL input -> [`Role::UrlInput`].
    Url,
    /// Phone input -> [`Role::PhoneNumberInput`].
    Phone,
    /// Search box -> [`Role::SearchInput`].
    Search,
    /// Email input -> [`Role::EmailInput`].
    Email,
}

impl SemanticsInputType {
    /// The AccessKit role this input type forces, if any.
    #[must_use]
    pub const fn forced_role(self) -> Option<Role> {
        input_role(Some(self))
    }
}

/// Maps an optional [`SemanticsInputType`] to the [`Role`] it forces.
///
/// `None` and [`SemanticsInputType::None`] force no role.
const fn input_role(input_type: Option<SemanticsInputType>) -> Option<Role> {
    match input_type {
        Some(SemanticsInputType::Text) => Some(Role::TextInput),
        Some(SemanticsInputType::Url) => Some(Role::UrlInput),
        Some(SemanticsInputType::Phone) => Some(Role::PhoneNumberInput),
        Some(SemanticsInputType::Search) => Some(Role::SearchInput),
        Some(SemanticsInputType::Email) => Some(Role::EmailInput),
        Some(SemanticsInputType::None) | None => None,
    }
}

/// Flutter's `OrdinalSortKey` (`semantics.dart:7351-7384`): a finite
/// traversal order plus an optional grouping name.
///
/// Data-only in AccessKit 0.24 (no sort-key carrier); retained on
/// [`SemanticsProperties::sort_key`] for parity drivers and hosts.
#[derive(Debug, Clone, PartialEq)]
pub struct SemanticsSortKey {
    /// Placement ordinal; lower values are traversed first.
    pub order: f64,
    /// Optional group name (keys sort by name before order).
    pub name: Option<String>,
}

impl SemanticsSortKey {
    /// Creates an unnamed ordinal sort key.
    #[must_use]
    pub const fn new(order: f64) -> Self {
        Self { order, name: None }
    }

    /// Creates a named ordinal sort key.
    #[must_use]
    pub fn named(order: f64, name: impl Into<String>) -> Self {
        Self {
            order,
            name: Some(name.into()),
        }
    }
}

/// Alias matching Flutter's concrete `OrdinalSortKey` type name.
pub type OrdinalSortKey = SemanticsSortKey;

/// One Flutter `StringAttribute` span (`semantics.dart:907-978`).
///
/// Data-only: AccessKit carries no attributed-text spans, so these
/// attributes are preserved for parity hosts and never change the
/// published plain-text node properties.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SemanticsStringAttribute {
    /// Spell out the range character by character
    /// (`SpellOutStringAttribute`).
    SpellOut {
        /// Start byte offset in the attributed string.
        start: usize,
        /// End byte offset in the attributed string.
        end: usize,
    },
    /// Speak the range with the given locale (`LocaleStringAttribute`).
    Locale {
        /// Start byte offset in the attributed string.
        start: usize,
        /// End byte offset in the attributed string.
        end: usize,
        /// IETF language tag for the range.
        locale: String,
    },
}

impl SemanticsStringAttribute {
    /// Shifts this span forward by `offset` bytes (attributed merge).
    const fn shift(&mut self, offset: usize) {
        match self {
            Self::SpellOut { start, end } | Self::Locale { start, end, .. } => {
                *start += offset;
                *end += offset;
            }
        }
    }
}

/// Flutter's `AttributedString` (`semantics.dart:907-978`) as a
/// data-only Foundation mirror.
///
/// The plain [`SemanticsProperties::label`] / `value` / `hint` strings
/// stay the published AccessKit carriers; attributed variants carry
/// spans for parity drivers and hosts without node output.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AttributedString {
    /// Plain text content.
    pub string: String,
    /// Attribute spans into [`Self::string`].
    pub attributes: Vec<SemanticsStringAttribute>,
}

impl AttributedString {
    /// Creates an attributed string with no spans.
    #[must_use]
    pub fn new(string: impl Into<String>) -> Self {
        Self {
            string: string.into(),
            attributes: Vec::new(),
        }
    }

    /// Appends one span attribute.
    #[must_use]
    pub fn with_attribute(mut self, attribute: SemanticsStringAttribute) -> Self {
        self.attributes.push(attribute);
        self
    }
}

impl SemanticsProperties {
    /// The role the node will carry: the slider/text-field markers and
    /// the portable Flutter flag/input-type markers force a role in
    /// this precedence order: `slider`, `obscured` (`PasswordInput`),
    /// `multiline` (`MultilineTextInput`), `input_type`, `text_field`
    /// (`TextInput`), `button`, `header`, `image`, then the explicit
    /// [`Self::role`].
    #[must_use]
    pub const fn effective_role(&self) -> Role {
        if self.slider {
            Role::Slider
        } else if matches!(self.obscured, Some(true)) {
            Role::PasswordInput
        } else if matches!(self.multiline, Some(true)) {
            Role::MultilineTextInput
        } else if let Some(role) = input_role(self.input_type) {
            role
        } else if self.text_field {
            Role::TextInput
        } else if matches!(self.button, Some(true)) {
            Role::Button
        } else if matches!(self.header, Some(true)) {
            Role::Header
        } else if matches!(self.image, Some(true)) {
            Role::Image
        } else {
            self.role
        }
    }

    /// Sets Flutter's `button` flag: `true` forces [`Role::Button`].
    #[must_use]
    pub const fn button(mut self, button: bool) -> Self {
        self.button = Some(button);
        self
    }

    /// Sets Flutter's `toggled` flag (switch/toggle button state),
    /// distinct from the tri-state `checked`; `checked` wins if both
    /// are set.
    #[must_use]
    pub const fn toggled(mut self, toggled: bool) -> Self {
        self.toggled = Some(toggled);
        self
    }

    /// Sets Flutter's `header` flag: `true` forces [`Role::Header`].
    #[must_use]
    pub const fn header(mut self, header: bool) -> Self {
        self.header = Some(header);
        self
    }

    /// Sets Flutter's `keyboardKey` flag (data-only in AccessKit 0.24).
    #[must_use]
    pub const fn keyboard_key(mut self, keyboard_key: bool) -> Self {
        self.keyboard_key = Some(keyboard_key);
        self
    }

    /// Sets Flutter's `image` flag: `true` forces [`Role::Image`].
    #[must_use]
    pub const fn image(mut self, image: bool) -> Self {
        self.image = Some(image);
        self
    }

    /// Sets Flutter's `obscured` flag: `true` forces
    /// [`Role::PasswordInput`] and masks the published value.
    #[must_use]
    pub const fn obscured(mut self, obscured: bool) -> Self {
        self.obscured = Some(obscured);
        self
    }

    /// Sets Flutter's `multiline` flag: `true` forces
    /// [`Role::MultilineTextInput`].
    #[must_use]
    pub const fn multiline(mut self, multiline: bool) -> Self {
        self.multiline = Some(multiline);
        self
    }

    /// Sets Flutter's `scopesRoute` flag (data-only).
    #[must_use]
    pub const fn scopes_route(mut self, scopes_route: bool) -> Self {
        self.scopes_route = Some(scopes_route);
        self
    }

    /// Sets Flutter's `namesRoute` flag (data-only).
    #[must_use]
    pub const fn names_route(mut self, names_route: bool) -> Self {
        self.names_route = Some(names_route);
        self
    }

    /// Sets Flutter's `identifier` (published as AccessKit `author_id`).
    #[must_use]
    pub fn identifier(mut self, identifier: impl Into<String>) -> Self {
        self.identifier = Some(identifier.into());
        self
    }

    /// Sets Flutter's `traversalParentIdentifier` (data-only).
    #[must_use]
    pub fn traversal_parent_identifier(mut self, identifier: impl Into<String>) -> Self {
        self.traversal_parent_identifier = Some(identifier.into());
        self
    }

    /// Sets Flutter's `traversalChildIdentifier` (data-only).
    #[must_use]
    pub fn traversal_child_identifier(mut self, identifier: impl Into<String>) -> Self {
        self.traversal_child_identifier = Some(identifier.into());
        self
    }

    /// Sets Flutter's `OrdinalSortKey` (data-only).
    #[must_use]
    pub fn sort_key(mut self, sort_key: SemanticsSortKey) -> Self {
        self.sort_key = Some(sort_key);
        self
    }

    /// Sets an unnamed ordinal sort key (data-only).
    #[must_use]
    pub fn ordinal_sort_key(mut self, order: f64) -> Self {
        self.sort_key = Some(SemanticsSortKey::new(order));
        self
    }

    /// Sets Flutter's `onTapHint` override (published through
    /// `state_description` when `hint` is absent).
    #[must_use]
    pub fn on_tap_hint(mut self, hint: impl Into<String>) -> Self {
        self.on_tap_hint = Some(hint.into());
        self
    }

    /// Sets Flutter's `onLongPressHint` override (published through
    /// `state_description` when `hint` and `on_tap_hint` are absent).
    #[must_use]
    pub fn on_long_press_hint(mut self, hint: impl Into<String>) -> Self {
        self.on_long_press_hint = Some(hint.into());
        self
    }

    /// Sets Flutter's `inputType` (forces the matching AccessKit input
    /// role; [`SemanticsInputType::None`] leaves the role untouched).
    #[must_use]
    pub const fn input_type(mut self, input_type: SemanticsInputType) -> Self {
        self.input_type = Some(input_type);
        self
    }

    /// Sets Flutter's `increasedValue` (data-only: AccessKit 0.24 has
    /// no before/after-increment carrier, so this is not published
    /// to AccessKit nodes — portable data for custom a11y
    /// adapters/tests until AccessKit upgrades; see the module docs).
    #[must_use]
    pub fn increased_value(mut self, value: impl Into<String>) -> Self {
        self.increased_value = Some(value.into());
        self
    }

    /// Sets Flutter's `decreasedValue` (data-only: AccessKit 0.24 has
    /// no before/after-increment carrier, so this is not published
    /// to AccessKit nodes — portable data for custom a11y
    /// adapters/tests until AccessKit upgrades; see the module docs).
    #[must_use]
    pub fn decreased_value(mut self, value: impl Into<String>) -> Self {
        self.decreased_value = Some(value.into());
        self
    }

    /// Sets Flutter's `attributedLabel` (data-only).
    #[must_use]
    pub fn attributed_label(mut self, label: AttributedString) -> Self {
        self.attributed_label = Some(label);
        self
    }

    /// Sets Flutter's `attributedValue` (data-only).
    #[must_use]
    pub fn attributed_value(mut self, value: AttributedString) -> Self {
        self.attributed_value = Some(value);
        self
    }

    /// Sets Flutter's `attributedHint` (data-only).
    #[must_use]
    pub fn attributed_hint(mut self, hint: AttributedString) -> Self {
        self.attributed_hint = Some(hint);
        self
    }
}

/// The value published onto AccessKit's `value` property:
/// [`SemanticsProperties::value`], filtered for emptiness and masked
/// with one `•` per grapheme when `obscured` is `true`.
pub(crate) fn published_value(properties: &SemanticsProperties) -> Option<String> {
    let value = properties
        .value
        .as_deref()
        .filter(|value| !value.is_empty())?;
    if properties.obscured == Some(true) {
        Some("\u{2022}".repeat(grapheme_count(value)))
    } else {
        Some(value.to_owned())
    }
}

/// The published `character_lengths` for `published_value`.
///
/// For obscured fields the host-supplied geometry still determines
/// whether lengths are published (entry count must match the grapheme
/// count), but each entry is recomputed from the masked published value
/// (three bytes per `•`), so stale raw-text byte lengths never violate
/// AccessKit's sum contract.
pub(crate) fn published_character_lengths(
    properties: &SemanticsProperties,
    published_value: Option<&str>,
) -> Option<Vec<u8>> {
    let value = published_value.filter(|value| !value.is_empty())?;
    if properties.character_lengths.is_empty() {
        return None;
    }
    if properties.obscured == Some(true) {
        let lengths = grapheme_byte_lengths(value);
        if lengths.len() != properties.character_lengths.len() {
            return None;
        }
        let mut bytes = Vec::with_capacity(lengths.len());
        for length in lengths {
            let byte = u8::try_from(length).ok()?;
            if byte == 0 {
                return None;
            }
            bytes.push(byte);
        }
        return Some(bytes);
    }
    let mut bytes = Vec::with_capacity(properties.character_lengths.len());
    let mut total = 0_usize;
    for length in &properties.character_lengths {
        let byte = u8::try_from(*length).ok()?;
        if byte == 0 {
            return None;
        }
        bytes.push(byte);
        total += *length;
    }
    (total == value.len()).then_some(bytes)
}

/// The effective AccessKit `Toggled` value: Flutter's tri-state
/// `checked` when set, else the separate `toggled` flag.
pub(crate) const fn effective_toggled(properties: &SemanticsProperties) -> Option<Toggled> {
    if let Some(checked) = properties.checked {
        Some(checked)
    } else {
        match properties.toggled {
            Some(true) => Some(Toggled::True),
            Some(false) => Some(Toggled::False),
            None => None,
        }
    }
}

/// The `state_description` text: `hint` first, then `on_tap_hint`,
/// then `on_long_press_hint`, ignoring empty strings.
pub(crate) fn published_state_description(properties: &SemanticsProperties) -> Option<&str> {
    [
        properties.hint.as_deref(),
        properties.on_tap_hint.as_deref(),
        properties.on_long_press_hint.as_deref(),
    ]
    .into_iter()
    .flatten()
    .find(|text| !text.is_empty())
}

/// Writes the extended identity carrier (`identifier` -> `author_id`)
/// onto `node`, clearing it when absent or empty.
pub(crate) fn apply_extended_fields(properties: &SemanticsProperties, node: &mut Node) {
    if let Some(identifier) = properties
        .identifier
        .as_deref()
        .filter(|identifier| !identifier.is_empty())
    {
        node.set_author_id(identifier);
    } else {
        node.clear_author_id();
    }
}

/// Whether `properties` force a semantic node boundary (Flutter
/// `isSemanticBoundary = container || identifier != null`).
pub(crate) fn is_container_boundary(properties: &SemanticsProperties) -> bool {
    properties.container
        || properties
            .identifier
            .as_deref()
            .is_some_and(|identifier| !identifier.is_empty())
}

/// Merges a boolean flag with OR semantics: `true` wins,
/// otherwise the first set value is kept.
fn merge_flag(target: &mut Option<bool>, source: Option<bool>) {
    if source == Some(true) {
        *target = Some(true);
    } else if target.is_none() {
        *target = source;
    }
}

/// Merges text first-wins: fills `target` only when it is missing or
/// empty and `source` is non-empty.
fn merge_text(target: &mut Option<String>, source: Option<&str>) {
    if target.as_deref().is_none_or(str::is_empty)
        && let Some(text) = source.filter(|text| !text.is_empty())
    {
        *target = Some(text.to_owned());
    }
}

/// Merges an optional value first-wins: clones `source` into `target`
/// when `target` is unset.
fn merge_first<T: Clone>(target: &mut Option<T>, source: Option<&T>) {
    if target.is_none() {
        *target = source.cloned();
    }
}

/// Merges an input type first-wins: takes the first value that is not
/// [`SemanticsInputType::None`].
fn merge_input_type(target: &mut Option<SemanticsInputType>, source: Option<SemanticsInputType>) {
    if matches!(target, None | Some(SemanticsInputType::None))
        && let Some(input_type) =
            source.filter(|input_type| *input_type != SemanticsInputType::None)
    {
        *target = Some(input_type);
    }
}

/// Concatenates `source` onto `target` following Flutter's
/// `_concatAttributedString` (`semantics.dart:7235-7262`).
///
/// A `\n` separator goes between non-empty sides, with RLE/LRE + PDF
/// directional embedding around an appended part whose direction
/// differs from the accumulated direction, and attribute spans shifted
/// by every inserted byte (embedding prefix, separator) so the spans
/// keep covering their original text.
fn merge_attributed_text(
    target: &mut Option<AttributedString>,
    source: Option<&AttributedString>,
    accumulated_direction: Option<TextDirection>,
    appended_direction: Option<TextDirection>,
) {
    let Some(source) = source.filter(|value| !value.string.is_empty()) else {
        return;
    };
    let embedding = direction_embedding_prefix(accumulated_direction, appended_direction);
    let embedding_len = embedding.map_or(0, str::len);
    let mut appended = String::new();
    if let Some(prefix) = embedding {
        appended.push_str(prefix);
    }
    appended.push_str(&source.string);
    if embedding.is_some() {
        appended.push_str(UNICODE_PDF);
    }
    let target_empty = target
        .as_ref()
        .is_none_or(|existing| existing.string.is_empty());
    if target_empty {
        let mut attributes = source.attributes.clone();
        if embedding_len > 0 {
            for attribute in &mut attributes {
                attribute.shift(embedding_len);
            }
        }
        *target = Some(AttributedString {
            string: appended,
            attributes,
        });
        return;
    }
    let Some(existing) = target.as_mut() else {
        return;
    };
    let separator_len = usize::from(!existing.string.is_empty());
    let offset = existing.string.len() + separator_len + embedding_len;
    if separator_len > 0 {
        existing.string.push('\n');
    }
    existing.string.push_str(&appended);
    existing
        .attributes
        .extend(source.attributes.iter().cloned().map(|mut attribute| {
            attribute.shift(offset);
            attribute
        }));
}

/// First non-empty attributed string wins (Flutter checks
/// `attributedValue.string == ''`, not null, `semantics.dart:4035-4045`).
fn merge_attributed_first(
    target: &mut Option<AttributedString>,
    source: Option<&AttributedString>,
) {
    let target_empty = target.as_ref().is_none_or(|value| value.string.is_empty());
    if target_empty && let Some(source) = source.filter(|value| !value.string.is_empty()) {
        *target = Some(source.clone());
    }
}

/// Merges the WP-28-1/SEM-04 fields following Flutter's
/// `SemanticsFlags.merge` (boolean flags OR: `true` wins) and
/// `SemanticsConfiguration.absorb` / `getSemanticsData` merge rules.
///
/// * Scalars (`identifier`, traversal ids, `sort_key`, per-action
///   hints, increased/decreased values, attributed values) are
///   first-wins.
/// * Attributed label/hint concatenate like Flutter's
///   `_concatAttributedString` (newline separator + RLE/LRE/PDF
///   direction embedding).
/// * `input_type` takes the first non-`None` value.
pub(crate) fn merge_semantics_fields(
    target: &mut SemanticsProperties,
    source: &SemanticsProperties,
) {
    // Flutter's absorb/merge sets `textDirection ??= child.textDirection`
    // before concatenating, so the effective accumulated direction is the
    // target's unless it was unset.
    let accumulated_direction = target.text_direction.or(source.text_direction);
    let appended_direction = source.text_direction;
    merge_flag(&mut target.toggled, source.toggled);
    merge_flag(&mut target.button, source.button);
    merge_flag(&mut target.header, source.header);
    merge_flag(&mut target.keyboard_key, source.keyboard_key);
    merge_flag(&mut target.image, source.image);
    merge_flag(&mut target.obscured, source.obscured);
    merge_flag(&mut target.multiline, source.multiline);
    merge_flag(&mut target.scopes_route, source.scopes_route);
    merge_flag(&mut target.names_route, source.names_route);
    merge_text(&mut target.identifier, source.identifier.as_deref());
    // Flutter's absorb: a node cannot carry both traversal identifiers,
    // so a target already marked as a traversal child does not adopt a
    // parent identifier from descendants.
    if target
        .traversal_child_identifier
        .as_deref()
        .is_none_or(str::is_empty)
    {
        merge_text(
            &mut target.traversal_parent_identifier,
            source.traversal_parent_identifier.as_deref(),
        );
    }
    merge_text(
        &mut target.traversal_child_identifier,
        source.traversal_child_identifier.as_deref(),
    );
    merge_first(&mut target.sort_key, source.sort_key.as_ref());
    merge_text(&mut target.on_tap_hint, source.on_tap_hint.as_deref());
    merge_text(
        &mut target.on_long_press_hint,
        source.on_long_press_hint.as_deref(),
    );
    merge_input_type(&mut target.input_type, source.input_type);
    merge_text(
        &mut target.increased_value,
        source.increased_value.as_deref(),
    );
    merge_text(
        &mut target.decreased_value,
        source.decreased_value.as_deref(),
    );
    merge_attributed_text(
        &mut target.attributed_label,
        source.attributed_label.as_ref(),
        accumulated_direction,
        appended_direction,
    );
    merge_attributed_first(
        &mut target.attributed_value,
        source.attributed_value.as_ref(),
    );
    merge_attributed_text(
        &mut target.attributed_hint,
        source.attributed_hint.as_ref(),
        accumulated_direction,
        appended_direction,
    );
    merge_attributed_first(
        &mut target.attributed_increased_value,
        source.attributed_increased_value.as_ref(),
    );
    merge_attributed_first(
        &mut target.attributed_decreased_value,
        source.attributed_decreased_value.as_ref(),
    );
}
