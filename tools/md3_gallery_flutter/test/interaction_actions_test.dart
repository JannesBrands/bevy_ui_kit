// Runtime verification of the Flutter "Actions" gallery section.
//
// Scope: `lib/sections/actions.dart` rendered through
// `GalleryApp(sectionFilter: 'Actions', initialReducedMotion: false)`.
//
// The gallery imports `package:material_ui/material_ui.dart` (the Material
// library extracted from the Flutter framework), so every runtime citation
// below points at the compiled implementation in
// `~/.pub-cache/hosted/pub.dev/material_ui-1.12.0/lib/src/…` and names the
// equivalent Flutter SDK file/line where the brief refers to one.
//
// The harness is deterministic: a fixed 1280×900 / DPR 1 surface, fonts loaded
// like `test/capture_sections_test.dart`, time advanced only through
// `tester.pump(Duration)`, and no golden/screenshot comparisons. Hover uses a
// real mouse gesture so the `MouseTracker`/`InkWell` pipeline runs.
//
// Run with:
//   flutter test test/interaction_actions_test.dart

import 'package:flutter/gestures.dart'
    show kLongPressTimeout, kTouchSlop, PointerDeviceKind;
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:md3_gallery_flutter/main.dart';

// ---------------------------------------------------------------------------
// Harness
// ---------------------------------------------------------------------------

const String _actions = 'Actions';

/// The gallery's MD3 surface at the reference capture size.
///
/// `capture_sections_test.dart` uses the same viewport; the filtered preview
/// renders exactly one section, so all finders below are unambiguous.
Future<void> _pumpGallery(WidgetTester tester) async {
  tester.view.devicePixelRatio = 1.0;
  tester.view.physicalSize = const Size(1280, 900);
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    const GalleryApp(sectionFilter: _actions, initialReducedMotion: false),
  );
  await tester.pump();
}

ColorScheme _scheme(WidgetTester tester) =>
    Theme.of(tester.element(find.text(_actions))).colorScheme;

/// The `_ActionGroup` column that owns [caption].
///
/// `lib/sections/actions.dart:697-733` builds every preview group as
/// `Padding > Column [caption, gap, child]`; the nearest `Column` ancestor of
/// the caption text is therefore the group itself.
Finder _group(String caption) =>
    find.ancestor(of: find.text(caption), matching: find.byType(Column)).first;

Finder _inGroup(String caption, Finder matching) =>
    find.descendant(of: _group(caption), matching: matching);

/// The single [InkWell] a Flutter button/icon-button/FAB builds.
///
/// `ButtonStyleButton` wraps its content in exactly one InkWell
/// (`material_ui-1.12.0/lib/src/button_style_button.dart:583-600`);
/// `IconButton` and `FloatingActionButton` route through it as well.
Finder _inkIn(Finder ancestor) =>
    find.descendant(of: ancestor, matching: find.byType(InkWell)).first;

/// Tooltips are built around the button, so the FAB/IconButton is an ancestor
/// of the `RawTooltip` that `find.byTooltip` matches.
Finder _fabOf(Finder tooltip) => find
    .ancestor(of: tooltip, matching: find.byType(FloatingActionButton))
    .first;

Finder _iconButtonOf(Finder tooltip) =>
    find.ancestor(of: tooltip, matching: find.byType(IconButton)).first;

/// Live `WidgetState` set of a `ButtonStyleButton`/`IconButton`.
///
/// `_ButtonStyleButtonState.statesController` is public
/// (`button_style_button.dart:351-352`) and is forwarded to the InkWell
/// (`button_style_button.dart:597`); reading it from the InkWell widget keeps
/// the test independent of the private state class.
WidgetStatesController _states(WidgetTester tester, Finder button) =>
    tester.widget<InkWell>(_inkIn(button)).statesController!;

/// Resolved state layer of a button for [state].
///
/// `_ButtonStyleButtonState.build` resolves `ButtonStyle.overlayColor` into the
/// InkWell (`button_style_button.dart:465-468`, `594`); the defaults supply the
/// M3 alpha values.
Color? _stateOverlay(
  WidgetTester tester,
  Finder button,
  WidgetState state, {
  Set<WidgetState> also = const <WidgetState>{},
}) => tester.widget<InkWell>(_inkIn(button)).overlayColor?.resolve(
  <WidgetState>{state, ...also},
);

int _argb(Color color) => color.toARGB32();

Future<void> _reveal(WidgetTester tester, Finder target) async {
  await tester.ensureVisible(target);
  await tester.pump();
}

Future<TestGesture> _mouse(WidgetTester tester) async {
  final TestGesture gesture = await tester.createGesture(
    kind: PointerDeviceKind.mouse,
  );
  await gesture.addPointer(location: Offset.zero);
  addTearDown(gesture.removePointer);
  return gesture;
}

Future<void> _hover(
  WidgetTester tester,
  TestGesture mouse,
  Finder target,
) async {
  await _reveal(tester, target);
  await mouse.moveTo(tester.getCenter(target));
  await tester.pump();
}

/// Moves the mouse off every widget and lets hover fades/tooltip timers finish.
Future<void> _leaveMouse(WidgetTester tester, TestGesture mouse) async {
  await mouse.moveTo(const Offset(1, 1));
  await tester.pump(const Duration(milliseconds: 100));
  await tester.pump(const Duration(milliseconds: 200));
}

Visibility _slot(WidgetTester tester, Finder descendant) =>
    tester.widget<Visibility>(
      find.ancestor(of: descendant, matching: find.byType(Visibility)).first,
    );

/// The crate-shadow wrapper the gallery paints around FABs and extended FABs
/// (`lib/sections/actions.dart`, `_ActionShadow`).
BoxShadow _actionShadow(WidgetTester tester, Finder descendant) {
  final BoxShadow? shadow = _paintedActionShadow(tester, descendant);
  if (shadow == null) {
    fail('no painted _ActionShadow around $descendant');
  }
  return shadow;
}

/// The painted crate shadow around [descendant], or `null` when none exists.
BoxShadow? _paintedActionShadow(WidgetTester tester, Finder descendant) {
  for (final Element element
      in find
          .ancestor(of: descendant, matching: find.byType(DecoratedBox))
          .evaluate()) {
    final Decoration decoration = (element.widget as DecoratedBox).decoration;
    if (decoration is BoxDecoration &&
        decoration.boxShadow != null &&
        decoration.boxShadow!.isNotEmpty) {
      return decoration.boxShadow!.first;
    }
  }
  return null;
}

