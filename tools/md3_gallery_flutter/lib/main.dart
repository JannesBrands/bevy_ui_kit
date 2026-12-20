import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter/cupertino.dart';
import 'package:flutter/services.dart'
    show FontLoader, LogicalKeyboardKey, SystemMouseCursors, rootBundle;
import 'package:material_ui/material_ui.dart';

part 'sections/actions.dart';
part 'sections/communication.dart';
part 'sections/containment.dart';
part 'sections/cupertino.dart';
part 'sections/navigation.dart';
part 'sections/selection.dart';
part 'sections/text_input.dart';

/// Seed colours cycled by the "Seed colour" control.
///
/// These are the exact same five seeds used by
/// `rust/crates/bevy_ui_material/examples/gallery.rs`.
const List<Color> kSeeds = <Color>[
  Color(0xFF388E3C),
  Color(0xFF6750A4),
  Color(0xFF0060AC),
  Color(0xFF8B5000),
  Color(0xFFBA1A1A),
];

/// Half period of the motion-demo pulse, in seconds.
const double kPulseHalfSeconds = 0.9;

/// Number of logical rows in the virtualized demo list.
const int kVirtualItemCount = 1000;

/// Number of logical rows in the paged catalog's virtual list.
const int kPagingItemCount = 200;

/// The Bevy gallery's `assets/sprites/dot.png`, embedded so the Flutter
/// `FadeInImage` demo renders the exact same texture without an extra asset.
const String _kDotPngBase64 =
    'iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAYAAACqaXHeAAACDklEQVR42u1bO67CQAxEUNAgIdERCU5A8yR6'
    'jpAKjkCXNmWukWPAJWgQPRRcgJKOAmK80uQpD4XwBEnYrD3SNCjZrIf9eL12i4haNbDL9JhTps9cMkNmBIb4'
    'zcczHt6pvG9VNdxhjpkLZszcMk/MCzOh50jwzAnvxGhjjDatF2DAnDNXMOJGn+OGtlZoe2CjAEMM4z3zStXh'
    'im+E+ObXBegzA+bxxdAuGwm+GaAPtQvQZs6Ym5KG+SfTY4O+tOsSoIeV+0z24Iw+9aoWYMRcf/lfLxoNa/Sx'
    'EgEmzB3Zjx36WqoAP8wDNQcH9LkUASYNMz4rwuRTAUYNGfZF02H0rgA9LCpNx7podyja5yNLV/t3dofomZ/w'
    'TICZZft8GX7C7L8C9OFduYZNntucJ0DgyNDPmwrBKwGGOGS4iuPjKfJRgLDmU13dSGBjrgADnLVdxz4bVMkK'
    'MK84mGELrrD1jwAdhJykYJXGGFMBxoi7ScEJNv8KsHB06yvaEhdZAWKShzgVwFxAbAUKYGzuGgE8YfM/uw54'
    'RgBzFXURKICxeWoE8B33/oq8Qt8IsCS5WKb+v1SELURLpCJSAXQK6CKo26B4R0i8Kyz+MCT+OKwBEdKQmAZF'
    'xYfF9WKE9GpML0f1epw0QUJTZDRJijRNThMlNVWWNFla0+W1YIK0ZEaLprRsjrRwUktntXiaHC+fvwN7kPTC'
    'YWhoxgAAAABJRU5ErkJggg==';

/// Decoded [`_kDotPngBase64`], shared by the placeholder and the target image.
final Uint8List _kDotPng = base64Decode(_kDotPngBase64);

/// Viewport presets that limit the preview frame width live.
enum GalleryBreakpoint {
  desktop(1280, 'Desktop 1280'),
  tablet(720, 'Tablet 720'),
  mobile(420, 'Mobile 420');

  const GalleryBreakpoint(this.widthPx, this.label);

  /// Preview width of this preset in logical pixels.
  final double widthPx;

  /// Label shown on the control button and in the status line.
  final String label;
}

/// Design-system families the reference gallery can switch between.
enum GalleryFamily {
  base('Base'),
  material('Material 3'),
  cupertino('Cupertino');

  const GalleryFamily(this.label);

  /// Label shown on the control button and in the status line.
  final String label;
}

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  // CupertinoAlertDialog/CupertinoActionSheet hardcode the
  // 'CupertinoSystemText'/'CupertinoSystemDisplay' families with
  // inherit:false, bypassing the theme's Inter styles. Alias these families (and 'Roboto')
  // to the bundled Inter face (the shared cross-platform typeface) so
  // dialog/action-sheet text renders on Linux instead of falling back to
  // placeholder glyphs. Best-effort: failure keeps the previous fallback.
  try {
    for (final String family in <String>[
      'CupertinoSystemText',
      'CupertinoSystemDisplay',
      'Roboto',
    ]) {
      final FontLoader alias = FontLoader(family)
        ..addFont(rootBundle.load('assets/fonts/Inter-Variable.ttf'));
      await alias.load();
    }
  } on Object {
    // Fall back to the platform fonts.
  }
  runApp(const GalleryApp());
}

/// Interactive Material Design 3 + base-widget gallery.
///
/// The initial parameters exist so the whole showcase can be driven
/// deterministically from widget tests while staying fully interactive at
/// runtime.
class GalleryApp extends StatefulWidget {
  const GalleryApp({
    super.key,
    this.initialFamily = GalleryFamily.material,
    this.initialDark = false,
    this.initialContrastLevel = 0.0,
    this.initialReducedMotion = false,
    this.initialBreakpointPx = 1280,
    this.initialSeedIndex = 0,
    this.initialRtl = false,
    this.initialScrollOffset = 0.0,
    this.sectionFilter,
  });

  /// When set, only the component section with exactly this title is shown
  /// (per-section parity captures; mirrors `--section` of the Bevy gallery).
  final String? sectionFilter;

  /// Key of the full-screen surface captured by the golden tests.
  static const ValueKey<String> rootKey = ValueKey<String>('md3-gallery-root');

  /// Initial design-system family shown in the preview.
  final GalleryFamily initialFamily;

  /// Initial light / dark polarity.
  final bool initialDark;

  /// Initial contrast level: `0.0` standard, `0.5` medium, `1.0` high.
  final double initialContrastLevel;

  /// Whether springs and pulses start out disabled.
  final bool initialReducedMotion;

  /// Initial preview width in logical pixels.
  final double initialBreakpointPx;

  /// Initial seed-colour index into [kSeeds].
  ///
  /// Defaults to the Bevy gallery's baseline seed (`0x6750A4`).
  final int initialSeedIndex;

  /// Whether the gallery starts in right-to-left mode.
  final bool initialRtl;

  /// Scroll offset applied to the gallery's main scroll view on start-up.
  ///
  /// Used by the reference screenshots to jump straight to the MD3 component
  /// sections instead of capturing the primitives catalog again.
  final double initialScrollOffset;

  @override
  State<GalleryApp> createState() => _GalleryAppState();
}

class _GalleryAppState extends State<GalleryApp> {
  late bool _dark;
  late double _contrastLevel;
  late bool _reducedMotion;
  late double _breakpointPx;
  late int _seedIndex;
  late bool _rtl;
  late GalleryFamily _family;
  late final ScrollController _scrollController;

