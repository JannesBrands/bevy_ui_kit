import 'package:material_ui/material_ui.dart';

/// A case drawn with one deliberate mistake.
///
/// The comparison must report every one of them against the reference [shot]
/// of [caseId]. A mistake that it misses means that it would miss the same
/// mistake in the kit.
class Fault {
  const Fault(
    this.caseId,
    this.build, {
    this.shot = 'rest',
    this.system = 'material',
  });

  final String caseId;
  final String shot;

  /// The design system of [caseId] (`material` or `cupertino` in
  /// `cases.json`); it selects the app and the platform the fault is
  /// recorded with.
  final String system;
  final WidgetBuilder build;
}

Widget _filled({ButtonStyle? style, Widget child = const Text('Save')}) =>
    FilledButton(onPressed: () {}, style: style, child: child);

Widget _elevated(double elevation) => ElevatedButton(
  onPressed: () {},
  style: ElevatedButton.styleFrom(elevation: elevation),
  child: const Text('Save'),
);

Widget _card(double elevation) =>
    Card(elevation: elevation, child: const SizedBox(width: 80, height: 40));

Widget _box({
  Color color = const Color(0xFF6750A4),
  double radius = 12,
  double border = 2,
}) => Container(
  width: 80,
  height: 40,
  decoration: BoxDecoration(
    color: color,
    borderRadius: BorderRadius.circular(radius),
    border: Border.all(color: const Color(0xFF1D1B20), width: border),
  ),
);

