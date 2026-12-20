part of '../main.dart';

class _TextInputSection extends StatelessWidget {
  const _TextInputSection();

  @override
  Widget build(BuildContext context) {
    const flow = _SectionFlow(
      children: [
        _TextFieldVariantSection(title: 'Text Inputs', filled: true),
        SizedBox(height: 16),
        _TextFieldVariantSection(
          title: 'Text Fields – Outlined',
          filled: false,
        ),
        SizedBox(height: 16),
        _CharacterCounterSection(),
        SizedBox(height: 16),
        _SearchBarSection(),
        SizedBox(height: 16),
        _SearchViewSection(),
      ],
    );
    return _withGalleryMotion(context, flow);
  }
}

/// Whether the gallery's reduced-motion switch (or the platform) asks for the
/// end state instead of a transition.
///
/// `GalleryApp.initialReducedMotion` only reaches the primitives catalog
/// (`main.dart:510-521`); the component sections read the same flag through the
/// app state so their implicit animations honour it too.
bool _galleryReducedMotion(BuildContext context) {
  final gallery = context.findAncestorStateOfType<_GalleryAppState>();
  final flag = gallery?._reducedMotion ?? false;
  return flag || MediaQuery.maybeOf(context)?.disableAnimations == true;
}

/// Whether `title` should own the initial focus for the clear-action demo.
///
/// Mirrors `autofocus_clear_action` in the Rust gallery. Flutter's
/// `EditableText` scrolls a focused field into view, so only a section-filtered
/// capture focuses its short clear demo (the counter or the search-view bar);
/// the unfiltered gallery and the long field sections stay at offset 0.
bool _autofocusSection(String title) {
  final filter = gallerySectionFilter;
  return filter != null && filter == title;
}

/// Mirrors the gallery flag into [MediaQueryData.disableAnimations] for the
/// section, so framework-owned implicit animations (label colour, hint fade)
/// collapse the same way explicit ones do.
Widget _withGalleryMotion(BuildContext context, Widget child) {
  if (!_galleryReducedMotion(context)) {
    return child;
  }
  return MediaQuery(
    data: MediaQuery.of(context).copyWith(disableAnimations: true),
    child: child,
  );
}

/// Caption with the Bevy column's 10 px gap above and below, so the subgroup
/// spacing matches the Rust gallery.
class _FieldCaption extends StatelessWidget {
  const _FieldCaption(
    this.text, {
    this.first = false,
    this.tightBottom = false,
  });

  final String text;
  final bool first;

  /// Drops the 10 px of bottom padding when another caption follows directly.
  /// The Rust column uses a 10 px row gap between every pair of rows, so two
  /// captions must not double the gap here.
  final bool tightBottom;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final caption = Text(
      text,
      style: TextStyle(
        fontSize: 11,
        // Bevy rounds 11 px * 1.2 up to a 14 px line box; the inherited
        // Material line height would inflate it by ~2 px.
        height: 14 / 11,
        color: scheme.onSurfaceVariant,
      ),
    );
    if (first) {
      // Flutter's 20 px section title line box is ~5 px taller than Bevy's, so
      // the content below it starts 5 px too low. Trim that offset from the
      // first caption: the transform pulls the ink up to Bevy's row (the
      // remaining 1 px is Inter's ink offset) while the smaller bottom padding
      // removes the 5 px of layout height, putting every following row back on
      // the Rust raster and making the section exactly as tall as Bevy's.
      return Transform.translate(
        offset: const Offset(0, -6),
        child: Padding(
          padding: const EdgeInsets.only(bottom: 5),
          child: caption,
        ),
      );
    }
    // Inter draws its ink 1 px lower than Roboto inside the 14 px line box;
    // the asymmetric padding keeps the block height while aligning the ink.
    return Padding(
      padding: EdgeInsets.only(top: 9, bottom: tightBottom ? 1 : 11),
      child: caption,
    );
  }
}

/// Filled or outlined text fields: label, placeholder, supporting text,
/// prefix/suffix, error, disabled, read-only, the focus-gated clear action, and
/// the selection toolbar.
class _TextFieldVariantSection extends StatelessWidget {
  const _TextFieldVariantSection({required this.title, required this.filled});

  final String title;
  final bool filled;

  @override
  Widget build(BuildContext context) {
    final outlined = !filled;
    return _Section(
      title: title,
      children: [
        const _FieldCaption('Label and placeholder', first: true),
        _TextFieldPreview(
          label: 'Name',
          placeholder: 'Ada Lovelace',
          outlined: outlined,
        ),
        const _FieldCaption('Supporting text'),
        _TextFieldPreview(
          label: 'Email',
          initialValue: 'ada@example.com',
          supportingText: 'We will never share it',
          outlined: outlined,
        ),
        const _FieldCaption('Prefix and suffix'),
        _TextFieldPreview(
          label: 'Price',
          initialValue: '12.00',
          prefix: r'$',
          suffix: 'USD',
          outlined: outlined,
        ),
        const _FieldCaption('Error'),
        _TextFieldPreview(
          label: 'Email',
          initialValue: 'ada@',
          errorText: 'Enter a valid email',
          // A real `errorText`: correcting the address removes the message and
          // the framework clears the error styling/semantics with it.
          errorWhen: _isIncompleteEmail,
          outlined: outlined,
        ),
        const _FieldCaption('Disabled'),
        _TextFieldPreview(
          label: 'Email',
          initialValue: 'ada@example.com',
          outlined: outlined,
          disabled: true,
        ),
        // Wave-7 additions, appended after the original five so the existing
        // captions, values, and measured heights stay untouched.
        const _FieldCaption('Read-only'),
        _TextFieldPreview(
          label: 'Email',
          initialValue: 'ada@example.com',
          supportingText: 'Read-only · copy and select still work',
          outlined: outlined,
          readOnly: true,
        ),
        const _FieldCaption('Multiline – single-line shell', tightBottom: true),
        const _FieldCaption('Trailing clear action'),
        _TextFieldPreview(
          label: 'Search term',
          initialValue: 'haystack',
          supportingText: 'Clear keeps the focus',
          outlined: outlined,
          clearButton: true,
        ),
        if (filled) ...[
          const _FieldCaption('Selection toolbar'),
          const _SelectionToolbarPreview(),
        ],
      ],
    );
  }
}