  @override
  void initState() {
    super.initState();
    _dark = widget.initialDark;
    _contrastLevel = widget.initialContrastLevel.clamp(0.0, 1.0);
    _reducedMotion = widget.initialReducedMotion;
    _breakpointPx = widget.initialBreakpointPx;
    _seedIndex =
        ((widget.initialSeedIndex % kSeeds.length) + kSeeds.length) %
        kSeeds.length;
    _rtl = widget.initialRtl;
    _family = widget.initialFamily;
    gallerySectionFilter = widget.sectionFilter;
    _scrollController = ScrollController(
      initialScrollOffset: widget.initialScrollOffset,
    );
  }

  @override
  void dispose() {
    _scrollController.dispose();
    super.dispose();
  }

  ColorScheme get _scheme => ColorScheme.fromSeed(
    seedColor: kSeeds[_seedIndex],
    brightness: _dark ? Brightness.dark : Brightness.light,
    contrastLevel: _contrastLevel,
  );

  void _cycleSeed() {
    setState(() {
      _seedIndex = (_seedIndex + 1) % kSeeds.length;
    });
  }

  void _toggleRtl() {
    setState(() {
      _rtl = !_rtl;
    });
  }

  @override
  Widget build(BuildContext context) {
    final scheme = _scheme;
    final theme = ThemeData(
      colorScheme: scheme,
      useMaterial3: true,
      fontFamily: 'Inter',
    );

    return MaterialApp(
      title: 'Material Design 3 + Base Widgets — Gallery',
      debugShowCheckedModeBanner: false,
      theme: theme,
      // Theme polarity switches must be visible on the frame that follows the
      // control-bar tap (the gallery tests assert the preview brightness right
      // after a single pump).
      themeAnimationDuration: Duration.zero,
      builder: (context, child) {
        final MediaQueryData media =
            MediaQuery.maybeOf(context) ?? const MediaQueryData();
        return MediaQuery(
          // The control bar's "Reduced Motion" switch is the gallery-local
          // source of truth for `MediaQuery.disableAnimations`, so every
          // section sees the same flag the primitives catalog uses. A
          // platform-level reduced-motion request stays in effect as well.
          data: media.copyWith(
            disableAnimations: media.disableAnimations || _reducedMotion,
          ),
          child: Directionality(
            textDirection: _rtl ? TextDirection.rtl : TextDirection.ltr,
            child: child ?? const SizedBox.shrink(),
          ),
        );
      },
      home: RepaintBoundary(
        key: GalleryApp.rootKey,
        child: Scaffold(
          backgroundColor: scheme.surface,
          body: SafeArea(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  _ControlBar(
                    family: _family,
                    dark: _dark,
                    contrastLevel: _contrastLevel,
                    reducedMotion: _reducedMotion,
                    breakpointPx: _breakpointPx,
                    seedIndex: _seedIndex,
                    rtl: _rtl,
                    onDarkChanged: (value) => setState(() => _dark = value),
                    onContrastChanged: (value) =>
                        setState(() => _contrastLevel = value),
                    onReducedMotionChanged: (value) =>
                        setState(() => _reducedMotion = value),
                    onBreakpointChanged: (value) =>
                        setState(() => _breakpointPx = value),
                    onCycleSeed: _cycleSeed,
                    onToggleRtl: _toggleRtl,
                    onFamilyChanged: (value) => setState(() => _family = value),
                  ),
                  const SizedBox(height: 6),
                  Expanded(
                    child: SingleChildScrollView(
                      controller: _scrollController,
                      // Top-aligned like the Bevy gallery: the preview starts
                      // right below the control bar instead of being centred
                      // in the remaining space.
                      child: Align(
                        alignment: Alignment.topCenter,
                        child: ConstrainedBox(
                          constraints: BoxConstraints(maxWidth: _breakpointPx),
                          child: Padding(
                            padding: const EdgeInsets.all(4),
                            child: _GalleryPreview(
                              reducedMotion: _reducedMotion,
                              family: _family,
                              contrastLevel: _contrastLevel,
                            ),
                          ),
                        ),
                      ),
                    ),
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

// ---------------------------------------------------------------------------
// Control bar
// ---------------------------------------------------------------------------

class _ControlBar extends StatelessWidget {
  const _ControlBar({
    required this.family,
    required this.dark,
    required this.contrastLevel,
    required this.reducedMotion,
    required this.breakpointPx,
    required this.seedIndex,
    required this.rtl,
    required this.onDarkChanged,
    required this.onContrastChanged,
    required this.onReducedMotionChanged,
    required this.onBreakpointChanged,
    required this.onFamilyChanged,
    required this.onCycleSeed,
    required this.onToggleRtl,
  });

  final GalleryFamily family;
  final bool dark;
  final double contrastLevel;
  final bool reducedMotion;
  final double breakpointPx;
  final int seedIndex;
  final bool rtl;
  final ValueChanged<bool> onDarkChanged;
  final ValueChanged<double> onContrastChanged;
  final ValueChanged<bool> onReducedMotionChanged;
  final ValueChanged<double> onBreakpointChanged;
  final ValueChanged<GalleryFamily> onFamilyChanged;
  final VoidCallback onCycleSeed;
  final VoidCallback onToggleRtl;

  String get _statusText {
    final appearance = dark ? 'dark' : 'light';
    final contrast = switch (contrastLevel) {
      <= 0.0 => 'standard',
      < 0.75 => 'medium',
      _ => 'high',
    };
    final direction = rtl ? 'RTL' : 'LTR';
    final motion = reducedMotion ? 'reduced motion' : 'full motion';
    final preset = GalleryBreakpoint.values
        .where((candidate) => (candidate.widthPx - breakpointPx).abs() < 0.5)
        .firstOrNull;
    final viewport = preset?.label ?? '${breakpointPx.round()} px';
    return '$appearance · $contrast contrast · seed ${seedIndex + 1}/'
        '${kSeeds.length} · $direction · $motion · $viewport';
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;

    return Container(
      decoration: BoxDecoration(
        color: scheme.surfaceContainer,
        borderRadius: BorderRadius.circular(20),
        border: Border.all(color: scheme.outlineVariant),
      ),
      padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 14),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                'Material Design 3 + Base Widgets',
                style: TextStyle(
                  fontSize: 26,
                  fontWeight: FontWeight.w600,
                  color: scheme.onSurface,
                ),
              ),
              const SizedBox(height: 2),
              Text(
                'Primitives catalog · live theme controls · six MD3 categories',
                style: TextStyle(fontSize: 13, color: scheme.onSurfaceVariant),
              ),
              const SizedBox(height: 2),
              Text(
                _statusText,
                style: TextStyle(fontSize: 13, color: scheme.primary),
              ),
            ],
          ),
          const SizedBox(height: 14),
          Wrap(
            spacing: 18,
            runSpacing: 14,
            crossAxisAlignment: WrapCrossAlignment.start,
            children: [
              _ControlGroup(
                title: 'Design system',
                children: [
                  for (final option in GalleryFamily.values)
                    _OptionButton(
                      label: option.label,
                      active: family == option,
                      onPressed: () => onFamilyChanged(option),
                    ),
                ],
              ),
              _ControlGroup(
                title: 'Polarität',
                children: [
                  _OptionButton(
                    label: 'Light',
                    active: !dark,
                    onPressed: () => onDarkChanged(false),
                  ),
                  _OptionButton(
                    label: 'Dark',
                    active: dark,
                    onPressed: () => onDarkChanged(true),
                  ),
                ],
              ),
              _ControlGroup(
                title: 'Kontrast',
                children: [
                  _OptionButton(
                    label: 'Standard',
                    active: contrastLevel <= 0.0,
                    onPressed: () => onContrastChanged(0.0),
                  ),
                  _OptionButton(
                    label: 'Medium',
                    active: contrastLevel > 0.0 && contrastLevel < 0.75,
                    onPressed: () => onContrastChanged(0.5),
                  ),
                  _OptionButton(
                    label: 'High',
                    active: contrastLevel >= 0.75,
                    onPressed: () => onContrastChanged(1.0),
                  ),
                ],
              ),
              _ControlGroup(
                title: 'Reduced Motion',
                children: [
                  _OptionButton(
                    label: 'An',
                    active: reducedMotion,
                    onPressed: () => onReducedMotionChanged(true),
                  ),
                  _OptionButton(
                    label: 'Aus',
                    active: !reducedMotion,
                    onPressed: () => onReducedMotionChanged(false),
                  ),
                ],
              ),
              _ControlGroup(
                title: 'Viewport',
                children: [
                  for (final preset in GalleryBreakpoint.values)
                    _OptionButton(
                      label: preset.label,
                      active: (breakpointPx - preset.widthPx).abs() < 0.5,
                      onPressed: () => onBreakpointChanged(preset.widthPx),
                    ),
                ],
              ),
              _ControlGroup(
                title: 'Weitere',
                children: [
                  OutlinedButton(
                    onPressed: onCycleSeed,
                    style: _outlinedPillStyle(scheme),
                    child: const Text('Seed colour', style: _pillLabelStyle),
                  ),
                  OutlinedButton(
                    onPressed: onToggleRtl,
                    style: _outlinedPillStyle(scheme),
                    child: const Text('RTL', style: _pillLabelStyle),
                  ),
                ],
              ),
            ],
          ),
        ],
      ),
    );
  }
}

class _ControlGroup extends StatelessWidget {
  const _ControlGroup({required this.title, required this.children});