/// Every deliberate mistake, by file name.
final Map<String, Fault> faults = <String, Fault>{
  'box_shifted_1dp': Fault(
    'control_box',
    (_) => Transform.translate(offset: const Offset(0, 1), child: _box()),
  ),
  'box_radius_10': Fault('control_box', (_) => _box(radius: 10)),
  'box_border_1dp': Fault('control_box', (_) => _box(border: 1)),
  'box_colour_off_by_6': Fault(
    'control_box',
    (_) => _box(color: const Color(0xFF6D56AA)),
  ),
  'box_opacity_95': Fault(
    'control_box',
    (_) => Opacity(opacity: 0.95, child: _box()),
  ),
  'text_letter_spacing_0': Fault(
    'control_text',
    (BuildContext context) => Text(
      'Hamburgefonstiv 123',
      style: Theme.of(context).textTheme.bodyLarge!.copyWith(letterSpacing: 0),
    ),
  ),
  'text_weight_500': Fault(
    'control_text',
    (BuildContext context) => Text(
      'Hamburgefonstiv 123',
      style: Theme.of(context).textTheme.bodyLarge!
          .copyWith(fontWeight: FontWeight.w500),
    ),
  ),
  'text_wrong_digit': Fault(
    'control_text',
    (BuildContext context) => Text(
      'Hamburgefonstiv 128',
      style: Theme.of(context).textTheme.bodyLarge,
    ),
  ),
  'button_radius_12': Fault(
    'button_filled',
    (_) => _filled(
      style: FilledButton.styleFrom(
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(12)),
      ),
    ),
  ),
  'button_padding_23': Fault(
    'button_filled',
    (_) => _filled(
      style: FilledButton.styleFrom(
        padding: const EdgeInsets.symmetric(horizontal: 23),
      ),
    ),
  ),
  'button_label_weight_700': Fault(
    'button_filled',
    (_) => _filled(
      child: const Text('Save', style: TextStyle(fontWeight: FontWeight.w700)),
    ),
  ),
  'button_label_1dp_low': Fault(
    'button_filled',
    (_) => _filled(
      child: Transform.translate(
        offset: const Offset(0, 1),
        child: const Text('Save'),
      ),
    ),
  ),
  'button_no_shadow': Fault('button_elevated', (_) => _elevated(0)),
  'button_shadow_level_2': Fault('button_elevated', (_) => _elevated(3)),
  'card_12_no_shadow': Fault('card_elevation_12', (_) => _card(0)),
  'card_12_shadow_6': Fault('card_elevation_12', (_) => _card(6)),
  'button_outline_primary': Fault(
    'button_outlined',
    (_) => OutlinedButton(
      onPressed: () {},
      style: OutlinedButton.styleFrom(
        side: const BorderSide(color: Color(0xFF65558F)),
      ),
      child: const Text('Save'),
    ),
  ),
  'tabs_indicator_2dp': Fault(
    'tabs_primary',
    (_) => const DefaultTabController(
      length: 3,
      child: TabBar(
        indicator: UnderlineTabIndicator(
          borderRadius: BorderRadius.vertical(top: Radius.circular(3)),
          borderSide: BorderSide(width: 2, color: Color(0xFF6750A4)),
        ),
        tabs: <Widget>[
          Tab(text: 'One'),
          Tab(text: 'Two'),
          Tab(text: 'Three'),
        ],
      ),
    ),
  ),
  // The steps are not replayed, so the slide and its sparkle are missing.
  'tabs_slide_missing': Fault(
    'tabs_primary',
    (_) => const DefaultTabController(
      length: 3,
      child: TabBar(
        tabs: <Widget>[
          Tab(text: 'One'),
          Tab(text: 'Two'),
          Tab(text: 'Three'),
        ],
      ),
    ),
    shot: 'slide_100ms',
  ),
  'tabs_no_divider': Fault(
    'tabs_primary',
    (_) => const DefaultTabController(
      length: 3,
      child: TabBar(
        dividerHeight: 0,
        tabs: <Widget>[
          Tab(text: 'One'),
          Tab(text: 'Two'),
          Tab(text: 'Three'),
        ],
      ),
    ),
  ),
  // The steps are not replayed, so the state of the shot is missing.
  'button_hover_missing': Fault(
    'button_filled',
    (_) => _filled(),
    shot: 'hover',
  ),
  'button_press_missing': Fault(
    'button_filled',
    (_) => _filled(),
    shot: 'press_100ms',
  ),
  'button_focus_missing': Fault(
    'button_filled_focus',
    (_) => _filled(),
    shot: 'focus',
  ),
  'button_hover_shadow_missing': Fault(
    'button_elevated',
    (_) => _elevated(1),
    shot: 'hover',
  ),
  'textfield_filled_no_fill': Fault(
    'textfield_filled',
    (_) => const TextField(decoration: InputDecoration(labelText: 'Name')),
  ),
  'textfield_filled_indicator_2dp': Fault(
    'textfield_filled',
    (_) => const TextField(
      decoration: InputDecoration(
        labelText: 'Name',
        filled: true,
        enabledBorder: UnderlineInputBorder(
          borderSide: BorderSide(width: 2, color: Color(0xFF49454F)),
        ),
      ),
    ),
  ),
  'textfield_outlined_radius_12': Fault(
    'textfield_outlined',
    (_) => const TextField(
      decoration: InputDecoration(
        labelText: 'Name',
        border: OutlineInputBorder(
          borderRadius: BorderRadius.all(Radius.circular(12)),
        ),
      ),
    ),
  ),
  'textfield_filled_error_missing': Fault(
    'textfield_filled_error',
    (_) => TextField(
      controller: TextEditingController(text: 'ada@'),
      decoration: const InputDecoration(labelText: 'Email', filled: true),
    ),
  ),
  'textfield_helper_counter_missing': Fault(
    'textfield_helper_counter',
    (_) => const TextField(
      decoration: InputDecoration(labelText: 'Name', filled: true),
    ),
  ),
  'searchbar_no_leading_icon': Fault(
    'textfield_searchbar',
    (_) => const SearchBar(leading: SizedBox(width: 24, height: 24)),
  ),
  'button_filled_disabled_but_enabled': Fault(
    'button_filled_disabled',
    (_) => _filled(),
  ),
  'button_icon_missing': Fault('button_filled_icon', (_) => _filled()),
  'icon_button_wrong_glyph': Fault(
    'icon_button',
    (_) => IconButton(onPressed: () {}, icon: const Icon(Icons.add)),
  ),
  'tabs_scrollable_not_scrollable': Fault(
    'tabs_scrollable',
    (_) => const DefaultTabController(
      length: 5,
      child: TabBar(
        tabs: <Widget>[
          Tab(text: 'Overview'),
          Tab(text: 'Components'),
          Tab(text: 'Typography'),
          Tab(text: 'Accessibility'),
          Tab(text: 'Motion'),
        ],
      ),
    ),
  ),
  'tabs_scrollable_no_divider': Fault(
    'tabs_scrollable',
    (_) => const DefaultTabController(
      length: 5,
      child: TabBar(
        isScrollable: true,
        dividerHeight: 0,
        tabs: <Widget>[
          Tab(text: 'Overview'),
          Tab(text: 'Components'),
          Tab(text: 'Typography'),
          Tab(text: 'Accessibility'),
          Tab(text: 'Motion'),
        ],
      ),
    ),
  ),
  'navigation_bar_selected_two': Fault(
    'navigation_bar',
    (_) => NavigationBar(
      selectedIndex: 1,
      destinations: <Widget>[
        NavigationDestination(
          icon: Icon(Icons.home_outlined),
          selectedIcon: Icon(Icons.home),
          label: 'Home',
        ),
        NavigationDestination(icon: Icon(Icons.search), label: 'Search'),
        NavigationDestination(
          icon: Icon(Icons.favorite_border),
          selectedIcon: Icon(Icons.favorite),
          label: 'Favorites',
        ),
      ],
    ),
  ),
  'navigation_rail_selected_two': Fault(
    'navigation_rail',
    (_) => NavigationRail(
      selectedIndex: 1,
      destinations: <NavigationRailDestination>[
        NavigationRailDestination(
          icon: Icon(Icons.home_outlined),
          selectedIcon: Icon(Icons.home),
          label: Text('Home'),
        ),
        NavigationRailDestination(
          icon: Icon(Icons.search),
          label: Text('Search'),
        ),
        NavigationRailDestination(
          icon: Icon(Icons.favorite_border),
          selectedIcon: Icon(Icons.favorite),
          label: Text('Favorites'),
        ),
      ],
    ),
  ),
  'list_tile_wrong_title': Fault(
    'list_tile',
    (_) => ListTile(
      leading: const Icon(Icons.person_outline),
      title: const Text('Grace Hopper'),
      subtitle: const Text('ada@example.com'),
      trailing: const Icon(Icons.chevron_right),
      onTap: () {},
    ),
  ),
  'alert_dialog_wrong_title': Fault(
    'alert_dialog',
    (_) => const _WrongTitleDialog(),
    shot: 'open',
  ),
  'snackbar_action_missing': Fault(
    'snackbar_action',
    (_) => const _NoActionSnackbar(),
    shot: 'shown',
  ),
  'progress_linear_value_90': Fault(
    'progress_linear',
    (_) => const LinearProgressIndicator(value: 0.9),
  ),
  'progress_circular_value_20': Fault(
    'progress_circular',
    (_) => const CircularProgressIndicator(value: 0.2),
  ),
  // Faint hairlines across the arc, like the joints of an arc that is
  // built from rotated segments. Too thin and too faint for the shape
  // and tone measures.
  'progress_circular_seams': Fault(
    'progress_circular',
    (_) => const CustomPaint(
      foregroundPainter: _Seams(),
      child: CircularProgressIndicator(value: 0.6),
    ),
  ),
  // The painted fill ends 1 dp inside the chip edge on every side (the
  // ring is surface again). The fill differs from the surface by only
  // 27/255 per channel, so shape and hue stay blind and the tone mean
  // (4.3-4.7) stays under the contrast-raised limit without the flat
  // low-contrast tone term.
  'chip_fill_inset_1dp': Fault(
    'chip_filter_disabled',
    (BuildContext context) => _insetChip(context),
  ),
  // A 1 dp line (18/255 below the white box) that the reference does not
  // have: the comparison is symmetric, so a kit missing such a line (for
  // example a divider) is the same case turned around.
  'box_line_1dp': Fault('control_shadow', (_) => _linedBox()),
  'tooltip_missing': Fault(
    'tooltip_plain',
    (_) => FilledButton(onPressed: () {}, child: const Text('Save')),
    shot: 'hover',
  ),
  'tooltip_long_press_missing': Fault(
    'tooltip_long_press',
    (_) => FilledButton(onPressed: () {}, child: const Text('Save')),
    shot: 'press_600ms',
  ),
  'badge_small_missing': Fault(
    'badge_small',
    (_) => IconButton(onPressed: () {}, icon: const Icon(Icons.favorite)),
  ),
  'badge_count_wrong': Fault(
    'badge_count',
    (_) => Badge.count(
      count: 3,
      child: IconButton(onPressed: () {}, icon: const Icon(Icons.favorite)),
    ),
  ),
  'badge_overflow_not_capped': Fault(
    'badge_count_overflow',
    (_) => Badge.count(
      count: 1000,
      maxCount: 9999,
      child: IconButton(onPressed: () {}, icon: const Icon(Icons.favorite)),
    ),
  ),
  'app_bar_small_height_64': Fault(
    'app_bar_small',
    (_) => AppBar(
      toolbarHeight: 64,
      title: const Text('Title'),
      leading: IconButton(onPressed: () {}, icon: const Icon(Icons.menu)),
      actions: <Widget>[
        IconButton(onPressed: () {}, icon: const Icon(Icons.favorite)),
      ],
    ),
  ),
  'app_bar_medium_centered_title': Fault(
    'app_bar_medium',
    (_) => AppBar(
      toolbarHeight: 112,
      title: const Text('Title'),
      leading: IconButton(onPressed: () {}, icon: const Icon(Icons.menu)),
      actions: <Widget>[
        IconButton(onPressed: () {}, icon: const Icon(Icons.favorite)),
      ],
    ),
  ),
  'bottom_app_bar_height_64': Fault(
    'bottom_app_bar',
    (_) => BottomAppBar(
      height: 64,
      child: Row(
        mainAxisAlignment: MainAxisAlignment.center,
        spacing: 8,
        children: <Widget>[
          IconButton(onPressed: () {}, icon: const Icon(Icons.menu)),
          IconButton(onPressed: () {}, icon: const Icon(Icons.search)),
          IconButton(onPressed: () {}, icon: const Icon(Icons.favorite)),
        ],
      ),
    ),
  ),
  'menu_popup_wrong_icon': Fault(
    'menu_popup',
    (_) => PopupMenuButton<String>(
      onSelected: (_) {},
      icon: const Icon(Icons.settings),
      itemBuilder: (_) => const <PopupMenuEntry<String>>[
        PopupMenuItem<String>(value: 'one', child: Text('One')),
        PopupMenuItem<String>(value: 'two', child: Text('Two')),
        PopupMenuItem<String>(value: 'three', child: Text('Three')),
      ],
    ),
  ),
  'dropdown_menu_wrong_selection': Fault(
    'dropdown_menu',
    (_) => const DropdownMenu<String>(
      label: Text('Fruit'),
      initialSelection: 'Apple',
      dropdownMenuEntries: <DropdownMenuEntry<String>>[
        DropdownMenuEntry<String>(value: 'Apple', label: 'Apple'),
        DropdownMenuEntry<String>(value: 'Banana', label: 'Banana'),
        DropdownMenuEntry<String>(value: 'Cherry', label: 'Cherry'),
      ],
    ),
  ),
  // The steps are not replayed, so the opened sheet is missing.
  'bottom_sheet_never_opens': Fault(
    'bottom_sheet_modal',
    (_) => FilledButton(onPressed: () {}, child: const Text('Show sheet')),
    shot: 'open',
  ),
  // The steps are not replayed, so the opened drawer is missing.
  'drawer_never_opens': Fault(
    'drawer_modal',
    (_) => FilledButton(onPressed: () {}, child: const Text('Open drawer')),
    shot: 'open',
  ),
  'banner_single_action_missing': Fault(
    'banner_single_action',
    (_) => MaterialBanner(
      content: const Text('File deleted'),
      actions: <Widget>[
        TextButton(onPressed: () {}, child: const Text('Retry')),
      ],
    ),
  ),
  'banner_two_actions_wrong_content': Fault(
    'banner_two_actions',
    (_) => MaterialBanner(
      content: const Text('A new version is ready'),
      actions: <Widget>[
        TextButton(onPressed: () {}, child: const Text('Later')),
        TextButton(onPressed: () {}, child: const Text('Update')),
      ],
    ),
  ),
};

