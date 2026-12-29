//! Edit state of a Material Design 3 search surface.

use bevy_ui_foundation::numeric::positive_or;
use std::cmp::Reverse;
use std::sync::Mutex;

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy_ui_foundation::text::grapheme_count;
use bevy_ui_foundation::{
    ComposingRange, TextAffinity, TextEditCore, TextSelectionPolicy, clear_ime_preedit_mirror,
    ime_mirror_composing_range, set_ime_preedit_mirror,
};
use nucleo_matcher::pattern::{AtomKind, CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::core::events::{Md3TextChanged, Md3TextSubmitted};
use crate::foundations::component_themes_more::Md3SearchViewThemeData;

use super::text_state::{
    apply_core_movement_in, clear_in, delete_in, grapheme_index_of_byte, insert_char_in,
    insert_str_in, redo_in, set_value_in, sync_core_from_fields_in, sync_fields_from_core_in,
    truncate_to_limit_in, undo_in,
};

/// Visual style of a Material Design 3 search surface.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3SearchStyle {
    /// Elevated, pill-shaped search bar on a tonal surface.
    #[default]
    Contained,
    /// Flat search bar separated from the content by a divider.
    Divided,
}

impl Md3SearchStyle {
    /// Returns `true` for [`Self::Divided`].
    #[must_use]
    pub const fn is_divided(self) -> bool {
        matches!(self, Self::Divided)
    }
}

/// Default minimum width of the search view in dp
/// (`BoxConstraints(minWidth: 360.0, ...)` of the M3 view defaults,
/// `search_anchor.dart:1962`).
pub const SEARCH_VIEW_MIN_WIDTH_DP: f32 = 360.0;

/// Default minimum height of the search view in dp
/// (`minHeight: 240.0`, `search_anchor.dart:1962`).
pub const SEARCH_VIEW_MIN_HEIGHT_DP: f32 = 240.0;

/// Height of the full-screen search view's header bar in dp
/// (`_SearchViewDefaultsM3.fullScreenBarHeight = 72.0`,
/// `search_anchor.dart:1937, 1156-1160`).
pub const SEARCH_VIEW_FULL_SCREEN_BAR_HEIGHT_DP: f32 = 72.0;

/// Minimum height of the non-full-screen search bar in dp
/// (`BoxConstraints(minHeight: 56.0)`, `search_anchor.dart:1911-1912`).
pub const SEARCH_VIEW_BAR_HEIGHT_DP: f32 = 56.0;

/// Height of the divider between the view header and the list in dp
/// (`Divider(height: 1)`, `search_anchor.dart:1110-1113`).
pub const SEARCH_VIEW_DIVIDER_HEIGHT_DP: f32 = 1.0;

/// Platform default for the full-screen search view: mobile platforms
/// (iOS/Android/Fuchsia) open full-screen, desktop platforms
/// (macOS/Linux/Windows) open as a floating view
/// (`search_anchor.dart:558-564`).
///
/// Bevy exposes no `TargetPlatform` source, so the crate resolves the
/// desktop set from the build target like the adaptive density
/// defaults; a host-reported touch profile (see
/// `Md3SearchState::resolved_full_screen`) wins over this default.
#[must_use]
pub const fn search_view_full_screen_default() -> bool {
    !cfg!(any(
        target_os = "linux",
        target_os = "macos",
        target_os = "windows"
    ))
}

/// Resolves the view's laid-out maximum width:
/// `maxWidth = min(viewMaxWidth, screen)` (`search_anchor.dart:1138`).
///
/// A non-finite or non-positive view width defers to the screen width
/// (and vice versa); two unusable inputs resolve to `0.0`.
#[must_use]
pub fn search_view_resolved_max_width_dp(view_max_width_dp: f32, screen_width_dp: f32) -> f32 {
    let view_ok = view_max_width_dp.is_finite() && view_max_width_dp > 0.0;
    let screen_ok = screen_width_dp.is_finite() && screen_width_dp > 0.0;
    match (view_ok, screen_ok) {
        (true, true) => view_max_width_dp.min(screen_width_dp),
        (true, false) => view_max_width_dp,
        (false, true) => screen_width_dp,
        (false, false) => 0.0,
    }
}

/// Resolves the effective minimum width: `min(constraint, available)`
/// (`search_anchor.dart:1104`).
///
/// A narrow screen never forces the `360 dp` floor past the available
/// width. A non-finite or non-positive available width leaves the
/// constraint untouched; a non-finite or negative constraint counts
/// as `0.0`.
#[must_use]
pub fn search_view_min_width_dp(constraint_min_width_dp: f32, available_width_dp: f32) -> f32 {
    let constraint = positive_or(constraint_min_width_dp, 0.0);
    if available_width_dp.is_finite() && available_width_dp > 0.0 {
        constraint.min(available_width_dp)
    } else {
        constraint
    }
}

/// One suggestion or result entry of a search surface.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Md3SearchItem {
    /// Primary label of the entry.
    pub label: String,
    /// Group heading; an empty string renders without a heading.
    pub group: String,
    /// Value committed when the entry is accepted. Defaults to the label.
    pub value: String,
}

impl Md3SearchItem {
    /// Creates an ungrouped entry whose committed value is the label.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        let label = label.into();
        Self {
            value: label.clone(),
            label,
            group: String::new(),
        }
    }

    /// Assigns the group heading.
    #[must_use]
    pub fn with_group(mut self, group: impl Into<String>) -> Self {
        self.group = group.into();
        self
    }

    /// Assigns the value committed when the entry is accepted.
    #[must_use]
    pub fn with_value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self
    }

    /// Returns `true` when the entry belongs to a named group.
    #[must_use]
    pub const fn is_grouped(&self) -> bool {
        !self.group.is_empty()
    }
}

/// A group heading and its matching search entries.
pub type Md3SearchGroup<'a> = (&'a str, Vec<&'a Md3SearchItem>);

/// Per-state nucleo filter cache: the compiled pattern for the last query
/// plus the stateful matcher.
///
/// The cache lives on the [`Md3SearchState`] it serves, behind a [`Mutex`]
/// because the filter methods take `&self`. One shared thread-local slot would
/// make two alternating search bars evict each other on every pass; per-state
/// caches keep their own last query instead.
///
/// The matcher (which allocates its scoring slab eagerly) is only built on the
/// first non-empty filter pass.
///
/// The cache is excluded from `Clone` (a clone starts cold) and from the
/// manual `PartialEq`/`Eq`, so state equality still compares the pub fields
/// only, exactly like the private editing core.
#[derive(Debug, Default)]
struct SearchFilterCache {
    query: String,
    pattern: Option<Pattern>,
    matcher: Option<Matcher>,
}