/// `ada@` is incomplete, `ada@example.com` is not.
bool _isIncompleteEmail(String value) {
  final at = value.indexOf('@');
  return at < 0 || !value.substring(at + 1).contains('.');
}

/// The 24 dp trailing action the crate renders for `clear_button(true)`.
///
/// A `TextField` has no built-in clear affordance, so the gallery composes the
/// same 24 x 24 target with the crate's 12 px `✕` glyph. The surrounding
/// `suffixIconConstraints` keep Material's 48 dp minimum from changing the
/// measured row.
class _ClearAction extends StatelessWidget {
  const _ClearAction({super.key, required this.onPressed});

  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Tooltip(
      message: 'Clear',
      child: Semantics(
        button: true,
        label: 'Clear',
        child: InkResponse(
          onTap: onPressed,
          radius: 12,
          child: SizedBox(
            width: 24,
            height: 24,
            child: Center(
              child: Text(
                '✕',
                style: TextStyle(
                  fontSize: 12,
                  height: 1,
                  color: scheme.onSurfaceVariant,
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Material selection toolbar preview.
///
/// `Md3TextSelectionToolbar` spawns a 44 dp pill with a 22 dp radius, a
/// `surface` fill, elevation 1, and real buttons for Cut/Copy/Paste/Select all.
/// Flutter's `_TextSelectionToolbarContainer` is private, so the pill is
/// rebuilt from public Material pieces while the buttons stay the real
/// [TextSelectionToolbarTextButton]s (44 dp by the height constraint, outer
/// padding 14.5 dp, inner 9.5 dp).
class _SelectionToolbarPreview extends StatefulWidget {
  const _SelectionToolbarPreview();

  @override
  State<_SelectionToolbarPreview> createState() =>
      _SelectionToolbarPreviewState();
}

class _SelectionToolbarPreviewState extends State<_SelectionToolbarPreview> {
  int? _lastAction;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final localizations = MaterialLocalizations.of(context);
    final labels = <String>[
      localizations.cutButtonLabel,
      localizations.copyButtonLabel,
      localizations.pasteButtonLabel,
      localizations.selectAllButtonLabel,
    ];
    return Semantics(
      container: true,
      label: _lastAction == null
          ? 'Text selection'
          : 'Text selection · ${labels[_lastAction!]} requested',
      child: Material(
        key: const ValueKey('selection-toolbar'),
        type: MaterialType.card,
        elevation: 1,
        color: scheme.surface,
        borderRadius: const BorderRadius.all(Radius.circular(22)),
        clipBehavior: Clip.antiAlias,
        child: SizedBox(
          height: 44,
          // The four real toolbar actions need ~394 dp with the wide test font.
          // In the narrow two-column raster (720 px preset) a section card only
          // offers ~334 dp, so scale the intrinsic row down instead of letting
          // the `Row` overflow. On desktop/tablet widths it stays at 1:1.
          child: FittedBox(
            fit: BoxFit.scaleDown,
            alignment: AlignmentDirectional.centerStart,
            child: SizedBox(
              height: 44,
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  for (var index = 0; index < labels.length; index++)
                    TextSelectionToolbarTextButton(
                      key: ValueKey('selection-action-$index'),
                      padding: TextSelectionToolbarTextButton.getPadding(
                        index,
                        labels.length,
                      ),
                      alignment: AlignmentDirectional.centerStart,
                      onPressed: () => setState(() => _lastAction = index),
                      child: Text(labels[index]),
                    ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Character counter inside the field, normal / at limit / focused clear /
/// with error.
class _CharacterCounterSection extends StatelessWidget {
  const _CharacterCounterSection();

  @override
  Widget build(BuildContext context) {
    return _Section(
      title: 'Text Fields – Character Counter',
      children: [
        const _FieldCaption('Counter', first: true),
        _TextFieldPreview(
          label: 'Display name',
          initialValue: 'Ada',
          maxChars: 20,
          supportingText: 'Visible on your profile',
        ),
        const _FieldCaption('At limit'),
        _TextFieldPreview(label: 'Code', initialValue: 'ABC-123', maxChars: 7),
        // Focused clear action: a filtered capture focuses this short demo so
        // the focus-gated trailing action is part of the screenshot.
        const _FieldCaption('Clear action with counter'),
        _TextFieldPreview(
          label: 'Code',
          initialValue: 'ABC-123',
          maxChars: 7,
          supportingText: 'Clear keeps the focus',
          clearButton: true,
          autofocus: _autofocusSection('Text Fields – Character Counter'),
        ),
        const _FieldCaption('Outlined counter'),
        _TextFieldPreview(
          label: 'Display name',
          initialValue: 'Ada',
          maxChars: 20,
          supportingText: 'Visible on your profile',
          outlined: true,
        ),
        const _FieldCaption('Error with counter'),
        _TextFieldPreview(
          label: 'Code',
          initialValue: 'ABC-123',
          maxChars: 7,
          // The expired code has no valid replacement; the framework error
          // state stays, like the static Rust error text.
          errorText: 'This code has expired',
        ),
      ],
    );
  }
}

/// Bevy's elevation-3 shadow is far wider and lighter than Flutter's own
/// elevation shadows. Calibrated against the measured profile (16 px above,
/// 33 px below, darkest edge 225 on a 241 background).
///
/// The Bevy `Md3Search` entity carries `ElevationLevel::Level3`, so in the
/// expanded search view the shadow surrounds the whole bar+gap+panel rect
/// (straight edges): it shows above the bar, at both sides of the list, and
/// directly below the panel's bottom edge.
const List<BoxShadow> _searchSurfaceShadow = <BoxShadow>[
  BoxShadow(
    color: Color(0x1A000000),
    offset: Offset(0, 4),
    blurRadius: 17,
    spreadRadius: 1.5,
  ),
];

// ---------------------------------------------------------------------------
// Linear-light blending for the disabled search tokens
// ---------------------------------------------------------------------------
//
// Bevy (`bevy_ui_material`) renders in linear light and composites the
// disabled `onSurface` alphas there; Flutter blends `Color` in sRGB. A 12 %
// `onSurface` container therefore lands ~13/255 darker in Flutter, and the
// pre-dimmed placeholder looks much darker still. The helpers below convert
// the token blends through the sRGB transfer function so the Flutter raster
// matches the Rust capture, without hard-coding a theme-specific colour:
//
//   container = 12 % onSurface over surface        -> (234,237,228)
//   content   = 38 % onSurface over that container -> (189,193,185)
//
// `dart:math` is not available in this part file, so the sRGB exponent is
// evaluated with a Newton fifth root (`t^2.4 == t^2 * (t^2)^0.2`).
double _srgbToLinear(double channel) {
  if (channel <= 0.04045) {
    return channel / 12.92;
  }
  final t = (channel + 0.055) / 1.055;
  final squared = t * t;
  var fifth = 0.5 + 0.5 * squared;
  for (var i = 0; i < 6; i++) {
    fifth = (4 * fifth + squared / (fifth * fifth * fifth * fifth)) / 5;
  }
  return squared * fifth;
}

double _linearToSrgb(double linear) {
  if (linear <= 0.0031308) {
    return 12.92 * linear;
  }
  var channel = 0.5 + 0.5 * linear;
  for (var i = 0; i < 8; i++) {
    final t = (channel + 0.055) / 1.055;
    final squared = t * t;
    var fifth = 0.5 + 0.5 * squared;
    for (var j = 0; j < 4; j++) {
      fifth = (4 * fifth + squared / (fifth * fifth * fifth * fifth)) / 5;
    }
    final value = squared * fifth; // t^2.4
    final slope = 2.4 / 1.055 * t * fifth; // d/dt^2.4 * dt/dchannel
    channel -= (value - linear) / slope;
  }
  return channel.clamp(0.0, 1.0).toDouble();
}

/// Opaque sRGB equivalent of `foreground` at [alpha] over [background],
/// blended in linear light like Bevy does.
Color _linearBlend(Color foreground, Color background, double alpha) {
  double mix(double fg, double bg) => _linearToSrgb(
    (1 - alpha) * _srgbToLinear(bg) + alpha * _srgbToLinear(fg),
  );
  return Color.from(
    alpha: 1,
    red: mix(foreground.r, background.r),
    green: mix(foreground.g, background.g),
    blue: mix(foreground.b, background.b),
  );
}

/// The ink that makes the disabled placeholder/content land on Bevy's 38 %
/// `onSurface` raster after [SearchBar] has wrapped it in its own
/// `Opacity(0.38)` layer (`search_anchor.dart:1766`).
Color _disabledSearchInk(ColorScheme scheme, Color container) {
  final visible = _linearBlend(scheme.onSurface, container, 0.38);
  const layer = 0.38;
  double split(double channel, double background) =>
      ((channel - (1 - layer) * background) / layer).clamp(0.0, 1.0).toDouble();
  return Color.from(
    alpha: 1,
    red: split(visible.r, container.r),
    green: split(visible.g, container.g),
    blue: split(visible.b, container.b),
  );
}

/// A real [SearchBar] with the Bevy `Md3Search` geometry: 56 px high, a 1 px
/// `outlineVariant` border, and a 20 px text inset inside the pill.
///
/// `clear_button(true)` mirrors `Md3Search::clear_button`: a 24 x 24 trailing
/// action that is only visible while the bar is focused, enabled, and
/// non-empty, and clears the query without dropping focus. [onTap] opens a
/// [SearchAnchor] view and typing drives [onChanged]. `enabled: false` keeps
/// the framework's disabled state (38 % content opacity, `IgnorePointer`,
/// `WidgetState.disabled`) but paints the M3 disabled container (12 %
/// `onSurface`) behind the bar, because the SDK would otherwise dim container
/// and content together.
class _SearchBarSurface extends StatefulWidget {
  const _SearchBarSurface({
    this.controller,
    this.divided = false,
    this.enabled = true,
    this.castShadow = true,
    this.clearButton = false,
    this.autofocus = false,
    this.onTap,
    this.onChanged,
    this.onSubmitted,
  });

  final TextEditingController? controller;
  final bool divided;
  final bool enabled;

  /// Whether this widget paints the elevation shadow itself. The expanded
  /// search view turns it off because its outer surface casts one shared
  /// shadow around the whole bar and list.
  final bool castShadow;

  /// Shows the opt-in trailing clear action (`Md3Search::clear_button`).
  final bool clearButton;

  /// Requests focus on the first frame so the capture shows the focus-gated
  /// clear action.
  final bool autofocus;
  final GestureTapCallback? onTap;
  final ValueChanged<String>? onChanged;
  final ValueChanged<String>? onSubmitted;

  static const BoxConstraints _barConstraints = BoxConstraints(
    minWidth: 0,
    minHeight: 56,
  );

  @override
  State<_SearchBarSurface> createState() => _SearchBarSurfaceState();
}

class _SearchBarSurfaceState extends State<_SearchBarSurface> {
  TextEditingController? _ownedController;
  TextEditingController get _controller =>
      widget.controller ?? (_ownedController ??= TextEditingController());
  final FocusNode _focusNode = FocusNode();

  @override
  void initState() {
    super.initState();
    _controller.addListener(_handleControllerChanged);
    _focusNode.addListener(_handleFocusChanged);
  }

  @override
  void didUpdateWidget(covariant _SearchBarSurface oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.controller != widget.controller) {
      oldWidget.controller?.removeListener(_handleControllerChanged);
      _controller.addListener(_handleControllerChanged);
    }
  }

  void _handleControllerChanged() => setState(() {});

  void _handleFocusChanged() => setState(() {});

  /// Empties the query, keeps the field focused, and reports the change
  /// (`SearchController.clear()` in the crate keeps focus and the open view).
  void _clear() {
    _controller.clear();
    widget.onChanged?.call('');
    _focusNode.requestFocus();
  }

  void _submit(String value) {
    widget.onSubmitted?.call(value);
    FocusScope.of(context).unfocus();
  }

  @override
  void dispose() {
    _controller.removeListener(_handleControllerChanged);
    _focusNode
      ..removeListener(_handleFocusChanged)
      ..dispose();
    _ownedController?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final disabled = !widget.enabled;
    final clearVisible =
        widget.clearButton &&
        !disabled &&
        _focusNode.hasFocus &&
        _controller.text.isNotEmpty;
    final radius = widget.divided ? 8.0 : 28.0;
    // Bevy paints the disabled search bar on its own `surface` backdrop, so
    // the 12 % container is blended over `surface`, not over the section card.
    final disabledContainer = disabled
        ? _linearBlend(scheme.onSurface, scheme.surface, 0.12)
        : null;
    final disabledInk = disabledContainer == null
        ? null
        : _disabledSearchInk(scheme, disabledContainer);
    return Container(
      decoration: BoxDecoration(
        // The SDK applies `Opacity(0.38)` around the whole bar when disabled
        // (search_anchor.dart:1766), which would also dim the container. M3
        // puts the container and border at 12 % `onSurface`, so the gallery
        // paints that layer behind the bar and keeps the inner surface
        // transparent. The opaque colour equals Bevy's linear-light blend, so
        // the sRGB-only Flutter raster does not come out darker.
        color: disabledContainer,
        borderRadius: BorderRadius.circular(radius),
        // Rust uses ElevationLevel::Level0 for the disabled bar; casting the
        // elevation-3 shadow through the 12 % fill was what darkened it to
        // ~24 % in the first place.
        boxShadow: widget.castShadow && !disabled ? _searchSurfaceShadow : null,
      ),
      // The 1 px disabled border is a foreground decoration: a `BoxDecoration`
      // border on `decoration` would add its 2 dp padding to the layout and
      // stretch the 56 dp bar to 58 dp (the `Search – Search Bar` section grew
      // from 420 to 422 px). `foregroundDecoration` paints without reflowing.
      foregroundDecoration: disabledContainer == null
          ? null
          : BoxDecoration(
              borderRadius: BorderRadius.circular(radius),
              border: Border.all(color: disabledContainer),
            ),
      child: SearchBar(
        controller: _controller,
        focusNode: _focusNode,
        autoFocus: widget.autofocus,
        enabled: widget.enabled,
        hintText: 'Search components',
        constraints: _SearchBarSurface._barConstraints,
        onTap: widget.onTap,
        onChanged: widget.onChanged,
        onSubmitted: _submit,
        trailing: clearVisible
            ? <Widget>[
                // Keeps the TextField from treating the trailing action as an
                // outside tap (which would unfocus and hide the action before
                // the pointer-up completes).
                TextFieldTapRegion(
                  child: _ClearAction(
                    key: const ValueKey('search-clear'),
                    onPressed: _clear,
                  ),
                ),
              ]
            : null,
        // A real SearchBar pads its row and then the inner text field, so
        // 10 px per side yields the crate's 20 px text inset
        // (`text_inputs/mod.rs:1876`).
        padding: const WidgetStatePropertyAll<EdgeInsetsGeometry>(
          EdgeInsets.symmetric(horizontal: 10),
        ),
        textStyle: WidgetStatePropertyAll<TextStyle>(
          TextStyle(fontSize: 16, color: disabledInk ?? scheme.onSurface),
        ),
        hintStyle: WidgetStatePropertyAll<TextStyle>(
          TextStyle(
            fontSize: 16,
            color: disabledInk ?? scheme.onSurfaceVariant,
          ),
        ),
        elevation: const WidgetStatePropertyAll<double>(0),
        backgroundColor: WidgetStatePropertyAll<Color>(
          disabled
              ? Colors.transparent
              : widget.divided
              ? scheme.surface
              : scheme.surfaceContainerHigh,
        ),
        side: WidgetStatePropertyAll<BorderSide>(
          disabled ? BorderSide.none : BorderSide(color: scheme.outlineVariant),
        ),
        shape: WidgetStatePropertyAll<OutlinedBorder>(
          widget.divided
              ? const RoundedRectangleBorder(
                  borderRadius: BorderRadius.all(Radius.circular(8)),
                )
              : const StadiumBorder(),
        ),
      ),
    );
  }
}

/// Contained / divided search bars, with query, and disabled.
class _SearchBarSection extends StatefulWidget {
  const _SearchBarSection();

  @override
  State<_SearchBarSection> createState() => _SearchBarSectionState();
}

class _SearchBarSectionState extends State<_SearchBarSection> {
  late final TextEditingController _queryController = TextEditingController(
    text: 'card',
  );
  late final TextEditingController _clearController = TextEditingController(
    text: 'card',
  );
  String _lastQuery = 'card';
  String? _lastSubmitted;

  @override
  void dispose() {
    _queryController.dispose();
    _clearController.dispose();
    super.dispose();
  }

  void _handleChanged(String value) {
    setState(() => _lastQuery = value);
  }

  void _handleSubmitted(String value) {
    setState(() => _lastSubmitted = value);
  }

  @override
  Widget build(BuildContext context) {
    return _Section(
      title: 'Search – Search Bar',
      children: [
        const _FieldCaption('Contained', first: true),
        _SearchBarSurface(
          onChanged: _handleChanged,
          onSubmitted: _handleSubmitted,
        ),
        const _FieldCaption('With query'),
        _SearchBarSurface(
          controller: _queryController,
          onChanged: _handleChanged,
          onSubmitted: _handleSubmitted,
        ),
        const _FieldCaption('Divided'),
        _SearchBarSurface(
          divided: true,
          onChanged: _handleChanged,
          onSubmitted: _handleSubmitted,
        ),
        const _FieldCaption('Disabled'),
        _SearchBarSurface(
          enabled: false,
          onChanged: _handleChanged,
          onSubmitted: _handleSubmitted,
        ),
        // `Md3Search::clear_button`: the 24 dp action appears on focus and
        // clears the query without closing the search.
        const _FieldCaption('Trailing clear action'),
        _SearchBarSurface(
          controller: _clearController,
          clearButton: true,
          onChanged: _handleChanged,
          onSubmitted: _handleSubmitted,
        ),
        // The tracked callbacks keep the state machine honest; the query status
        // is exposed to assistive tech without adding a visible row.
        Semantics(
          label: _lastSubmitted == null
              ? 'Query: $_lastQuery'
              : 'Query: $_lastQuery, submitted: $_lastSubmitted',
          child: const SizedBox.shrink(),
        ),
      ],
    );
  }
}

/// Expanded search view with grouped and filtered suggestions.
class _SearchViewSection extends StatefulWidget {
  const _SearchViewSection();

  @override
  State<_SearchViewSection> createState() => _SearchViewSectionState();
}

class _SearchViewSectionState extends State<_SearchViewSection> {
  late final SearchController _groupedController = SearchController();
  late final SearchController _filteredController = SearchController()
    ..text = 'car';
  late final SearchController _dividedController = SearchController()
    ..text = 'but';
  late final SearchController _clickableController = SearchController();

  @override
  void dispose() {
    _groupedController.dispose();
    _filteredController.dispose();
    _dividedController.dispose();
    _clickableController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return _Section(
      title: 'Search – Search View',
      children: [
        const _FieldCaption('Grouped suggestions', first: true),
        _SearchViewPreview(
          controller: _groupedController,
          groups: const <String, List<String>>{
            'Components': <String>['Card', 'Button', 'Chip'],
            'Tokens': <String>['Primary', 'Surface'],
          },
        ),
        const _FieldCaption('Filtered suggestions'),
        _SearchViewPreview(
          controller: _filteredController,
          // The focused bar carries the `Md3SearchClearButton` demo: a real
          // clear action appears, and clearing expands the filtered panel to
          // every suggestion without closing the view.
          clearButton: true,
          autofocus: _autofocusSection('Search – Search View'),
          groups: const <String, List<String>>{
            'Components': <String>['Card', 'Carousel', 'Chip'],
          },
        ),
        const _FieldCaption('Divided suggestions'),
        _SearchViewPreview(
          divided: true,
          controller: _dividedController,
          groups: const <String, List<String>>{
            'Components': <String>['Button', 'Button group'],
          },
        ),
        // The Rust rows are real `Md3SearchSuggestionButton`s; the inline
        // panel mirrors that by committing a clicked label into the query.
        const _FieldCaption('Clickable suggestions · 600 ms reveal'),
        _SearchViewPreview(
          controller: _clickableController,
          clickablePanel: true,
          groups: const <String, List<String>>{
            'Fields': <String>['Name', 'Phone'],
          },
        ),
      ],
    );
  }
}

/// Real [SearchAnchor] (bar, view route, filtering, selection) over the
/// expanded suggestion panel the Rust gallery renders below the bar.
///
/// The panel is the static preview of the expanded state; it is rebuilt from
/// the shared query, so it filters exactly like the pushed search view.
class _SearchViewPreview extends StatefulWidget {
  const _SearchViewPreview({
    required this.controller,
    required this.groups,
    this.divided = false,
    this.clearButton = false,
    this.autofocus = false,
    this.clickablePanel = false,
  });

  final SearchController controller;
  final Map<String, List<String>> groups;
  final bool divided;

  /// Mirrors `Md3Search::clear_button`; the action is focus-gated like the
  /// crate's `Md3SearchClearButton`.
  final bool clearButton;

  /// Requests focus on the first frame so the clear-action capture shows the
  /// focus-gated action.
  final bool autofocus;

  /// Makes the inline panel rows commit their label into the query, mirroring
  /// the crate's real `Md3SearchSuggestionButton` rows.
  final bool clickablePanel;

  @override
  State<_SearchViewPreview> createState() => _SearchViewPreviewState();
}

class _SearchViewPreviewState extends State<_SearchViewPreview> {
  @override
  void initState() {
    super.initState();
    widget.controller.addListener(_handleQueryChanged);
  }

  @override
  void didUpdateWidget(covariant _SearchViewPreview oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.controller != widget.controller) {
      oldWidget.controller.removeListener(_handleQueryChanged);
      widget.controller.addListener(_handleQueryChanged);
    }
  }

  void _handleQueryChanged() {
    setState(() {});
  }

  /// Commits a clicked inline suggestion into the shared query
  /// (`commit_search_suggestion` in the crate).
  void _commitSuggestion(String label) {
    widget.controller.value = TextEditingValue(
      text: label,
      selection: TextSelection.collapsed(offset: label.length),
    );
  }

  @override
  void dispose() {
    widget.controller.removeListener(_handleQueryChanged);
    super.dispose();
  }

  /// Case-insensitive contains filter over the ordered groups; empty groups
  /// disappear, like `Md3SearchState::grouped_suggestions`.
  Map<String, List<String>> _filteredGroups() {
    final query = widget.controller.text.trim().toLowerCase();
    return <String, List<String>>{
      for (final entry in widget.groups.entries)
        if (query.isEmpty ||
            entry.value.any((label) => label.toLowerCase().contains(query)))
          entry.key: <String>[
            for (final label in entry.value)
              if (query.isEmpty || label.toLowerCase().contains(query)) label,
          ],
    };
  }

  Iterable<Widget> _buildViewSuggestions(
    BuildContext context,
    SearchController controller,
  ) {
    final scheme = Theme.of(context).colorScheme;
    final filtered = _filteredGroups();
    return <Widget>[
      for (final entry in filtered.entries) ...[
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 8, 16, 4),
          child: Text(
            entry.key,
            style: TextStyle(
              fontSize: 12,
              height: 1.25,
              color: scheme.onSurfaceVariant,
            ),
          ),
        ),
        for (final label in entry.value)
          ListTile(
            title: Text(label, style: const TextStyle(fontSize: 16)),
            onTap: () => controller.closeView(label),
          ),
      ],
    ];
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final filtered = _filteredGroups();
    // Bevy's search entity carries one elevation-3 shadow around the complete
    // bar+list rect. Paint it here behind the whole column; the bar itself
    // skips its own shadow so the top profile is not darkened twice.
    return Container(
      // Bevy's search entity paints `SemanticToken::Surface` behind the whole
      // bar+gap+panel rect (`text_inputs/mod.rs:1927`). Without the fill the
      // outer elevation shadow bled through the pill's rounded corner cutouts.
      decoration: BoxDecoration(
        color: scheme.surface,
        boxShadow: _searchSurfaceShadow,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          SearchAnchor(
            enableTapHandling: false,
            isFullScreen: false,
            searchController: widget.controller,
            viewHintText: 'Search components',
            viewBackgroundColor: widget.divided
                ? scheme.surfaceContainerLow
                : scheme.surfaceContainerHigh,
            viewElevation: 0,
            viewShape: const RoundedRectangleBorder(
              borderRadius: BorderRadius.all(Radius.circular(8)),
            ),
            viewBarPadding: const EdgeInsets.symmetric(horizontal: 10),
            suggestionsBuilder: _buildViewSuggestions,
            builder: (context, controller) => _SearchBarSurface(
              controller: controller,
              divided: widget.divided,
              castShadow: false,
              clearButton: widget.clearButton,
              autofocus: widget.autofocus,
              onTap: controller.openView,
            ),
          ),
          // The Bevy search surface paints `surface` behind bar and list; that
          // background covers the bar's lower shadow inside the 8 px gap, so the
          // expanded Rust variant shows no shadow below the bar.
          Container(height: 8, color: scheme.surface),
          Container(
            decoration: BoxDecoration(
              color: widget.divided
                  ? scheme.surfaceContainerLow
                  : scheme.surfaceContainerHigh,
            ),
            // Inter's ink sits 1 px lower than Roboto's in the 15/20 px rows, so
            // the panel keeps its measured height but starts its rows 1 px
            // higher (4/4 -> 3/5) to land on the Rust row grid.
            padding: const EdgeInsets.fromLTRB(8, 3, 8, 5),
            child: widget.clickablePanel
                ? Material(
                    type: MaterialType.transparency,
                    child: _panelBody(scheme, filtered),
                  )
                : _panelBody(scheme, filtered),
          ),
        ],
      ),
    );
  }

  Widget _panelBody(ColorScheme scheme, Map<String, List<String>> filtered) {
    Widget row(String label) {
      final text = Text(
        label,
        style: TextStyle(fontSize: 16, height: 1.25, color: scheme.onSurface),
      );
      if (!widget.clickablePanel) {
        return text;
      }
      return InkWell(
        onTap: () => _commitSuggestion(label),
        child: SizedBox(width: double.infinity, child: text),
      );
    }

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 4,
      children: [
        for (final entry in filtered.entries) ...[
          Text(
            entry.key,
            style: TextStyle(
              fontSize: 12,
              // Bevy's line height is 1.25 of the font size, which fixes
              // the search-view row heights (15 px / 20 px).
              height: 1.25,
              color: scheme.onSurfaceVariant,
            ),
          ),
          for (final label in entry.value) row(label),
        ],
      ],
    );
  }
}

/// A single-line text field backed by a real [TextField] decoration: floating
/// label, hint, helper, real error text, and the framework character counter.
///
/// The Bevy `Md3TextField` shell keeps its own fill/indicator so the measured
/// geometry stays on the Rust raster; the decoration supplies semantics, the
/// label float, error propagation, and the counter's live region.
class _TextFieldPreview extends StatefulWidget {
  const _TextFieldPreview({
    required this.label,
    this.initialValue = '',
    this.placeholder,
    this.supportingText,
    this.errorText,
    this.errorWhen,
    this.prefix,
    this.suffix,
    this.maxChars,
    this.outlined = false,
    this.disabled = false,
    this.readOnly = false,
    this.clearButton = false,
    this.autofocus = false,
  });

  final String label;
  final String initialValue;
  final String? placeholder;
  final String? supportingText;
  final String? errorText;

  /// When non-null, the field only reports [errorText] while this predicate is
  /// true; correcting the value clears the framework error state.
  final bool Function(String value)? errorWhen;
  final String? prefix;
  final String? suffix;
  final int? maxChars;
  final bool outlined;
  final bool disabled;

  /// Focusable, selectable, and copyable, but rejects edits (`TextField.readOnly`),
  /// mirroring `Md3TextField::read_only`.
  final bool readOnly;

  /// Shows the opt-in trailing clear action while focused, enabled, writable,
  /// and non-empty (`Md3TextField::clear_button`).
  final bool clearButton;

  /// Requests focus on the first frame so the clear-action capture shows the
  /// affordance (the crate's `Md3TextFieldClearButton` is focus-gated too).
  final bool autofocus;

  @override
  State<_TextFieldPreview> createState() => _TextFieldPreviewState();
}

class _TextFieldPreviewState extends State<_TextFieldPreview> {
  /// M3 floats the label at 75 % of the inline size
  /// (`input_decorator.dart:44, 1653-1664`). The Rust shell keeps the label at
  /// 16 px, so the floating style compensates for the framework scale and the
  /// inline style reserves its 16 px line box in the floated position.
  static const double _kFloatingFontSize = 64 / 3;
  static const double _kLabelLayoutFontSize = 24;
  static const Duration _kTransitionDuration = Duration(milliseconds: 167);

  /// The Rust crate gives plain text the ambient `bodyMedium` tracking
  /// (`0.25` logical px) because `Material` installs that style as the
  /// `DefaultTextStyle`; the field's own M3 value (`bodyLarge`, `0.5`) would
  /// widen the value and push the suffix away from it. Pinning the field
  /// styles to the Rust value keeps both sides on the same advances.
  static const double _kBevyTracking = 0.25;

  late final TextEditingController _controller = TextEditingController(
    text: widget.initialValue,
  );
  final FocusNode _focusNode = FocusNode();

  @override
  void initState() {
    super.initState();
    _controller.addListener(_handleTextChanged);
    _focusNode.addListener(_handleFocusChanged);
  }

  void _handleTextChanged() {
    setState(() {});
  }

  void _handleFocusChanged() {
    setState(() {});
  }

  /// Empties the value and keeps the field focused, like the crate's clear
  /// observer (`Md3TextChanged` without a focus change).
  void _clear() {
    _controller.clear();
    _focusNode.requestFocus();
  }

  @override
  void dispose() {
    _controller
      ..removeListener(_handleTextChanged)
      ..dispose();
    _focusNode
      ..removeListener(_handleFocusChanged)
      ..dispose();
    super.dispose();
  }

  bool get _hasError =>
      widget.errorText != null &&
      (widget.errorWhen?.call(_controller.text) ?? true);

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final disabled = widget.disabled;
    final error = _hasError;
    final text = _controller.text;
    final hasValue = text.isNotEmpty;
    final focused = !disabled && _focusNode.hasFocus;
    // The capture demos request focus on the first frame. The framework's
    // label colour animates over 167 ms even under MediaQuery
    // `disableAnimations`, so paint the focused end state from the start; the
    // real focus arrives one frame later and then targets the same colour.
    final focusVisual = focused || (widget.autofocus && !disabled);
    final clearVisible =
        widget.clearButton &&
        !widget.readOnly &&
        !disabled &&
        focused &&
        hasValue;
    final disabledColor = scheme.onSurface.withValues(alpha: 0.38);
    final labelColor = disabled
        ? disabledColor
        : error
        ? scheme.error
        : focusVisual
        ? scheme.primary
        : scheme.onSurfaceVariant;
    final borderColor = disabled
        ? widget.outlined
              ? scheme.onSurface.withValues(alpha: 0.12)
              : disabledColor
        : error
        ? scheme.error
        : focusVisual
        ? scheme.primary
        : widget.outlined
        ? scheme.outline
        : scheme.onSurfaceVariant;
    final fillColor = widget.outlined
        ? Colors.transparent
        : disabled
        ? scheme.onSurface.withValues(alpha: 0.04)
        : scheme.surfaceContainerHighest;
    final supportingColor = disabled ? disabledColor : scheme.onSurfaceVariant;
    final valueStyle = TextStyle(
      fontSize: 16,
      height: 1.25,
      letterSpacing: _kBevyTracking,
      color: disabled ? disabledColor : scheme.onSurface,
    );
    final affixStyle = TextStyle(
      fontSize: 16,
      height: 1.25,
      letterSpacing: _kBevyTracking,
      color: disabled ? disabledColor : scheme.onSurfaceVariant,
    );
    final hintStyle = TextStyle(
      fontSize: 16,
      height: 1.25,
      letterSpacing: _kBevyTracking,
      color: disabled ? disabledColor : scheme.onSurfaceVariant,
    );
    final reducedMotion = MediaQuery.disableAnimationsOf(context);
    final radius = widget.outlined
        ? const BorderRadius.all(Radius.circular(4))
        : const BorderRadius.vertical(top: Radius.circular(4));
    final border = widget.outlined
        ? Border.all(color: borderColor, width: focusVisual ? 2 : 1)
        : Border(
            bottom: BorderSide(color: borderColor, width: focusVisual ? 2 : 1),
          );
    // The framework border is painted in the foreground so a focus/error
    // transition (1 dp -> 2 dp) never reflows the text.
    final field = AnimatedContainer(
      width: double.infinity,
      constraints: const BoxConstraints(minHeight: 56),
      duration: reducedMotion ? Duration.zero : _kTransitionDuration,
      curve: Curves.fastOutSlowIn,
      // Bevy's shell inset: 16 px horizontally, the label's 7 px top row and a
      // 10 px bottom row. The outlined shell adds 1 px on each side because
      // Bevy's 1 px border sits outside the content; painting the border in the
      // foreground keeps the same offsets here.
      padding: EdgeInsets.fromLTRB(16, widget.outlined ? 8 : 7, 16, 10),
      decoration: BoxDecoration(color: fillColor, borderRadius: radius),
      foregroundDecoration: BoxDecoration(border: border, borderRadius: radius),
      child: TextField(
        controller: _controller,
        focusNode: _focusNode,
        enabled: !disabled,
        readOnly: widget.readOnly,
        autofocus: widget.autofocus,
        maxLength: widget.maxChars,
        style: valueStyle,
        cursorColor: scheme.primary,
        decoration: InputDecoration(
          labelText: widget.label,
          // The Rust shell draws the label in its floated position in every
          // state; `always` keeps that position and makes the framework float
          // path (colour transition, semantics) the real one.
          floatingLabelBehavior: FloatingLabelBehavior.always,
          labelStyle: TextStyle(
            fontSize: _kLabelLayoutFontSize,
            height: 1,
            letterSpacing: _kBevyTracking,
            color: labelColor,
          ),
          floatingLabelStyle: TextStyle(
            fontSize: _kFloatingFontSize,
            height: 1,
            letterSpacing: _kBevyTracking,
            color: labelColor,
          ),
          hintText: widget.placeholder,
          hintStyle: hintStyle,
          helperText: widget.supportingText,
          helperStyle: TextStyle(
            fontSize: 12,
            height: 1.25,
            color: supportingColor,
          ),
          errorText: error ? widget.errorText : null,
          errorStyle: TextStyle(
            fontSize: 12,
            height: 1.25,
            color: scheme.error,
          ),
          // The framework counter owns the live region
          // (text_field.dart:1220-1237); the gallery no longer draws its own.
          counterStyle: TextStyle(
            fontSize: 12,
            height: 1.25,
            color: supportingColor,
          ),
          prefix: hasValue && widget.prefix != null
              ? Padding(
                  padding: const EdgeInsets.only(right: 4),
                  child: Text(widget.prefix!, style: affixStyle),
                )
              : null,
          suffix: hasValue && widget.suffix != null
              ? Padding(
                  padding: const EdgeInsets.only(left: 4),
                  child: Text(widget.suffix!, style: affixStyle),
                )
              : null,
          // The crate's `Md3TextFieldClearButton` is a 24 x 24 action after the
          // value/suffix; the tight constraints keep the icon slot from
          // inflating the row with Material's 48 dp minimum.
          suffixIcon: clearVisible
              ? _ClearAction(
                  key: const ValueKey('text-field-clear'),
                  onPressed: _clear,
                )
              : null,
          suffixIconConstraints: const BoxConstraints.tightFor(
            width: 24,
            height: 24,
          ),
          isDense: true,
          contentPadding: EdgeInsets.zero,
          supportingTextPadding: const EdgeInsetsDirectional.only(top: 2),
          border: InputBorder.none,
          enabledBorder: InputBorder.none,
          focusedBorder: InputBorder.none,
          disabledBorder: InputBorder.none,
          errorBorder: InputBorder.none,
          focusedErrorBorder: InputBorder.none,
          filled: false,
        ),
      ),
    );
    return field;
  }
}

// ---------------------------------------------------------------------------
// Layout helpers
// ---------------------------------------------------------------------------

int _columnsFor(double width, double minCardWidth) {
  // A single filtered section fills the row, like the Bevy flex-grow cards.
  if (gallerySectionFilter != null) {
    return 1;
  }
  if (width >= minCardWidth * 3 + 32) {
    return 3;
  }
  if (width >= minCardWidth * 2 + 16) {
    return 2;
  }
  return 1;
}