Widget _insetChip(BuildContext context) {
  final Color surface = Theme.of(context).colorScheme.surface;
  return Stack(
    children: <Widget>[
      const FilterChip(label: Text('Extras'), selected: true, onSelected: null),
      Positioned.fill(child: CustomPaint(painter: _InsetFillPainter(surface))),
    ],
  );
}

/// Paints the surface colour over the 1 dp ring between the painted chip
/// edge (corner radius 8) and the fill inset by 1 dp (radius 7), so the
/// fill ends 1 dp inside the painted edge on every side.
class _InsetFillPainter extends CustomPainter {
  const _InsetFillPainter(this.color);

  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    // The painted chip is 38 dp high, centred in the 48 dp tap target.
    final double top = (size.height - 38) / 2;
    final Path path = Path()
      ..addRRect(
        RRect.fromRectAndRadius(
          Rect.fromLTWH(0, top, size.width, 38),
          const Radius.circular(8),
        ),
      )
      ..addRRect(
        RRect.fromRectAndRadius(
          Rect.fromLTWH(1, top + 1, size.width - 2, 36),
          const Radius.circular(7),
        ),
      )
      ..fillType = PathFillType.evenOdd;
    canvas.drawPath(path, Paint()..color = color);
  }

  @override
  bool shouldRepaint(_InsetFillPainter oldDelegate) =>
      oldDelegate.color != color;
}