  final String title;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          title,
          style: TextStyle(fontSize: 11, color: scheme.onSurfaceVariant),
        ),
        const SizedBox(height: 6),
        Wrap(spacing: 6, runSpacing: 6, children: children),
      ],
    );
  }
}

class _OptionButton extends StatelessWidget {
  const _OptionButton({
    required this.label,
    required this.active,
    required this.onPressed,
  });

  final String label;
  final bool active;
  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) {
    final text = Text(
      '${active ? '\u25CF' : '\u25CB'} $label',
      style: _pillLabelStyle,
    );
    // The Bevy control bar renders every option as a tonal button with the
    // default `onSecondaryContainer` label; only the marker distinguishes the
    // active option.
    return FilledButton.tonal(
      onPressed: onPressed,
      style: _pillStyle(Theme.of(context).colorScheme),
      child: text,
    );
  }
}

const ButtonStyle _compactButtonStyle = ButtonStyle(
  visualDensity: VisualDensity.compact,
  minimumSize: WidgetStatePropertyAll<Size>(Size(0, 32)),
  padding: WidgetStatePropertyAll<EdgeInsetsGeometry>(
    EdgeInsets.symmetric(horizontal: 12, vertical: 4),
  ),
  tapTargetSize: MaterialTapTargetSize.shrinkWrap,
);

/// Pill geometry shared by the control-bar buttons: 48 px high, fully rounded,
/// 16 px horizontal padding (the Material 3 Expressive `Md3ButtonSize::Small`
/// measurements; `Md3ButtonSize::horizontal_padding_dp` is 16 dp).
ButtonStyle _pillStyle(ColorScheme scheme) {
  return _compactButtonStyle.copyWith(
    visualDensity: VisualDensity.standard,
    minimumSize: const WidgetStatePropertyAll<Size>(Size(0, 48)),
    padding: const WidgetStatePropertyAll<EdgeInsetsGeometry>(
      EdgeInsets.symmetric(horizontal: 16),
    ),
    shape: const WidgetStatePropertyAll<OutlinedBorder>(StadiumBorder()),
  );
}

/// Label style of the control-bar pills.
///
/// The Bevy control bar renders every option through `Md3ButtonSize::Small`,
/// whose label token is `LabelMedium` (12 sp on a 16 sp line, 0.5 tracking).
/// Matching it keeps the pills the same width and lets the control rows wrap at
/// the same place as the Flutter layout.
const TextStyle _pillLabelStyle = TextStyle(
  fontSize: 12,
  height: 16 / 12,
  letterSpacing: 0.5,
  fontWeight: FontWeight.w500,
);

/// Outlined pill used by the "Weitere" controls: same height and padding as the
/// filled option pills; the default outlined-button foreground/border stay in
/// place so it matches the Bevy `Md3ButtonVariant::Outlined` buttons.
ButtonStyle _outlinedPillStyle(ColorScheme scheme) => _pillStyle(scheme);

// ---------------------------------------------------------------------------
// Preview frame
// ---------------------------------------------------------------------------

/// Active `--section` filter; `null` shows every section.
String? gallerySectionFilter;

/// Titles of all sections built so far (filled while rendering unfiltered).
final Set<String> gallerySectionTitles = <String>{};

class _GalleryPreview extends StatelessWidget {
  const _GalleryPreview({
    required this.reducedMotion,
    required this.family,
    required this.contrastLevel,
  });

  final bool reducedMotion;
  final GalleryFamily family;
  final double contrastLevel;

  @override
  Widget build(BuildContext context) {
    final bool filtered = gallerySectionFilter != null;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (!filtered) ...[
          _PrimitivesCatalog(reducedMotion: reducedMotion),
          const SizedBox(height: 16),
        ],
        // An active section filter still isolates the matching MD3 section for
        // the Base family (the capture pipeline drives the gallery through
        // it); Material always shows today's catalog and Cupertino adds its
        // own showcase next to the shared base primitives catalog.
        if (family == GalleryFamily.material) const _ComponentsGrid(),
        if (family == GalleryFamily.base && filtered) const _ComponentsGrid(),
        if (family == GalleryFamily.cupertino)
          _CupertinoShowcase(contrastLevel: contrastLevel),
      ],
    );
  }
}

// ---------------------------------------------------------------------------
// Base primitives catalog
// ---------------------------------------------------------------------------

class _PrimitivesCatalog extends StatelessWidget {
  const _PrimitivesCatalog({required this.reducedMotion});

  final bool reducedMotion;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;

    return Container(
      decoration: BoxDecoration(
        color: scheme.surfaceContainerLow,
        borderRadius: BorderRadius.circular(16),
        border: Border.all(color: scheme.outlineVariant),
      ),
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(
            'Base Primitives Catalog',
            style: TextStyle(
              fontSize: 20,
              fontWeight: FontWeight.w500,
              color: scheme.onSurface,
            ),
          ),
          const SizedBox(height: 12),
          LayoutBuilder(
            builder: (context, constraints) {
              final columns = _columnsFor(constraints.maxWidth, 320);
              final cardWidth =
                  (constraints.maxWidth - 16 * (columns - 1)) / columns;
              return Wrap(
                spacing: 16,
                runSpacing: 16,
                crossAxisAlignment: WrapCrossAlignment.start,
                children: [
                  SizedBox(width: cardWidth, child: const _LayoutCard()),
                  SizedBox(width: cardWidth, child: const _ScrollCard()),
                  SizedBox(
                    width: cardWidth,
                    child: _MotionCard(reducedMotion: reducedMotion),
                  ),
                  SizedBox(width: cardWidth, child: const _LayoutBoxesCard()),
                  SizedBox(
                    width: cardWidth,
                    child: _DisplayMotionCard(reducedMotion: reducedMotion),
                  ),
                  SizedBox(width: cardWidth, child: const _ScrollPagingCard()),
                  SizedBox(width: cardWidth, child: const _InputOverlaysCard()),
                ],
              );
            },
          ),
        ],
      ),
    );
  }
}