/// Edit and presentation state of a Material Design 3 search surface.
///
/// Editing delegates to one persistent grapheme-indexed [`TextEditCore`].
/// Before each operation the core is re-synced from the pub byte-offset
/// fields when they were written directly, with undo history preserved;
/// afterwards the fields are written back from the core.
///
/// The pub fields remain the writable surface. Like `Md3TextFieldState`,
/// they are a byte-offset adapter over the core's grapheme coordinates,
/// exposed through [`Self::cursor_grapheme`] and
/// [`Self::selection_grapheme_range`], with the same lossy
/// anchor-direction reconstruction on re-sync.
#[derive(Component, Debug, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity state; flags mirror independent Flutter properties"
)]
pub struct Md3SearchState {
    /// Contained or divided styling.
    pub style: Md3SearchStyle,
    /// Whether the search surface currently owns input focus.
    pub focused: bool,
    /// Current query text.
    pub query: String,
    /// Cursor position as a byte offset into [`Self::query`], snapped to a
    /// grapheme-cluster boundary.
    pub cursor: usize,
    /// Whether the search view (suggestions/results) is expanded.
    ///
    /// A host that sets this through `Md3Search::expanded` or
    /// [`Md3SearchState::set_expanded`] pins the view: transient focus changes
    /// (for example the gallery's `AutoFocus` moving to the native editor) must
    /// not close a view the caller deliberately opened. Flutter's
    /// `SearchAnchor` route likewise stays open until it is dismissed.
    pub expanded: bool,
    /// Whether [`Self::expanded`] was pinned by an explicit host request.
    ///
    /// Focus changes still open the view; they only close it while this flag is
    /// clear, which keeps the default `auto` behaviour of a bare `SearchBar`.
    pub expand_pinned: bool,
    /// Placeholder shown while the query is empty.
    pub placeholder: String,
    /// Suggestions shown while typing or when the query is empty.
    pub suggestions: Vec<Md3SearchItem>,
    /// Result entries shown for the current query.
    pub results: Vec<Md3SearchItem>,
    /// Selected entry inside the filtered suggestion list.
    pub selected_index: Option<usize>,
    /// Optional cap on the number of returned results.
    pub max_results: Option<usize>,
    /// Host suggestion builder (WP-26-9/MAT-20; Flutter's
    /// `SearchAnchor.suggestionsBuilder`, `search_anchor.dart:404`).
    ///
    /// When set, [`Self::filter_suggestions`] consults it instead of the
    /// internal nucleo ranking. It receives the raw query text and the full
    /// [`Self::suggestions`] list and returns the indices to show, in host
    /// order; out-of-range and duplicate indices are dropped.
    ///
    /// Flutter's builder is async and returns widgets. The Bevy equivalent is
    /// a synchronous index mapping over the crate's item type, with the host
    /// owning any async prefetch.
    pub suggestions_callback: Option<fn(&str, &[Md3SearchItem]) -> Vec<usize>>,
    /// Selected byte range `(start, end)` with `start <= end`, snapped to
    /// grapheme-cluster boundaries.
    ///
    /// Flutter's `SearchBar` is a `TextField`, so it edits a `TextSelection`
    /// (`search_anchor.dart`); the crate mirrors that contract with the same
    /// normalised byte range as `Md3TextFieldState::selection`.
    pub selection: Option<(usize, usize)>,
    /// Whether user query edits are blocked while focus, selection, and
    /// keyboard navigation stay available.
    ///
    /// Mirrors `Md3TextFieldState::read_only` and Flutter's
    /// `SearchBar`/`TextField.readOnly` semantics.
    pub read_only: bool,
    /// Hard upper bound on the number of grapheme clusters in the query.
    ///
    /// Mirrors `Md3TextFieldState::max_chars`: insertions are truncated to
    /// the remaining budget and `set_query` truncates an overlong value.
    pub max_chars: Option<usize>,
    /// Platform `IME` composition string not yet part of the query.
    ///
    /// Rendered after the query by [`Self::display_text`], exactly like
    /// `Md3TextFieldState::ime_preedit`.
    pub ime_preedit: Option<String>,
    /// Maximum suggestion-panel height in dp (WP-9, N-34; default 560,
    /// Flutter's panel has a 240 dp minimum — see the panel spawn).
    pub panel_max_height_dp: f32,
    /// Whether the view opens full-screen (`SearchAnchor.isFullScreen`,
    /// `search_anchor.dart:228`); `None` resolves the platform default
    /// (mobile full-screen, desktop floating,
    /// `search_anchor.dart:558-564`) through
    /// [`Self::resolved_full_screen`].
    pub is_full_screen: Option<bool>,
    /// Minimum view width in dp (`viewConstraints.minWidth`, M3 default
    /// `360`, `search_anchor.dart:1962`).
    pub view_min_width_dp: f32,
    /// Minimum view height in dp (`viewConstraints.minHeight`, M3
    /// default `240`, `search_anchor.dart:1962`).
    pub view_min_height_dp: f32,
    /// Resolved maximum view width in dp (`min(viewMaxWidth, screen)`,
    /// `search_anchor.dart:1138`); `None` leaves the panel at the
    /// anchor width with no px cap.
    pub view_max_width_dp: Option<f32>,
    /// Builder search-view theme stamped at spawn (WP-24-5): the
    /// effective `Md3SearchViewThemeData` (builder clone filled from
    /// `Md3Theme::search_view_theme`) the panel spawns read, so the
    /// runtime open-animation path resolves the same theme as the
    /// static spawn. `None` on builder-constructed states.
    pub view_theme_data: Option<Md3SearchViewThemeData>,
    /// Whether Left/Right arrow intents swap under RTL (visual
    /// arrows; WP-27-1/TXT-06). Default `false`: Flutter's intents
    /// are logical even in RTL; see
    /// `Md3TextFieldState::visual_arrow_swap`.
    pub visual_arrow_swap: bool,
    /// Persistent grapheme-indexed editing core (query, caret, anchor,
    /// and undo/redo history) backing every edit operation.
    pub(super) core: TextEditCore,
    /// Per-state nucleo filter cache (see [`SearchFilterCache`]); starts
    /// cold on every clone and stays out of equality.
    filter_cache: Mutex<SearchFilterCache>,
}

// Equality compares the pub fields only: the private core is derived
// editing state plus undo bookkeeping and the filter cache is derived
// matching scratch, both mirroring `Md3TextFieldState`.
#[allow(
    unpredictable_function_pointer_comparisons,
    reason = "the state equality includes the host suggestions builder's identity, like other fn-pointer builder fields in this crate"
)]
impl PartialEq for Md3SearchState {
    fn eq(&self, other: &Self) -> bool {
        self.style == other.style
            && self.focused == other.focused
            && self.query == other.query
            && self.cursor == other.cursor
            && self.expanded == other.expanded
            && self.expand_pinned == other.expand_pinned
            && self.placeholder == other.placeholder
            && self.suggestions == other.suggestions
            && self.results == other.results
            && self.selected_index == other.selected_index
            && self.max_results == other.max_results
            && self.suggestions_callback == other.suggestions_callback
            && self.selection == other.selection
            && self.read_only == other.read_only
            && self.max_chars == other.max_chars
            && self.ime_preedit == other.ime_preedit
            && self.panel_max_height_dp.to_bits() == other.panel_max_height_dp.to_bits()
            && self.is_full_screen == other.is_full_screen
            && self.view_min_width_dp.to_bits() == other.view_min_width_dp.to_bits()
            && self.view_min_height_dp.to_bits() == other.view_min_height_dp.to_bits()
            && self
                .view_max_width_dp
                .map_or(0.0f32.to_bits(), f32::to_bits)
                == other
                    .view_max_width_dp
                    .map_or(0.0f32.to_bits(), f32::to_bits)
            && self.view_max_width_dp.is_some() == other.view_max_width_dp.is_some()
            && self.view_theme_data == other.view_theme_data
            && self.visual_arrow_swap == other.visual_arrow_swap
    }
}

impl Eq for Md3SearchState {}

/// Clones every pub field plus the editing core; the filter cache starts
/// cold (a clone shares no matcher scratch with its source).
impl Clone for Md3SearchState {
    fn clone(&self) -> Self {
        Self {
            style: self.style,
            focused: self.focused,
            query: self.query.clone(),
            cursor: self.cursor,
            expanded: self.expanded,
            expand_pinned: self.expand_pinned,
            placeholder: self.placeholder.clone(),
            suggestions: self.suggestions.clone(),
            results: self.results.clone(),
            selected_index: self.selected_index,
            max_results: self.max_results,
            suggestions_callback: self.suggestions_callback,
            selection: self.selection,
            read_only: self.read_only,
            max_chars: self.max_chars,
            ime_preedit: self.ime_preedit.clone(),
            panel_max_height_dp: self.panel_max_height_dp,
            is_full_screen: self.is_full_screen,
            view_min_width_dp: self.view_min_width_dp,
            view_min_height_dp: self.view_min_height_dp,
            view_max_width_dp: self.view_max_width_dp,
            view_theme_data: self.view_theme_data.clone(),
            visual_arrow_swap: self.visual_arrow_swap,
            core: self.core.clone(),
            filter_cache: Mutex::new(SearchFilterCache::default()),
        }
    }
}

