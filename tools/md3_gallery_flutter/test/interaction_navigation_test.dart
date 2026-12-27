// Runtime interaction matrix for the Material 3 gallery section "Navigation".
//
// Scope: Flutter gallery only. The tests drive the real widgets rendered by
// `GalleryApp` (NavigationBar, the hand-laid-out rail with InkWell,
// NavigationDrawer inside a real DrawerController, AppBar with IconButton,
// SearchBar, TabBar/Tab, FloatingActionButton and the toolbar IconButtons).
//
// Determinism: no wall clock, no randomness, no `pumpAndSettle`. Time advances
// only through `pump(Duration)`. Each test pumps its own filtered gallery.
//
// Expectations are grounded in the Material 3 specification
// (https://m3.material.io/components) and the widget sources the gallery
// actually imports. The gallery uses the extracted Material library
// `package:material_ui/material_ui.dart` 1.12.0 (lib/main.dart:1); the
// `package:flutter/material.dart` library is deprecated since Flutter 3.47.
// Citations therefore refer to
// ~/.pub-cache/hosted/pub.dev/material_ui-1.12.0/lib/src/ and its
// `generated/*_defaults_m3.g.dart` token defaults; `widget_state.dart` and
// `raw_tooltip.dart` come from the Flutter SDK's `src/widgets/`.
// Gallery-side citations use `lib/sections/navigation.dart` / `lib/main.dart`.

import 'package:flutter/gestures.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:md3_gallery_flutter/main.dart';

const Size _viewport = Size(1280, 900);

Future<void> _pumpSection(
  WidgetTester tester,
  String section, {
  bool reducedMotion = false,
  double breakpoint = 1280,
}) async {
  tester.view.devicePixelRatio = 1.0;
  tester.view.physicalSize = _viewport;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    GalleryApp(
      sectionFilter: section,
      initialReducedMotion: reducedMotion,
      initialBreakpointPx: breakpoint,
    ),
  );
  await tester.pump();
}

/// Scrolls [finder] into the vertical gallery viewport without animating.
Future<void> _reveal(WidgetTester tester, Finder finder) async {
  await tester.ensureVisible(finder);
  await tester.pump();
}

ThemeData _theme(WidgetTester tester) =>
    Theme.of(tester.element(find.byType(Scaffold).first));

Finder _navigationBar(int index) => find.byType(NavigationBar).at(index);

Finder _indicator(Finder parent, int index) => find
    .descendant(of: parent, matching: find.byType(NavigationIndicator))
    .at(index);

Finder _indicatorInBar(int barIndex, int destinationIndex) =>
    _indicator(_navigationBar(barIndex), destinationIndex);

/// The indicator itself is not hit-testable (its RenderTransform is skipped by
/// hit testing), so pointer input targets the destination icon. Icon and
/// indicator share the icon Stack (`navigation_bar.dart:479-495`).
Finder _destinationIcon(Finder indicator) {
  final Finder stack = find
      .ancestor(of: indicator, matching: find.byType(Stack))
      .first;
  return find.descendant(of: stack, matching: find.byType(Icon)).first;
}

/// Ink state layers are painted by the private `_RenderInkFeatures` of the
/// enclosing Material. Buttons wrap their content in their own Material, plain
/// InkWells use the next ancestor Material, so search the widget subtree first
/// and fall back to the ancestor chain.
RenderObject _inkFeaturesFor(WidgetTester tester, Finder finder) {
  final RenderObject root = tester.renderObject(finder);
  final List<RenderObject> pending = <RenderObject>[root];
  while (pending.isNotEmpty) {
    final RenderObject current = pending.removeAt(0);
    if (current.runtimeType.toString() == '_RenderInkFeatures') {
      return current;
    }
    current.visitChildren(pending.add);
  }
  RenderObject? ancestor = root.parent;
  while (ancestor != null) {
    if (ancestor.runtimeType.toString() == '_RenderInkFeatures') {
      return ancestor;
    }
    ancestor = ancestor.parent;
  }
  fail('No Material ink layer around $finder');
}

/// Creates a mouse pointer that stays alive for the whole test.
Future<TestGesture> _mouse(WidgetTester tester) async {
  final TestGesture gesture = await tester.createGesture(
    kind: PointerDeviceKind.mouse,
  );
  await gesture.addPointer(location: Offset.zero);
  addTearDown(gesture.removePointer);
  await tester.pump();
  return gesture;
}

/// Hover overlay of an InkWell that does not override its colors
/// (`ink_well.dart:1071-1093`, default `ThemeData.hoverColor`).
Future<void> _hoverAndSettleInk(
  WidgetTester tester,
  TestGesture mouse,
  Offset target,
) async {
  await mouse.moveTo(target);
  await tester.pump();
  await tester.pump(const Duration(milliseconds: 250));
}

/// Reads the color of the first Container decoration inside [scope].
Color? _containerColor(WidgetTester tester, Finder scope) {
  final Finder container = find
      .descendant(of: scope, matching: find.byType(Container))
      .first;
  final Decoration? decoration = tester.widget<Container>(container).decoration;
  return decoration is BoxDecoration ? decoration.color : null;
}

/// Matches a paint call that uses [color]. InkWell paints its state layer as
/// a circle (InkResponse), rectangle (InkWell) or clip path, so the concrete
/// canvas primitive is intentionally not asserted.
PaintPattern _paintsColor(Color color) {
  return paints..something((Symbol method, List<dynamic> arguments) {
    for (final dynamic argument in arguments) {
      // Paint stores its colour as float32, so compare the packed 8-bit value
      // instead of the double based Color equality.
      if (argument is Paint && argument.color.toARGB32() == color.toARGB32()) {
        return true;
      }
    }
    return false;
  });
}

/// Returns the alpha the ink layer currently paints for [color], ignoring
/// full-opacity paints of the same RGB (text, icons).
double? _paintedAlpha(RenderObject ink, Color color) {
  final int rgb = color.toARGB32() & 0x00FFFFFF;
  double? found;
  expect(
    ink,
    paints..everything((Symbol method, List<dynamic> arguments) {
      for (final dynamic argument in arguments) {
        if (argument is Paint) {
          final Color candidate = argument.color;
          if ((candidate.toARGB32() & 0x00FFFFFF) == rgb &&
              candidate.a > 0 &&
              candidate.a <= color.a + 0.001) {
            found ??= candidate.a;
          }
        }
      }
      return true;
    }),
  );
  return found;
}

/// M3 state layer colours used by the hand-built InkWells and the drawer
/// destinations (hover 8 %, focus/press 10 %).
Color _m3Hover(ColorScheme scheme) => scheme.onSurface.withValues(alpha: 0.08);

Color _m3Press(ColorScheme scheme) => scheme.onSurface.withValues(alpha: 0.10);

double _indicatorScale(WidgetTester tester, Finder indicatorFinder) {
  final Transform transform = tester.widget<Transform>(
    find
        .descendant(of: indicatorFinder, matching: find.byType(Transform))
        .first,
  );
  return transform.transform.storage[0];
}

Color? _resolvedTextColor(WidgetTester tester, Finder textFinder) {
  final RenderParagraph paragraph = tester.renderObject<RenderParagraph>(
    textFinder,
  );
  return paragraph.text.style?.color;
}