class _PrimitiveCard extends StatelessWidget {
  const _PrimitiveCard({required this.title, required this.children});

  final String title;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Container(
      decoration: BoxDecoration(
        color: scheme.surfaceContainer,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: scheme.outlineVariant),
      ),
      padding: const EdgeInsets.all(12),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(
            title,
            style: TextStyle(
              fontSize: 14,
              fontWeight: FontWeight.w500,
              color: scheme.onSurface,
            ),
          ),
          const SizedBox(height: 10),
          ...children,
        ],
      ),
    );
  }
}

class _Caption extends StatelessWidget {
  const _Caption(this.text, {this.fontWeight});

  final String text;

  /// Optional explicit weight; captions otherwise inherit the body weight.
  final FontWeight? fontWeight;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Padding(
      padding: const EdgeInsets.only(top: 8, bottom: 4),
      child: Text(
        text,
        style: TextStyle(
          fontSize: 11,
          fontWeight: fontWeight,
          color: scheme.onSurfaceVariant,
        ),
      ),
    );
  }
}

class _LayoutCard extends StatelessWidget {
  const _LayoutCard();

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;

    return _PrimitiveCard(
      title: 'Layout & Display',
      children: [
        const _Caption('Row'),
        Row(
          spacing: 8,
          children: [
            _Swatch(color: scheme.primary, size: 34),
            _Swatch(color: scheme.secondary, size: 34),
            _Swatch(color: scheme.tertiary, size: 34),
          ],
        ),
        const _Caption('Column'),
        Text(
          'Column · erste Zeile',
          style: TextStyle(fontSize: 11, color: scheme.onSurface),
        ),
        Text(
          'Column · zweite Zeile',
          style: TextStyle(fontSize: 11, color: scheme.onSurfaceVariant),
        ),
        const _Caption('Stack + Positioned badge'),
        SizedBox(
          width: 220,
          height: 84,
          child: Stack(
            children: [
              Positioned.fill(
                child: DecoratedBox(
                  decoration: BoxDecoration(
                    color: scheme.surfaceContainerHighest,
                    borderRadius: BorderRadius.circular(10),
                  ),
                ),
              ),
              Positioned(
                left: 14,
                top: 18,
                child: Container(
                  width: 150,
                  height: 48,
                  alignment: Alignment.center,
                  decoration: BoxDecoration(
                    color: scheme.primaryContainer,
                    borderRadius: BorderRadius.circular(8),
                  ),
                  child: Text(
                    'Stack-Layer',
                    style: TextStyle(
                      fontSize: 11,
                      color: scheme.onPrimaryContainer,
                    ),
                  ),
                ),
              ),
              Positioned(
                top: 8,
                right: 8,
                child: Container(
                  width: 22,
                  height: 22,
                  alignment: Alignment.center,
                  decoration: BoxDecoration(
                    color: scheme.error,
                    borderRadius: BorderRadius.circular(11),
                  ),
                  child: Text(
                    '3',
                    style: TextStyle(fontSize: 11, color: scheme.onError),
                  ),
                ),
              ),
            ],
          ),
        ),
        const _Caption('Grid(3)'),
        for (var row = 0; row < 2; row++) ...[
          Row(
            spacing: 6,
            children: [
              for (var column = 0; column < 3; column++)
                Expanded(
                  child: Container(
                    height: 26,
                    alignment: Alignment.center,
                    decoration: BoxDecoration(
                      color: [
                        scheme.primaryContainer,
                        scheme.secondaryContainer,
                        scheme.tertiaryContainer,
                      ][(row * 3 + column) % 3],
                      borderRadius: BorderRadius.circular(6),
                    ),
                    child: Text(
                      '${row * 3 + column + 1}',
                      style: TextStyle(fontSize: 11, color: scheme.onSurface),
                    ),
                  ),
                ),
            ],
          ),
          if (row == 0) const SizedBox(height: 6),
        ],
        const SizedBox(height: 10),
        Divider(height: 1, color: scheme.outlineVariant),
        const _Caption('ClipRRect'),
        ClipRRect(
          borderRadius: BorderRadius.circular(12),
          child: SizedBox(
            width: 240,
            height: 44,
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                for (final color in [
                  scheme.primary,
                  scheme.secondary,
                  scheme.tertiary,
                  scheme.error,
                ])
                  Expanded(child: ColoredBox(color: color)),
              ],
            ),
          ),
        ),
        const _Caption('Opacity'),
        Row(
          spacing: 8,
          children: [
            _Swatch(color: scheme.primary, width: 40, height: 22),
            Opacity(
              opacity: 0.35,
              child: _Swatch(color: scheme.primary, width: 40, height: 22),
            ),
            Text(
              '35 %',
              style: TextStyle(fontSize: 11, color: scheme.onSurfaceVariant),
            ),
          ],
        ),
      ],
    );
  }
}

class _ScrollCard extends StatelessWidget {
  const _ScrollCard();

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;

    return _PrimitiveCard(
      title: 'Scroll & Virtualisierung',
      children: [
        const _Caption('ScrollView · 12 Zeilen, Mausrad'),
        Container(
          height: 110,
          clipBehavior: Clip.antiAlias,
          decoration: BoxDecoration(
            color: scheme.surfaceContainerLow,
            borderRadius: BorderRadius.circular(8),
          ),
          child: ListView.builder(
            primary: false,
            padding: EdgeInsets.zero,
            itemExtent: 26,
            itemCount: 12,
            itemBuilder: (context, index) {
              return Container(
                padding: const EdgeInsets.symmetric(horizontal: 8),
                alignment: Alignment.centerLeft,
                child: Text(
                  'Scroll-Zeile ${index + 1}',
                  style: TextStyle(fontSize: 11, color: scheme.onSurface),
                ),
              );
            },
          ),
        ),
        const _Caption('VirtualListView · 1.000 Einträge'),
        Container(
          height: 160,
          clipBehavior: Clip.antiAlias,
          decoration: BoxDecoration(
            color: scheme.surfaceContainerLow,
            borderRadius: BorderRadius.circular(8),
          ),
          child: ListView.builder(
            key: const ValueKey<String>('gallery-virtual-list'),
            primary: false,
            padding: EdgeInsets.zero,
            itemExtent: 26,
            itemCount: kVirtualItemCount,
            itemBuilder: (context, index) {
              return Container(
                padding: const EdgeInsets.symmetric(horizontal: 8),
                alignment: Alignment.centerLeft,
                color: index.isEven
                    ? scheme.surfaceContainerHigh
                    : scheme.surfaceContainer,
                child: Text(
                  'Eintrag ${(index + 1).toString().padLeft(4, '0')}',
                  style: TextStyle(fontSize: 11, color: scheme.onSurface),
                ),
              );
            },
          ),
        ),
        const SizedBox(height: 8),
        Container(
          padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
          decoration: BoxDecoration(
            color: scheme.primaryContainer,
            borderRadius: BorderRadius.circular(999),
          ),
          child: Text(
            '1.000 Einträge virtualisiert',
            style: TextStyle(fontSize: 11, color: scheme.onPrimaryContainer),
          ),
        ),
      ],
    );
  }
}