Widget _linedBox() => Container(
  width: 80,
  height: 40,
  decoration: const BoxDecoration(
    color: Color(0xFFFFFFFF),
    boxShadow: <BoxShadow>[
      BoxShadow(color: Color(0x33000000), offset: Offset(0, 4), blurRadius: 8),
    ],
  ),
  child: const Stack(
    children: <Widget>[
      Positioned(
        left: 0,
        right: 0,
        top: 20,
        height: 1,
        child: ColoredBox(color: Color(0xFFEDEDEE)),
      ),
    ],
  ),
);

/// Shows a [SnackBar] without an action on the first frame, through
/// the same `ScaffoldMessenger` route as the `snackbar_action` case.
class _NoActionSnackbar extends StatefulWidget {
  const _NoActionSnackbar();

  @override
  State<_NoActionSnackbar> createState() => _NoActionSnackbarState();
}

class _NoActionSnackbarState extends State<_NoActionSnackbar> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      ScaffoldMessenger.of(context)
          .showSnackBar(const SnackBar(content: Text('File deleted')));
    });
  }

  @override
  Widget build(BuildContext context) => const SizedBox.shrink();
}

/// Opens an [AlertDialog] with a different title on the first frame,
/// through the same `showDialog` route as the `alert_dialog` case.
class _WrongTitleDialog extends StatefulWidget {
  const _WrongTitleDialog();