impl Md3SearchState {
    /// Creates a collapsed, empty search state.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            style: Md3SearchStyle::Contained,
            focused: false,
            query: String::new(),
            cursor: 0,
            expanded: false,
            expand_pinned: false,
            placeholder: String::new(),
            suggestions: Vec::new(),
            results: Vec::new(),
            selected_index: None,
            max_results: None,
            suggestions_callback: None,
            selection: None,
            read_only: false,
            max_chars: None,
            ime_preedit: None,
            panel_max_height_dp: 560.0,
            is_full_screen: None,
            view_min_width_dp: SEARCH_VIEW_MIN_WIDTH_DP,
            view_min_height_dp: SEARCH_VIEW_MIN_HEIGHT_DP,
            view_max_width_dp: None,
            view_theme_data: None,
            visual_arrow_swap: false,
            core: TextEditCore::new(),
            filter_cache: Mutex::new(SearchFilterCache {
                query: String::new(),
                pattern: None,
                matcher: None,
            }),
        }
    }

    /// Resolves whether the view opens full-screen for `touch_hint`:
    /// an explicit [`Self::is_full_screen`] wins, then the host touch
    /// profile (`Some(true)` = mobile/touch hosts, mirroring
    /// `Md3Theme::preferred_touch_profile`), then the platform default
    /// ([`search_view_full_screen_default`], `search_anchor.dart:558-564`).
    #[must_use]
    pub const fn resolved_full_screen(&self, touch_hint: Option<bool>) -> bool {
        match self.is_full_screen {
            Some(full_screen) => full_screen,
            None => match touch_hint {
                Some(touch) => touch,
                None => search_view_full_screen_default(),
            },
        }
    }

    /// Returns the central flag-level selection/clipboard policy for
    /// this search surface (found-text-input WP-3/T24): a search bar
    /// is never obscured or disabled at the state level (the
    /// `Md3Disabled` component gates dispatch at the system entry),
    /// so only `read_only` narrows the policy.
    #[must_use]
    pub const fn selection_policy(&self) -> TextSelectionPolicy {
        TextSelectionPolicy::new(false, self.read_only, false)
    }

    /// Returns `true` when interactive selection is allowed at all
    /// (found-text WP-3/T24; a search bar is never obscured or
    /// state-disabled, so this is always `true` — the `Md3Disabled`
    /// marker gates dispatch separately). Mirrors
    /// `Md3TextFieldState::can_select` for the pointer observers.
    #[must_use]
    pub const fn can_select(&self) -> bool {
        self.selection_policy().can_select
    }

    /// Returns `true` when [`Self::query`] is empty or whitespace only.
    #[must_use]
    pub fn is_query_empty(&self) -> bool {
        self.query.trim().is_empty()
    }

    /// Returns the number of grapheme clusters in the query.
    #[must_use]
    pub fn char_count(&self) -> usize {
        grapheme_count(&self.query)
    }

    /// Sets the grapheme limit and truncates an overlong query immediately.
    pub fn set_max_chars(&mut self, max_chars: Option<usize>) {
        self.max_chars = max_chars;
        self.truncate_to_limit();
    }

    /// Truncates the query so it satisfies [`Self::max_chars`].
    pub fn truncate_to_limit(&mut self) {
        truncate_to_limit_in(
            &mut self.core,
            &mut self.query,
            &mut self.cursor,
            &mut self.selection,
            self.max_chars,
        );
    }

    /// Replaces the query and moves the cursor to its end.
    ///
    /// The new query is truncated to [`Self::max_chars`]. Returns `None`
    /// when the query is unchanged.
    #[must_use]
    pub fn set_query(
        &mut self,
        entity: Entity,
        query: impl Into<String>,
    ) -> Option<Md3TextChanged> {
        let changed = set_value_in(
            &mut self.core,
            &mut self.query,
            &mut self.cursor,
            &mut self.selection,
            self.max_chars,
            query.into(),
        );
        if !changed {
            return None;
        }
        self.selected_index = None;
        self.clear_ime_composition();
        Some(self.changed_event(entity))
    }

    /// Sets or clears the `IME` preedit string without touching the query.
    ///
    /// Mirrors the backing core's composing state exactly like
    /// `Md3TextFieldState::set_ime_preedit` (found-text-input
    /// WP-5/T17): a non-empty preedit also records a collapsed
    /// composing range at the caret on the core.
    pub fn set_ime_preedit(&mut self, text: impl Into<String>) {
        let text = text.into();
        if text.is_empty() {
            self.clear_ime_composition();
            return;
        }
        self.sync_core_from_fields();
        self.ime_preedit = Some(text);
        let caret = self.core.cursor();
        set_ime_preedit_mirror(&mut self.core, caret);
    }

    /// Applies one `Ime::Preedit` update (found-text-input WP-5/T17);
    /// see `Md3TextFieldState::apply_ime_preedit` for the cursor
    /// contract.
    pub fn apply_ime_preedit(&mut self, text: &str, _cursor: Option<(usize, usize)>) {
        self.set_ime_preedit(text);
    }

    /// Discards the active composition (`Ime::Disabled`/cancel): the
    /// preedit mirror and the core's composing range clear.
    pub fn cancel_ime_composing(&mut self) {
        self.sync_core_from_fields();
        self.clear_ime_composition();
    }

    /// Returns the composing range in grapheme clusters (the core's
    /// collapsed range at the caret while a preedit mirror is
    /// present), else `None`; see `Md3TextFieldState::composing_range`.
    #[must_use]
    pub fn composing_range(&self) -> Option<ComposingRange> {
        ime_mirror_composing_range(
            &self.core,
            self.cursor_grapheme(),
            self.ime_preedit.is_some(),
        )
    }

    /// Clears the `IME` preedit string and the core composing range.
    pub fn clear_ime_preedit(&mut self) {
        self.clear_ime_composition();
    }

    /// Clears the preedit mirror and the core composing range
    /// together (see `Md3TextFieldState`).
    fn clear_ime_composition(&mut self) {
        self.ime_preedit = None;
        clear_ime_preedit_mirror(&mut self.core);
    }

    /// Returns `true` while an `IME` composition is in progress.
    #[must_use]
    pub const fn is_composing(&self) -> bool {
        self.ime_preedit.is_some() || self.core.is_composing()
    }

    /// Returns the query with a pending `IME` preedit appended for display.
    #[must_use]
    pub fn display_text(&self) -> String {
        self.ime_preedit.as_ref().map_or_else(
            || self.query.clone(),
            |preedit| {
                let mut text = String::with_capacity(self.query.len() + preedit.len());
                text.push_str(&self.query);
                text.push_str(preedit);
                text
            },
        )
    }

    /// Commits a platform `IME` composition string at the cursor.
    #[must_use]
    pub fn commit_ime(&mut self, entity: Entity, text: &str) -> Option<Md3TextChanged> {
        self.commit_ime_timed(entity, text, None)
    }

    /// Timed form of [`Self::commit_ime`]: `now_ms` feeds the
    /// 500 ms undo-coalescing window (WP-27-1/TXT-07).
    #[must_use]
    pub fn commit_ime_at(
        &mut self,
        entity: Entity,
        text: &str,
        now_ms: u64,
    ) -> Option<Md3TextChanged> {
        self.commit_ime_timed(entity, text, Some(now_ms))
    }

    /// Shared implementation of [`Self::commit_ime`] and
    /// [`Self::commit_ime_at`].
    fn commit_ime_timed(
        &mut self,
        entity: Entity,
        text: &str,
        now_ms: Option<u64>,
    ) -> Option<Md3TextChanged> {
        self.clear_ime_composition();
        self.insert_str_timed(entity, text, now_ms)
    }

    /// Returns `true` when [`Self::undo`] would restore a previous query.
    ///
    /// Reads the core directly: a pending field sync transfers the
    /// recorded stacks verbatim, so the answer is stable either way.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.core.can_undo()
    }

    /// Returns `true` when [`Self::redo`] would replay an undone query.
    /// See [`Self::can_undo`] for why no sync is needed for this read.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.core.can_redo()
    }

    /// Restores the query, cursor, and selection from before the last edit.
    ///
    /// Mirrors `Md3TextFieldState::undo`: every query-changing edit records
    /// one step. Returns `None` when there is nothing to undo.
    #[must_use]
    pub fn undo(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        let changed = undo_in(
            &mut self.core,
            &mut self.query,
            &mut self.cursor,
            &mut self.selection,
        );
        if !changed {
            return None;
        }
        self.selected_index = None;
        self.clear_ime_composition();
        Some(self.changed_event(entity))
    }

    /// Replays the most recently undone query edit.
    #[must_use]
    pub fn redo(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        let changed = redo_in(
            &mut self.core,
            &mut self.query,
            &mut self.cursor,
            &mut self.selection,
        );
        if !changed {
            return None;
        }
        self.selected_index = None;
        self.clear_ime_composition();
        Some(self.changed_event(entity))
    }

    /// Inserts one character at the cursor.
    ///
    /// A non-empty selection is replaced first, like Flutter's
    /// `_replaceTextAction`. Line breaks are ignored because the search bar is
    /// single-line. Returns the [`Md3TextChanged`] payload to trigger on
    /// `entity`.
    #[must_use]
    pub fn insert_char(&mut self, entity: Entity, ch: char) -> Option<Md3TextChanged> {
        self.insert_char_timed(entity, ch, None)
    }

    /// Timed form of [`Self::insert_char`]; see [`Self::commit_ime_at`].
    #[must_use]
    pub fn insert_char_at(
        &mut self,
        entity: Entity,
        ch: char,
        now_ms: u64,
    ) -> Option<Md3TextChanged> {
        self.insert_char_timed(entity, ch, Some(now_ms))
    }

    /// Shared implementation of [`Self::insert_char`] and
    /// [`Self::insert_char_at`]; line breaks are ignored.
    fn insert_char_timed(
        &mut self,
        entity: Entity,
        ch: char,
        now_ms: Option<u64>,
    ) -> Option<Md3TextChanged> {
        if matches!(ch, '\n' | '\r') {
            return None;
        }
        self.clear_ime_composition();
        let changed = insert_char_in(
            &mut self.core,
            &mut self.query,
            &mut self.cursor,
            &mut self.selection,
            self.max_chars,
            &[],
            ch,
            now_ms,
        );
        if changed {
            self.selected_index = None;
        }
        changed.then(|| self.changed_event(entity))
    }

    /// Inserts a string at the cursor, for example an `IME` commit or paste.
    ///
    /// A non-empty selection is replaced first (`PasteTextIntent`), and line
    /// breaks are removed because the search bar is single-line. Returns `None`
    /// when the text is empty and no selection was replaced.
    #[must_use]
    pub fn insert_str(&mut self, entity: Entity, text: &str) -> Option<Md3TextChanged> {
        self.insert_str_timed(entity, text, None)
    }

    /// Timed form of [`Self::insert_str`]; see [`Self::commit_ime_at`].
    #[must_use]
    pub fn insert_str_at(
        &mut self,
        entity: Entity,
        text: &str,
        now_ms: u64,
    ) -> Option<Md3TextChanged> {
        self.insert_str_timed(entity, text, Some(now_ms))
    }

    /// Shared implementation of [`Self::insert_str`] and
    /// [`Self::insert_str_at`].
    fn insert_str_timed(
        &mut self,
        entity: Entity,
        text: &str,
        now_ms: Option<u64>,
    ) -> Option<Md3TextChanged> {
        self.clear_ime_composition();
        let changed = insert_str_in(
            &mut self.core,
            &mut self.query,
            &mut self.cursor,
            &mut self.selection,
            self.max_chars,
            &[],
            text,
            false,
            now_ms,
        );
        if changed {
            self.selected_index = None;
        }
        changed.then(|| self.changed_event(entity))
    }

    /// Deletes the selection or the grapheme cluster before the cursor.
    ///
    /// Returns `None` when there is nothing to delete.
    #[must_use]
    pub fn backspace(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        self.backspace_timed(entity, None)
    }

    /// Timed form of [`Self::backspace`]; see [`Self::commit_ime_at`].
    #[must_use]
    pub fn backspace_at(&mut self, entity: Entity, now_ms: u64) -> Option<Md3TextChanged> {
        self.backspace_timed(entity, Some(now_ms))
    }

    /// Shared implementation of [`Self::backspace`] and
    /// [`Self::backspace_at`].
    fn backspace_timed(&mut self, entity: Entity, now_ms: Option<u64>) -> Option<Md3TextChanged> {
        self.clear_ime_composition();
        let deleted = delete_in(
            &mut self.core,
            &mut self.query,
            &mut self.cursor,
            &mut self.selection,
            self.max_chars,
            &[],
            true,
            false,
            now_ms,
        );
        if !deleted {
            return None;
        }
        self.selected_index = None;
        Some(self.changed_event(entity))
    }

    /// Deletes only the active selection, leaving the caret at its
    /// start (found-text-input WP-9/T28: the empty
    /// `ReplaceSelectedText` assistive-technology action). Unlike
    /// [`Self::backspace`] a collapsed caret is a no-op. Returns
    /// `None` when there is no non-empty selection.
    #[must_use]
    pub fn delete_selection(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        if self.selection.is_none_or(|(start, end)| start >= end) {
            return None;
        }
        self.clear_ime_composition();
        let deleted = delete_in(
            &mut self.core,
            &mut self.query,
            &mut self.cursor,
            &mut self.selection,
            self.max_chars,
            &[],
            true,
            false,
            None,
        );
        if !deleted {
            return None;
        }
        self.selected_index = None;
        Some(self.changed_event(entity))
    }

    /// Clears the query and the selection.
    ///
    /// Returns `None` when the query was already empty.
    #[must_use]
    pub fn clear(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        let changed = clear_in(
            &mut self.core,
            &mut self.query,
            &mut self.cursor,
            &mut self.selection,
        );
        self.clear_ime_composition();
        self.selected_index = None;
        changed.then(|| self.changed_event(entity))
    }

    /// Deletes the selection or the grapheme cluster after the cursor.
    ///
    /// This is the `Delete` counterpart of [`Self::backspace`] and matches the
    /// Flutter `EditableText` forward-delete shortcut. Returns `None` when the
    /// cursor already sits at the end of the query.
    #[must_use]
    pub fn delete_forward(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        self.delete_forward_timed(entity, None)
    }

    /// Timed form of [`Self::delete_forward`]; see
    /// [`Self::commit_ime_at`].
    #[must_use]
    pub fn delete_forward_at(&mut self, entity: Entity, now_ms: u64) -> Option<Md3TextChanged> {
        self.delete_forward_timed(entity, Some(now_ms))
    }

    /// Shared implementation of [`Self::delete_forward`] and
    /// [`Self::delete_forward_at`].
    fn delete_forward_timed(
        &mut self,
        entity: Entity,
        now_ms: Option<u64>,
    ) -> Option<Md3TextChanged> {
        self.clear_ime_composition();
        let deleted = delete_in(
            &mut self.core,
            &mut self.query,
            &mut self.cursor,
            &mut self.selection,
            self.max_chars,
            &[],
            false,
            false,
            now_ms,
        );
        if !deleted {
            return None;
        }
        self.selected_index = None;
        Some(self.changed_event(entity))
    }

    /// Moves the query cursor one grapheme cluster to the left, or collapses a
    /// selection to its start.
    pub fn move_cursor_left(&mut self) {
        apply_core_movement_in(
            &mut self.core,
            &mut self.query,
            &mut self.cursor,
            &mut self.selection,
            TextEditCore::move_left,
        );
        self.selected_index = None;
    }

    /// Moves the query cursor one grapheme cluster to the right, or collapses
    /// a selection to its end.
    pub fn move_cursor_right(&mut self) {
        apply_core_movement_in(
            &mut self.core,
            &mut self.query,
            &mut self.cursor,
            &mut self.selection,
            TextEditCore::move_right,
        );
        self.selected_index = None;
    }

    /// Moves the query cursor to the start.
    pub fn move_cursor_home(&mut self) {
        apply_core_movement_in(
            &mut self.core,
            &mut self.query,
            &mut self.cursor,
            &mut self.selection,
            TextEditCore::move_home,
        );
        self.selected_index = None;
    }

    /// Moves the query cursor to the end.
    pub fn move_cursor_end(&mut self) {
        apply_core_movement_in(
            &mut self.core,
            &mut self.query,
            &mut self.cursor,
            &mut self.selection,
            TextEditCore::move_end,
        );
        self.selected_index = None;
    }

    /// Moves the cursor to the previous word boundary
    /// (`Control+ArrowLeft`, `ExtendSelectionToNextWordBoundaryIntent`).
    pub fn move_cursor_word_left(&mut self) {
        apply_core_movement_in(
            &mut self.core,
            &mut self.query,
            &mut self.cursor,
            &mut self.selection,
            |core| core.move_word_left(false),
        );
        self.selected_index = None;
    }

    /// Moves the cursor to the next word boundary (`Control+ArrowRight`).
    pub fn move_cursor_word_right(&mut self) {
        apply_core_movement_in(
            &mut self.core,
            &mut self.query,
            &mut self.cursor,
            &mut self.selection,
            |core| core.move_word_right(false),
        );
        self.selected_index = None;
    }

    /// Returns the normalised selection range.
    #[must_use]
    pub const fn selection_range(&self) -> Option<(usize, usize)> {
        self.selection
    }

    /// Returns the selected query text, or `None` when nothing is selected.
    #[must_use]
    pub fn selected_text(&self) -> Option<&str> {
        let (start, end) = self.selection?;
        self.query.get(start..end)
    }

    /// Returns the caret position in grapheme clusters, derived
    /// from the pub byte-offset [`Self::cursor`] (the writable
    /// surface) — the search mirror of
    /// `Md3TextFieldState::cursor_grapheme`. Reads the pub fields
    /// directly, so it is correct even after direct writes the
    /// core has not synced yet.
    #[must_use]
    pub fn cursor_grapheme(&self) -> usize {
        grapheme_index_of_byte(&self.query, self.cursor)
    }

    /// Returns the selection range in grapheme clusters, derived
    /// from the pub byte-offset [`Self::selection`] exactly like
    /// [`Self::cursor_grapheme`] derives the caret. `None` when
    /// nothing is selected.
    #[must_use]
    pub fn selection_grapheme_range(&self) -> Option<(usize, usize)> {
        self.selection.map(|(start, end)| {
            (
                grapheme_index_of_byte(&self.query, start),
                grapheme_index_of_byte(&self.query, end),
            )
        })
    }

    /// Returns the caret's stored affinity (found-text WP-7/T13):
    /// the backing core's visual-side state, set by layout-aware
    /// moves and preserved by logical edits.
    #[must_use]
    pub const fn caret_affinity(&self) -> TextAffinity {
        self.core.affinity()
    }

    /// Selects everything in the query.
    pub fn select_all(&mut self) {
        self.sync_core_from_fields();
        self.core.select_all();
        self.sync_fields_from_core();
    }

    /// Places the cursor at `cursor` and clears the selection.
    pub fn set_cursor(&mut self, cursor: usize) {
        self.sync_core_from_fields();
        let grapheme = self.core.grapheme_index_of_byte(cursor);
        self.core.set_cursor(grapheme);
        self.sync_fields_from_core();
    }

    /// Selects the range between `anchor` and `focus`.
    pub fn set_selection(&mut self, anchor: usize, focus: usize) {
        self.sync_core_from_fields();
        let anchor_grapheme = self.core.grapheme_index_of_byte(anchor);
        let focus_grapheme = self.core.grapheme_index_of_byte(focus);
        self.core.set_selection(anchor_grapheme, focus_grapheme);
        self.sync_fields_from_core();
    }

    /// Selects the grapheme range between `anchor` and `focus` (the
    /// core's native coordinates; direction preserved exactly — see
    /// `Md3TextFieldState::set_selection_grapheme`).
    pub fn set_selection_grapheme(&mut self, anchor: usize, focus: usize) {
        self.sync_core_from_fields();
        self.core.set_selection(anchor, focus);
        self.sync_fields_from_core();
    }

    /// Places the caret at grapheme `grapheme` and clears the selection.
    pub fn set_cursor_grapheme(&mut self, grapheme: usize) {
        self.sync_core_from_fields();
        self.core.set_cursor(grapheme);
        self.sync_fields_from_core();
    }

    /// Places the caret at grapheme `grapheme` with `affinity` and
    /// clears the selection (found-text WP-6/T14+TXT-12): the
    /// headless pointer-press placement routes here, so a hit at a
    /// soft-wrap boundary lands upstream on the preceding line.
    pub fn set_cursor_grapheme_with_affinity(&mut self, grapheme: usize, affinity: TextAffinity) {
        self.sync_core_from_fields();
        self.core.set_cursor_with_affinity(grapheme, affinity);
        self.sync_fields_from_core();
    }

    /// Extends the selection from its anchor (or the caret when no
    /// anchor is set) to grapheme `grapheme`, stamping `affinity` on
    /// the caret in the same step (found-text WP-6/T14): the headless
    /// pointer-drag placement routes here. Like the other search
    /// extension moves it clears the suggestion highlight.
    pub fn extend_selection_to_grapheme(&mut self, grapheme: usize, affinity: TextAffinity) {
        self.sync_core_from_fields();
        let anchor = self.core.anchor().unwrap_or_else(|| self.core.cursor());
        self.core
            .set_selection_with_affinity(anchor, grapheme, affinity);
        self.sync_fields_from_core();
        self.selected_index = None;
    }

    /// Selects the word around grapheme `grapheme_idx` (double-press
    /// placement, found-text WP-6/T14; Flutter
    /// `widgets/text_selection.dart:2958-2970`).
    pub fn select_word_at(&mut self, grapheme_idx: usize) {
        self.sync_core_from_fields();
        self.core.select_word_at(grapheme_idx, false);
        self.sync_fields_from_core();
    }

    /// Selects the paragraph around grapheme `grapheme_idx`
    /// (triple-press placement, found-text WP-6/T14; Flutter
    /// `widgets/text_selection.dart:3083`). A search query is
    /// single-line, so this selects the whole query.
    pub fn select_paragraph_at(&mut self, grapheme_idx: usize) {
        self.sync_core_from_fields();
        self.core.select_paragraph_at(grapheme_idx, false);
        self.sync_fields_from_core();
    }

    /// Returns the selection anchor in grapheme clusters, derived from
    /// the pub byte-offset fields exactly like [`Self::cursor_grapheme`]
    /// derives the caret. `None` when nothing is selected.
    #[must_use]
    pub fn selection_anchor_grapheme(&self) -> Option<usize> {
        self.selection.map(|(start, end)| {
            let anchor_byte = if self.cursor >= end { start } else { end };
            grapheme_index_of_byte(&self.query, anchor_byte)
        })
    }

    /// The `(anchor, focus)` grapheme selection published to
    /// assistive technology (found-text-input WP-9/T28); see
    /// `Md3TextFieldState::a11y_text_selection_graphemes`.
    #[must_use]
    pub fn a11y_text_selection_graphemes(&self) -> (usize, usize) {
        let caret = self.cursor_grapheme();
        self.selection_anchor_grapheme()
            .map_or((caret, caret), |anchor| (anchor, caret))
    }

    /// Extends the selection one grapheme cluster to the left
    /// (`Shift+ArrowLeft`).
    pub fn extend_selection_left(&mut self) {
        apply_core_movement_in(
            &mut self.core,
            &mut self.query,
            &mut self.cursor,
            &mut self.selection,
            TextEditCore::extend_left,
        );
        self.selected_index = None;
    }

    /// Extends the selection one grapheme cluster to the right
    /// (`Shift+ArrowRight`).
    pub fn extend_selection_right(&mut self) {
        apply_core_movement_in(
            &mut self.core,
            &mut self.query,
            &mut self.cursor,
            &mut self.selection,
            TextEditCore::extend_right,
        );
        self.selected_index = None;
    }

    /// Extends the selection to the start of the query (`Shift+Home`).
    pub fn extend_selection_to_start(&mut self) {
        apply_core_movement_in(
            &mut self.core,
            &mut self.query,
            &mut self.cursor,
            &mut self.selection,
            TextEditCore::extend_home,
        );
        self.selected_index = None;
    }

    /// Extends the selection to the end of the query (`Shift+End`).
    pub fn extend_selection_to_end(&mut self) {
        apply_core_movement_in(
            &mut self.core,
            &mut self.query,
            &mut self.cursor,
            &mut self.selection,
            TextEditCore::extend_end,
        );
        self.selected_index = None;
    }

    /// Extends the selection to the previous word boundary
    /// (`Shift+Control+ArrowLeft`).
    pub fn extend_selection_word_left(&mut self) {
        apply_core_movement_in(
            &mut self.core,
            &mut self.query,
            &mut self.cursor,
            &mut self.selection,
            |core| core.move_word_left(true),
        );
        self.selected_index = None;
    }

    /// Extends the selection to the next word boundary
    /// (`Shift+Control+ArrowRight`).
    pub fn extend_selection_word_right(&mut self) {
        apply_core_movement_in(
            &mut self.core,
            &mut self.query,
            &mut self.cursor,
            &mut self.selection,
            |core| core.move_word_right(true),
        );
        self.selected_index = None;
    }

    /// Re-syncs the persistent core from the pub byte-offset fields
    /// when they were written directly, history preserved.
    pub(super) fn sync_core_from_fields(&mut self) {
        sync_core_from_fields_in(&mut self.core, &self.query, self.cursor, self.selection);
    }

    /// Writes the core's editing state back into the pub fields.
    pub(super) fn sync_fields_from_core(&mut self) {
        sync_fields_from_core_in(
            &self.core,
            &mut self.query,
            &mut self.cursor,
            &mut self.selection,
        );
    }

    /// Submits the current query and clears the selection highlight.
    #[must_use]
    pub fn submit(&mut self, entity: Entity) -> Md3TextSubmitted {
        self.clear_ime_composition();
        self.selected_index = None;
        Md3TextSubmitted {
            entity,
            value: self.query.clone(),
        }
    }

    /// Builds the [`Md3TextChanged`] payload for the current query.
    #[must_use]
    pub fn changed_event(&self, entity: Entity) -> Md3TextChanged {
        Md3TextChanged {
            entity,
            value: self.query.clone(),
        }
    }

    /// Sets the expanded state and returns whether it changed.
    ///
    /// This is the explicit host control: it pins the view so a later focus
    /// change cannot collapse it. Use [`Self::set_focused`] for the transient
    /// focus-driven behaviour.
    #[must_use]
    pub const fn set_expanded(&mut self, expanded: bool) -> bool {
        self.expand_pinned = expanded;
        self.apply_expanded(expanded)
    }

    /// Toggles the expanded state and returns the new state.
    ///
    /// Like [`Self::set_expanded`], the explicit request pins the view.
    #[must_use]
    pub const fn toggle_expanded(&mut self) -> bool {
        self.expanded.toggle();
        self.expand_pinned = self.expanded;
        self.expanded
    }

    /// Opens the search view (WP-26-9/MAT-20; Flutter
    /// `SearchController.openView()`, `search_anchor.dart:1349`).
    ///
    /// Thin alias of `set_expanded(true)`: the view is
    /// pinned open, so a later focus loss cannot collapse it.
    /// Returns whether the expanded state changed.
    #[must_use]
    pub const fn open_view(&mut self) -> bool {
        self.set_expanded(true)
    }

    /// Closes the search view (WP-26-9/MAT-20; Flutter
    /// `SearchController.closeView()`, `search_anchor.dart:1358`).
    ///
    /// Thin alias of `set_expanded(false)`. Returns
    /// whether the expanded state changed.
    #[must_use]
    pub const fn close_view(&mut self) -> bool {
        self.set_expanded(false)
    }

    /// Closes the search view, optionally adopting `selected_text`
    /// as the query first (WP-26-9/MAT-20; Flutter
    /// `SearchController.closeView(selectedText)`).
    ///
    /// Returns the [`Md3TextChanged`] payload to trigger on
    /// `entity` when the text was adopted and changed.
    pub fn close_view_with_selected_text(
        &mut self,
        entity: Entity,
        selected_text: Option<&str>,
    ) -> Option<Md3TextChanged> {
        let changed = selected_text.and_then(|text| self.set_query(entity, text));
        let _ = self.set_expanded(false);
        changed
    }

    /// Applies the expanded state without touching [`Self::expand_pinned`]:
    /// the transient tap/typing-driven open and close path (Flutter's
    /// `SearchController.openView`/`closeView` without pinning).
    pub const fn apply_expanded(&mut self, expanded: bool) -> bool {
        if self.expanded == expanded {
            return false;
        }
        self.expanded = expanded;
        true
    }

    /// Applies focus: blurring closes the view unless it was explicitly
    /// pinned open. Focusing alone does not open the view — Flutter
    /// opens it on tap (`SearchBar.onTap` → `SearchController.openView`)
    /// or on typing (`onChanged`), never on keyboard focus alone
    /// (`search_anchor.dart:1406-1413`).
    ///
    /// Returns whether the expanded state changed.
    pub const fn set_focused(&mut self, focused: bool) -> bool {
        self.focused = focused;
        if focused || self.expand_pinned {
            false
        } else {
            self.apply_expanded(false)
        }
    }

    /// Returns all suggestions matching the current query, best match first.
    ///
    /// Matching is fuzzy and case-insensitive, label first, then value, then
    /// group heading (see the `filter_items` helper). An empty or
    /// whitespace-only query returns every suggestion in its original order.
    ///
    /// When [`Self::suggestions_callback`] is set (WP-26-9/MAT-20), the host
    /// builder replaces the nucleo ranking entirely: it receives the raw query
    /// and the full suggestion list, and its returned indices select the
    /// entries shown, in host order, with out-of-range and duplicate indices
    /// dropped.
    ///
    /// Grouping and the render-path cap in `search_view_slots` still apply
    /// after it.
    #[must_use]
    pub fn filter_suggestions(&self) -> Vec<&Md3SearchItem> {
        if let Some(callback) = self.suggestions_callback {
            let mut shown: Vec<&Md3SearchItem> = Vec::new();
            for index in callback(&self.query, &self.suggestions) {
                if let Some(item) = self.suggestions.get(index)
                    && !shown.iter().any(|existing| std::ptr::eq(*existing, item))
                {
                    shown.push(item);
                }
            }
            return shown;
        }
        self.filter_items(&self.suggestions, self.query.trim())
    }

    /// Returns all results matching the current query, best match first,
    /// capped by `max_results` after ranking.
    #[must_use]
    pub fn filtered_results(&self) -> Vec<&Md3SearchItem> {
        let items = self.filter_items(&self.results, self.query.trim());
        match self.max_results {
            Some(max) => items.into_iter().take(max).collect(),
            None => items,
        }
    }

    /// Returns the matching suggestions grouped by their heading.
    ///
    /// Items are ranked globally first (see the `filter_items` helper).
    /// Groups then keep the order in which they first appear in that ranked
    /// list, and entries within a group keep ranked order.
    ///
    /// With an empty query the ranking is the original [`Self::suggestions`]
    /// order, so groups appear in first-seen order as before. Entries without
    /// a heading are collected under the empty group name.
    #[must_use]
    pub fn grouped_suggestions(&self) -> Vec<Md3SearchGroup<'_>> {
        Self::group_items(self.filter_suggestions())
    }

    /// Returns the matching results grouped by their heading, capped by
    /// [`Self::max_results`] after ranking.
    #[must_use]
    pub fn grouped_results(&self) -> Vec<Md3SearchGroup<'_>> {
        Self::group_items(self.filtered_results())
    }

    /// Selects the next entry of `count` and returns the new index.
    pub fn select_next(&mut self, count: usize) -> Option<usize> {
        if count == 0 {
            self.selected_index = None;
            return None;
        }
        let next = self.selected_index.map_or(0, |index| (index + 1) % count);
        self.selected_index = Some(next);
        Some(next)
    }

    /// Selects the previous entry of `count` and returns the new index.
    pub fn select_previous(&mut self, count: usize) -> Option<usize> {
        if count == 0 {
            self.selected_index = None;
            return None;
        }
        let previous = self
            .selected_index
            .map_or(count - 1, |index| (index + count - 1) % count);
        self.selected_index = Some(previous);
        Some(previous)
    }

    /// Returns the value of the selected entry of `items`.
    #[must_use]
    pub fn selected_value<'b>(&self, items: &[&'b Md3SearchItem]) -> Option<&'b str> {
        let index = self.selected_index?;
        items.get(index).map(|item| item.value.as_str())
    }

    /// Filters `items` against `query` with fuzzy subsequence matching.
    ///
    /// Matching delegates to `nucleo-matcher`, label first, then the committed
    /// [`Md3SearchItem::value`], then the [`Md3SearchItem::group`] heading. An
    /// item keeps the best tier it matches, tiers rank above nucleo scores, and
    /// within a tier matches rank by nucleo score: prefix, contiguous, and
    /// word/camel-case boundary matches score highest.
    ///
    /// The trimmed query must appear in the matched text as a case-insensitive
    /// subsequence (characters in order, gaps allowed), so `"fb"` matches
    /// `"FooBar"` where a substring check did not. The sort is stable, so equal
    /// keys keep the original item order.
    ///
    /// Callers apply [`Self::max_results`] only after this ranking, so a cap
    /// keeps the best-ranked entries.
    ///
    /// The pattern is built with [`Pattern::new`] rather than
    /// [`Pattern::parse`]: a typed query is plain text, so `^`, `$`, `!`, and
    /// `'` carry no nucleo special syntax and match literally (whitespace still
    /// splits the query into independently matched words).
    ///
    /// [`Config::DEFAULT`] is used as-is; [`Config::match_paths`] bonuses
    /// target file paths, not the plain-text labels matched here. An empty or
    /// whitespace-only query returns every item unranked, in original order.
    ///
    /// The stateful `Matcher` (which caches its scoring matrix and allocates
    /// eagerly) and the compiled `Pattern` are reused across calls through this
    /// state's own cache (see [`SearchFilterCache`]), keyed by the query text.
    ///
    /// Only the pattern and matcher are cached, never a filtered result list,
    /// so the `max_results` cap in [`Self::filtered_results`] still applies
    /// after ranking on every call, and suggestion/result passes over the same
    /// query share the one compiled pattern.
    #[allow(
        clippy::significant_drop_tightening,
        reason = "pattern and matcher borrow disjoint fields of the guarded cache, so the lock must live across scoring; the scoped block still drops it before sorting"
    )]
    fn filter_items<'a>(&self, items: &'a [Md3SearchItem], query: &str) -> Vec<&'a Md3SearchItem> {
        let query = query.trim();
        if query.is_empty() {
            return items.iter().collect();
        }
        // The cache lock only covers pattern compilation and scoring; it
        // drops with this block, before the ranking sort below.
        let mut scored: Vec<(u8, u32, &'a Md3SearchItem)> = {
            let mut cache = self
                .filter_cache
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if cache.query != query {
                query.clone_into(&mut cache.query);
                cache.pattern = Some(Pattern::new(
                    query,
                    CaseMatching::Ignore,
                    Normalization::Smart,
                    AtomKind::Fuzzy,
                ));
            }
            if cache.matcher.is_none() {
                cache.matcher = Some(Matcher::new(Config::DEFAULT));
            }
            let SearchFilterCache {
                pattern, matcher, ..
            } = &mut *cache;
            let (Some(pattern), Some(matcher)) = (pattern.as_ref(), matcher.as_mut()) else {
                return items.iter().collect();
            };
            if pattern.atoms.is_empty() {
                return items.iter().collect();
            }
            let mut buf = Vec::new();
            items
                .iter()
                .filter_map(|item| {
                    if let Some(score) =
                        pattern.score(Utf32Str::new(&item.label, &mut buf), matcher)
                    {
                        return Some((2, score, item));
                    }
                    if item.value != item.label
                        && let Some(score) =
                            pattern.score(Utf32Str::new(&item.value, &mut buf), matcher)
                    {
                        return Some((1, score, item));
                    }
                    if !item.group.is_empty()
                        && let Some(score) =
                            pattern.score(Utf32Str::new(&item.group, &mut buf), matcher)
                    {
                        return Some((0, score, item));
                    }
                    None
                })
                .collect()
        };
        // `sort_by_key` is stable: equal keys keep the original order.
        scored.sort_by_key(|(tier, score, _)| (Reverse(*tier), Reverse(*score)));
        scored.into_iter().map(|(_, _, item)| item).collect()
    }

    /// Groups matching entries by heading, preserving the order in which
    /// groups first appear in `items` (the ranked match list).
    pub(super) fn group_items(items: Vec<&Md3SearchItem>) -> Vec<Md3SearchGroup<'_>> {
        let mut groups: Vec<Md3SearchGroup<'_>> = Vec::new();
        for item in items {
            if let Some(group) = groups
                .iter_mut()
                .find(|group| group.0 == item.group.as_str())
            {
                group.1.push(item);
            } else {
                groups.push((item.group.as_str(), vec![item]));
            }
        }
        groups
    }
}
#[cfg(test)]
mod tests {
    use std::assert_matches;