class _MotionCard extends StatefulWidget {
  const _MotionCard({required this.reducedMotion});

  final bool reducedMotion;

  @override
  State<_MotionCard> createState() => _MotionCardState();
}

class _MotionCardState extends State<_MotionCard>
    with SingleTickerProviderStateMixin {
  late final AnimationController _controller;
  final Stopwatch _stopwatch = Stopwatch();
  int _pulses = 0;
  bool _wasExpanded = false;

  @override
  void initState() {
    super.initState();
    _controller = AnimationController(
      vsync: this,
      duration: Duration(milliseconds: (kPulseHalfSeconds * 2 * 1000).round()),
    )..addListener(_onTick);
    _syncMotion();
  }

  @override
  void didUpdateWidget(covariant _MotionCard oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.reducedMotion != widget.reducedMotion) {
      _syncMotion();
    }
  }

  void _syncMotion() {
    if (widget.reducedMotion) {
      _controller.stop();
      // Resetting to 0 must not count as a pulse: the listener sees the jump
      // to the expanded value and would increment the counter.
      _controller.removeListener(_onTick);
      _controller.value = 0;
      _controller.addListener(_onTick);
      _stopwatch.stop();
      _wasExpanded = false;
    } else {
      _stopwatch.start();
      _controller.repeat();
    }
  }

  void _onTick() {
    final expanded = _controller.value < 0.5;
    if (expanded && !_wasExpanded) {
      _pulses++;
    }
    _wasExpanded = expanded;
  }

  @override
  void dispose() {
    _controller
      ..removeListener(_onTick)
      ..dispose();
    _stopwatch.stop();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final duration = widget.reducedMotion
        ? Duration.zero
        : const Duration(milliseconds: 650);

    return AnimatedBuilder(
      animation: _controller,
      builder: (context, child) {
        final expanded = !widget.reducedMotion && _controller.value < 0.5;
        final size = expanded ? 72.0 : 56.0;
        final color = expanded ? scheme.tertiary : scheme.primary;
        final opacity = expanded ? 1.0 : 0.35;

        return _PrimitiveCard(
          title: 'Motion & Reactive',
          children: [
            const _Caption('AnimatedBox · Spring-Größe und -Farbe'),
            Row(
              spacing: 12,
              children: [
                AnimatedContainer(
                  duration: duration,
                  curve: Curves.easeOutBack,
                  width: size,
                  height: size,
                  decoration: BoxDecoration(
                    color: color,
                    borderRadius: BorderRadius.circular(14),
                  ),
                ),
                Text(
                  expanded ? 'expand' : 'collapse',
                  style: TextStyle(
                    fontSize: 11,
                    color: scheme.onSurfaceVariant,
                  ),
                ),
              ],
            ),
            const _Caption('AnimatedOpacity · Puls'),
            AnimatedOpacity(
              duration: duration,
              opacity: opacity,
              child: Container(
                width: 140,
                height: 48,
                alignment: Alignment.center,
                decoration: BoxDecoration(
                  color: scheme.secondaryContainer,
                  borderRadius: BorderRadius.circular(12),
                ),
                child: Text(
                  'Fade',
                  style: TextStyle(
                    fontSize: 11,
                    color: scheme.onSecondaryContainer,
                  ),
                ),
              ),
            ),
            const SizedBox(height: 8),
            Text(
              'ReactiveText · $_pulses Pulse · '
              '${_stopwatch.elapsed.inSeconds} s Laufzeit',
              style: TextStyle(fontSize: 11, color: scheme.primary),
            ),
            const _Caption(
              'Reduced Motion lässt alle Federn sofort einrasten.',
            ),
          ],
        );
      },
    );
  }
}

// ---------------------------------------------------------------------------
// Wave-7 primitive cards (layout boxes, display/motion, paging, input/overlays)
// ---------------------------------------------------------------------------

/// Small rounded demo tile with optional centered 11 sp label.
Widget _demoTile({
  required Color color,
  double width = 44,
  double height = 44,
  double radius = 8,
  Widget? child,
}) {
  return Container(
    width: width,
    height: height,
    alignment: child == null ? null : Alignment.center,
    decoration: BoxDecoration(
      color: color,
      borderRadius: BorderRadius.circular(radius),
    ),
    child: child,
  );
}

/// 11 sp label line used inside the demo tiles and status rows.
Widget _microLabel(String text, Color color, {double size = 11}) {
  return Text(
    text,
    style: TextStyle(fontSize: size, color: color),
  );
}

/// Fixed-width `OverflowBar` pill.
Widget _demoPill({
  required String label,
  required Color background,
  required Color foreground,
  double width = 72,
}) {
  return Container(
    width: width,
    height: 28,
    alignment: Alignment.center,
    decoration: BoxDecoration(
      color: background,
      borderRadius: BorderRadius.circular(999),
    ),
    child: _microLabel(label, foreground),
  );
}

class _LayoutBoxesCard extends StatelessWidget {
  const _LayoutBoxesCard();

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;

    Widget tableCell(String text, Color bg, Color fg) {
      return Container(
        height: 26,
        alignment: Alignment.centerLeft,
        padding: const EdgeInsets.symmetric(horizontal: 6),
        color: bg,
        child: _microLabel(text, fg),
      );
    }