void main() {
  // -------------------------------------------------------------------------
  // Navigation bar (Material NavigationBar)
  // -------------------------------------------------------------------------

  testWidgets('navigation bar tap selects a destination and stays selected', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Navigation');

    // M3 navigation bar height is 80 dp (`generated/navigation_bar_defaults_m3.g.dart:13`).
    expect(find.byType(NavigationBar), findsNWidgets(5));
    for (var index = 0; index < 5; index++) {
      expect(tester.getSize(_navigationBar(index)).height, 80);
    }

    // Gallery initial state: bar 0 = Planning (1), bar 1 = Fields (0),
    // labels-hidden bar = Tasks (2), only-selected labels bar = Tasks (2),
    // disabled-destination bar = Fields (0)
    // (lib/sections/navigation.dart:15-27).
    expect(tester.widget<NavigationBar>(_navigationBar(0)).selectedIndex, 1);
    expect(tester.widget<NavigationBar>(_navigationBar(1)).selectedIndex, 0);
    expect(tester.widget<NavigationBar>(_navigationBar(2)).selectedIndex, 2);
    expect(tester.widget<NavigationBar>(_navigationBar(3)).selectedIndex, 2);
    expect(tester.widget<NavigationBar>(_navigationBar(4)).selectedIndex, 0);

    // Tap selects exactly the tapped destination: M3 navigation bar exposes
    // one selected item at a time.
    final Finder settings = _indicatorInBar(0, 2);
    await _reveal(tester, settings);
    await tester.tap(_destinationIcon(settings));
    await tester.pump();
    expect(tester.widget<NavigationBar>(_navigationBar(0)).selectedIndex, 2);
    // Neighbouring bars keep their own selection.
    expect(tester.widget<NavigationBar>(_navigationBar(1)).selectedIndex, 0);
    expect(tester.widget<NavigationBar>(_navigationBar(2)).selectedIndex, 2);

    // Second bar selects its fifth destination.
    final Finder reports = _indicatorInBar(1, 4);
    await _reveal(tester, reports);
    await tester.tap(_destinationIcon(reports));
    await tester.pump();
    expect(tester.widget<NavigationBar>(_navigationBar(1)).selectedIndex, 4);

    // Re-selecting the active destination is a no-op: the selection stays and
    // the completed animation is not restarted.
    await tester.tap(_destinationIcon(reports));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 500));
    expect(tester.widget<NavigationBar>(_navigationBar(1)).selectedIndex, 4);
    expect(
      tester.widget<NavigationIndicator>(_indicatorInBar(1, 4)).animation.value,
      1.0,
    );

    // No endless animation at rest.
    await tester.pump(const Duration(seconds: 1));
    expect(tester.binding.hasScheduledFrame, isFalse);
  });

  testWidgets('navigation bar indicator animates 500 ms with a 100 ms fade', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Navigation');

    // The destination animation runs 500 ms (`navigation_bar.dart:329`), the
    // indicator fade 100 ms on every direction change
    // (`navigation_bar.dart:892-895`).
    expect(
      tester.widget<NavigationIndicator>(_indicatorInBar(0, 0)).animation.value,
      0.0,
    );
    expect(
      tester.widget<NavigationIndicator>(_indicatorInBar(0, 1)).animation.value,
      1.0,
    );
    expect(
      tester.widget<NavigationIndicator>(_indicatorInBar(0, 2)).animation.value,
      0.0,
    );

    final Finder target = _indicatorInBar(0, 2);
    await _reveal(tester, target);
    await tester.tap(_destinationIcon(target));
    await tester.pump();

    final Finder selected = _indicatorInBar(0, 2);
    final Finder previous = _indicatorInBar(0, 1);

    // After 50 ms the 100 ms fade is halfway, the 500 ms destination animation
    // is only 10 % in.
    await tester.pump(const Duration(milliseconds: 50));
    final FadeTransition fade = tester.widget<FadeTransition>(
      find
          .descendant(of: selected, matching: find.byType(FadeTransition))
          .first,
    );
    expect(fade.opacity.value, moreOrLessEquals(0.5, epsilon: 0.02));
    expect(
      tester.widget<NavigationIndicator>(selected).animation.value,
      moreOrLessEquals(0.1, epsilon: 0.02),
    );

    // The indicator fade reaches its end state after 100 ms.
    await tester.pump(const Duration(milliseconds: 50));
    expect(
      tester
          .widget<FadeTransition>(
            find
                .descendant(of: selected, matching: find.byType(FadeTransition))
                .first,
          )
          .opacity
          .value,
      1.0,
    );

    // Halfway through the 500 ms destination animation both indicators are at
    // 0.5 and the indicator is scaled between its 40 % start and 100 % end
    // (`navigation_bar.dart:860-875`).
    await tester.pump(const Duration(milliseconds: 150));
    expect(
      tester.widget<NavigationIndicator>(selected).animation.value,
      moreOrLessEquals(0.5, epsilon: 0.02),
    );
    expect(
      tester.widget<NavigationIndicator>(previous).animation.value,
      moreOrLessEquals(0.5, epsilon: 0.02),
    );
    final double midScale = _indicatorScale(tester, selected);
    expect(midScale, greaterThan(0.4));
    expect(midScale, lessThan(1.0));

    // At 500 ms the animation is complete; the indicator is full size and the
    // previous destination is fully deselected.
    await tester.pump(const Duration(milliseconds: 250));
    expect(tester.widget<NavigationIndicator>(selected).animation.value, 1.0);
    expect(tester.widget<NavigationIndicator>(previous).animation.value, 0.0);
    expect(_indicatorScale(tester, selected), 1.0);
    // The tap ripple is still fading; once it is gone no animation is running.
    await tester.pump(const Duration(seconds: 1));
    expect(tester.binding.hasScheduledFrame, isFalse);
  });

  testWidgets('navigation bar hover paints the state layer and clears on exit', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Navigation');

    final Finder destination = _indicatorInBar(0, 0);
    await _reveal(tester, destination);

    // An unthemed InkWell hover resolves `ThemeData.hoverColor`
    // (`ink_well.dart:1071-1093`); InkWell fades the hover state layer over
    // 50 ms (`ink_well.dart:1035-1039`).
    final Color hoverColor = _theme(tester).hoverColor;
    final RenderObject ink = _inkFeaturesFor(tester, destination);
    expect(ink, isNot(_paintsColor(hoverColor)));

    final TestGesture mouse = await _mouse(tester);
    await mouse.moveTo(tester.getCenter(_destinationIcon(destination)));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 25));
    expect(
      _paintedAlpha(ink, hoverColor),
      moreOrLessEquals(hoverColor.a / 2, epsilon: 0.006),
    );
    await tester.pump(const Duration(milliseconds: 50));
    expect(
      _paintedAlpha(ink, hoverColor),
      moreOrLessEquals(hoverColor.a, epsilon: 0.001),
    );
    expect(ink, _paintsColor(hoverColor));

    // InkWell installs a MouseRegion for the pointer (`ink_well.dart:1457-1467`).
    // On desktop the adaptive clickable cursor is the basic arrow, not the web
    // hand (`widget_state.dart:435-439`).
    final MouseRegion region = tester.widget<MouseRegion>(
      find.ancestor(of: destination, matching: find.byType(MouseRegion)).first,
    );
    expect(region.cursor, SystemMouseCursors.basic);

    // Leaving removes the highlight after its 50 ms fade.
    await mouse.moveTo(Offset.zero);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 100));
    expect(ink, isNot(_paintsColor(hoverColor)));
    expect(tester.widget<NavigationBar>(_navigationBar(0)).selectedIndex, 1);
  });

  testWidgets('navigation bar hidden labels are transparent yet selectable', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Navigation');

    // `alwaysHide` keeps the labels in the tree but fades them to 0
    // (`navigation_bar.dart:998-999`, `_DestinationLayoutAnimationBuilder`).
    final NavigationBar hiddenBar = tester.widget<NavigationBar>(
      _navigationBar(2),
    );
    expect(
      hiddenBar.labelBehavior,
      NavigationDestinationLabelBehavior.alwaysHide,
    );
    for (final String label in <String>[
      'Fields',
      'Planning',
      'Tasks',
      'Settings',
    ]) {
      final Finder text = find.descendant(
        of: _navigationBar(2),
        matching: find.text(label),
      );
      expect(text, findsOneWidget);
      final FadeTransition fade = tester.widget<FadeTransition>(
        find.ancestor(of: text, matching: find.byType(FadeTransition)).first,
      );
      expect(fade.opacity.value, 0.0);
    }

    // Hiding labels does not disable selection.
    final Finder fields = _indicatorInBar(2, 0);
    await _reveal(tester, fields);
    await tester.tap(_destinationIcon(fields));
    await tester.pump(const Duration(milliseconds: 500));
    expect(tester.widget<NavigationBar>(_navigationBar(2)).selectedIndex, 0);
  });

  testWidgets('only selected labels fade with the selection animation', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Navigation');

    // `NavigationDestinationLabelBehavior.onlyShowSelected` keeps only the
    // active destination's label visible (`navigation_bar.dart:998-999`).
    final NavigationBar onlySelected = tester.widget<NavigationBar>(
      _navigationBar(3),
    );
    expect(
      onlySelected.labelBehavior,
      NavigationDestinationLabelBehavior.onlyShowSelected,
    );
    expect(onlySelected.selectedIndex, 2);

    double labelOpacity(String label) {
      final Finder text = find.descendant(
        of: _navigationBar(3),
        matching: find.text(label),
      );
      return tester
          .widget<FadeTransition>(
            find
                .ancestor(of: text, matching: find.byType(FadeTransition))
                .first,
          )
          .opacity
          .value;
    }

    expect(labelOpacity('Tasks'), 1.0);
    expect(labelOpacity('Fields'), 0.0);
    expect(labelOpacity('Planning'), 0.0);
    expect(labelOpacity('Settings'), 0.0);
    // The label keeps its slot: hiding it does not change the bar height.
    expect(tester.getSize(_navigationBar(3)).height, 80);

    // Selecting another destination moves the visible label.
    final Finder settings = _indicatorInBar(3, 3);
    await _reveal(tester, settings);
    await tester.tap(_destinationIcon(settings));
    // The tap schedules the rebuild; the label animation starts on the next
    // frame and then needs its 500 ms to complete.
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 500));
    expect(tester.widget<NavigationBar>(_navigationBar(3)).selectedIndex, 3);
    expect(labelOpacity('Settings'), 1.0);
    expect(labelOpacity('Tasks'), 0.0);
  });

  testWidgets('gallery disabled destination is dimmed and ignores taps', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Navigation');

    // Bar 4 mirrors `NavigationDestination(enabled: false)`: the gallery's
    // Tasks destination is the disabled one
    // (lib/sections/navigation.dart `_buildNavigationBarSection`).
    final NavigationBar bar = tester.widget<NavigationBar>(_navigationBar(4));
    final NavigationDestination tasksDestination =
        bar.destinations[2] as NavigationDestination;
    expect(tasksDestination.label, 'Tasks');
    expect(tasksDestination.enabled, isFalse);
    expect(bar.selectedIndex, 0);

    final Finder tasks = _indicatorInBar(4, 2);
    await _reveal(tester, tasks);
    await tester.tap(_destinationIcon(tasks));
    await tester.pump(const Duration(milliseconds: 500));
    expect(
      tester.widget<NavigationBar>(_navigationBar(4)).selectedIndex,
      0,
      reason: 'a disabled destination must not select',
    );

    // The enabled neighbours still select.
    final Finder settings = _indicatorInBar(4, 3);
    await tester.tap(_destinationIcon(settings));
    await tester.pump(const Duration(milliseconds: 500));
    expect(tester.widget<NavigationBar>(_navigationBar(4)).selectedIndex, 3);
  });

  testWidgets(
    'badged navigation bar ink wells select and show press feedback',
    (WidgetTester tester) async {
      await _pumpSection(tester, 'Navigation');

      // The gallery hand-lays the badged bar with one InkWell per destination
      // (lib/sections/navigation.dart:201-267); the '3' badge is unique.
      final Finder badgeBar = find
          .ancestor(of: find.text('3'), matching: find.byType(Material))
          .first;
      final Finder inkWells = find.descendant(
        of: badgeBar,
        matching: find.byType(InkWell),
      );
      expect(inkWells, findsNWidgets(4));
      await _reveal(tester, badgeBar);

      final ColorScheme scheme = _theme(tester).colorScheme;
      // Selected destination paints the 64x32 pill in secondaryContainer
      // (`generated/navigation_bar_defaults_m3.g.dart:46`), unselected stays transparent
      // (lib/sections/navigation.dart:228-230).
      expect(
        _containerColor(tester, inkWells.at(0)),
        scheme.secondaryContainer,
      );
      expect(_containerColor(tester, inkWells.at(3)), Colors.transparent);

      await tester.tap(inkWells.at(3));
      await tester.pump();
      expect(
        _containerColor(tester, inkWells.at(3)),
        scheme.secondaryContainer,
      );
      expect(_containerColor(tester, inkWells.at(0)), Colors.transparent);

      // Hover/hold feedback on the same InkWell: the gallery overrides the
      // 4 % `ThemeData.hoverColor` fallback with the M3 8 %/10 % state layer.
      final TestGesture mouse = await _mouse(tester);
      await _hoverAndSettleInk(tester, mouse, tester.getCenter(inkWells.at(1)));
      expect(
        _inkFeaturesFor(tester, inkWells.at(1)),
        _paintsColor(_m3Hover(scheme)),
      );

      final TestGesture hold = await tester.startGesture(
        tester.getCenter(inkWells.at(1)),
      );
      // After the 100 ms press timeout the tap recognizer reports the down and
      // the pressed highlight fades in over 200 ms (`ink_well.dart:1035-1039`).
      await tester.pump(const Duration(milliseconds: 150));
      await tester.pump(const Duration(milliseconds: 250));
      expect(
        _inkFeaturesFor(tester, inkWells.at(1)),
        _paintsColor(_m3Press(scheme)),
      );
      await hold.up();
      await mouse.moveTo(Offset.zero);
      await tester.pump();
      await tester.pump(const Duration(seconds: 2));
      expect(
        _inkFeaturesFor(tester, inkWells.at(1)),
        isNot(_paintsColor(_m3Press(scheme))),
      );
    },
  );

  testWidgets('disabled navigation destination ignores taps', (
    WidgetTester tester,
  ) async {
    // The gallery has no disabled destination, so the enabled gate of the same
    // widget is exercised in isolation: `onTap: widget.enabled ? ... : null`
    // (`navigation_bar.dart:627`).
    tester.view.devicePixelRatio = 1.0;
    tester.view.physicalSize = _viewport;
    addTearDown(tester.view.reset);

    int selected = 0;
    int callbacks = 0;
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Align(
            alignment: Alignment.topLeft,
            child: SizedBox(
              width: 400,
              child: NavigationBar(
                selectedIndex: selected,
                onDestinationSelected: (int index) {
                  callbacks++;
                  selected = index;
                },
                destinations: const <NavigationDestination>[
                  NavigationDestination(icon: Icon(Icons.home), label: 'Home'),
                  NavigationDestination(
                    icon: Icon(Icons.block),
                    label: 'Blocked',
                    enabled: false,
                  ),
                  NavigationDestination(icon: Icon(Icons.star), label: 'Star'),
                ],
              ),
            ),
          ),
        ),
      ),
    );

    await tester.tap(find.text('Blocked'));
    await tester.pump(const Duration(milliseconds: 500));
    expect(callbacks, 0);
    expect(selected, 0);

    await tester.tap(find.text('Star'));
    await tester.pump(const Duration(milliseconds: 500));
    expect(callbacks, 1);
    expect(selected, 2);
  });

  // -------------------------------------------------------------------------
  // Navigation rail (gallery's hand-laid-out rail with InkWell)
  // -------------------------------------------------------------------------

  testWidgets('collapsed rail ink well selects and moves the indicator pill', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Navigation rail');

    // Collapsed rail: Fields (0) is selected initially
    // (lib/sections/navigation.dart:19).
    final Finder homeIcon = find.byIcon(Icons.home_outlined).first;
    final Finder homeCell = find
        .ancestor(of: homeIcon, matching: find.byType(InkWell))
        .first;
    final Finder planningIcon = find
        .byIcon(Icons.calendar_today_outlined)
        .first;
    final Finder planningCell = find
        .ancestor(of: planningIcon, matching: find.byType(InkWell))
        .first;
    await _reveal(tester, homeCell);

    final ColorScheme scheme = _theme(tester).colorScheme;
    // Selected pill = secondaryContainer, unselected transparent
    // (`generated/navigation_bar_defaults_m3.g.dart:46`; lib/sections/navigation.dart:420-424).
    expect(_containerColor(tester, homeCell), scheme.secondaryContainer);
    expect(_containerColor(tester, planningCell), Colors.transparent);

    await tester.tap(planningCell);
    await tester.pump();
    expect(_containerColor(tester, planningCell), scheme.secondaryContainer);
    expect(_containerColor(tester, homeCell), Colors.transparent);

    // Icons follow the pill: selected onSecondaryContainer, unselected
    // onSurfaceVariant (`generated/navigation_bar_defaults_m3.g.dart:32-43`).
    expect(
      tester.widget<Icon>(planningIcon).color,
      scheme.onSecondaryContainer,
    );
    expect(tester.widget<Icon>(homeIcon).color, scheme.onSurfaceVariant);

    // Rail items keep the M3 56 dp row height (lib/sections/navigation.dart:408-410).
    expect(tester.getSize(homeCell).height, 56);
  });

  testWidgets('rail ink well shows hover and held press feedback', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Navigation rail');

    final Finder planningIcon = find
        .byIcon(Icons.calendar_today_outlined)
        .first;
    final Finder planningCell = find
        .ancestor(of: planningIcon, matching: find.byType(InkWell))
        .first;
    await _reveal(tester, planningCell);

    final ColorScheme scheme = _theme(tester).colorScheme;
    final TestGesture mouse = await _mouse(tester);
    await _hoverAndSettleInk(tester, mouse, tester.getCenter(planningCell));
    expect(
      _inkFeaturesFor(tester, planningCell),
      _paintsColor(_m3Hover(scheme)),
    );

    // Holding the pointer keeps a pressed indication painted
    // (`ink_well.dart:1071-1093`).
    final Offset center = tester.getCenter(planningCell);
    final TestGesture hold = await tester.startGesture(center);
    await tester.pump(const Duration(milliseconds: 150));
    await tester.pump(const Duration(milliseconds: 250));
    expect(
      _inkFeaturesFor(tester, planningCell),
      _paintsColor(_m3Press(scheme)),
    );
    await tester.pump(const Duration(milliseconds: 700));
    expect(
      _inkFeaturesFor(tester, planningCell),
      _paintsColor(_m3Press(scheme)),
    );

    // Releasing and leaving removes every transient ink layer.
    await hold.up();
    await mouse.moveTo(Offset.zero);
    await tester.pump();
    await tester.pump(const Duration(seconds: 2));
    expect(
      _inkFeaturesFor(tester, planningCell),
      isNot(_paintsColor(_m3Press(scheme))),
    );

    // A tap without movement still selects the destination.
    await tester.tap(planningCell);
    await tester.pump();
    expect(
      _containerColor(tester, planningCell),
      _theme(tester).colorScheme.secondaryContainer,
    );
  });

  testWidgets('expanded rail labels select and follow the selection colour', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Navigation rail');

    // The expanded rail is the second stage and is the first place where the
    // 'Fields' label exists (lib/sections/navigation.dart:288-299).
    final Finder fieldsLabel = find.text('Fields').first;
    final Finder planningLabel = find.text('Planning').first;
    await _reveal(tester, fieldsLabel);

    final ColorScheme scheme = _theme(tester).colorScheme;
    expect(_resolvedTextColor(tester, fieldsLabel), scheme.onSurfaceVariant);
    expect(
      _resolvedTextColor(tester, planningLabel),
      scheme.onSurface,
      reason: 'Planning is selected initially in the expanded rail',
    );

    await tester.tap(fieldsLabel);
    await tester.pump();
    expect(_resolvedTextColor(tester, fieldsLabel), scheme.onSurface);
    expect(_resolvedTextColor(tester, planningLabel), scheme.onSurfaceVariant);

    // Rows stay 56 dp tall in the expanded layout
    // (lib/sections/navigation.dart:388-390).
    final Finder fieldRow = find
        .ancestor(of: fieldsLabel, matching: find.byType(InkWell))
        .first;
    expect(tester.getSize(fieldRow).height, 56);

    // The extended rail keeps the collapsed 56x32 indicator pill around the
    // icon, so the label starts after pill + 12 dp gap (destinations.rs:1288).
    final Finder pill = find
        .descendant(
          of: fieldRow,
          matching: find.byWidgetPredicate(
            (Widget widget) =>
                widget is Container &&
                widget.decoration is BoxDecoration &&
                (widget.decoration! as BoxDecoration).borderRadius ==
                    BorderRadius.circular(16),
          ),
        )
        .first;
    expect(tester.getSize(pill), const Size(56, 32));
    expect(
      (tester.widget<Container>(pill).decoration! as BoxDecoration).color,
      scheme.secondaryContainer,
    );
    expect(
      tester.getTopLeft(fieldsLabel).dx - tester.getTopLeft(fieldRow).dx,
      moreOrLessEquals(80, epsilon: 0.5),
    );
  });

  // -------------------------------------------------------------------------
  // Navigation drawer
  // -------------------------------------------------------------------------

  testWidgets('navigation drawer tap selects and animates over 500 ms', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Navigation drawer');

    // Both stages embed a NavigationDrawer plus the new header variant; the
    // drawer is 304 dp wide (`drawer.dart:65`) and the standard stage starts
    // on Planning (1) (lib/sections/navigation.dart:23).
    expect(find.byType(NavigationDrawer), findsNWidgets(3));
    expect(find.byType(Drawer), findsNWidgets(3));
    expect(tester.getSize(find.byType(Drawer).first).width, 304);
    expect(
      tester
          .widget<NavigationDrawer>(find.byType(NavigationDrawer).first)
          .selectedIndex,
      1,
    );

    final Finder standardDrawer = find.byType(NavigationDrawer).first;
    final Finder tasks = find
        .descendant(of: standardDrawer, matching: find.text('Tasks'))
        .first;
    await _reveal(tester, tasks);

    // Drawer destinations share the 500 ms selection animation
    // (`navigation_drawer.dart:169-170`).
    final Finder tasksIndicator = find
        .descendant(
          of: standardDrawer,
          matching: find.byType(NavigationIndicator),
        )
        .at(2);
    expect(
      tester.widget<NavigationIndicator>(tasksIndicator).animation.value,
      0.0,
    );

    await tester.tap(tasks);
    await tester.pump();
    expect(tester.widget<NavigationDrawer>(standardDrawer).selectedIndex, 2);
    expect(
      tester
          .widget<NavigationDrawer>(find.byType(NavigationDrawer).last)
          .selectedIndex,
      1,
      reason: 'The modal stage has its own selection state',
    );

    await tester.pump(const Duration(milliseconds: 250));
    expect(
      tester.widget<NavigationIndicator>(tasksIndicator).animation.value,
      moreOrLessEquals(0.5, epsilon: 0.02),
    );
    await tester.pump(const Duration(milliseconds: 250));
    expect(
      tester.widget<NavigationIndicator>(tasksIndicator).animation.value,
      1.0,
    );
  });

  testWidgets('drawer header keeps the Flutter DrawerHeader metrics', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Navigation drawer');

    // The header stage is the second drawer; it starts on Tasks (2)
    // (lib/sections/navigation.dart state fields).
    expect(find.byType(DrawerHeader), findsOneWidget);
    final Finder headerDrawer = find.byType(NavigationDrawer).at(1);
    expect(tester.widget<NavigationDrawer>(headerDrawer).selectedIndex, 2);

    final Rect headerRect = tester.getRect(find.byType(DrawerHeader));
    final Rect drawerRect = tester.getRect(find.byType(Drawer).at(1));
    expect(headerRect.size, const Size(304, 161));
    expect(drawerRect.size, const Size(304, 502));
    // DrawerHeader's 8 dp bottom margin plus the drawer's 16 dp top padding
    // reproduce the crate's 161 + 8 dp header row.
    expect(headerRect.top - drawerRect.top, 16);
    expect(
      find.byType(DrawerHeader),
      findsOneWidget,
      reason: 'only the header stage carries a DrawerHeader',
    );

    // Title and supporting line are unique to the header.
    expect(find.text('Field Planner'), findsOneWidget);
    expect(find.text('Feldplanung'), findsOneWidget);
    expect(
      tester.getTopLeft(find.text('Field Planner')).dy - drawerRect.top,
      moreOrLessEquals(32, epsilon: 0.5),
      reason: '16 dp drawer padding + 16 dp DrawerHeader padding',
    );
    expect(
      tester.widget<Text>(find.text('Field Planner')).style?.fontSize,
      16,
      reason: 'DrawerHeader uses bodyLarge',
    );
    expect(
      tester.widget<Text>(find.text('Feldplanung')).style?.fontSize,
      14,
      reason: 'the supporting line uses bodyMedium',
    );

    // The first destination follows the header (161 + 8 dp margin).
    final Finder fields = find
        .descendant(of: headerDrawer, matching: find.text('Fields'))
        .first;
    expect(tester.getTopLeft(fields).dy - drawerRect.top, greaterThan(161));

    // The selection works inside the header drawer as well.
    final Finder reports = find
        .descendant(of: headerDrawer, matching: find.text('Reports'))
        .first;
    await _reveal(tester, reports);
    await tester.tap(reports);
    await tester.pump(const Duration(milliseconds: 500));
    expect(tester.widget<NavigationDrawer>(headerDrawer).selectedIndex, 3);
  });

  testWidgets('navigation drawer hover paints the state layer', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Navigation drawer');

    final Finder standardDrawer = find.byType(NavigationDrawer).first;
    final Finder reports = find
        .descendant(of: standardDrawer, matching: find.text('Reports'))
        .first;
    await _reveal(tester, reports);

    final TestGesture mouse = await _mouse(tester);
    await _hoverAndSettleInk(tester, mouse, tester.getCenter(reports));
    expect(
      _inkFeaturesFor(tester, reports),
      _paintsColor(_m3Hover(_theme(tester).colorScheme)),
    );

    await mouse.moveTo(Offset.zero);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 250));
    expect(
      _inkFeaturesFor(tester, reports),
      isNot(_paintsColor(_m3Hover(_theme(tester).colorScheme))),
    );
  });

  testWidgets('disabled drawer destination ignores taps', (
    WidgetTester tester,
  ) async {
    // The gallery never disables a drawer destination; the gate is
    // `onTap: enabled ? info.onTap : null` (`navigation_drawer.dart:384`).
    tester.view.devicePixelRatio = 1.0;
    tester.view.physicalSize = _viewport;
    addTearDown(tester.view.reset);

    int selected = 0;
    int callbacks = 0;
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Align(
            alignment: Alignment.topLeft,
            child: SizedBox(
              width: 320,
              height: 400,
              child: NavigationDrawer(
                selectedIndex: selected,
                onDestinationSelected: (int index) {
                  callbacks++;
                  selected = index;
                },
                children: const <Widget>[
                  NavigationDrawerDestination(
                    icon: Icon(Icons.home),
                    label: Text('Home'),
                  ),
                  NavigationDrawerDestination(
                    icon: Icon(Icons.block),
                    label: Text('Blocked'),
                    enabled: false,
                  ),
                  NavigationDrawerDestination(
                    icon: Icon(Icons.star),
                    label: Text('Star'),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );

    await tester.tap(find.text('Blocked'));
    await tester.pump(const Duration(milliseconds: 500));
    expect(callbacks, 0);
    expect(selected, 0);

    await tester.tap(find.text('Star'));
    await tester.pump(const Duration(milliseconds: 500));
    expect(callbacks, 1);
    expect(selected, 2);
  });

  testWidgets('modal drawer dismisses on the scrim and reopens', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Navigation drawer');

    // The modal stage now hosts a real DrawerController inside the 320x360
    // surface: the drawer starts open (304 dp, like the Rust stage) and the
    // scrim covers the remaining 16 dp (`drawer.dart:65,68,523`).
    expect(find.byType(DrawerController), findsOneWidget);
    expect(find.byType(NavigationDrawer), findsNWidgets(3));
    expect(tester.getSize(find.byType(Drawer).last).width, 304);
    // At rest the drawer covers the stage, so the "Open drawer" surface must
    // not exist behind it (it is only built after a dismissal).
    expect(find.text('Open drawer'), findsNothing);

    final Finder modalStage = find
        .ancestor(
          of: find.byType(DrawerController),
          matching: find.byType(Container),
        )
        .first;
    await _reveal(tester, modalStage);
    final Rect stage = tester.getRect(modalStage);
    // The crate's stage is 320x360; the bordered 320 dp surface leaves the
    // 304 dp drawer at 358 dp interior height.
    expect(stage.size, const Size(320, 360));
    expect(tester.getSize(find.byType(Drawer).last), const Size(304, 358));
    final Finder scrim = find.descendant(
      of: modalStage,
      matching: find.byType(ColoredBox),
    );
    expect(scrim, findsOneWidget);
    expect(
      tester.widget<ColoredBox>(scrim).color,
      const Color(0x52000000),
      reason: 'the crate scrim fill is kept',
    );

    // Tapping the uncovered strip starts the 246 ms close animation. 60 ms in
    // the scrim is partially transparent and the controller is still ticking.
    final TestGesture tapAt = await tester.startGesture(
      Offset(stage.right - 6, stage.center.dy),
    );
    await tapAt.up();
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 60));
    final Color midScrim = tester.widget<ColoredBox>(scrim).color;
    expect(midScrim.a, greaterThan(0));
    expect(midScrim.a, lessThan(0x52 / 255));
    expect(tester.binding.transientCallbackCount, greaterThan(0));

    // The Material settle is 246 ms; after it the controller is idle and the
    // modal surface left the tree. The selection is untouched.
    await tester.pump(const Duration(milliseconds: 400));
    expect(tester.binding.transientCallbackCount, 0);
    expect(find.byType(NavigationDrawer), findsNWidgets(2));
    // Only after the dismissal does the reopen surface appear.
    expect(find.text('Open drawer'), findsOneWidget);
    expect(
      tester
          .widget<NavigationDrawer>(find.byType(NavigationDrawer).first)
          .selectedIndex,
      1,
      reason: 'dismissing the overlay does not change a selection',
    );

    // The surface below opens the drawer again; it comes back on the same
    // 246 ms path and keeps its own selection (Planning, 1).
    await tester.tap(find.text('Open drawer'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 400));
    expect(find.byType(NavigationDrawer), findsNWidgets(3));
    expect(find.text('Open drawer'), findsNothing);
    expect(
      tester
          .widget<NavigationDrawer>(find.byType(NavigationDrawer).last)
          .selectedIndex,
      1,
    );
    expect(
      tester.widget<ColoredBox>(scrim).color.a,
      moreOrLessEquals(0x52 / 255, epsilon: 0.01),
    );
  });

  testWidgets('modal drawer drag dismisses it and taps select its own state', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Navigation drawer');

    final Finder modalDrawer = find.byType(NavigationDrawer).last;
    final Finder modalStage = find
        .ancestor(
          of: find.byType(DrawerController),
          matching: find.byType(Container),
        )
        .first;
    await _reveal(tester, modalStage);

    // The modal drawer keeps its own selection state.
    final Finder tasks = find
        .descendant(of: modalDrawer, matching: find.text('Tasks'))
        .last;
    final Finder indicator = find
        .descendant(of: modalDrawer, matching: find.byType(NavigationIndicator))
        .at(2);
    expect(tester.widget<NavigationIndicator>(indicator).animation.value, 0.0);

    await tester.tap(tasks);
    await tester.pump();
    expect(
      tester
          .widget<NavigationDrawer>(find.byType(NavigationDrawer).last)
          .selectedIndex,
      2,
    );
    await tester.pump(const Duration(milliseconds: 250));
    expect(
      tester.widget<NavigationIndicator>(indicator).animation.value,
      moreOrLessEquals(0.5, epsilon: 0.02),
    );
    await tester.pump(const Duration(milliseconds: 250));
    expect(tester.widget<NavigationIndicator>(indicator).animation.value, 1.0);

    // A horizontal drag on the drawer moves the controller and, released past
    // the halfway point, dismisses it (`drawer.dart:653-680`). The first move
    // is consumed by the touch slop, so drag in two steps.
    final TestGesture drag = await tester.startGesture(
      tester.getCenter(modalDrawer),
    );
    await drag.moveBy(const Offset(-200, 0));
    await tester.pump();
    await drag.moveBy(const Offset(-200, 0));
    await tester.pump();
    await drag.up();
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 400));
    expect(find.byType(NavigationDrawer), findsNWidgets(2));
    expect(find.text('Open drawer'), findsOneWidget);
    expect(tester.binding.transientCallbackCount, 0);
  });

  // -------------------------------------------------------------------------
  // Top app bar
  // -------------------------------------------------------------------------

  testWidgets('top app bar exposes its heights and enabled actions', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Top app bar');

    // Heights follow the M3 app bar sizes: small 80, scrolled small 80, medium
    // 112, large 152, center-aligned 80, and the bottom-aligned expanded
    // medium 112 (lib/sections/navigation.dart). The gallery bars are
    // embedded, so they disable primary scrolling and the scrolled-under tint.
    final Finder appBars = find.byType(AppBar);
    expect(appBars, findsNWidgets(6));
    expect(
      <double>[
        for (var index = 0; index < 6; index++)
          tester.getSize(appBars.at(index)).height,
      ],
      <double>[80, 80, 112, 152, 80, 112],
    );
    final ColorScheme scheme = _theme(tester).colorScheme;
    for (var index = 0; index < 6; index++) {
      final AppBar bar = tester.widget<AppBar>(appBars.at(index));
      expect(bar.primary, isFalse);
      expect(bar.automaticallyImplyLeading, isFalse);
      expect(bar.elevation, 0);
      expect(bar.scrolledUnderElevation, 0);
    }
    // Resting fill is `surface`, the scrolled variant switches to
    // `surfaceContainer` (lib/sections/navigation.dart:613; M3 app bar
    // container roles).
    expect(
      tester.widget<AppBar>(appBars.at(0)).backgroundColor,
      scheme.surface,
    );
    expect(
      tester.widget<AppBar>(appBars.at(1)).backgroundColor,
      scheme.surfaceContainer,
    );

    // Title alignment: the small bar anchors the title after its 78 dp leading
    // slot (start), the centre-aligned variant centres it across the bar.
    final Rect smallBar = tester.getRect(appBars.at(0));
    expect(
      tester.getTopLeft(find.text('Workspace').at(0)).dx - smallBar.left,
      moreOrLessEquals(78, epsilon: 0.5),
    );
    final Rect centerBar = tester.getRect(appBars.at(4));
    expect(
      tester.getCenter(find.text('Workspace').at(4)).dx,
      moreOrLessEquals(centerBar.center.dx, epsilon: 0.5),
    );

    // 11 icon actions: Menu x3, More x6, plus the Back/Close pair
    // (lib/sections/navigation.dart).
    expect(find.byType(IconButton), findsNWidgets(11));
    expect(find.byTooltip('Menu'), findsNWidgets(3));
    expect(find.byTooltip('More'), findsNWidgets(6));
    expect(find.byType(BackButton), findsOneWidget);
    expect(find.byType(CloseButton), findsOneWidget);
    expect(find.byTooltip('Back'), findsOneWidget);
    expect(find.byTooltip('Close'), findsOneWidget);
    for (final IconButton button in tester.widgetList<IconButton>(
      find.byType(IconButton),
    )) {
      expect(button.onPressed, isNotNull);
    }

    // A tap on the leading action fires its press path and leaves the bar in
    // place (the gallery callback is a no-op,
    // lib/sections/navigation.dart:625).
    final Finder menu = find.byTooltip('Menu').first;
    await _reveal(tester, menu);
    await tester.tap(menu);
    await tester.pump();
    expect(find.byType(AppBar), findsNWidgets(6));
    expect(find.text('Workspace'), findsNWidgets(6));

    // M3 `titleLarge` is w400, matching `TypeScaleToken::TitleLarge` in the
    // crate; the gallery no longer hardcodes w500 (typo parity).
    for (final Text workspace in tester.widgetList<Text>(
      find.text('Workspace'),
    )) {
      expect(workspace.style?.fontWeight, FontWeight.w400);
    }
    expect(
      tester.widget<Text>(find.text('Search').first).style?.fontWeight,
      FontWeight.w400,
    );
  });

  testWidgets('back and close buttons are enabled and pressable', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Top app bar');

    // Real Flutter `BackButton`/`CloseButton` (48 dp icon buttons with the
    // localized "Back"/"Close" tooltip).
    final Finder back = find.byType(BackButton);
    final Finder close = find.byType(CloseButton);
    await _reveal(tester, back);
    expect(tester.getSize(back), const Size(48, 48));
    expect(tester.getSize(close), const Size(48, 48));
    expect(find.byTooltip('Back'), findsOneWidget);
    expect(find.byTooltip('Close'), findsOneWidget);

    // Both run their press path without leaving the section.
    await tester.tap(back);
    await tester.pump();
    await tester.tap(close);
    await tester.pump();
    expect(find.byType(BackButton), findsOneWidget);
    expect(find.byType(CloseButton), findsOneWidget);
  });

  testWidgets('medium expanded app bar anchors its title at the bottom', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Top app bar');

    // Sixth bar: `Md3AppBarTitleAlignment::Bottom` +
    // `MediumFlexible.expanded_title_token()` on the crate side
    // (lib/sections/navigation.dart `_topAppBar(bottomAlignedTitle: true)`).
    final Finder bar = find.byType(AppBar).at(5);
    final Rect barRect = tester.getRect(bar);
    expect(barRect.height, 112);

    final Finder title = find.text('Workspace').at(5);
    expect(
      tester.widget<Text>(title).style?.fontSize,
      24,
      reason: 'headlineSmall is the expanded medium title token',
    );
    // The 20 dp `expandedTitlePadding` sits below the title.
    expect(
      barRect.bottom - tester.getRect(title).bottom,
      moreOrLessEquals(20, epsilon: 0.5),
    );
    // The title still starts at the bar's 16 dp inline padding.
    expect(
      tester.getTopLeft(title).dx - barRect.left,
      moreOrLessEquals(16, epsilon: 0.5),
    );
  });

  testWidgets('top app bar icon hover paints overlay and shows its tooltip', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Top app bar');

    final Finder more = find.byTooltip('More').first;
    await _reveal(tester, more);

    // M3 IconButton hover overlay: onSurfaceVariant at 8 %
    // (`generated/icon_button_defaults_m3.g.dart:55-58`, `.withOpacity(0.08)` == alpha 20).
    final Color overlay = _theme(tester).colorScheme.onSurfaceVariant
        .withAlpha(20);
    final TestGesture mouse = await _mouse(tester);
    await _hoverAndSettleInk(tester, mouse, tester.getCenter(more));
    expect(_inkFeaturesFor(tester, more), _paintsColor(overlay));

    // A hovered tooltip uses the zero wait duration and fades in
    // (`tooltip.dart:431`, `raw_tooltip.dart:249`).
    await tester.pump(const Duration(milliseconds: 300));
    expect(find.text('More'), findsOneWidget);

    await mouse.moveTo(Offset.zero);
    await tester.pump(const Duration(milliseconds: 300));
    await tester.pump(const Duration(milliseconds: 300));
    expect(find.text('More'), findsNothing);
    expect(_inkFeaturesFor(tester, more), isNot(_paintsColor(overlay)));
  });

  testWidgets('search app bar embeds a focusable field with input and submit', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Top app bar');

    // The "Search" app bar embeds a real M3 `SearchBar`
    // (lib/sections/navigation.dart `_searchAppBar`): 56 dp high,
    // surfaceContainerHigh fill, stadium shape, no elevation.
    expect(find.byType(SearchBar), findsOneWidget);
    expect(find.byType(TextField), findsOneWidget);
    expect(find.byType(EditableText), findsOneWidget);
    expect(find.text('Search'), findsNWidgets(3));

    final Finder searchBar = find.byType(SearchBar);
    await _reveal(tester, searchBar);
    expect(tester.getSize(searchBar).height, 56);
    expect(
      tester.widget<SearchBar>(searchBar).elevation!.resolve(<WidgetState>{}),
      0,
    );

    final EditableTextState editable = tester.state<EditableTextState>(
      find.byType(EditableText),
    );
    expect(editable.widget.focusNode.hasFocus, isFalse);

    // M3 search bars layer onSurface at 8 % on hover and 10 % on press
    // (`generated/search_bar_defaults_m3.g.dart:32-44`).
    final ColorScheme scheme = _theme(tester).colorScheme;
    final TestGesture mouse = await _mouse(tester);
    await _hoverAndSettleInk(tester, mouse, tester.getCenter(searchBar));
    expect(
      _inkFeaturesFor(tester, searchBar),
      _paintsColor(scheme.onSurface.withValues(alpha: 0.08)),
    );
    await mouse.moveTo(Offset.zero);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 250));

    // Tapping the bar focuses the inner TextField and accepts text.
    await tester.tap(searchBar);
    await tester.pump();
    expect(editable.widget.focusNode.hasFocus, isTrue);
    await tester.enterText(find.byType(TextField), 'wheat');
    await tester.pump();
    expect(editable.widget.controller.text, 'wheat');

    // Submitting runs the real `onSubmitted` path and updates the subtitle
    // (no layout change: the bar keeps its line).
    final double barHeight = tester.getSize(searchBar).height;
    await tester.testTextInput.receiveAction(TextInputAction.search);
    await tester.pump();
    expect(find.text('Results for “wheat”'), findsOneWidget);
    expect(tester.getSize(searchBar).height, barHeight);

    // Clearing the text empties the controller again.
    await tester.enterText(find.byType(TextField), '');
    await tester.pump();
    expect(editable.widget.controller.text, isEmpty);
  });

  // -------------------------------------------------------------------------
  // Bottom app bar
  // -------------------------------------------------------------------------

  testWidgets('bottom app bar actions are enabled and give press feedback', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Bottom app bar');

    // Two docked 80 dp bars with 4 + 3 icon actions
    // (lib/sections/navigation.dart:755-786).
    expect(find.byType(IconButton), findsNWidgets(7));
    for (final IconButton button in tester.widgetList<IconButton>(
      find.byType(IconButton),
    )) {
      expect(button.onPressed, isNotNull);
    }

    final Finder firstBar = find
        .ancestor(of: find.byIcon(Icons.menu).first, matching: find.byType(Row))
        .first;
    expect(tester.getSize(firstBar).height, 80);

    final Finder menu = find.byIcon(Icons.menu).first;
    await _reveal(tester, menu);
    final TestGesture hold = await tester.startGesture(tester.getCenter(menu));
    await tester.pump(const Duration(milliseconds: 150));
    await tester.pump(const Duration(milliseconds: 250));
    final IconButton menuButton = tester.widget<IconButton>(
      find.ancestor(of: menu, matching: find.byType(IconButton)).first,
    );
    // IconButton pressed overlay: the button colour at 10 %
    // (`icon_button.dart:739-748`, alpha 26).
    final Color pressedOverlay =
        (menuButton.color ?? _theme(tester).colorScheme.onSurfaceVariant)
            .withAlpha(26);
    expect(_inkFeaturesFor(tester, menu), _paintsColor(pressedOverlay));
    await hold.up();
    await tester.pump();
    await tester.pump(const Duration(seconds: 1));
    expect(find.byType(IconButton), findsNWidgets(7));
  });

  testWidgets(
    'docked floating action button hovers, presses and shows tooltip',
    (WidgetTester tester) async {
      await _pumpSection(tester, 'Bottom app bar');

      // The FAB is 56x56 (`generated/fab_defaults_m3.g.dart:18`) and straddles
      // the docked bar: the stage is 116 dp, the bar 80 dp, the FAB sits 52 dp
      // above the stage bottom, i.e. 28 dp above the bar top
      // (lib/sections/navigation.dart:794-826).
      final Finder fab = find.byType(FloatingActionButton);
      expect(fab, findsOneWidget);
      expect(tester.getSize(fab), const Size(56, 56));

      final Finder dockedBar = find
          .ancestor(
            of: find.byIcon(Icons.menu).last,
            matching: find.byType(Container),
          )
          .first;
      final Rect barRect = tester.getRect(dockedBar);
      final Rect fabRect = tester.getRect(fab);
      expect(fabRect.bottom, moreOrLessEquals(barRect.top + 28, epsilon: 0.5));
      expect(fabRect.right, moreOrLessEquals(barRect.right - 16, epsilon: 0.5));

      await _reveal(tester, fab);

      // Hover raises the FAB from elevation 0 to the M3 8 dp hover elevation
      // (`generated/fab_defaults_m3.g.dart:13-16`, gallery sets elevation 0).
      final Finder fabSurface = find
          .descendant(of: fab, matching: find.byType(Material))
          .first;
      expect(tester.widget<Material>(fabSurface).elevation, 0);

      final TestGesture mouse = await _mouse(tester);
      await mouse.moveTo(tester.getCenter(fab));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 250));
      expect(tester.widget<Material>(fabSurface).elevation, 8);

      // Holding a touch pointer switches to the 6 dp highlight elevation
      // (`generated/fab_defaults_m3.g.dart:13-16`).
      final TestGesture hold = await tester.startGesture(tester.getCenter(fab));
      await tester.pump(const Duration(milliseconds: 250));
      expect(tester.widget<Material>(fabSurface).elevation, 6);

      // A long press opens the 'Edit' tooltip (`floating_action_button.dart`
      // tooltip property, `tooltip.dart:429-431`). The gallery FAB has no other
      // 'Edit' text.
      await tester.pump(const Duration(milliseconds: 500));
      expect(find.text('Edit'), findsOneWidget);
      await hold.up();
      await mouse.moveTo(Offset.zero);

      // Touch tooltips stay for 1500 ms, then fade out.
      await tester.pump(const Duration(milliseconds: 1500));
      await tester.pump(const Duration(milliseconds: 400));
      expect(find.text('Edit'), findsNothing);
      await tester.pump(const Duration(milliseconds: 400));
      expect(tester.widget<Material>(fabSurface).elevation, 0);
    },
  );

  // -------------------------------------------------------------------------
  // Tabs
  // -------------------------------------------------------------------------

  testWidgets('primary fixed tabs switch with a 300 ms indicator animation', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Tabs');

    // Seven TabBars: primary/secondary, fixed/scrollable, icon variants
    // (lib/sections/navigation.dart:849-886). The first is fixed with three
    // labels and starts on Tokens (1).
    expect(find.byType(TabBar), findsNWidgets(7));
    final Finder primary = find.byType(TabBar).at(0);
    expect(tester.widget<TabBar>(primary).isScrollable, isFalse);

    final Element primaryElement = tester.element(primary);
    TabController controller = DefaultTabController.of(primaryElement);
    expect(controller.index, 1);

    final ColorScheme scheme = _theme(tester).colorScheme;
    final Finder tokens = find.descendant(
      of: primary,
      matching: find.text('Tokens'),
    );
    final Finder widgets = find.descendant(
      of: primary,
      matching: find.text('Widgets'),
    );
    expect(_resolvedTextColor(tester, tokens), scheme.primary);
    expect(_resolvedTextColor(tester, widgets), scheme.onSurfaceVariant);

    await _reveal(tester, widgets);
    await tester.tap(widgets);
    await tester.pump();

    // `TabBar._handleTap` calls `TabController.animateTo` and the controller
    // index changes immediately (`tabs.dart:1986-1989`).
    controller = DefaultTabController.of(primaryElement);
    expect(controller.index, 2);
    expect(controller.animationDuration, const Duration(milliseconds: 300));

    // The animation is the indicator driver and takes kTabScrollDuration
    // (300 ms, `constants.dart:51`, `tab_controller.dart:129`).
    await tester.pump(const Duration(milliseconds: 150));
    expect(controller.animation!.value, greaterThan(1.0));
    expect(controller.animation!.value, lessThan(2.0));
    // The deselected label is mid colour interpolation
    // (`tabs.dart:307-312`), neither primary nor unselected yet.
    final Color? midColor = _resolvedTextColor(tester, tokens);
    expect(midColor, isNot(scheme.primary));
    expect(midColor, isNot(scheme.onSurfaceVariant));

    await tester.pump(const Duration(milliseconds: 150));
    expect(controller.animation!.value, 2.0);
    expect(_resolvedTextColor(tester, tokens), scheme.onSurfaceVariant);
    expect(_resolvedTextColor(tester, widgets), scheme.primary);
    // Let the tap ripple finish before asserting that nothing animates.
    await tester.pump(const Duration(seconds: 1));
    expect(tester.binding.hasScheduledFrame, isFalse);
  });

  testWidgets('scrollable tabs drag changes the offset and clamps at the end', (
    WidgetTester tester,
  ) async {
    // The gallery breakpoint control narrows the preview to 600 dp
    // (lib/main.dart:29-38), which makes the eight scrollable tabs wider than
    // their viewport; at the full 1280 dp width the strip fits and has no
    // scroll extent.
    await _pumpSection(tester, 'Tabs', breakpoint: 600);

    // The second TabBar is the primary scrollable variant with
    // TabAlignment.start (lib/sections/navigation.dart:854-855,973).
    final Finder scrollable = find.byType(TabBar).at(1);
    final TabBar scrollableWidget = tester.widget<TabBar>(scrollable);
    expect(scrollableWidget.isScrollable, isTrue);
    expect(scrollableWidget.tabAlignment, TabAlignment.start);

    final Finder viewport = find.descendant(
      of: scrollable,
      matching: find.byType(Scrollable),
    );
    final ScrollableState state = tester.state<ScrollableState>(viewport);
    await _reveal(tester, scrollable);
    expect(state.position.pixels, 0);

    // Horizontal dragging scrolls the strip (`tabs.dart:1927` uses
    // kTabScrollDuration for programmatic scrolls; dragging follows the
    // pointer). The strip is wider than the 568 dp gallery column.
    await tester.drag(scrollable, const Offset(-100, 0));
    await tester.pump();
    final double dragged = state.position.pixels;
    expect(dragged, greaterThan(0));
    expect(state.position.maxScrollExtent, greaterThan(dragged));

    // Dragging far past the end clamps to maxScrollExtent.
    await tester.drag(scrollable, const Offset(-5000, 0));
    await tester.pump();
    expect(
      state.position.pixels,
      moreOrLessEquals(state.position.maxScrollExtent, epsilon: 0.5),
    );

    // Dragging does not change the selection.
    expect(DefaultTabController.of(tester.element(scrollable)).index, 1);
  });

  testWidgets(
    'icon-only tabs have no labels but draw an indicator and switch',
    (WidgetTester tester) async {
      await _pumpSection(tester, 'Tabs');

      // Fifth TabBar: primary icon-only, initial index 0
      // (lib/sections/navigation.dart:869-875).
      final Finder iconTabs = find.byType(TabBar).at(4);
      final TabBar iconBar = tester.widget<TabBar>(iconTabs);
      // Like stock Flutter, icon-only tabs keep the primary indicator (the
      // gallery's centred 24 dp bar); only the labels are gone.
      expect(iconBar.indicator, isNotNull);
      expect(iconBar.indicator, isNot(isA<BoxDecoration>()));
      expect(iconBar.indicator, isNot(isA<UnderlineTabIndicator>()));
      expect(
        find.descendant(of: iconTabs, matching: find.byType(Text)),
        findsNothing,
      );

      final Element iconElement = tester.element(iconTabs);
      expect(DefaultTabController.of(iconElement).index, 0);

      final Finder settings = find.descendant(
        of: iconTabs,
        matching: find.byIcon(Icons.settings_outlined),
      );
      await _reveal(tester, settings);
      await tester.tap(settings);
      await tester.pump(const Duration(milliseconds: 300));
      expect(DefaultTabController.of(iconElement).index, 2);
    },
  );

  testWidgets('secondary tabs use the 2 dp underline and switch on tap', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Tabs');

    // Third TabBar: secondary fixed with initial index 2
    // (lib/sections/navigation.dart:856-861).
    final Finder secondary = find.byType(TabBar).at(2);
    final TabBar secondaryBar = tester.widget<TabBar>(secondary);
    final UnderlineTabIndicator indicator =
        secondaryBar.indicator! as UnderlineTabIndicator;
    expect(indicator.borderSide.width, 2);
    expect(indicator.borderSide.color, _theme(tester).colorScheme.primary);

    final Element secondaryElement = tester.element(secondary);
    expect(DefaultTabController.of(secondaryElement).index, 2);

    final Finder overview = find.descendant(
      of: secondary,
      matching: find.text('Overview'),
    );
    await _reveal(tester, overview);
    await tester.tap(overview);
    await tester.pump(const Duration(milliseconds: 300));
    expect(DefaultTabController.of(secondaryElement).index, 0);
  });

  testWidgets('icon and label tabs stay inside the 420 dp preset', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Tabs', breakpoint: 420);

    // The narrow preset used to report "A RenderFlex overflowed by 2.0
    // pixels" for the icon+label tab column. The label is now flexible and
    // elides inside the 66 dp content box instead of overflowing the 72 dp
    // tab (lib/sections/navigation.dart `_tabs`).
    expect(tester.takeException(), isNull);
    final Finder iconAndLabel = find.byType(TabBar).at(5);
    expect(tester.getSize(iconAndLabel).height, 72);
    for (final Element tab
        in find
            .descendant(of: iconAndLabel, matching: find.byType(Tab))
            .evaluate()) {
      expect(tester.getSize(find.byWidget(tab.widget)).height, 72);
    }
    // The labels keep one line and still switch.
    final Element iconLabelElement = tester.element(iconAndLabel);
    final Finder widgets = find.descendant(
      of: iconAndLabel,
      matching: find.text('Widgets'),
    );
    await _reveal(tester, widgets);
    await tester.tap(widgets);
    await tester.pump(const Duration(milliseconds: 300));
    expect(DefaultTabController.of(iconLabelElement).index, 2);
  });

  testWidgets('tab hover paints the M3 state layer', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Tabs');

    // Unselected primary tab hover resolves onSurface at 8 %
    // (`generated/tabs_defaults_m3.g.dart:55-61`, alpha 20).
    final Finder primary = find.byType(TabBar).at(0);
    final Finder overview = find.descendant(
      of: primary,
      matching: find.text('Overview'),
    );
    await _reveal(tester, overview);

    final Color overlay = _theme(tester).colorScheme.onSurface.withAlpha(20);
    final TestGesture mouse = await _mouse(tester);
    await _hoverAndSettleInk(tester, mouse, tester.getCenter(overview));
    expect(_inkFeaturesFor(tester, overview), _paintsColor(overlay));

    await mouse.moveTo(Offset.zero);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 250));
    expect(_inkFeaturesFor(tester, overview), isNot(_paintsColor(overlay)));
    expect(DefaultTabController.of(tester.element(primary)).index, 1);
  });

  // -------------------------------------------------------------------------
  // Toolbars
  // -------------------------------------------------------------------------

  testWidgets('toolbar icon buttons are sized, enabled and show press ink', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Toolbars');

    // Docked standard 4, docked vibrant 4, floating horizontal 3, floating
    // vertical 3 (lib/sections/navigation.dart:994-1034).
    expect(find.byType(IconButton), findsNWidgets(14));
    for (final IconButton button in tester.widgetList<IconButton>(
      find.byType(IconButton),
    )) {
      expect(button.onPressed, isNotNull);
    }

    // Pinned toolbar boxes: 48x56 docked, 48x40 horizontal floating and
    // 40x56 vertical floating (lib/sections/navigation.dart:1096-1113).
    expect(tester.getSize(find.byType(IconButton).at(0)), const Size(48, 56));
    expect(tester.getSize(find.byType(IconButton).at(8)), const Size(48, 40));
    expect(tester.getSize(find.byType(IconButton).at(11)), const Size(40, 56));

    final Finder menu = find.byType(IconButton).first;
    await _reveal(tester, menu);
    final TestGesture hold = await tester.startGesture(tester.getCenter(menu));
    await tester.pump(const Duration(milliseconds: 150));
    await tester.pump(const Duration(milliseconds: 250));
    final IconButton menuButton = tester.widget<IconButton>(menu);
    // IconButton pressed overlay: the button colour at 10 %
    // (`icon_button.dart:739-748`, alpha 26).
    final Color pressedOverlay =
        (menuButton.color ?? _theme(tester).colorScheme.onSurfaceVariant)
            .withAlpha(26);
    expect(_inkFeaturesFor(tester, menu), _paintsColor(pressedOverlay));
    await hold.up();
    await tester.pump(const Duration(seconds: 1));
    expect(find.byType(IconButton), findsNWidgets(14));
  });

  testWidgets(
    'toolbar hover paints overlay and floating bars keep their axis',
    (WidgetTester tester) async {
      await _pumpSection(tester, 'Toolbars');

      // Standard icon button hover overlay: the button colour at 8 %
      // (`icon_button.dart:739-748`). The gallery passes `color` explicitly
      // (lib/sections/navigation.dart:1105-1108), which `styleFrom` turns into
      // the overlay fallback.
      final Finder second = find.byType(IconButton).at(1);
      await _reveal(tester, second);
      final IconButton secondButton = tester.widget<IconButton>(second);
      final Color overlay =
          (secondButton.color ?? _theme(tester).colorScheme.onSurfaceVariant)
              .withAlpha(20);
      final TestGesture mouse = await _mouse(tester);
      await _hoverAndSettleInk(tester, mouse, tester.getCenter(second));
      expect(_inkFeaturesFor(tester, second), _paintsColor(overlay));

      await mouse.moveTo(Offset.zero);
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 250));
      expect(_inkFeaturesFor(tester, second), isNot(_paintsColor(overlay)));

      // Floating horizontal: same y, 56 dp pitch (48 dp item + 8 dp gap).
      for (var index = 9; index <= 10; index++) {
        expect(
          tester.getCenter(find.byType(IconButton).at(index)).dy,
          moreOrLessEquals(
            tester.getCenter(find.byType(IconButton).at(8)).dy,
            epsilon: 0.5,
          ),
        );
        expect(
          tester.getCenter(find.byType(IconButton).at(index)).dx -
              tester.getCenter(find.byType(IconButton).at(index - 1)).dx,
          moreOrLessEquals(56, epsilon: 0.5),
        );
      }

      // Floating vertical: same x, 64 dp pitch (40 dp wide item, 56 dp high,
      // 8 dp gap).
      for (var index = 12; index <= 13; index++) {
        expect(
          tester.getCenter(find.byType(IconButton).at(index)).dx,
          moreOrLessEquals(
            tester.getCenter(find.byType(IconButton).at(11)).dx,
            epsilon: 0.5,
          ),
        );
        expect(
          tester.getCenter(find.byType(IconButton).at(index)).dy -
              tester.getCenter(find.byType(IconButton).at(index - 1)).dy,
          moreOrLessEquals(64, epsilon: 0.5),
        );
      }
    },
  );

  // -------------------------------------------------------------------------
  // Reduced motion
  // -------------------------------------------------------------------------

  testWidgets('gallery reduced motion flag snaps navigation bar animations', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Navigation', reducedMotion: true);

    // `initialReducedMotion` is read from the enclosing `_GalleryPreview`
    // (main.dart passes it there but not to the component grid) and published
    // as `MediaQuery.disableAnimations` for the section. The NavigationBar
    // receives an explicit zero duration.
    final Element barElement = tester.element(_navigationBar(0));
    expect(MediaQuery.of(barElement).disableAnimations, isTrue);
    expect(
      tester.widget<NavigationBar>(_navigationBar(0)).animationDuration,
      Duration.zero,
    );

    final Finder target = _indicatorInBar(0, 2);
    await _reveal(tester, target);
    await tester.tap(_destinationIcon(target));
    await tester.pump();

    // Reduced motion jumps straight to the end state instead of the 500 ms
    // destination animation; only the 100 ms indicator fade remains.
    expect(
      tester.widget<NavigationIndicator>(_indicatorInBar(0, 2)).animation.value,
      1.0,
    );
    expect(
      tester.widget<NavigationIndicator>(_indicatorInBar(0, 1)).animation.value,
      0.0,
    );
    await tester.pump(const Duration(milliseconds: 250));
    expect(
      tester.widget<NavigationIndicator>(_indicatorInBar(0, 2)).animation.value,
      1.0,
    );
    await tester.pump(const Duration(seconds: 1));
    expect(tester.binding.hasScheduledFrame, isFalse);
  });

  testWidgets('reduced motion collapses the tab transition duration', (
    WidgetTester tester,
  ) async {
    await _pumpSection(tester, 'Tabs', reducedMotion: true);

    final Finder primary = find.byType(TabBar).first;
    final Element primaryElement = tester.element(primary);
    TabController controller = DefaultTabController.of(primaryElement);
    expect(controller.animationDuration, Duration.zero);
    expect(controller.index, 1);

    final Finder widgets = find.descendant(
      of: primary,
      matching: find.text('Widgets'),
    );
    await _reveal(tester, widgets);
    await tester.tap(widgets);
    await tester.pump();

    controller = DefaultTabController.of(primaryElement);
    expect(controller.index, 2);
    expect(controller.animation!.value, 2.0);
    // The labels also resolve to their end colours without interpolation.
    expect(
      _resolvedTextColor(
        tester,
        find.descendant(of: primary, matching: find.text('Tokens')),
      ),
      _theme(tester).colorScheme.onSurfaceVariant,
    );
    expect(
      _resolvedTextColor(tester, widgets),
      _theme(tester).colorScheme.primary,
    );
  });
}