  @override
  State<_WrongTitleDialog> createState() => _WrongTitleDialogState();
}

class _WrongTitleDialogState extends State<_WrongTitleDialog> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      showDialog<void>(
        context: context,
        builder: (BuildContext dialogContext) => AlertDialog(
          title: const Text('Keep this file?'),
          content: const Text('This action cannot be undone.'),
          actions: <Widget>[
            TextButton(
              onPressed: () => Navigator.of(dialogContext).pop(),
              child: const Text('Cancel'),
            ),
            TextButton(
              onPressed: () => Navigator.of(dialogContext).pop(),
              child: const Text('Delete'),
            ),
          ],
        ),
      );
    });
  }

  @override
  Widget build(BuildContext context) => const SizedBox.shrink();
}

/// Thin, translucent surface-coloured spokes every 15 degrees.
class _Seams extends CustomPainter {
  const _Seams();

  @override
  void paint(Canvas canvas, Size size) {
    final Offset centre = size.center(Offset.zero);
    final Paint paint = Paint()
      ..color = const Color(0x40FFFFFF)
      ..strokeWidth = 0.5;
    for (int degrees = 0; degrees < 360; degrees += 15) {
      final Offset direction = Offset.fromDirection(
        degrees * 3.1415926535 / 180,
      );
      canvas.drawLine(centre + direction * 12, centre + direction * 22, paint);
    }
  }

  @override
  bool shouldRepaint(_Seams oldDelegate) => false;
}