    use crate::components::text_inputs::{Md3Search, Md3SearchItem, Md3SearchState};

    fn labels<'a>(items: &[&'a Md3SearchItem]) -> Vec<&'a str> {
        items.iter().map(|item| item.label.as_str()).collect()
    }
    #[test]
    fn search_filters_case_insensitively() {
        let suggestions = [
            Md3SearchItem::new("Documents").with_group("Files"),
            Md3SearchItem::new("Downloads").with_group("Files"),
            Md3SearchItem::new("Photos").with_group("Media"),
            Md3SearchItem::new("Music").with_group("Files"),
        ];
        let state = Md3Search::new()
            .query("DO")
            .suggestions(suggestions.clone())
            .build();

        let matches = state.filter_suggestions();
        assert_eq!(matches.len(), 2);
        assert_eq!(matches[0].label, "Documents");
        assert_eq!(matches[1].label, "Downloads");

        let empty = Md3Search::new()
            .query("   ")
            .suggestions(suggestions)
            .build();
        assert_eq!(empty.filter_suggestions().len(), 4);
        assert!(empty.is_query_empty());
    }

    #[test]
    fn search_fuzzy_matches_noncontiguous_subsequences() {
        // `fb` is not a substring of any label, but is a subsequence of all
        // but one; the camel-case boundary in `FooBar` outranks the others.
        let state = Md3Search::new()
            .query("FB")
            .suggestions([
                Md3SearchItem::new("Fxb"),
                Md3SearchItem::new("other"),
                Md3SearchItem::new("foobar"),
                Md3SearchItem::new("FooBar"),
            ])
            .build();
        assert_eq!(
            labels(&state.filter_suggestions()),
            ["FooBar", "Fxb", "foobar"]
        );
    }

    #[test]
    fn search_ranks_contiguous_matches_first_and_keeps_ties_stable() {
        let state = Md3Search::new()
            .query("abc")
            .suggestions([
                Md3SearchItem::new("xaxbxc"),
                Md3SearchItem::new("aXbXc"),
                Md3SearchItem::new("abc"),
                Md3SearchItem::new("xabc"),
            ])
            .build();
        assert_eq!(
            labels(&state.filter_suggestions()),
            ["abc", "aXbXc", "xabc", "xaxbxc"]
        );

        // `Documents` and `Downloads` score equally for `do`; the stable
        // sort keeps whichever came first in the input.
        let reversed = Md3Search::new()
            .query("do")
            .suggestions([
                Md3SearchItem::new("Downloads"),
                Md3SearchItem::new("Documents"),
            ])
            .build();
        assert_eq!(
            labels(&reversed.filter_suggestions()),
            ["Downloads", "Documents"]
        );
    }

    #[test]
    fn search_empty_query_returns_everything_unranked() {
        let state = Md3Search::new()
            .query("   ")
            .suggestions([
                Md3SearchItem::new("Zebra"),
                Md3SearchItem::new("apple"),
                Md3SearchItem::new("Mango"),
            ])
            .build();
        assert_eq!(
            labels(&state.filter_suggestions()),
            ["Zebra", "apple", "Mango"]
        );
    }

    #[test]
    fn search_without_matches_returns_empty() {
        let state = Md3Search::new()
            .query("zzz")
            .suggestions([
                Md3SearchItem::new("Documents"),
                Md3SearchItem::new("Photos"),
            ])
            .build();
        assert_matches!(state.filter_suggestions().as_slice(), []);
        assert_matches!(state.grouped_suggestions().as_slice(), []);
    }

    #[test]
    fn search_treats_pattern_special_characters_literally() {
        // `Pattern::new` (not `parse`): `$`/`^` in a typed query are literal
        // characters, not postfix/prefix operators.
        let dollars = Md3Search::new()
            .query("$100")
            .suggestions([
                Md3SearchItem::new("100 dollars"),
                Md3SearchItem::new("$100 bill"),
                Md3SearchItem::new("cost $100"),
            ])
            .build();
        assert_eq!(
            labels(&dollars.filter_suggestions()),
            ["$100 bill", "cost $100"]
        );

        let carets = Md3Search::new()
            .query("^foo")
            .suggestions([Md3SearchItem::new("foobar"), Md3SearchItem::new("^foo bar")])
            .build();
        assert_eq!(labels(&carets.filter_suggestions()), ["^foo bar"]);
    }

    #[test]
    fn search_max_results_caps_after_ranking() {
        // Only `abc` is a substring match, so a substring filter capped at
        // two could return one entry; fuzzy ranking keeps the two best.
        let state = Md3Search::new()
            .query("abc")
            .results([
                Md3SearchItem::new("xaxbxc"),
                Md3SearchItem::new("aXbXc"),
                Md3SearchItem::new("abc"),
            ])
            .max_results(2)
            .build();
        assert_eq!(labels(&state.filtered_results()), ["abc", "aXbXc"]);
    }

    #[test]
    fn search_groups_follow_ranked_order() {
        let state = Md3Search::new()
            .query("abc")
            .suggestions([
                Md3SearchItem::new("xaxbxc").with_group("Scattered"),
                Md3SearchItem::new("abc").with_group("Exact"),
                Md3SearchItem::new("aXbXc").with_group("Scattered"),
            ])
            .build();
        let groups = state.grouped_suggestions();
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].0, "Exact");
        assert_eq!(labels(&groups[0].1), ["abc"]);
        assert_eq!(groups[1].0, "Scattered");
        assert_eq!(labels(&groups[1].1), ["aXbXc", "xaxbxc"]);
    }

    #[test]
    fn search_groups_suggestions_in_first_seen_order() {
        let state = Md3Search::new()
            .suggestions([
                Md3SearchItem::new("Documents").with_group("Files"),
                Md3SearchItem::new("Photos").with_group("Media"),
                Md3SearchItem::new("Downloads").with_group("Files"),
                Md3SearchItem::new("Music").with_group("Files"),
                Md3SearchItem::new("Archive"),
            ])
            .build();

        let groups = state.grouped_suggestions();
        assert_eq!(groups.len(), 3);
        assert_eq!(groups[0].0, "Files");
        assert_eq!(groups[0].1.len(), 3);
        assert_eq!(groups[1].0, "Media");
        assert_eq!(groups[1].1.len(), 1);
        assert_eq!(groups[2].0, "");
        assert_eq!(groups[2].1.len(), 1);
        assert!(!groups[2].1[0].is_grouped());
    }

    #[test]
    fn search_results_respect_the_result_cap() {
        let state = Md3Search::new()
            .results([
                Md3SearchItem::new("A").with_group("Letters"),
                Md3SearchItem::new("B").with_group("Letters"),
                Md3SearchItem::new("C").with_group("Letters"),
            ])
            .max_results(2)
            .build();
        assert_eq!(state.filtered_results().len(), 2);
        assert_eq!(state.grouped_results().len(), 1);
        assert_eq!(state.grouped_results()[0].1.len(), 2);

        let item = Md3SearchItem::new("Visible");
        assert_eq!(item.value, "Visible");
        assert_eq!(item.with_value("id-1").value, "id-1");
    }

    #[test]
    fn search_focus_alone_does_not_expand_but_blur_collapses() {
        let mut state = Md3SearchState::new();
        assert!(!state.expanded);
        // Focus alone never opens (Flutter opens on tap/typing only).
        assert!(!state.set_focused(true));
        assert!(!state.expanded);
        assert!(state.apply_expanded(true));
        assert!(state.expanded);
        assert!(state.set_focused(false));
        assert!(!state.expanded);

        assert!(state.toggle_expanded());
        assert!(state.expanded);
        assert!(!state.set_expanded(true));
        assert!(state.set_expanded(false));
    }

    #[test]
    fn search_cursor_and_deletion_use_grapheme_clusters() {
        use bevy::ecs::entity::Entity;

        let entity = Entity::PLACEHOLDER;
        let mut state = Md3Search::new().query("a👨‍👩‍👦🇫🇷e\u{301}").build();
        // Boundaries: `a`(0..1), family(1..19), flag(19..27), `e`+mark(27..30).
        assert_eq!(state.cursor, 30);
        state.move_cursor_left();
        assert_eq!(state.cursor, 27);
        state.move_cursor_left();
        assert_eq!(state.cursor, 19);
        state.move_cursor_right();
        assert_eq!(state.cursor, 27);

        assert!(state.backspace(entity).is_some());
        assert_eq!(state.query, "a👨‍👩‍👦e\u{301}");
        assert_eq!(state.cursor, 19);
        assert!(state.delete_forward(entity).is_some());
        assert_eq!(state.query, "a👨‍👩‍👦");

        state.set_cursor(2);
        assert_eq!(
            state.cursor, 1,
            "interior offsets snap to the cluster start"
        );
        state.extend_selection_right();
        assert_eq!(state.selected_text(), Some("👨‍👩‍👦"));
    }

    #[test]
    fn search_grapheme_accessors_translate_the_byte_pub_fields() {
        // Mirror of the `Md3TextFieldState` accessors: byte pub
        // fields stay writable, the accessors report the backing
        // core's cluster coordinates (combining sequence = one).
        let mut state = Md3Search::new().query("e\u{301}x").build();
        assert_eq!(state.cursor_grapheme(), 2, "caret byte 4 is cluster 2");
        state.set_selection(3, 4);
        assert_eq!(
            state.selection_grapheme_range(),
            Some((1, 2)),
            "bytes 3..4 cover the second cluster only"
        );
        state.cursor = 0;
        state.selection = None;
        assert_eq!(state.cursor_grapheme(), 0);
        assert_eq!(state.selection_grapheme_range(), None);
    }

    #[test]
    fn search_matches_value_after_label() {
        // `r8` only appears in the committed value, so it ranks below every
        // label match even with a better fuzzy score.
        let state = Md3Search::new()
            .query("r8")
            .suggestions([
                Md3SearchItem::new("Route 8"),
                Md3SearchItem::new("Documents").with_value("r8"),
            ])
            .build();
        let matches = state.filter_suggestions();
        assert_eq!(matches.len(), 2);
        assert_eq!(matches[0].label, "Route 8");
        assert_eq!(matches[1].label, "Documents");
    }

    #[test]
    fn search_max_chars_ime_and_undo() {
        use bevy::ecs::entity::Entity;

        let entity = Entity::PLACEHOLDER;
        let mut state = Md3SearchState::new();
        state.set_max_chars(Some(3));
        assert!(state.insert_str(entity, "abcdef").is_some());
        assert_eq!(state.query, "abc");
        assert!(state.insert_char(entity, 'd').is_none());

        state.set_ime_preedit("に");
        assert!(state.is_composing());
        assert_eq!(state.display_text(), "abcに");
        assert!(state.commit_ime(entity, "x").is_none(), "at the limit");
        assert!(!state.is_composing());

        assert!(state.can_undo());
        assert!(state.undo(entity).is_some());
        assert_eq!(state.query, "");
        assert!(state.can_redo());
        assert!(state.redo(entity).is_some());
        assert_eq!(state.query, "abc");
    }

    #[test]
    fn search_undo_survives_external_pub_field_write() {
        use bevy::ecs::entity::Entity;

        let entity = Entity::PLACEHOLDER;
        let mut state = Md3Search::new().query("ab").build();
        assert!(state.insert_char(entity, 'c').is_some());
        assert!(state.insert_char(entity, 'd').is_some());
        assert_eq!(state.query, "abcd");
        state.selected_index = Some(1);

        // Direct pub writes re-base the core on the next mutator
        // while preserving the recorded history.
        state.query = "wxyz".to_owned();
        state.cursor = 3;
        state.selection = Some((1, 3));
        assert!(state.can_undo(), "history survives diverged fields");

        assert!(state.backspace(entity).is_some());
        assert_eq!(state.query, "wz");
        assert_eq!(state.selected_index, None);
        assert!(state.undo(entity).is_some());
        assert_eq!(state.query, "wxyz");
        assert_eq!(state.selection, Some((1, 3)));
        assert!(state.undo(entity).is_some());
        assert_eq!(state.query, "ab", "pre-burst snapshot: `c`/`d` coalesced");
        assert_eq!(state.cursor, 2);
    }

    #[test]
    fn search_selection_wraps() {
        let mut state = Md3SearchState::new();
        assert_eq!(state.select_next(3), Some(0));
        assert_eq!(state.select_next(3), Some(1));
        assert_eq!(state.select_previous(3), Some(0));
        assert_eq!(state.select_previous(3), Some(2));
        assert_eq!(state.select_next(0), None);
        assert_eq!(state.selected_index, None);
    }

    #[test]
    fn search_filter_caches_are_per_state_and_survive_alternation() {
        // Two search bars with different queries, filtered in alternation
        // (A-B-A-B): with the former single thread-local slot every pass
        // would evict the other bar's compiled pattern. Each state must
        // keep its own last query — the pattern is only rebuilt when the
        // cached query differs, so a retained query after the other bar's
        // pass is the no-recompute evidence available without instrumenting
        // the matcher — and both keep returning correct matches.
        let a = Md3Search::new()
            .query("do")
            .suggestions([
                Md3SearchItem::new("Documents"),
                Md3SearchItem::new("Photos"),
            ])
            .build();
        let b = Md3Search::new()
            .query("ph")
            .suggestions([
                Md3SearchItem::new("Documents"),
                Md3SearchItem::new("Photos"),
            ])
            .build();

        let cached_query = |state: &Md3SearchState| {
            state
                .filter_cache
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .query
                .clone()
        };

        assert_eq!(labels(&a.filter_suggestions()), ["Documents"]);
        assert_eq!(cached_query(&a), "do");
        assert_eq!(labels(&b.filter_suggestions()), ["Photos"]);
        assert_eq!(cached_query(&b), "ph");
        // B's pass must not have evicted A's cache.
        assert_eq!(cached_query(&a), "do");

        // Alternating again: results stay correct and neither cache moved.
        assert_eq!(labels(&a.filter_suggestions()), ["Documents"]);
        assert_eq!(labels(&b.filter_suggestions()), ["Photos"]);
        assert_eq!(cached_query(&a), "do");
        assert_eq!(cached_query(&b), "ph");
    }
}