RoundedRectangleBorder _roundedShape(ShapeBorder? shape) {
  expect(shape, isA<RoundedRectangleBorder>());
  return shape! as RoundedRectangleBorder;
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  setUpAll(() async {
    final FontLoader inter = FontLoader('Inter')
      ..addFont(rootBundle.load('assets/fonts/Inter-Variable.ttf'));
    await inter.load();
    try {
      final FontLoader icons = FontLoader('MaterialIcons')
        ..addFont(rootBundle.load('fonts/MaterialIcons-Regular.otf'));
      await icons.load();
    } on Object {
      // The Material icon font is optional for layout/state assertions.
    }
  });

  // -------------------------------------------------------------------------
  // Hover
  // -------------------------------------------------------------------------

  testWidgets('hover sets WidgetState.hovered and the M3 8 % overlay for all '
      'five button variants', (tester) async {
    await _pumpGallery(tester);
    final ColorScheme scheme = _scheme(tester);
    final TestGesture mouse = await _mouse(tester);

    // M3 state layer: hovered = 8 %, pressed/focused = 10 %.
    // material_ui filled/tonal/outlined/elevated/text defaults:
    //   generated/filled_button_defaults_m3.g.dart:44-56        (onPrimary)
    //   generated/filled_tonal_button_defaults_m3.g.dart:44-56  (onSecondaryContainer)
    //   generated/outlined_button_defaults_m3.g.dart:39-51      (primary)
    //   generated/elevated_button_defaults_m3.g.dart:44-56      (primary)
    //   generated/text_button_defaults_m3.g.dart:39-51          (primary)
    // Flutter SDK equivalents: filled_button.dart:568-575,
    // elevated_button.dart:548-559, outlined_button.dart:490-500,
    // text_button.dart:523-533.
    final List<(String, Finder, Color)> cases = <(String, Finder, Color)>[
      (
        'filled',
        _inGroup(
          'Buttons – Variants',
          find.widgetWithText(FilledButton, 'Filled'),
        ),
        scheme.onPrimary,
      ),
      (
        'tonal',
        _inGroup(
          'Buttons – Variants',
          find.widgetWithText(FilledButton, 'Tonal'),
        ),
        scheme.onSecondaryContainer,
      ),
      (
        'outlined',
        _inGroup(
          'Buttons – Variants',
          find.widgetWithText(OutlinedButton, 'Outlined'),
        ),
        scheme.primary,
      ),
      (
        'elevated',
        _inGroup(
          'Buttons – Variants',
          find.widgetWithText(ElevatedButton, 'Elevated'),
        ),
        scheme.primary,
      ),
      (
        'text',
        _inGroup('Buttons – Variants', find.widgetWithText(TextButton, 'Text')),
        scheme.primary,
      ),
    ];

    for (final (String name, Finder button, Color overlayBase) in cases) {
      await _hover(tester, mouse, button);
      final Set<WidgetState> states = _states(tester, button).value;
      expect(
        states,
        contains(WidgetState.hovered),
        reason:
            '$name must expose hovered after a mouse move '
            '(ink_well.dart:1379-1384 updates _hovering).',
      );
      expect(states, isNot(contains(WidgetState.pressed)));
      expect(states, isNot(contains(WidgetState.focused)));
      expect(states, isNot(contains(WidgetState.disabled)));

      expect(
        _argb(_stateOverlay(tester, button, WidgetState.hovered)!),
        _argb(overlayBase.withValues(alpha: 0.08)),
        reason: '$name hover overlay must be 8 % of its state-layer colour.',
      );
      expect(
        _argb(_stateOverlay(tester, button, WidgetState.pressed)!),
        _argb(overlayBase.withValues(alpha: 0.10)),
      );
      expect(
        _argb(_stateOverlay(tester, button, WidgetState.focused)!),
        _argb(overlayBase.withValues(alpha: 0.10)),
      );
    }

    // A hover never activates: the button keeps its enabled state only.
    await _leaveMouse(tester, mouse);
    expect(
      _states(
        tester,
        _inGroup(
          'Buttons – Variants',
          find.widgetWithText(FilledButton, 'Filled'),
        ),
      ).value,
      isEmpty,
    );
  });

  testWidgets('hover fades over 50 ms and the button theme animation runs '
      'kThemeChangeDuration = 200 ms', (tester) async {
    await _pumpGallery(tester);
    final Finder filled = _inGroup(
      'Buttons – Variants',
      find.widgetWithText(FilledButton, 'Filled'),
    );
    await _reveal(tester, filled);
    expect(tester.binding.transientCallbackCount, 0);

    final TestGesture mouse = await _mouse(tester);
    await mouse.moveTo(tester.getCenter(filled));
    await tester.pump();
    expect(_states(tester, filled).value, contains(WidgetState.hovered));

    // InkWell fades hover/focus in 50 ms and pressed in 200 ms
    // (material_ui-1.12.0/lib/src/ink_well.dart:1034-1041).
    expect(tester.binding.transientCallbackCount, greaterThan(0));
    final int running = tester.binding.transientCallbackCount;
    await tester.pump(const Duration(milliseconds: 25));
    expect(
      tester.binding.transientCallbackCount,
      running,
      reason: 'the hover highlight is still fading after 25 ms',
    );
    await tester.pump(const Duration(milliseconds: 26));
    expect(
      tester.binding.transientCallbackCount,
      lessThan(running),
      reason:
          'the 50 ms hover highlight must be the first animation to finish '
          '(ink_well.dart:1039)',
    );

    // The button's Material animates its own theme over 200 ms
    // (kThemeChangeDuration, material_ui constants.dart:39; the same constant
    // as Flutter SDK constants.dart:39).
    final Material material = tester.widget<Material>(
      find.descendant(of: filled, matching: find.byType(Material)).first,
    );
    expect(material.animationDuration, kThemeChangeDuration);
    expect(kThemeChangeDuration, const Duration(milliseconds: 200));

    await tester.pump(const Duration(milliseconds: 200));
    expect(tester.binding.transientCallbackCount, 0);
    await _leaveMouse(tester, mouse);
  });

  // -------------------------------------------------------------------------
  // Press / click / disabled
  // -------------------------------------------------------------------------

  testWidgets('pressing a button sets WidgetState.pressed; disabled buttons '
      'never press and keep their state', (tester) async {
    await _pumpGallery(tester);
    final Finder filled = _inGroup(
      'Buttons – Variants',
      find.widgetWithText(FilledButton, 'Filled'),
    );
    await _reveal(tester, filled);
    expect(tester.widget<InkWell>(_inkIn(filled)).onTap, isNotNull);

    final TestGesture press = await tester.startGesture(
      tester.getCenter(filled),
    );
    await tester.pump(const Duration(milliseconds: 100));
    expect(_states(tester, filled).value, contains(WidgetState.pressed));
    await press.up();
    await tester.pump();
    expect(_states(tester, filled).value, isNot(contains(WidgetState.pressed)));

    // Gallery disabled palette: onSurface container/outline at 12 %,
    // onSurface content at 38 %, transparent overlay, no interaction
    // (`lib/sections/actions.dart:202-228, 986-1021`).
    final List<(String, Finder)> disabledCases = <(String, Finder)>[
      (
        'filled',
        _inGroup(
          'Buttons – Disabled',
          find.widgetWithText(FilledButton, 'Filled'),
        ),
      ),
      (
        'tonal',
        _inGroup(
          'Buttons – Disabled',
          find.widgetWithText(FilledButton, 'Tonal'),
        ),
      ),
      (
        'outlined',
        _inGroup(
          'Buttons – Disabled',
          find.widgetWithText(OutlinedButton, 'Outlined'),
        ),
      ),
      (
        'elevated',
        _inGroup(
          'Buttons – Disabled',
          find.widgetWithText(ElevatedButton, 'Elevated'),
        ),
      ),
      (
        'text',
        _inGroup('Buttons – Disabled', find.widgetWithText(TextButton, 'Text')),
      ),
    ];

    final TestGesture mouse = await _mouse(tester);
    for (final (String name, Finder button) in disabledCases) {
      await _reveal(tester, button);
      expect(tester.widget<ButtonStyleButton>(button).onPressed, isNull);
      expect(tester.widget<InkWell>(_inkIn(button)).onTap, isNull);
      final Set<WidgetState> before = _states(tester, button).value;
      expect(
        before,
        contains(WidgetState.disabled),
        reason: '$name is disabled (button_style_button.dart:355-358).',
      );
      expect(
        _argb(
          tester.widget<InkWell>(_inkIn(button)).overlayColor!.resolve(
            <WidgetState>{WidgetState.disabled},
          )!,
        ),
        _argb(Colors.transparent),
      );

      await tester.tap(button, warnIfMissed: false);
      await tester.pump(const Duration(milliseconds: 100));
      expect(
        _states(tester, button).value,
        before,
        reason: 'a click on a disabled $name must not add pressed/hovered.',
      );

      // Hovering is equally inert (ink_well.dart:1379-1384 only updates the
      // hover highlight while `enabled`).
      await mouse.moveTo(tester.getCenter(button));
      await tester.pump(const Duration(milliseconds: 100));
      expect(_states(tester, button).value, before);
      await _leaveMouse(tester, mouse);
    }
  });

  // -------------------------------------------------------------------------
  // Toggle buttons
  // -------------------------------------------------------------------------

  testWidgets('toggle icon buttons flip isSelected on click; hover does not '
      'activate them and applies the selected/unselected overlay', (
    tester,
  ) async {
    await _pumpGallery(tester);
    final ColorScheme scheme = _scheme(tester);

    final Finder selected = _inGroup(
      'Icon buttons – Toggle',
      find.byTooltip('Star selected'),
    );
    final Finder starSelected = _iconButtonOf(selected);
    expect(
      tester.widget<IconButton>(starSelected).isSelected,
      isTrue,
      reason:
          'the gallery starts with "Star selected" on '
          '(lib/sections/actions.dart:825-830,1052-1058).',
    );

    // IconButton defaults: selected hover = primary 8 %, unselected hover =
    // onSurfaceVariant 8 % (generated/icon_button_defaults_m3.g.dart:41-61).
    expect(
      _argb(
        _stateOverlay(
          tester,
          starSelected,
          WidgetState.hovered,
          also: <WidgetState>{WidgetState.selected},
        )!,
      ),
      _argb(scheme.primary.withValues(alpha: 0.08)),
    );

    final TestGesture mouse = await _mouse(tester);
    await _hover(tester, mouse, starSelected);
    final Set<WidgetState> hoverStates = _states(tester, starSelected).value;
    expect(
      hoverStates,
      containsAll(<WidgetState>[WidgetState.hovered, WidgetState.selected]),
    );
    expect(
      tester.widget<IconButton>(starSelected).isSelected,
      isTrue,
      reason: 'hover must not run onPressed.',
    );
    // Tooltips open on hover with waitDuration 0
    // (material_ui tooltip.dart:624-631, 429-431).
    await tester.pump(const Duration(milliseconds: 16));
    expect(find.text('Star selected'), findsOneWidget);
    await _leaveMouse(tester, mouse);
    expect(find.text('Star selected'), findsNothing);
    expect(
      _states(tester, starSelected).value,
      isNot(contains(WidgetState.hovered)),
    );

    // Click toggles: selected -> unselected -> selected.
    await tester.tap(starSelected);
    await tester.pump();
    expect(tester.widget<IconButton>(starSelected).isSelected, isFalse);
    expect(
      _states(tester, starSelected).value,
      isNot(contains(WidgetState.selected)),
    );
    await tester.tap(starSelected);
    await tester.pump();
    expect(tester.widget<IconButton>(starSelected).isSelected, isTrue);
    expect(_states(tester, starSelected).value, contains(WidgetState.selected));

    final Finder unselected = _iconButtonOf(
      _inGroup('Icon buttons – Toggle', find.byTooltip('Star unselected')),
    );
    expect(tester.widget<IconButton>(unselected).isSelected, isFalse);
    expect(
      _argb(_stateOverlay(tester, unselected, WidgetState.hovered)!),
      _argb(scheme.onSurfaceVariant.withValues(alpha: 0.08)),
    );

    // "Buttons – Toggle" previews are plain ButtonStyleButtons; the gallery's
    // `_toggles` set is not read when these are built
    // (lib/sections/actions.dart:940-971), so no selected state exists to
    // assert.
    final Finder textToggle = _inGroup(
      'Buttons – Toggle',
      find.widgetWithText(OutlinedButton, 'Selected'),
    );
    await _reveal(tester, textToggle);
    await tester.tap(textToggle);
    await tester.pump();
    expect(_states(tester, textToggle).value, isEmpty);
  });

  // -------------------------------------------------------------------------
  // Hold / long press
  // -------------------------------------------------------------------------

  testWidgets('holding shows the tooltip after kLongPressTimeout and cancel '
      'restores the resting state', (tester) async {
    await _pumpGallery(tester);
    final Finder selected = _inGroup(
      'Icon buttons – Toggle',
      find.byTooltip('Star selected'),
    );
    final Finder button = _iconButtonOf(selected);
    await _reveal(tester, button);

    final TestGesture hold = await tester.startGesture(
      tester.getCenter(button),
    );
    await tester.pump(const Duration(milliseconds: 100));
    expect(
      _states(tester, button).value,
      containsAll(<WidgetState>[WidgetState.pressed, WidgetState.selected]),
    );

    // Tooltip default trigger mode is longPress
    // (material_ui tooltip.dart:308-309, 433, 620-625); the platform
    // kLongPressTimeout is 500 ms (Flutter gestures/constants.dart:29).
    expect(kLongPressTimeout, const Duration(milliseconds: 500));
    await tester.pump(kLongPressTimeout);
    expect(
      find.text('Star selected'),
      findsOneWidget,
      reason: 'long press must display the button tooltip.',
    );
    // The long-press recognizer wins the arena, so the tap recognizer is
    // rejected and InkWell clears WidgetState.pressed. This contradicts the
    // brief's assumption that pressed survives.
    expect(_states(tester, button).value, isNot(contains(WidgetState.pressed)));
    expect(
      _states(tester, button).value,
      contains(WidgetState.selected),
      reason: 'the long press must not toggle the button.',
    );

    await hold.cancel();
    await tester.pump();
    expect(_states(tester, button).value, isNot(contains(WidgetState.pressed)));
    await tester.pump(const Duration(milliseconds: 200));
    expect(
      find.text('Star selected'),
      findsNothing,
      reason:
          'pointer cancel dismisses the tooltip (raw_tooltip.dart:752-766, '
          'dismiss delay 100 ms from tooltip.dart:429-431).',
    );
    expect(tester.widget<IconButton>(button).isSelected, isTrue);
  });

  // -------------------------------------------------------------------------
  // Focus
  // -------------------------------------------------------------------------

  testWidgets('requesting focus exposes WidgetState.focused, the 10 % focused '
      'overlay, and unfocus clears it', (tester) async {
    await _pumpGallery(tester);
    final ColorScheme scheme = _scheme(tester);
    final Finder filled = _inGroup(
      'Buttons – Variants',
      find.widgetWithText(FilledButton, 'Filled'),
    );
    await _reveal(tester, filled);

    // The content sits below ButtonStyleButton's InkWell > Focus subtree
    // (material_ui ink_well.dart:1454-1458), so Focus.of resolves that node.
    final FocusNode node = Focus.of(
      tester.element(
        find.descendant(of: filled, matching: find.text('Filled')).first,
      ),
    );
    node.requestFocus();
    await tester.pump();

    expect(_states(tester, filled).value, contains(WidgetState.focused));
    expect(
      _argb(_stateOverlay(tester, filled, WidgetState.focused)!),
      _argb(scheme.onPrimary.withValues(alpha: 0.10)),
      reason:
          'focused state layer is 10 % '
          '(generated/filled_button_defaults_m3.g.dart:52-54).',
    );

    node.unfocus();
    await tester.pump();
    expect(_states(tester, filled).value, isNot(contains(WidgetState.focused)));
  });

  // -------------------------------------------------------------------------
  // Elevation
  // -------------------------------------------------------------------------

  testWidgets('elevated buttons use the M3 elevation tokens and rise from '
      '1 dp to 3 dp on hover over kThemeChangeDuration', (tester) async {
    await _pumpGallery(tester);
    final ColorScheme scheme = _scheme(tester);
    final Finder elevated = _inGroup(
      'Buttons – Variants',
      find.widgetWithText(ElevatedButton, 'Elevated'),
    );
    await _reveal(tester, elevated);

    Material material() => tester.widget<Material>(
      find.descendant(of: elevated, matching: find.byType(Material)).first,
    );

    // The gallery no longer pins the engine elevation to 0: the interactive
    // M3 elevation is back, resting at level 1
    // (generated/elevated_button_defaults_m3.g.dart:66-81).
    expect(material().elevation, 1);
    expect(material().animationDuration, kThemeChangeDuration);
    expect(
      _argb(material().shadowColor!),
      _argb(scheme.shadow),
      reason: 'the M3 elevated button shadow token is colorScheme.shadow.',
    );

    final TestGesture mouse = await _mouse(tester);
    await mouse.moveTo(tester.getCenter(elevated));
    await tester.pump();
    expect(_states(tester, elevated).value, contains(WidgetState.hovered));
    // Hover raises the surface to the M3 3 dp hover elevation; Material tweens
    // the change over the 200 ms button theme animation.
    expect(material().elevation, 3);
    expect(tester.binding.transientCallbackCount, greaterThan(0));
    await tester.pump(kThemeChangeDuration ~/ 2);
    await tester.pump(kThemeChangeDuration ~/ 2);
    await tester.pump();

    await _leaveMouse(tester, mouse);
    expect(material().elevation, 1);
  });

  // -------------------------------------------------------------------------
  // FABs
  // -------------------------------------------------------------------------

  testWidgets('FAB tiers render at 48/56/80/96 dp with the documented corner '
      'radii and colour roles', (tester) async {
    await _pumpGallery(tester);
    final ColorScheme scheme = _scheme(tester);
    // M3 FAB sizes and expressive radii; the gallery passes diameter/radius
    // through a scoped FloatingActionButtonTheme
    // (lib/sections/actions.dart:560-607, 1138-1196).
    final List<(String, double, double)> sizes = <(String, double, double)>[
      ('Small', 48, 12),
      ('Regular', 56, 16),
      ('Medium', 80, 20),
      ('Large', 96, 28),
    ];
    for (final (String tooltip, double diameter, double radius) in sizes) {
      final Finder fabTooltip = _inGroup(
        'FAB – Sizes',
        find.byTooltip(tooltip),
      );
      expect(tester.getSize(fabTooltip), Size(diameter, diameter));

      final FloatingActionButton fab = tester.widget<FloatingActionButton>(
        _fabOf(fabTooltip),
      );
      expect(fab.tooltip, tooltip);
      // The gallery paints the crate shadow itself, so the engine elevation is
      // pinned to 0 (M3 FAB resting elevation would be 6, hover 8:
      // material_ui floating_action_button.dart:354,368).
      expect(fab.elevation, 0);
      final RoundedRectangleBorder shape = _roundedShape(fab.shape);
      expect(
        shape.borderRadius,
        BorderRadius.circular(radius),
        reason: 'FAB $tooltip uses the $radius dp expressive corner.',
      );
    }

    final List<(String, Color, Color)> colors = <(String, Color, Color)>[
      ('Primary', scheme.primaryContainer, scheme.onPrimaryContainer),
      ('Secondary', scheme.secondaryContainer, scheme.onSecondaryContainer),
      ('Tertiary', scheme.tertiaryContainer, scheme.onTertiaryContainer),
      ('Surface', scheme.surfaceContainerHigh, scheme.primary),
    ];
    for (final (String tooltip, Color background, Color foreground) in colors) {
      final Finder fabTooltip = _inGroup(
        'FAB – Colors',
        find.byTooltip(tooltip),
      );
      final FloatingActionButton fab = tester.widget<FloatingActionButton>(
        _fabOf(fabTooltip),
      );
      expect(_argb(fab.backgroundColor!), _argb(background));
      expect(_argb(fab.foregroundColor!), _argb(foreground));
    }

    // Lowered uses shadow level 1: 20 % / 3 dp / 1 dp down
    // (lib/sections/actions.dart:112-115).
    final Finder lowered = _inGroup('FAB – States', find.byTooltip('Lowered'));
    final BoxShadow loweredShadow = _actionShadow(tester, lowered);
    expect(
      _argb(loweredShadow.color),
      _argb(scheme.shadow.withValues(alpha: 0.20)),
    );
    expect(loweredShadow.blurRadius, 3);
    expect(loweredShadow.offset, const Offset(0, 1));
  });

  testWidgets('disabled FABs use the 12 %/38 % M3 tokens without a shadow and '
      'enabled FABs raise their crate shadow on hover', (tester) async {
    await _pumpGallery(tester);
    final ColorScheme scheme = _scheme(tester);

    final Finder disabledTooltip = _inGroup(
      'FAB – States',
      find.byTooltip('Disabled'),
    );
    final FloatingActionButton disabled = tester.widget<FloatingActionButton>(
      _fabOf(disabledTooltip),
    );
    expect(disabled.onPressed, isNull);
    expect(
      tester.widget<InkWell>(_inkIn(_fabOf(disabledTooltip))).onTap,
      isNull,
    );
    // M3 disabled FAB: onSurface container at 12 %, onSurface content at 38 %,
    // elevation level 0 (`Md3InteractionState::container_alpha`).
    expect(
      _argb(disabled.backgroundColor!),
      _argb(scheme.onSurface.withValues(alpha: 0.12)),
    );
    expect(
      _argb(disabled.foregroundColor!),
      _argb(scheme.onSurface.withValues(alpha: 0.38)),
    );
    expect(disabled.disabledElevation, 0);
    expect(
      _paintedActionShadow(tester, _fabOf(disabledTooltip)),
      isNull,
      reason: 'a disabled FAB paints no level-3 shadow.',
    );

    await tester.tap(disabledTooltip, warnIfMissed: false);
    await tester.pump();
    expect(disabled.onPressed, isNull);

    // Hover on an enabled FAB: the crate shadow rises from level 3 to level 4
    // over kThemeChangeDuration while the engine elevation stays 0.
    final Finder regularTooltip = _inGroup(
      'FAB – Sizes',
      find.byTooltip('Regular'),
    );
    final FloatingActionButton regular = tester.widget<FloatingActionButton>(
      _fabOf(regularTooltip),
    );
    final BoxShadow rest = _actionShadow(tester, regularTooltip);
    expect(rest.offset, const Offset(0, 4));
    expect(rest.spreadRadius, 1.5);
    expect(rest.blurRadius, 10);
    final TestGesture mouse = await _mouse(tester);
    await _hover(tester, mouse, regularTooltip);
    await tester.pump(const Duration(milliseconds: 16));
    expect(
      find.text('Regular'),
      findsOneWidget,
      reason:
          'hovering the FAB must trigger its tooltip '
          '(tooltip.dart:429-431, 624-631).',
    );
    expect(regular.elevation, 0);
    await tester.pump(kThemeChangeDuration);
    await tester.pump();
    final BoxShadow hovered = _actionShadow(tester, regularTooltip);
    expect(hovered.offset, const Offset(0, 6));
    expect(hovered.spreadRadius, 2);
    expect(hovered.blurRadius, 14);
    await _leaveMouse(tester, mouse);
  });

  // -------------------------------------------------------------------------
  // FAB menu
  // -------------------------------------------------------------------------

  testWidgets('FAB menu opens and closes through its trigger/close slots while '
      'hidden slots keep their size; dragging off the trigger does not open', (
    tester,
  ) async {
    await _pumpGallery(tester);

    final Finder open0 = _inGroup(
      'FAB menu',
      find.byTooltip('Open menu'),
    ).at(0);
    final Finder edit0 = _inGroup('FAB menu', find.byTooltip('Edit')).at(0);
    final Finder close0 = _inGroup(
      'FAB menu',
      find.byTooltip('Close menu'),
    ).at(0);
    await _reveal(tester, open0);

    // _fabSlot keeps every hidden FAB laid out at its full size
    // (maintainSize, lib/sections/actions.dart:683-693).
    expect(_slot(tester, open0).visible, isTrue);
    expect(_slot(tester, edit0).visible, isFalse);
    expect(tester.getSize(edit0), const Size(56, 56));

    // A real drag beyond kTouchSlop (18 px, gestures/constants.dart:65) makes
    // the tap recognizer reject the gesture before it can win the arena
    // (gestures/recognizer.dart:720-738), so the menu stays closed. This is the
    // missing drag-to-open path.
    expect(kTouchSlop, 18.0);
    final Offset center = tester.getCenter(open0);
    final TestGesture drag = await tester.startGesture(center);
    await drag.moveTo(center + const Offset(150, 0));
    await tester.pump(const Duration(milliseconds: 20));
    await drag.up();
    await tester.pump(const Duration(milliseconds: 20));
    expect(_slot(tester, open0).visible, isTrue);

    // A tap opens: trigger hides, Edit/Share/Close appear.
    await _reveal(tester, open0);
    await tester.tap(open0);
    await tester.pump();
    expect(_slot(tester, open0).visible, isFalse);
    expect(_slot(tester, edit0).visible, isTrue);
    expect(
      _slot(
        tester,
        _inGroup('FAB menu', find.byTooltip('Share')).at(0),
      ).visible,
      isTrue,
    );
    expect(_slot(tester, close0).visible, isTrue);

    // The close slot closes the menu again.
    await _reveal(tester, close0);
    await tester.tap(close0);
    await tester.pump();
    expect(_slot(tester, open0).visible, isTrue);
    expect(_slot(tester, edit0).visible, isFalse);

    // Second menu starts open; third is disabled and must not open.
    final Finder close1 = _inGroup(
      'FAB menu',
      find.byTooltip('Close menu'),
    ).at(1);
    expect(_slot(tester, close1).visible, isTrue);
    expect(tester.widget<InkWell>(_inkIn(_fabOf(open0))).onTap, isNotNull);

    final Finder open2 = _inGroup(
      'FAB menu',
      find.byTooltip('Open menu'),
    ).at(2);
    expect(
      tester.widget<FloatingActionButton>(_fabOf(open2)).onPressed,
      isNull,
    );
    await _reveal(tester, open2);
    await tester.tap(open2, warnIfMissed: false);
    await tester.pump();
    expect(_slot(tester, open2).visible, isTrue);
    expect(
      _slot(tester, _inGroup('FAB menu', find.byTooltip('Edit')).at(2)).visible,
      isFalse,
    );
  });

  // -------------------------------------------------------------------------
  // Extended FABs
  // -------------------------------------------------------------------------

  testWidgets('extended FAB tiers use 56/80/96 dp surfaces, 16 dp corners and '
      'drop interaction when disabled', (tester) async {
    await _pumpGallery(tester);
    final ColorScheme scheme = _scheme(tester);

    final List<(String, double)> sizes = <(String, double)>[
      ('Small', 56),
      ('Medium', 80),
      ('Large', 96),
    ];
    for (final (String label, double height) in sizes) {
      final Finder fab = _inGroup(
        'Extended FAB – Sizes',
        find.widgetWithText(InkWell, label),
      );
      await _reveal(tester, fab);
      expect(tester.getSize(fab).height, height);
      final InkWell ink = tester.widget<InkWell>(fab);
      expect(ink.onTap, isNotNull);
      expect(ink.borderRadius, BorderRadius.circular(16));
    }

    final Finder disabled = _inGroup(
      'Extended FAB – Sizes',
      find.widgetWithText(InkWell, 'Disabled'),
    );
    expect(tester.widget<InkWell>(disabled).onTap, isNull);
    await _reveal(tester, disabled);
    await tester.tap(disabled, warnIfMissed: false);
    await tester.pump();
    expect(tester.widget<InkWell>(disabled).onTap, isNull);

    // Colour roles reuse primaryContainer … surfaceContainerHigh
    // (lib/sections/actions.dart:1256-1277).
    final Finder primary = _inGroup(
      'Extended FAB – Colors',
      find.widgetWithText(InkWell, 'Primary'),
    );
    final Material material = tester.widget<Material>(
      find.ancestor(of: primary, matching: find.byType(Material)).first,
    );
    expect(_argb(material.color!), _argb(scheme.primaryContainer));
    expect(material.elevation, 0);
    expect(
      _roundedShape(material.shape).borderRadius,
      BorderRadius.circular(16),
    );
  });

  // -------------------------------------------------------------------------
  // Split buttons
  // -------------------------------------------------------------------------

  testWidgets('split buttons keep primary and menu trigger as two separate '
      'interaction targets and disable both together', (tester) async {
    await _pumpGallery(tester);
    const String group = 'Split button – Variants';
    final Finder primary = _inGroup(
      group,
      find.widgetWithText(FilledButton, 'Split'),
    ).first;
    final Finder triggerTooltip = _inGroup(
      group,
      find.byTooltip('Open menu'),
    ).at(0);
    final Finder trigger = _iconButtonOf(triggerTooltip);
    await _reveal(tester, primary);

    expect(tester.getSize(primary).height, 56);
    expect(tester.getSize(trigger).height, 56);
    expect(tester.getSize(trigger).width, 48);
    // The 2 dp gap between the two halves (lib/sections/actions.dart:466-473).
    expect(
      tester.getRect(trigger).left - tester.getRect(primary).right,
      closeTo(2, 0.01),
    );

    final ButtonStyle primaryStyle = tester
        .widget<FilledButton>(primary)
        .style!;
    final ButtonStyle triggerStyle = tester.widget<IconButton>(trigger).style!;
    final BorderRadius primaryRadius =
        _roundedShape(primaryStyle.shape!.resolve(<WidgetState>{})).borderRadius
            as BorderRadius;
    expect(primaryRadius.topLeft, const Radius.circular(28));
    expect(primaryRadius.bottomLeft, const Radius.circular(28));
    expect(primaryRadius.topRight, Radius.zero);
    final BorderRadius triggerRadius =
        _roundedShape(triggerStyle.shape!.resolve(<WidgetState>{})).borderRadius
            as BorderRadius;
    expect(triggerRadius.topRight, const Radius.circular(28));
    expect(triggerRadius.bottomRight, const Radius.circular(28));
    expect(triggerRadius.topLeft, Radius.zero);

    expect(tester.widget<FilledButton>(primary).onPressed, isNotNull);
    expect(tester.widget<IconButton>(trigger).onPressed, isNotNull);
    expect(
      tester.widget<FilledButton>(primary).onPressed,
      isNot(same(tester.widget<IconButton>(trigger).onPressed)),
      reason: 'the trigger must not share the primary callback.',
    );

    final Finder disabledPrimary = _inGroup(
      group,
      find.widgetWithText(OutlinedButton, 'Disabled'),
    );
    final Finder disabledTrigger = _iconButtonOf(
      _inGroup(group, find.byTooltip('Open menu')).at(5),
    );
    expect(tester.widget<OutlinedButton>(disabledPrimary).onPressed, isNull);
    expect(tester.widget<IconButton>(disabledTrigger).onPressed, isNull);
    await _reveal(tester, disabledPrimary);
    await tester.tap(disabledPrimary, warnIfMissed: false);
    await tester.tap(disabledTrigger, warnIfMissed: false);
    await tester.pump();
    expect(tester.widget<OutlinedButton>(disabledPrimary).onPressed, isNull);

    // Size tiers: small = 48 dp touch target, medium = 56, large = 96
    // (lib/sections/actions.dart:22-33, 1320-1344).
    for (final (String label, double height) in <(String, double)>[
      ('Small', 48),
      ('Medium', 56),
      ('Large', 96),
    ]) {
      final Finder split = _inGroup(
        'Split button – Sizes',
        find.widgetWithText(FilledButton, label),
      );
      expect(tester.getSize(split).height, height);
    }
  });

  // -------------------------------------------------------------------------
  // Button groups
  // -------------------------------------------------------------------------

  testWidgets('connected button groups flatten inner corners and keep every '
      'button independently enabled', (tester) async {
    await _pumpGallery(tester);

    final Finder cut = _inGroup(
      'Button groups – Connected',
      find.widgetWithText(OutlinedButton, 'Cut'),
    );
    final Finder copy = _inGroup(
      'Button groups – Connected',
      find.widgetWithText(FilledButton, 'Copy'),
    );
    final Finder paste = _inGroup(
      'Button groups – Connected',
      find.widgetWithText(OutlinedButton, 'Paste'),
    );

    // Radius = small hitHeight/2 = 24, inner corners zero
    // (lib/sections/actions.dart:367-383, 1371-1390).
    final BorderRadius cutRadius =
        _roundedShape(
              tester
                  .widget<OutlinedButton>(cut)
                  .style!
                  .shape!
                  .resolve(<WidgetState>{}),
            ).borderRadius
            as BorderRadius;
    expect(cutRadius.topLeft, const Radius.circular(24));
    expect(cutRadius.topRight, Radius.zero);
    final BorderRadius copyRadius =
        _roundedShape(
              tester
                  .widget<FilledButton>(copy)
                  .style!
                  .shape!
                  .resolve(<WidgetState>{}),
            ).borderRadius
            as BorderRadius;
    expect(copyRadius, BorderRadius.zero);
    final BorderRadius pasteRadius =
        _roundedShape(
              tester
                  .widget<OutlinedButton>(paste)
                  .style!
                  .shape!
                  .resolve(<WidgetState>{}),
            ).borderRadius
            as BorderRadius;
    expect(pasteRadius.topRight, const Radius.circular(24));
    expect(pasteRadius.topLeft, Radius.zero);

    // 2 dp seams between connected entries, 48 dp tall.
    expect(
      tester.getRect(copy).left - tester.getRect(cut).right,
      closeTo(2, 0.01),
    );
    expect(
      tester.getRect(paste).left - tester.getRect(copy).right,
      closeTo(2, 0.01),
    );
    expect(tester.getSize(cut).height, 48);

    // Independent, non-toggle entries: tapping Cut leaves Copy/Paste without a
    // selected/pressed state.
    await _reveal(tester, cut);
    await tester.tap(cut);
    await tester.pump();
    for (final Finder button in <Finder>[cut, copy, paste]) {
      expect(tester.widget<ButtonStyleButton>(button).onPressed, isNotNull);
      expect(
        _states(tester, button).value.intersection(<WidgetState>{
          WidgetState.selected,
          WidgetState.pressed,
        }),
        isEmpty,
      );
    }

    // Standard (detached) group uses 8 dp Wrap spacing.
    final Finder standardCut = _inGroup(
      'Button groups – Standard',
      find.widgetWithText(OutlinedButton, 'Cut'),
    );
    final Finder standardCopy = _inGroup(
      'Button groups – Standard',
      find.widgetWithText(FilledButton, 'Copy'),
    );
    expect(
      tester.getRect(standardCopy).left - tester.getRect(standardCut).right,
      closeTo(8, 0.01),
    );
  });

  // -------------------------------------------------------------------------
  // Segmented buttons
  // -------------------------------------------------------------------------

  testWidgets('segmented rows: single is exclusive, multiple is additive, '
      'disabled paints the 12 %/38 % tokens and rejects input', (tester) async {
    await _pumpGallery(tester);
    final ColorScheme scheme = _scheme(tester);

    final Finder single = _inGroup(
      'Segmented buttons – Single',
      find.byType(SegmentedButton<int>),
    );
    SegmentedButton<int> singleWidget() =>
        tester.widget<SegmentedButton<int>>(single);

    await _reveal(tester, single);
    expect(singleWidget().selected, <int>{1});
    expect(singleWidget().onSelectionChanged, isNotNull);
    // 48 dp touch target; the 40 dp connected bar comes from the 4 dp
    // vertical padding that the framework expands to
    // `kMinInteractiveDimension` (lib/sections/actions.dart,
    // `_ActionSegmentedRow`).
    expect(tester.getSize(single).height, 48);
    final Finder weekSegment = find.descendant(
      of: single,
      matching: find.widgetWithText(TextButton, 'Week'),
    );
    expect(tester.getSize(weekSegment).height, 48);
    expect(
      tester
          .widget<TextButton>(weekSegment)
          .style!
          .padding!
          .resolve(<WidgetState>{})!
          .vertical,
      8,
      reason: '4 dp top + 4 dp bottom around the 40 dp bar',
    );
    // One connected 1 dp outline shared by the whole group.
    expect(
      singleWidget().style!.side!.resolve(<WidgetState>{})!.color.toARGB32(),
      scheme.outline.toARGB32(),
    );
    // The checked slot is reserved on every segment, shown on the selected one.
    Finder segmentVisibility(String label) => find.descendant(
      of: find.descendant(
        of: single,
        matching: find.widgetWithText(TextButton, label),
      ),
      matching: find.byType(Visibility),
    );
    expect(
      tester.widget<Visibility>(segmentVisibility('Week').first).visible,
      isTrue,
    );
    expect(
      tester.widget<Visibility>(segmentVisibility('Day').first).visible,
      isFalse,
    );

    // Single selection is exclusive.
    await tester.tap(find.descendant(of: single, matching: find.text('Day')));
    await tester.pump();
    expect(singleWidget().selected, <int>{0});
    await tester.tap(find.descendant(of: single, matching: find.text('Month')));
    await tester.pump();
    expect(singleWidget().selected, <int>{2});

    // A drag across the other segments is not a tap, so nothing changes.
    await tester.drag(
      find.descendant(of: single, matching: find.text('Month')),
      const Offset(-160, 0),
    );
    await tester.pump();
    expect(singleWidget().selected, <int>{2});

    // Multiple: starts on bold + underline, tapping italic adds it, tapping
    // bold removes it.
    final Finder multiple = _inGroup(
      'Segmented buttons – Multiple',
      find.byType(SegmentedButton<int>),
    );
    SegmentedButton<int> multipleWidget() =>
        tester.widget<SegmentedButton<int>>(multiple);
    await _reveal(tester, multiple);
    expect(multipleWidget().multiSelectionEnabled, isTrue);
    expect(multipleWidget().emptySelectionAllowed, isTrue);
    expect(multipleWidget().selected, <int>{0, 2});

    await tester.tap(
      find.descendant(of: multiple, matching: find.text('Italic')),
    );
    await tester.pump();
    expect(multipleWidget().selected, <int>{0, 1, 2});
    await tester.tap(
      find.descendant(of: multiple, matching: find.text('Bold')),
    );
    await tester.pump();
    expect(multipleWidget().selected, <int>{1, 2});

    // Disabled row: a null callback disables the whole group, the side token
    // dims to 12 % `onSurface` and clicks keep {0} selected.
    final Finder disabled = _inGroup(
      'Segmented buttons – Disabled',
      find.byType(SegmentedButton<int>),
    );
    SegmentedButton<int> disabledWidget() =>
        tester.widget<SegmentedButton<int>>(disabled);
    expect(disabledWidget().onSelectionChanged, isNull);
    expect(disabledWidget().selected, <int>{0});
    expect(
      disabledWidget().style!.side!
          .resolve(<WidgetState>{WidgetState.disabled})!
          .color
          .toARGB32(),
      scheme.onSurface.withValues(alpha: 0.12).toARGB32(),
    );
    // The selected disabled segment keeps a 12 % container and 38 % content.
    expect(
      disabledWidget().style!.backgroundColor!.resolve(<WidgetState>{
        WidgetState.disabled,
        WidgetState.selected,
      })!.toARGB32(),
      scheme.onSurface.withValues(alpha: 0.12).toARGB32(),
    );
    expect(
      disabledWidget().style!.foregroundColor!.resolve(<WidgetState>{
        WidgetState.disabled,
      })!.toARGB32(),
      scheme.onSurface.withValues(alpha: 0.38).toARGB32(),
    );
    await _reveal(tester, disabled);
    await tester.tap(
      find.descendant(of: disabled, matching: find.text('Day')),
      warnIfMissed: false,
    );
    await tester.pump();
    expect(disabledWidget().selected, <int>{0});
  });

  // -------------------------------------------------------------------------
  // Sizes and shapes of the common/icon buttons
  // -------------------------------------------------------------------------

  testWidgets('button and icon-button size tiers and shape variants match the '
      'declared dp metrics', (tester) async {
    await _pumpGallery(tester);

    // Button tiers clamp to the 48 dp touch target:
    // XS 32→48, S 40→48, M 56, L 96, XL 136
    // (lib/sections/actions.dart:24-33, 867-888).
    final List<(String, double)> buttonHeights = <(String, double)>[
      ('XS', 48),
      ('S', 48),
      ('M', 56),
      ('L', 96),
      ('XL', 136),
    ];
    for (final (String label, double height) in buttonHeights) {
      final Finder button = _inGroup(
        'Buttons – Sizes',
        find.widgetWithText(FilledButton, label),
      );
      final Size size = tester.getSize(button);
      expect(size.height, height, reason: 'button tier $label');
      expect(size.width, greaterThanOrEqualTo(48));
    }

    // Baseline round = 24 dp, square = 12 dp
    // (lib/sections/actions.dart:276-295, 889-908).
    final Finder round = _inGroup(
      'Buttons – Shapes',
      find.widgetWithText(FilledButton, 'Round'),
    );
    final Finder square = _inGroup(
      'Buttons – Shapes',
      find.widgetWithText(FilledButton, 'Square'),
    );
    expect(
      _roundedShape(
        tester
            .widget<FilledButton>(round)
            .style!
            .shape!
            .resolve(<WidgetState>{}),
      ).borderRadius,
      BorderRadius.circular(24),
    );
    expect(
      _roundedShape(
        tester
            .widget<FilledButton>(square)
            .style!
            .shape!
            .resolve(<WidgetState>{}),
      ).borderRadius,
      BorderRadius.circular(12),
    );

    // Icon tiers: 48×48 (XS/S), 48×56 (M), 48×96 (L), 48×136 (XL); radius is
    // half the height (lib/sections/actions.dart:297-311, 1094-1116).
    final List<(String, Size, double)> iconSizes = <(String, Size, double)>[
      ('XS', const Size(48, 48), 24),
      ('S', const Size(48, 48), 24),
      ('M', const Size(48, 56), 28),
      ('L', const Size(48, 96), 48),
      ('XL', const Size(48, 136), 68),
    ];
    for (final (String label, Size size, double radius) in iconSizes) {
      final Finder tooltip = _inGroup(
        'Icon buttons – Sizes',
        find.byTooltip(label),
      );
      expect(tester.getSize(tooltip), size, reason: 'icon tier $label');
      final IconButton button = tester.widget<IconButton>(
        _iconButtonOf(tooltip),
      );
      expect(
        _roundedShape(button.style!.shape!.resolve(<WidgetState>{}))
            .borderRadius,
        BorderRadius.circular(radius),
      );
    }

    // Square medium icon button = 12 dp radius (lib/sections/actions.dart:76-83).
    final Finder iconSquare = _inGroup(
      'Icon buttons – Shapes',
      find.byTooltip('Square'),
    );
    expect(
      _roundedShape(
        tester
            .widget<IconButton>(_iconButtonOf(iconSquare))
            .style!
            .shape!
            .resolve(<WidgetState>{}),
      ).borderRadius,
      BorderRadius.circular(12),
    );
    final Finder iconRound = _inGroup(
      'Icon buttons – Shapes',
      find.byTooltip('Round'),
    );
    expect(
      _roundedShape(
        tester
            .widget<IconButton>(_iconButtonOf(iconRound))
            .style!
            .shape!
            .resolve(<WidgetState>{}),
      ).borderRadius,
      BorderRadius.circular(28),
    );
  });

  testWidgets('icon-button hover exposes the 8 % state layer; disabled icon '
      'buttons keep the disabled state and refuse focus', (tester) async {
    await _pumpGallery(tester);
    final ColorScheme scheme = _scheme(tester);

    // Standard (unselected) icon button: onSurfaceVariant 8 %
    // (generated/icon_button_defaults_m3.g.dart:41-61).
    final Finder favouriteTooltip = _inGroup(
      'Icon buttons – Variants',
      find.byTooltip('Favourite'),
    );
    final Finder favourite = _iconButtonOf(favouriteTooltip);
    await _reveal(tester, favourite);
    final TestGesture mouse = await _mouse(tester);
    await mouse.moveTo(tester.getCenter(favourite));
    await tester.pump();
    expect(_states(tester, favourite).value, contains(WidgetState.hovered));
    expect(
      _argb(_stateOverlay(tester, favourite, WidgetState.hovered)!),
      _argb(scheme.onSurfaceVariant.withValues(alpha: 0.08)),
    );
    await _leaveMouse(tester, mouse);

    // Disabled icon button: `Favourite disabled` gets a null callback
    // (lib/sections/actions.dart:1080-1090); it keeps WidgetState.disabled and
    // never becomes hovered.
    final Finder disabledTooltip = _inGroup(
      'Icon buttons – Toggle',
      find.byTooltip('Favourite disabled'),
    );
    final Finder disabled = _iconButtonOf(disabledTooltip);
    expect(tester.widget<IconButton>(disabled).onPressed, isNull);
    expect(
      tester.widget<IconButton>(disabled).style!.foregroundColor!.resolve(
        <WidgetState>{WidgetState.disabled},
      )!.toARGB32(),
      scheme.onSurface.withValues(alpha: 0.38).toARGB32(),
    );
    await _reveal(tester, disabled);
    await mouse.moveTo(tester.getCenter(disabled));
    await tester.pump(const Duration(milliseconds: 100));
    final Set<WidgetState> disabledStates = _states(tester, disabled).value;
    expect(disabledStates, contains(WidgetState.disabled));
    expect(disabledStates, isNot(contains(WidgetState.hovered)));
    await tester.tap(disabled, warnIfMissed: false);
    await tester.pump();
    expect(_states(tester, disabled).value, disabledStates);
    await _leaveMouse(tester, mouse);
  });

  // -------------------------------------------------------------------------
  // Wave 7: expressive sizes, icon alignment, selected icons, focus/elevation
  // -------------------------------------------------------------------------

  testWidgets('expressive size tiers pair the round stadium with the square '
      'corner tokens and the M3E padding scale', (tester) async {
    await _pumpGallery(tester);

    // Round radii are half the (touch-clamped) height; square radii come from
    // `Md3ButtonSize::square_corner_dp` (8/8/12/12/16/16)
    // (lib/sections/actions.dart, `_ActionSizeMetrics`).
    const Map<String, double> squareRadii = <String, double>{
      'XS': 8,
      'S': 8,
      'M': 12,
      'L': 16,
      'XL': 16,
    };
    const Map<String, double> roundRadii = <String, double>{
      'XS': 24,
      'S': 24,
      'M': 28,
      'L': 48,
      'XL': 68,
    };
    for (final MapEntry<String, double> entry in squareRadii.entries) {
      final Finder button = _inGroup(
        'Buttons – Sizes (square)',
        find.widgetWithText(FilledButton, entry.key),
      );
      expect(
        _roundedShape(
          tester
              .widget<FilledButton>(button)
              .style!
              .shape!
              .resolve(<WidgetState>{}),
        ).borderRadius,
        BorderRadius.circular(entry.value),
        reason: 'square tier ${entry.key} uses the expressive corner token.',
      );
    }
    for (final MapEntry<String, double> entry in roundRadii.entries) {
      final Finder button = _inGroup(
        'Buttons – Sizes',
        find.widgetWithText(FilledButton, entry.key),
      );
      expect(
        _roundedShape(
          tester
              .widget<FilledButton>(button)
              .style!
              .shape!
              .resolve(<WidgetState>{}),
        ).borderRadius,
        BorderRadius.circular(entry.value),
        reason: 'round tier ${entry.key} keeps the stadium radius.',
      );
    }

    // M3E horizontal padding: XS 12, L 48, XL 64 per side.
    for (final (String label, double perSide) in <(String, double)>[
      ('XS', 12),
      ('S', 16),
      ('M', 24),
      ('L', 48),
      ('XL', 64),
    ]) {
      final Finder button = _inGroup(
        'Buttons – Sizes',
        find.widgetWithText(FilledButton, label),
      );
      expect(
        tester
            .widget<FilledButton>(button)
            .style!
            .padding!
            .resolve(<WidgetState>{})!
            .horizontal,
        perSide * 2,
        reason: 'tier $label must use the M3E horizontal padding token.',
      );
    }

    // The icon-button scale uses its own glyph sizes (20/24/24/32/40) and the
    // same square corner tokens (lib/sections/actions.dart,
    // `iconButtonGlyphSize`).
    const Map<String, (double, double)> iconTiers = <String, (double, double)>{
      'XS': (20, 8),
      'S': (24, 8),
      'M': (24, 12),
      'L': (32, 16),
      'XL': (40, 16),
    };
    for (final MapEntry<String, (double, double)> entry in iconTiers.entries) {
      final Finder tooltip = _inGroup(
        'Icon buttons – Sizes (square)',
        find.byTooltip(entry.key),
      );
      final IconButton button = tester.widget<IconButton>(
        _iconButtonOf(tooltip),
      );
      expect(
        button.style!.iconSize!.resolve(<WidgetState>{}),
        entry.value.$1,
        reason: 'icon tier ${entry.key} glyph size',
      );
      expect(
        _roundedShape(button.style!.shape!.resolve(<WidgetState>{}))
            .borderRadius,
        BorderRadius.circular(entry.value.$2),
        reason: 'icon tier ${entry.key} square corner',
      );
    }
  });

  testWidgets('IconAlignment.start renders the icon before the label and '
      'IconAlignment.end after it', (tester) async {
    await _pumpGallery(tester);

    // The gallery uses the framework's `.icon` constructors, whose
    // `_FilledButtonWithIconChild` builds `[icon, Flexible(label)]` for start
    // and `[Flexible(label), icon]` for end (filled_button.dart:504-519).
    bool iconLeads(String label) {
      final Finder button = _inGroup(
        'Buttons – Icon alignment',
        find.widgetWithText(FilledButton, label),
      );
      final Row row = tester.widget<Row>(
        find.descendant(of: button, matching: find.byType(Row)).first,
      );
      return row.children.first is Icon;
    }

    expect(iconLeads('Start'), isTrue);
    expect(iconLeads('End'), isFalse);

    // The outlined pair reports the same order through OutlinedButton.
    final Finder outlinedStart = _inGroup(
      'Buttons – Icon alignment',
      find.widgetWithText(OutlinedButton, 'Outlined start'),
    );
    final Row startRow = tester.widget<Row>(
      find.descendant(of: outlinedStart, matching: find.byType(Row)).first,
    );
    expect(startRow.children.first, isA<Icon>());
    final Finder outlinedEnd = _inGroup(
      'Buttons – Icon alignment',
      find.widgetWithText(OutlinedButton, 'Outlined end'),
    );
    final Row endRow = tester.widget<Row>(
      find.descendant(of: outlinedEnd, matching: find.byType(Row)).first,
    );
    expect(endRow.children.first, isNot(isA<Icon>()));
    expect(endRow.children.last, isA<Icon>());
  });

  testWidgets('toggle icon buttons swap between icon and selectedIcon across '
      'all four emphases and keep the disabled palette', (tester) async {
    await _pumpGallery(tester);
    final ColorScheme scheme = _scheme(tester);

    const String group = 'Icon buttons – Selected icon';
    Finder button(String tooltip) =>
        _iconButtonOf(_inGroup(group, find.byTooltip(tooltip)));
    Icon glyph(Finder finder) => tester.widget<Icon>(
      find.descendant(of: finder, matching: find.byType(Icon)).first,
    );

    // Unselected rows show the outline box, selected rows the checked box.
    for (final String variant in <String>[
      'Std',
      'Filled',
      'Tonal',
      'Outlined',
    ]) {
      expect(
        tester.widget<IconButton>(button('$variant off')).isSelected,
        isFalse,
      );
      expect(glyph(button('$variant off')).icon, Icons.check_box_outline_blank);
      expect(
        tester.widget<IconButton>(button('$variant sel')).isSelected,
        isTrue,
      );
      expect(glyph(button('$variant sel')).icon, Icons.check_box);
      expect(
        tester.widget<IconButton>(button('$variant disabled')).onPressed,
        isNull,
      );
      expect(
        tester.widget<IconButton>(button('$variant disabled sel')).onPressed,
        isNull,
      );
      expect(
        tester.widget<IconButton>(button('$variant disabled sel')).isSelected,
        isTrue,
      );
      expect(glyph(button('$variant disabled sel')).icon, Icons.check_box);
    }

    // Disabled tone: onSurface 38 % glyph everywhere; filled/tonal keep a
    // 12 % container, an unselected outlined button keeps a 12 % outline and
    // no container, a selected outlined button flips that.
    final Color content = scheme.onSurface.withValues(alpha: 0.38);
    final Color container = scheme.onSurface.withValues(alpha: 0.12);
    for (final String variant in <String>[
      'Std',
      'Filled',
      'Tonal',
      'Outlined',
    ]) {
      final ButtonStyle style = tester
          .widget<IconButton>(button('$variant disabled'))
          .style!;
      expect(
        _argb(
          style.foregroundColor!.resolve(<WidgetState>{WidgetState.disabled})!,
        ),
        _argb(content),
        reason: '$variant disabled glyph',
      );
    }
    final ButtonStyle filledDisabled = tester
        .widget<IconButton>(button('Filled disabled'))
        .style!;
    expect(
      _argb(
        filledDisabled.backgroundColor!.resolve(<WidgetState>{
          WidgetState.disabled,
        })!,
      ),
      _argb(container),
    );
    final ButtonStyle outlinedDisabled = tester
        .widget<IconButton>(button('Outlined disabled'))
        .style!;
    expect(
      _argb(
        outlinedDisabled.backgroundColor!.resolve(<WidgetState>{
          WidgetState.disabled,
        })!,
      ),
      _argb(Colors.transparent),
    );
    expect(
      _argb(
        outlinedDisabled.side!.resolve(<WidgetState>{
          WidgetState.disabled,
        })!.color,
      ),
      _argb(container),
    );
    final ButtonStyle outlinedDisabledSelected = tester
        .widget<IconButton>(button('Outlined disabled sel'))
        .style!;
    expect(
      _argb(
        outlinedDisabledSelected.backgroundColor!.resolve(<WidgetState>{
          WidgetState.disabled,
          WidgetState.selected,
        })!,
      ),
      _argb(container),
    );
    expect(
      outlinedDisabledSelected.side!.resolve(<WidgetState>{
        WidgetState.disabled,
        WidgetState.selected,
      })!.style,
      BorderStyle.none,
    );

    // Clicking an unselected toggle flips it and reveals the selected glyph.
    final Finder stdOff = button('Std off');
    await _reveal(tester, stdOff);
    await tester.tap(stdOff);
    await tester.pump();
    expect(tester.widget<IconButton>(stdOff).isSelected, isTrue);
    expect(glyph(stdOff).icon, Icons.check_box);
  });

  testWidgets('segmented custom selected icon keeps the reserved trailing slot '
      'and follows the selected segment', (tester) async {
    await _pumpGallery(tester);
    const String group = 'Segmented buttons – Selected icon';

    final Finder segmented = _inGroup(group, find.byType(SegmentedButton<int>));
    SegmentedButton<int> widget() =>
        tester.widget<SegmentedButton<int>>(segmented);
    expect(widget().selected, <int>{0});
    expect(widget().multiSelectionEnabled, isFalse);
    // The crate paints the override in the reserved checkmark slot, so the
    // framework's leading-edge `selectedIcon` stays off.
    expect(widget().selectedIcon, isNull);
    expect(widget().showSelectedIcon, isFalse);

    bool starVisible(String label) {
      final Finder icon = find.descendant(
        of: find.descendant(
          of: segmented,
          matching: find.widgetWithText(TextButton, label),
        ),
        matching: find.byIcon(Icons.star),
      );
      expect(icon, findsOneWidget, reason: '$label reserves the icon slot');
      return tester
          .widget<Visibility>(
            find.ancestor(of: icon, matching: find.byType(Visibility)).first,
          )
          .visible;
    }

    expect(starVisible('Bold'), isTrue);
    expect(starVisible('Italic'), isFalse);
    expect(starVisible('Underline'), isFalse);

    await _reveal(tester, segmented);
    await tester.tap(
      find.descendant(of: segmented, matching: find.text('Italic')),
    );
    await tester.pump();
    expect(widget().selected, <int>{1});
    expect(starVisible('Bold'), isFalse);
    expect(starVisible('Italic'), isTrue);
  });

  testWidgets('hover elevation demo lifts filled/tonal buttons from 0 to 1 dp '
      'and elevated buttons from 1 to 3 dp', (tester) async {
    await _pumpGallery(tester);
    const String group = 'Buttons – Hover elevation';

    Finder button(String label) => find
        .ancestor(
          of: _inGroup(group, find.text(label)),
          matching: find.byWidgetPredicate(
            (Widget widget) => widget is ButtonStyleButton,
          ),
        )
        .first;
    Material material(Finder button) => tester.widget<Material>(
      find.descendant(of: button, matching: find.byType(Material)).first,
    );

    final TestGesture mouse = await _mouse(tester);
    for (final (String label, double rest, double hovered)
        in <(String, double, double)>[
          ('Filled hover', 0, 1),
          ('Tonal hover', 0, 1),
          ('Elevated hover', 1, 3),
        ]) {
      final Finder target = button(label);
      await _reveal(tester, target);
      expect(
        material(target).elevation,
        rest,
        reason: '$label rests at $rest dp',
      );

      await mouse.moveTo(tester.getCenter(target));
      await tester.pump();
      expect(
        _states(tester, target).value,
        contains(WidgetState.hovered),
        reason: '$label must react to the pointer',
      );
      expect(
        material(target).elevation,
        hovered,
        reason: '$label raises to $hovered dp',
      );
      await _leaveMouse(tester, mouse);
      expect(material(target).elevation, rest);
    }
  });

  testWidgets('outlined focus demo paints the primary side while focused and '
      'restores the outline token afterwards', (tester) async {
    await _pumpGallery(tester);
    final ColorScheme scheme = _scheme(tester);
    const String group = 'Buttons – Outlined focus';

    final Finder focusA = _inGroup(
      group,
      find.widgetWithText(OutlinedButton, 'Focus A'),
    );
    final OutlinedButton button = tester.widget<OutlinedButton>(focusA);
    final ButtonStyle style = button.style!;
    expect(
      _argb(style.side!.resolve(<WidgetState>{})!.color),
      _argb(scheme.outline),
      reason: 'the resting outline stays the outline token.',
    );
    expect(
      _argb(style.side!.resolve(<WidgetState>{WidgetState.focused})!.color),
      _argb(scheme.primary),
      reason: 'focus switches the 1 dp side to primary.',
    );

    await _reveal(tester, focusA);
    await tester.tap(focusA);
    await tester.pump();
    expect(
      _states(tester, focusA).value,
      contains(WidgetState.focused),
      reason: 'tapping requests focus through the explicit FocusNode.',
    );

    button.focusNode!.unfocus();
    await tester.pump();
    expect(_states(tester, focusA).value, isNot(contains(WidgetState.focused)));
  });
}