    return _PrimitiveCard(
      title: 'Layout-Boxen & Table',
      children: [
        const _Caption('ConstrainedBox · tight 180 × 40'),
        ConstrainedBox(
          constraints: const BoxConstraints.tightFor(width: 180, height: 40),
          child: Container(
            alignment: Alignment.center,
            decoration: BoxDecoration(
              color: scheme.primaryContainer,
              borderRadius: BorderRadius.circular(8),
            ),
            child: _microLabel('tight 180 × 40', scheme.onPrimaryContainer),
          ),
        ),
        const _Caption('LimitedBox · max 200 × 40'),
        LimitedBox(
          maxWidth: 200,
          maxHeight: 40,
          child: Container(
            width: 200,
            height: 40,
            alignment: Alignment.center,
            decoration: BoxDecoration(
              color: scheme.secondaryContainer,
              borderRadius: BorderRadius.circular(8),
            ),
            child: _microLabel('max 200 × 40', scheme.onSecondaryContainer),
          ),
        ),
        const _Caption('FractionallySizedBox · 60 % × 90 %'),
        SizedBox(
          width: 220,
          height: 40,
          child: DecoratedBox(
            decoration: BoxDecoration(
              color: scheme.surfaceContainerHighest,
              borderRadius: BorderRadius.circular(8),
            ),
            child: FractionallySizedBox(
              widthFactor: 0.6,
              heightFactor: 0.9,
              alignment: Alignment.centerLeft,
              child: Container(
                alignment: Alignment.center,
                decoration: BoxDecoration(
                  color: scheme.tertiaryContainer,
                  borderRadius: BorderRadius.circular(6),
                ),
                child: _microLabel('60 %', scheme.onTertiaryContainer),
              ),
            ),
          ),
        ),
        const _Caption('IndexedStack · Index 1'),
        SizedBox(
          width: 220,
          height: 44,
          child: IndexedStack(
            index: 1,
            children: [
              _demoTile(
                width: 220,
                height: 44,
                radius: 0,
                color: scheme.surfaceContainerHighest,
                child: _microLabel('Index 0', scheme.onSurfaceVariant),
              ),
              _demoTile(
                width: 220,
                height: 44,
                radius: 0,
                color: scheme.primaryContainer,
                child: _microLabel('Index 1', scheme.onPrimaryContainer),
              ),
              _demoTile(
                width: 220,
                height: 44,
                radius: 0,
                color: scheme.secondaryContainer,
                child: _microLabel('Index 2', scheme.onSecondaryContainer),
              ),
            ],
          ),
        ),
        const _Caption('Visibility · sichtbar / erhalten / entfernt'),
        Row(
          spacing: 8,
          children: [
            _Swatch(color: scheme.primary, size: 34),
            Visibility(
              visible: false,
              maintainSize: true,
              maintainAnimation: true,
              maintainState: true,
              child: _Swatch(color: scheme.secondary, size: 34),
            ),
            Visibility(
              visible: false,
              child: _Swatch(color: scheme.tertiary, size: 34),
            ),
            _microLabel('2 erhalten · 3 entfernt', scheme.onSurfaceVariant),
          ],
        ),
        const _Caption('Offstage · Kind nicht im Layout'),
        Row(
          spacing: 8,
          children: [
            Offstage(
              offstage: true,
              child: _Swatch(color: scheme.primary, size: 34),
            ),
            _microLabel('offstage', scheme.onSurfaceVariant),
          ],
        ),
        const _Caption('Table · 3 Spalten'),
        Table(
          columnWidths: const <int, TableColumnWidth>{
            0: FlexColumnWidth(2),
            1: FlexColumnWidth(1),
            2: FlexColumnWidth(1),
          },
          children: <TableRow>[
            TableRow(
              children: [
                tableCell(
                  'Kennzahl',
                  scheme.surfaceContainerHighest,
                  scheme.onSurfaceVariant,
                ),
                tableCell(
                  'Ist',
                  scheme.surfaceContainerHighest,
                  scheme.onSurfaceVariant,
                ),
                tableCell(
                  'Plan',
                  scheme.surfaceContainerHighest,
                  scheme.onSurfaceVariant,
                ),
              ],
            ),
            TableRow(
              children: [
                tableCell(
                  'Ertrag',
                  scheme.surfaceContainerHigh,
                  scheme.onSurface,
                ),
                tableCell('12', scheme.surfaceContainerHigh, scheme.onSurface),
                tableCell('10', scheme.surfaceContainerHigh, scheme.onSurface),
              ],
            ),
            TableRow(
              children: [
                tableCell('Kosten', scheme.surfaceContainer, scheme.onSurface),
                tableCell('4', scheme.surfaceContainer, scheme.onSurface),
                tableCell('5', scheme.surfaceContainer, scheme.onSurface),
              ],
            ),
          ],
        ),
        const _Caption('OverflowBar · passt'),
        OverflowBar(
          spacing: 8,
          overflowSpacing: 4,
          children: [
            for (final label in const <String>['OK', 'Abbrechen', 'Mehr'])
              _demoPill(
                label: label,
                background: scheme.secondaryContainer,
                foreground: scheme.onSecondaryContainer,
              ),
          ],
        ),
        const _Caption('OverflowBar · Umbruch'),
        OverflowBar(
          spacing: 8,
          overflowSpacing: 4,
          children: [
            for (final label in const <String>[
              'Erste Aktion',
              'Zweite Aktion',
              'Dritte Aktion',
            ])
              _demoPill(
                label: label,
                background: scheme.tertiaryContainer,
                foreground: scheme.onTertiaryContainer,
                width: 150,
              ),
          ],
        ),
      ],
    );
  }
}

class _DisplayMotionCard extends StatelessWidget {
  const _DisplayMotionCard({required this.reducedMotion});

  final bool reducedMotion;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final Duration duration = reducedMotion
        ? Duration.zero
        : const Duration(milliseconds: 400);

    Widget transformSlot({required String label, required Widget child}) {
      return Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          child,
          const SizedBox(height: 4),
          _microLabel(label, scheme.onSurfaceVariant, size: 10),
        ],
      );
    }

    return _PrimitiveCard(
      title: 'Display & Motion',
      children: [
        const _Caption('ClipRect · harter AABB-Clip'),
        SizedBox(
          width: 240,
          height: 44,
          child: ClipRect(
            child: OverflowBox(
              maxWidth: 300,
              alignment: Alignment.topLeft,
              child: SizedBox(
                width: 300,
                height: 44,
                child: Row(
                  children: [
                    for (final color in <Color>[
                      scheme.primary,
                      scheme.secondary,
                      scheme.tertiary,
                      scheme.error,
                    ])
                      SizedBox(
                        width: 75,
                        height: 44,
                        child: ColoredBox(color: color),
                      ),
                  ],
                ),
              ),
            ),
          ),
        ),
        const _Caption('FractionalTranslation · 25 % / 10 %'),
        SizedBox(
          width: 200,
          height: 40,
          child: DecoratedBox(
            decoration: BoxDecoration(
              color: scheme.surfaceContainerHighest,
              borderRadius: BorderRadius.circular(8),
            ),
            child: Align(
              alignment: Alignment.centerLeft,
              child: FractionalTranslation(
                translation: const Offset(0.25, 0.1),
                child: _demoTile(
                  width: 80,
                  height: 32,
                  radius: 6,
                  color: scheme.primaryContainer,
                  child: _microLabel('25 %', scheme.onPrimaryContainer),
                ),
              ),
            ),
          ),
        ),
        const _Caption('UiTextOverflow · Clip'),
        SizedBox(
          width: 200,
          height: 20,
          child: ClipRect(
            child: Align(
              alignment: Alignment.topLeft,
              child: Text(
                'UiTextOverflow · ein langer Text ohne Zeilenumbruch wird '
                'beschnitten',
                maxLines: 1,
                softWrap: false,
                overflow: TextOverflow.clip,
                style: TextStyle(fontSize: 11, color: scheme.onSurface),
              ),
            ),
          ),
        ),
        const _Caption('AnimatedCrossFade · first'),
        // Tight bounds keep the internal `RenderAnimatedSize` stable while the
        // responsive card raster reflows (a size change during layout would
        // re-dirty it in `performLayout`; with a zero duration the assertion
        // fires before the animation can even start).
        SizedBox(
          width: 200,
          height: 44,
          child: AnimatedCrossFade(
            crossFadeState: CrossFadeState.showFirst,
            duration: duration,
            firstChild: _demoTile(
              width: 200,
              height: 44,
              color: scheme.primaryContainer,
              child: _microLabel('first', scheme.onPrimaryContainer),
            ),
            secondChild: _demoTile(
              width: 200,
              height: 44,
              color: scheme.tertiaryContainer,
              child: _microLabel('second', scheme.onTertiaryContainer),
            ),
          ),
        ),
        const _Caption(
          'AnimatedScale 1.15 · AnimatedRotation 0.25 · AnimatedSlide 0.15',
        ),
        Row(
          spacing: 12,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            transformSlot(
              label: 'scale 1.15',
              child: AnimatedScale(
                scale: 1.15,
                duration: duration,
                child: _demoTile(color: scheme.secondaryContainer),
              ),
            ),
            transformSlot(
              label: '0.25 turns',
              child: AnimatedRotation(
                turns: 0.25,
                duration: duration,
                child: _demoTile(color: scheme.tertiaryContainer),
              ),
            ),
            transformSlot(
              label: '0.15 offset',
              child: AnimatedSlide(
                offset: const Offset(0.15, 0),
                duration: duration,
                child: _demoTile(color: scheme.primaryContainer),
              ),
            ),
          ],
        ),
        const _Caption('FadeInImage · 700 ms'),
        Row(
          spacing: 8,
          children: [
            FadeInImage(
              image: MemoryImage(_kDotPng),
              placeholder: MemoryImage(_kDotPng),
              width: 64,
              height: 64,
              fit: BoxFit.cover,
              fadeInDuration: reducedMotion
                  ? Duration.zero
                  : const Duration(milliseconds: 700),
            ),
            _microLabel('Platzhalter → Zielbild', scheme.onSurfaceVariant),
          ],
        ),
      ],
    );
  }
}

class _ScrollPagingCard extends StatefulWidget {
  const _ScrollPagingCard();

  @override
  State<_ScrollPagingCard> createState() => _ScrollPagingCardState();
}

class _ScrollPagingCardState extends State<_ScrollPagingCard> {
  final ScrollController _pinnedController = ScrollController();
  final ScrollController _virtualController = ScrollController();
  final PageController _pageController = PageController(initialPage: 1);

  @override
  void dispose() {
    _pinnedController.dispose();
    _virtualController.dispose();
    _pageController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final ScrollBehavior noAutoScrollbars = ScrollConfiguration.of(context)
        .copyWith(scrollbars: false);
    final List<(Color, Color)> pageColors = <(Color, Color)>[
      (scheme.primaryContainer, scheme.onPrimaryContainer),
      (scheme.secondaryContainer, scheme.onSecondaryContainer),
      (scheme.tertiaryContainer, scheme.onTertiaryContainer),
    ];

    Widget frame({required double height, required Widget child}) {
      return Container(
        height: height,
        clipBehavior: Clip.antiAlias,
        decoration: BoxDecoration(
          color: scheme.surfaceContainerLow,
          borderRadius: BorderRadius.circular(8),
        ),
        child: child,
      );
    }

    Widget rows({
      required ScrollController? controller,
      required String prefix,
      required int count,
      bool alternate = false,
    }) {
      return ListView.builder(
        primary: false,
        controller: controller,
        padding: EdgeInsets.zero,
        itemExtent: 26,
        itemCount: count,
        itemBuilder: (context, index) {
          return Container(
            padding: const EdgeInsets.symmetric(horizontal: 8),
            alignment: Alignment.centerLeft,
            color: alternate
                ? (index.isEven
                      ? scheme.surfaceContainerHigh
                      : scheme.surfaceContainer)
                : null,
            child: _microLabel('$prefix ${index + 1}', scheme.onSurface),
          );
        },
      );
    }

    return _PrimitiveCard(
      title: 'Scroll & Paging',
      children: [
        const _Caption('ScrollView · Standard-Scrollbar (Hover/Fade)'),
        frame(
          height: 90,
          child: ScrollConfiguration(
            behavior: noAutoScrollbars,
            child: Scrollbar(
              thumbVisibility: false,
              trackVisibility: false,
              child: rows(controller: null, prefix: 'Standard-Zeile', count: 8),
            ),
          ),
        ),
        const _Caption('ScrollView · thumbVisibility + trackVisibility'),
        frame(
          height: 90,
          child: ScrollConfiguration(
            behavior: noAutoScrollbars,
            child: Scrollbar(
              controller: _pinnedController,
              thumbVisibility: true,
              trackVisibility: true,
              child: rows(
                controller: _pinnedController,
                prefix: 'Fixierte Zeile',
                count: 8,
                alternate: true,
              ),
            ),
          ),
        ),
        const _Caption('VirtualListView · 200 Einträge, Scrollbar sichtbar'),
        frame(
          height: 110,
          child: ScrollConfiguration(
            behavior: noAutoScrollbars,
            child: Scrollbar(
              controller: _virtualController,
              thumbVisibility: true,
              child: ListView.builder(
                key: const ValueKey<String>('gallery-paging-virtual'),
                primary: false,
                controller: _virtualController,
                padding: EdgeInsets.zero,
                itemExtent: 26,
                itemCount: kPagingItemCount,
                itemBuilder: (context, index) {
                  return Container(
                    padding: const EdgeInsets.symmetric(horizontal: 8),
                    alignment: Alignment.centerLeft,
                    color: index.isEven
                        ? scheme.surfaceContainerHigh
                        : scheme.surfaceContainer,
                    child: _microLabel(
                      'Seitenzeile ${(index + 1).toString().padLeft(4, '0')}',
                      scheme.onSurface,
                    ),
                  );
                },
              ),
            ),
          ),
        ),
        const _Caption('PageView · 3 Seiten, Start Seite 1'),
        SizedBox(
          width: 220,
          height: 88,
          child: ClipRRect(
            borderRadius: BorderRadius.circular(8),
            child: PageView(
              controller: _pageController,
              children: <Widget>[
                for (var index = 0; index < pageColors.length; index++)
                  Container(
                    color: pageColors[index].$1,
                    alignment: Alignment.center,
                    child: _microLabel(
                      'Seite ${index + 1}',
                      pageColors[index].$2,
                    ),
                  ),
              ],
            ),
          ),
        ),
      ],
    );
  }
}

class _InputOverlaysCard extends StatefulWidget {
  const _InputOverlaysCard();

  @override
  State<_InputOverlaysCard> createState() => _InputOverlaysCardState();
}

class _InputOverlaysCardState extends State<_InputOverlaysCard> {
  final MenuController _menu = MenuController();
  final ValueNotifier<int> _events = ValueNotifier<int>(0);
  String _lastGesture = 'Tap';
  bool _dismissed = false;

  @override
  void dispose() {
    _events.dispose();
    super.dispose();
  }

  void _record(String gesture) {
    _lastGesture = gesture;
    _events.value = _events.value + 1;
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;

    Widget fullWidthBox({required double height, required Widget child}) {
      return Container(
        width: double.infinity,
        height: height,
        alignment: Alignment.center,
        decoration: BoxDecoration(
          color: scheme.surfaceContainerHighest,
          borderRadius: BorderRadius.circular(8),
        ),
        child: child,
      );
    }

    return _PrimitiveCard(
      title: 'Input & Overlays',
      children: [
        const _Caption('MouseRegion · Hover-Ziel, Cursor Pointer'),
        MouseRegion(
          cursor: SystemMouseCursors.click,
          child: fullWidthBox(
            height: 36,
            child: _microLabel('MouseRegion · Hover-Ziel', scheme.onSurface),
          ),
        ),
        const _Caption('GestureDetector · Tap / DoubleTap / LongPress'),
        GestureDetector(
          key: const ValueKey<String>('gallery-gesture'),
          onTap: () => _record('Tap'),
          onDoubleTap: () => _record('DoubleTap'),
          onLongPress: () => _record('LongPress'),
          child: Container(
            width: double.infinity,
            height: 36,
            alignment: Alignment.center,
            decoration: BoxDecoration(
              color: scheme.primaryContainer,
              borderRadius: BorderRadius.circular(8),
            ),
            child: _microLabel(
              'Tippen / doppelt / lang drücken',
              scheme.onPrimaryContainer,
            ),
          ),
        ),
        ValueListenableBuilder<int>(
          valueListenable: _events,
          builder: (context, events, _) {
            return Padding(
              padding: const EdgeInsets.only(top: 4),
              child: _microLabel(
                'zuletzt: $_lastGesture · $events Ereignisse',
                scheme.onSurfaceVariant,
              ),
            );
          },
        ),
        const _Caption('Dismissible · nach links wischen'),
        if (!_dismissed)
          Dismissible(
            key: const ValueKey<String>('gallery-dismissible'),
            direction: DismissDirection.endToStart,
            onDismissed: (direction) {
              setState(() => _dismissed = true);
              _record('Dismiss');
            },
            child: Container(
              width: double.infinity,
              height: 40,
              alignment: Alignment.centerLeft,
              padding: const EdgeInsets.symmetric(horizontal: 10),
              decoration: BoxDecoration(
                color: scheme.surfaceContainerHigh,
                borderRadius: BorderRadius.circular(8),
              ),
              child: _microLabel(
                'Dismissible · nach links wischen',
                scheme.onSurface,
              ),
            ),
          ),
        const _Caption('OverlayAnchorPlacement · Anker-Menü (below start)'),
        MenuAnchor(
          controller: _menu,
          menuChildren: <Widget>[
            MenuItemButton(
              onPressed: () => _menu.close(),
              child: const Text('Anchor · below start'),
            ),
          ],
          builder: (context, controller, _) {
            return GestureDetector(
              key: const ValueKey<String>('gallery-anchor'),
              onTap: () {
                if (controller.isOpen) {
                  controller.close();
                } else {
                  controller.open();
                }
              },
              child: Container(
                width: double.infinity,
                height: 36,
                alignment: Alignment.center,
                decoration: BoxDecoration(
                  color: scheme.secondaryContainer,
                  borderRadius: BorderRadius.circular(8),
                ),
                child: _microLabel('Anker-Menü', scheme.onSecondaryContainer),
              ),
            );
          },
        ),
        const _Caption('PopScope · Veto-Guard'),
        PopScope(
          canPop: false,
          onPopInvokedWithResult: (didPop, result) {},
          child: fullWidthBox(
            height: 32,
            child: _microLabel(
              'PopScope · canPop: false',
              scheme.onSurfaceVariant,
            ),
          ),
        ),
        const _Caption('ReactiveEffect · Rebuild-Zähler'),
        SizedBox(
          width: double.infinity,
          height: 28,
          child: Align(
            alignment: Alignment.centerLeft,
            child: ValueListenableBuilder<int>(
              valueListenable: _events,
              builder: (context, events, _) {
                return Container(
                  width: 120 + 16.0 * events,
                  height: 28,
                  alignment: Alignment.center,
                  decoration: BoxDecoration(
                    color: scheme.tertiaryContainer,
                    borderRadius: BorderRadius.circular(8),
                  ),
                  child: _microLabel(
                    'ReactiveEffect · $events',
                    scheme.onTertiaryContainer,
                  ),
                );
              },
            ),
          ),
        ),
      ],
    );
  }
}

class _Swatch extends StatelessWidget {
  const _Swatch({required this.color, this.size, this.width, this.height});

  final Color color;
  final double? size;
  final double? width;
  final double? height;

  @override
  Widget build(BuildContext context) {
    return Container(
      width: size ?? width,
      height: size ?? height,
      decoration: BoxDecoration(
        color: color,
        borderRadius: BorderRadius.circular(8),
      ),
    );
  }
}

// ---------------------------------------------------------------------------
// Material Design 3 components
// ---------------------------------------------------------------------------

/// Lays out section cells in the gallery's wrapping grid.
///
/// With an active `--section` filter every other section collapses to zero
/// height, but a `Wrap` would still give each of them a row and a `runSpacing`
/// gap. A filtered preview therefore stacks the cells in a column, so the one
/// visible section starts right below the control bar like in the Bevy gallery.
Widget _sectionCells(List<Widget> cells, double width) {
  final sized = [for (final cell in cells) SizedBox(width: width, child: cell)];
  if (gallerySectionFilter != null) {
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: sized,
    );
  }
  return Wrap(
    spacing: 16,
    runSpacing: 16,
    crossAxisAlignment: WrapCrossAlignment.start,
    children: sized,
  );
}

class _ComponentsGrid extends StatelessWidget {
  const _ComponentsGrid();

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) {
        // MD3 section cells carry dense component rows (for example the
        // selection toolbar with four action labels), so they need more room
        // than the primitive cards. At the 1280 reference surface this yields
        // two columns instead of three and keeps every section overflow-free.
        final columns = _columnsFor(constraints.maxWidth, 440);
        final sectionWidth =
            (constraints.maxWidth - 16 * (columns - 1)) / columns;
        return _sectionCells(const [
          _ActionsSection(),
          _CommunicationSection(),
          _ContainmentSection(),
          _NavigationSection(),
          _SelectionSection(),
          _TextInputSection(),
        ], sectionWidth);
      },
    );
  }
}

class _Section extends StatelessWidget {
  const _Section({required this.title, required this.children});

  final String title;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    gallerySectionTitles.add(title);
    final filter = gallerySectionFilter;
    if (filter != null && filter != title) {
      return const SizedBox.shrink();
    }
    final scheme = Theme.of(context).colorScheme;
    // Same minimum height as the Bevy gallery's section cells; a filtered
    // preview hugs its content instead of filling the viewport.
    return LayoutBuilder(
      builder: (context, constraints) {
        // The mobile preset narrows the cell enough that the widest component
        // rows (the four-action selection toolbar) would no longer fit inside
        // the 16 dp inset. Trim the horizontal inset on narrow cells only; the
        // desktop and tablet cells keep the 16 dp padding.
        final horizontalPadding = constraints.maxWidth < 440 ? 6.0 : 16.0;
        return Container(
          constraints: const BoxConstraints(minHeight: 260),
          decoration: BoxDecoration(
            color: scheme.surfaceContainerLow,
            borderRadius: BorderRadius.circular(16),
            border: Border.all(color: scheme.outlineVariant),
          ),
          padding: EdgeInsets.symmetric(
            horizontal: horizontalPadding,
            vertical: 16,
          ),
          // A transparent `Material` sits between the section's decorated box
          // and its children. `ListTile` paints its background and ink
          // splashes on the nearest `Material` ancestor; without this layer
          // the section's `DecoratedBox` would hide them (the framework
          // reports that as "ListTile background color or ink splashes may be
          // invisible").
          child: Material(
            type: MaterialType.transparency,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Text(
                  title,
                  style: TextStyle(
                    fontSize: 20,
                    fontWeight: FontWeight.w500,
                    color: scheme.onSurface,
                  ),
                ),
                const SizedBox(height: 12),
                ...children,
              ],
            ),
          ),
        );
      },
    );
  }
}

/// Lays out several sibling sections as grid cells (same flow as the Bevy
/// gallery's wrapping grid). Spacer `SizedBox`es between sections are dropped.
class _SectionFlow extends StatelessWidget {
  const _SectionFlow({required this.children});

  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    final cells = children
        .where((c) => !(c is SizedBox && c.child == null))
        .toList();
    return LayoutBuilder(
      builder: (context, constraints) {
        final columns = _columnsFor(constraints.maxWidth, 320);
        final width = (constraints.maxWidth - 16 * (columns - 1)) / columns;
        return _sectionCells(cells, width);
      },
    );
  }
}
