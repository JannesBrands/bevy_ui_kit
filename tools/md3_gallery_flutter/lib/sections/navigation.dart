part of '../main.dart';

/// Material Design 3 navigation category.
///
/// The section is split into one card per component so it stays comparable to
/// the Rust gallery, which spawns the same seven sections into its grid.
class _NavigationSection extends StatefulWidget {
  const _NavigationSection();

  @override
  State<_NavigationSection> createState() => _NavigationSectionState();
}

class _NavigationSectionState extends State<_NavigationSection> {
  int _barThreeSelected = 1;
  int _barFiveSelected = 0;
  int _badgeBarSelected = 0;
  int _hiddenLabelBarSelected = 2;
  int _onlySelectedLabelBarSelected = 2;
  int _disabledDestinationBarSelected = 0;
  int _railCollapsedSelected = 0;
  int _railExpandedSelected = 1;
  int _railFabSelected = 0;
  int _railModalSelected = 2;
  int _drawerStandardSelected = 1;
  int _drawerHeaderSelected = 2;
  int _drawerModalSelected = 1;

  /// Opens the modal drawer again after a scrim dismissal.
  final GlobalKey<DrawerControllerState> _modalDrawerKey =
      GlobalKey<DrawerControllerState>();

  /// Whether the modal drawer preview is open.
  ///
  /// The Rust stage renders the modal drawer open at rest, so the
  /// "Open drawer" surface is only built while the drawer is dismissed.
  bool _modalDrawerOpen = true;

  /// Real search field of the search app bar.
  late final TextEditingController _searchController;
  late final FocusNode _searchFocusNode;

  /// Last submitted query; shown in the bar's subtitle instead of the static
  /// placeholder, so the `onSubmitted` path has a visible state change.
  String? _searchSubmitted;

  @override
  void initState() {
    super.initState();
    _searchController = TextEditingController();
    _searchFocusNode = FocusNode();
  }

  @override
  void dispose() {
    _searchController.dispose();
    _searchFocusNode.dispose();
    super.dispose();
  }

  /// Fields / Planning / Settings destinations used by the rail.
  ///
  /// The rail is laid out by hand so its rhythm matches the Rust crate:
  /// 12 dp rail padding, 56 dp rows and 12 dp gaps, with an optional FAB
  /// inserted as the first row of the same column.
  static const List<_RailEntry> _railEntries = <_RailEntry>[
    _RailEntry(Icons.home_outlined, 'Fields'),
    _RailEntry(Icons.calendar_today_outlined, 'Planning'),
    _RailEntry(Icons.settings_outlined, 'Settings'),
  ];

  /// Five destinations shared by the navigation bar and the drawer.
  List<NavigationDestination> _fiveDestinations() {
    return const <NavigationDestination>[
      NavigationDestination(icon: Icon(Icons.home_outlined), label: 'Fields'),
      NavigationDestination(
        icon: Icon(Icons.calendar_today_outlined),
        label: 'Planning',
      ),
      NavigationDestination(icon: Icon(Icons.check), label: 'Tasks'),
      NavigationDestination(icon: Icon(Icons.star_outline), label: 'Reports'),
      NavigationDestination(
        icon: Icon(Icons.settings_outlined),
        label: 'Settings',
      ),
    ];
  }

  List<NavigationDrawerDestination> _drawerDestinations() {
    return const <NavigationDrawerDestination>[
      NavigationDrawerDestination(
        icon: Icon(Icons.home_outlined),
        label: Text('Fields'),
      ),
      NavigationDrawerDestination(
        icon: Icon(Icons.calendar_today_outlined),
        label: Text('Planning'),
      ),
      NavigationDrawerDestination(
        icon: Icon(Icons.check),
        label: Text('Tasks'),
      ),
      NavigationDrawerDestination(
        icon: Icon(Icons.star_outline),
        label: Text('Reports'),
      ),
      NavigationDrawerDestination(
        icon: Icon(Icons.settings_outlined),
        label: Text('Settings'),
      ),
    ];
  }

  /// Drawer children with the same 4 dp gap between tiles as the Rust drawer.
  ///
  /// `NavigationDrawer` wraps every `NavigationDrawerDestination` with its own
  /// selection handling; a plain `SizedBox` between two destinations is left
  /// untouched and keeps the destination indices aligned.
  List<Widget> _drawerChildren() {
    final destinations = _drawerDestinations();
    return <Widget>[
      for (var index = 0; index < destinations.length; index++) ...<Widget>[
        if (index > 0) const SizedBox(height: 4),
        destinations[index],
      ],
    ];
  }

  @override
  Widget build(BuildContext context) {
    final reducedMotion = _usesReducedMotion(context);
    return MediaQuery(
      // The gallery flag and the platform accessibility setting both collapse
      // the section's animations. Components read the effective value from
      // this scope; the durations that accept an override are passed below.
      data: MediaQuery.of(context).copyWith(disableAnimations: reducedMotion),
      child: _SectionFlow(
        children: <Widget>[
          _buildNavigationBarSection(context, reducedMotion: reducedMotion),
          const SizedBox(height: 16),
          _buildNavigationRailSection(context),
          const SizedBox(height: 16),
          _buildNavigationDrawerSection(context),
          const SizedBox(height: 16),
          _buildTopAppBarSection(context),
          const SizedBox(height: 16),
          _buildBottomAppBarSection(context),
          const SizedBox(height: 16),
          _buildTabsSection(context, reducedMotion: reducedMotion),
          const SizedBox(height: 16),
          _buildToolbarsSection(context),
        ],
      ),
    );
  }

  /// Whether this section should skip its animations.
  ///
  /// `GalleryApp.initialReducedMotion` is handed to [_GalleryPreview] but not
  /// to the component grid and never becomes `MediaQuery.disableAnimations`.
  /// Reading the preview widget keeps the section in sync with the gallery
  /// flag; the platform setting is honoured on top of it.
  bool _usesReducedMotion(BuildContext context) {
    final _GalleryPreview? preview = context
        .findAncestorWidgetOfExactType<_GalleryPreview>();
    return (preview?.reducedMotion ?? false) ||
        (MediaQuery.maybeOf(context)?.disableAnimations ?? false);
  }

  /// M3 state layer: 8 % hover, 10 % focus and press
  /// (`generated/*_defaults_m3.g.dart`). Plain `InkWell`s otherwise fall back
  /// to `ThemeData.hoverColor` (4 %).
  WidgetStateProperty<Color?> _m3StateLayer(Color base) {
    return WidgetStateProperty.resolveWith((Set<WidgetState> states) {
      if (states.contains(WidgetState.pressed) ||
          states.contains(WidgetState.focused)) {
        return base.withValues(alpha: 0.10);
      }
      if (states.contains(WidgetState.hovered)) {
        return base.withValues(alpha: 0.08);
      }
      return null;
    });
  }

  /// Aligns the hover/focus colours of widgets whose `InkWell` cannot take an
  /// explicit `overlayColor` (the SDK's `NavigationDrawer` destinations).
  Widget _stateLayerTheme(BuildContext context, Widget child) {
    final ThemeData theme = Theme.of(context);
    final Color base = theme.colorScheme.onSurface;
    return Theme(
      data: theme.copyWith(
        hoverColor: base.withValues(alpha: 0.08),
        focusColor: base.withValues(alpha: 0.10),
      ),
      child: child,
    );
  }

  // -------------------------------------------------------------------------
  // Navigation bar
  // -------------------------------------------------------------------------

  Widget _buildNavigationBarSection(
    BuildContext context, {
    required bool reducedMotion,
  }) {
    final Duration? animationDuration = reducedMotion ? Duration.zero : null;
    return _Section(
      title: 'Navigation',
      children: <Widget>[
        const _NavCaptionFirst('3 destinations'),
        _navigationBar(
          selectedIndex: _barThreeSelected,
          animationDuration: animationDuration,
          onDestinationSelected: (index) {
            setState(() => _barThreeSelected = index);
          },
          destinations: const <NavigationDestination>[
            NavigationDestination(
              icon: Icon(Icons.home_outlined),
              label: 'Fields',
            ),
            NavigationDestination(
              icon: Icon(Icons.calendar_today_outlined),
              label: 'Planning',
            ),
            NavigationDestination(
              icon: Icon(Icons.settings_outlined),
              label: 'Settings',
            ),
          ],
        ),
        const _NavCaption('5 destinations'),
        _navigationBar(
          selectedIndex: _barFiveSelected,
          animationDuration: animationDuration,
          onDestinationSelected: (index) {
            setState(() => _barFiveSelected = index);
          },
          destinations: _fiveDestinations(),
        ),
        const _NavCaption('Badge on destination'),
        _badgedNavigationBar(context),
        const _NavCaption('Labels hidden'),
        _navigationBar(
          selectedIndex: _hiddenLabelBarSelected,
          animationDuration: animationDuration,
          onDestinationSelected: (index) {
            setState(() => _hiddenLabelBarSelected = index);
          },
          labelBehavior: NavigationDestinationLabelBehavior.alwaysHide,
          destinations: const <NavigationDestination>[
            NavigationDestination(
              icon: Icon(Icons.home_outlined),
              label: 'Fields',
            ),
            NavigationDestination(
              icon: Icon(Icons.calendar_today_outlined),
              label: 'Planning',
            ),
            NavigationDestination(icon: Icon(Icons.check), label: 'Tasks'),
            NavigationDestination(
              icon: Icon(Icons.settings_outlined),
              label: 'Settings',
            ),
          ],
        ),
        const _NavCaption('Only selected labels'),
        _navigationBar(
          selectedIndex: _onlySelectedLabelBarSelected,
          animationDuration: animationDuration,
          onDestinationSelected: (index) {
            setState(() => _onlySelectedLabelBarSelected = index);
          },
          labelBehavior: NavigationDestinationLabelBehavior.onlyShowSelected,
          destinations: const <NavigationDestination>[
            NavigationDestination(
              icon: Icon(Icons.home_outlined),
              label: 'Fields',
            ),
            NavigationDestination(
              icon: Icon(Icons.calendar_today_outlined),
              label: 'Planning',
            ),
            NavigationDestination(icon: Icon(Icons.check), label: 'Tasks'),
            NavigationDestination(
              icon: Icon(Icons.settings_outlined),
              label: 'Settings',
            ),
          ],
        ),
        const _NavCaption('Disabled destination'),
        _navigationBar(
          selectedIndex: _disabledDestinationBarSelected,
          animationDuration: animationDuration,
          onDestinationSelected: (index) {
            setState(() => _disabledDestinationBarSelected = index);
          },
          destinations: const <NavigationDestination>[
            NavigationDestination(
              icon: Icon(Icons.home_outlined),
              label: 'Fields',
            ),
            NavigationDestination(
              icon: Icon(Icons.calendar_today_outlined),
              label: 'Planning',
            ),
            NavigationDestination(
              icon: Icon(Icons.check),
              label: 'Tasks',
              enabled: false,
            ),
            NavigationDestination(
              icon: Icon(Icons.settings_outlined),
              label: 'Settings',
            ),
          ],
        ),
      ],
    );
  }

  Widget _navigationBar({
    required int selectedIndex,
    required ValueChanged<int> onDestinationSelected,
    required List<NavigationDestination> destinations,
    Duration? animationDuration,
    NavigationDestinationLabelBehavior labelBehavior =
        NavigationDestinationLabelBehavior.alwaysShow,
  }) {
    return NavigationBar(
      selectedIndex: selectedIndex,
      animationDuration: animationDuration,
      onDestinationSelected: onDestinationSelected,
      labelBehavior: labelBehavior,
      destinations: destinations,
    );
  }

  /// Navigation bar that mirrors the Rust badge: the number is a separate text
  /// line below the label instead of a dot on the icon. Flutter's
  /// `NavigationDestination` only accepts a plain label string, so the badged
  /// bar is laid out by hand using the same 64x32 pill, 24 dp icon, and
  /// 12/11 sp text sizes as the Rust crate.
  Widget _badgedNavigationBar(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    const destinations = <_BadgeDestination>[
      _BadgeDestination(Icons.home_outlined, 'Fields', '3'),
      _BadgeDestination(Icons.calendar_today_outlined, 'Planning', null),
      _BadgeDestination(Icons.check, 'Tasks', null),
      _BadgeDestination(Icons.settings_outlined, 'Settings', null),
    ];
    return Material(
      color: scheme.surfaceContainer,
      child: SizedBox(
        height: 80,
        child: Row(
          children: <Widget>[
            for (var index = 0; index < destinations.length; index++)
              Expanded(
                child: InkWell(
                  overlayColor: _m3StateLayer(scheme.onSurface),
                  onTap: () {
                    setState(() => _badgeBarSelected = index);
                  },
                  child: Column(
                    mainAxisAlignment: MainAxisAlignment.center,
                    children: <Widget>[
                      Container(
                        width: 64,
                        height: 32,
                        decoration: BoxDecoration(
                          color: index == _badgeBarSelected
                              ? scheme.secondaryContainer
                              : Colors.transparent,
                          borderRadius: BorderRadius.circular(16),
                        ),
                        child: Icon(
                          destinations[index].icon,
                          size: 24,
                          color: index == _badgeBarSelected
                              ? scheme.onSecondaryContainer
                              : scheme.onSurfaceVariant,
                        ),
                      ),
                      const SizedBox(height: 4),
                      Text(
                        destinations[index].label,
                        style: TextStyle(
                          fontSize: 12,
                          color: index == _badgeBarSelected
                              ? scheme.onSurface
                              : scheme.onSurfaceVariant,
                        ),
                      ),
                      if (destinations[index].badge != null)
                        Text(
                          destinations[index].badge!,
                          style: TextStyle(
                            fontSize: 11,
                            color: _badgeDigitColor(scheme),
                          ),
                        ),
                    ],
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }

  // -------------------------------------------------------------------------
  // Navigation rail
  // -------------------------------------------------------------------------

  Widget _buildNavigationRailSection(BuildContext context) {
    return _Section(
      title: 'Navigation rail',
      children: <Widget>[
        const _NavCaptionFirst('Collapsed – labels hidden'),
        _railStage(
          width: 80,
          height: 280,
          child: _navRail(
            selectedIndex: _railCollapsedSelected,
            onSelected: (index) {
              setState(() => _railCollapsedSelected = index);
            },
          ),
        ),
        const _NavCaption('Expanded – labels shown'),
        _railStage(
          width: 256,
          height: 280,
          child: _navRail(
            extended: true,
            selectedIndex: _railExpandedSelected,
            onSelected: (index) {
              setState(() => _railExpandedSelected = index);
            },
          ),
        ),
        const _NavCaption('With FAB'),
        _railStage(
          width: 80,
          height: 300,
          child: _navRail(
            selectedIndex: _railFabSelected,
            leading: _railFab(),
            onSelected: (index) {
              setState(() => _railFabSelected = index);
            },
          ),
        ),
        const _NavCaption('Modal expanded (scrim)'),
        _railStage(
          width: 256,
          height: 280,
          child: Stack(
            children: <Widget>[
              const Positioned.fill(
                child: ColoredBox(color: Color(0x52000000)),
              ),
              Positioned.fill(
                child: _navRail(
                  extended: true,
                  selectedIndex: _railModalSelected,
                  onSelected: (index) {
                    setState(() => _railModalSelected = index);
                  },
                ),
              ),
            ],
          ),
        ),
      ],
    );
  }

  /// Rail column matching `Md3NavigationRail`: 12 dp padding, 56 dp rows and
  /// 12 dp gaps between consecutive rows.
  Widget _navRail({
    required int selectedIndex,
    required ValueChanged<int> onSelected,
    bool extended = false,
    Widget? leading,
  }) {
    final scheme = Theme.of(context).colorScheme;
    final rows = <Widget>[
      ?leading,
      for (var index = 0; index < _railEntries.length; index++)
        _navRailItem(
          _railEntries[index],
          extended: extended,
          selected: index == selectedIndex,
          onTap: () => onSelected(index),
        ),
    ];
    return Container(
      color: scheme.surface,
      // The 1 dp stage border already insets the child by one pixel; the two
      // pixels less on the right keep the 56 dp rail items at the crate's
      // 80 - 24 dp width instead of letting the column clamp them to 54 dp.
      padding: const EdgeInsets.fromLTRB(12, 12, 10, 12),
      child: Column(
        crossAxisAlignment: extended
            ? CrossAxisAlignment.stretch
            : CrossAxisAlignment.center,
        children: <Widget>[
          for (var index = 0; index < rows.length; index++) ...<Widget>[
            if (index > 0) const SizedBox(height: 12),
            rows[index],
          ],
        ],
      ),
    );
  }

  Widget _navRailItem(
    _RailEntry entry, {
    required bool extended,
    required bool selected,
    required VoidCallback onTap,
  }) {
    final scheme = Theme.of(context).colorScheme;
    final iconColor = selected
        ? scheme.onSecondaryContainer
        : scheme.onSurfaceVariant;
    final labelColor = selected ? scheme.onSurface : scheme.onSurfaceVariant;
    if (extended) {
      return SizedBox(
        height: 56,
        child: InkWell(
          overlayColor: _m3StateLayer(scheme.onSurface),
          onTap: onTap,
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 12),
            child: Row(
              children: <Widget>[
                // M3 extended rail keeps the collapsed 56x32 indicator pill
                // around the icon, so the label starts after pill + 12 dp gap
                // (`destinations.rs:1288-1315`, `navigation_rail.dart:783-848`).
                Container(
                  width: 56,
                  height: 32,
                  decoration: BoxDecoration(
                    color: selected
                        ? scheme.secondaryContainer
                        : Colors.transparent,
                    borderRadius: BorderRadius.circular(16),
                  ),
                  child: Icon(entry.icon, size: 24, color: iconColor),
                ),
                const SizedBox(width: 12),
                Text(
                  entry.label,
                  style: TextStyle(fontSize: 12, color: labelColor),
                ),
              ],
            ),
          ),
        ),
      );
    }
    return SizedBox(
      height: 56,
      width: 56,
      child: InkWell(
        overlayColor: _m3StateLayer(scheme.onSurface),
        onTap: onTap,
        customBorder: const RoundedRectangleBorder(
          borderRadius: BorderRadius.all(Radius.circular(16)),
        ),
        child: Center(
          child: Container(
            width: 56,
            height: 32,
            decoration: BoxDecoration(
              color: selected ? scheme.secondaryContainer : Colors.transparent,
              borderRadius: BorderRadius.circular(16),
            ),
            child: Icon(entry.icon, size: 24, color: iconColor),
          ),
        ),
      ),
    );
  }

  /// 56 dp rounded FAB used as the first row of the rail.
  Widget _railFab() {
    final scheme = Theme.of(context).colorScheme;
    return SizedBox(
      width: 56,
      height: 56,
      child: Material(
        color: scheme.primaryContainer,
        elevation: 0,
        borderRadius: BorderRadius.circular(16),
        clipBehavior: Clip.antiAlias,
        child: InkWell(
          onTap: () {},
          child: Center(
            child: Icon(Icons.add, color: scheme.onPrimaryContainer),
          ),
        ),
      ),
    );
  }

  /// Bordered stage that bounds a rail exactly like `spawn_stage` in Rust.
  Widget _railStage({
    required double width,
    required double height,
    required Widget child,
  }) {
    final scheme = Theme.of(context).colorScheme;
    return Align(
      alignment: Alignment.centerLeft,
      child: Container(
        width: width,
        height: height,
        clipBehavior: Clip.antiAlias,
        decoration: BoxDecoration(
          color: scheme.surfaceContainerHigh,
          borderRadius: BorderRadius.circular(12),
          border: Border.all(color: scheme.outlineVariant),
        ),
        child: child,
      ),
    );
  }

  // -------------------------------------------------------------------------
  // Navigation drawer
  // -------------------------------------------------------------------------

  Widget _buildNavigationDrawerSection(BuildContext context) {
    return _Section(
      title: 'Navigation drawer',
      children: <Widget>[
        const _NavCaptionFirst('Standard'),
        _drawerStage(
          child: _navigationDrawer(
            context,
            selectedIndex: _drawerStandardSelected,
            onDestinationSelected: (index) {
              setState(() => _drawerStandardSelected = index);
            },
          ),
        ),
        const _NavCaption('With header'),
        // Flutter's `DrawerHeader` is 161 dp tall plus an 8 dp bottom margin.
        // The 16 dp padding above it reproduces the crate drawer's own top
        // padding, so the header text sits 32 dp below the drawer's top edge.
        _drawerStage(
          height: 504,
          child: _navigationDrawer(
            context,
            selectedIndex: _drawerHeaderSelected,
            onDestinationSelected: (index) {
              setState(() => _drawerHeaderSelected = index);
            },
            header: _drawerHeader(context),
          ),
        ),
        const _NavCaption('Modal'),
        _modalDrawerStage(context),
      ],
    );
  }

  /// `DrawerHeader` with the crate's leading icon, `bodyLarge` title and
  /// `bodyMedium` supporting line.
  ///
  /// The 4 dp spacer after the header reproduces the crate drawer's own 4 dp
  /// `row_gap`, which also applies between the header and the first
  /// destination.
  Widget _drawerHeader(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Padding(
      padding: const EdgeInsets.only(top: 16),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          DrawerHeader(
            // Flutter's DrawerHeader carries an 8 dp bottom margin. The test
            // and the crate's header row measure the 161 dp surface itself, so
            // the margin moves one level out and is re-added as a spacer below.
            margin: EdgeInsets.zero,
            // DrawerHeader gives its child the full 137 dp content height;
            // without an explicit alignment the Row would centre vertically,
            // pushing the title 44 dp below the crate's 16 dp inset.
            child: Align(
              alignment: Alignment.topLeft,
              child: Row(
                children: <Widget>[
                  Icon(
                    Icons.home_outlined,
                    size: 24,
                    color: scheme.onSurfaceVariant,
                  ),
                  const SizedBox(width: 12),
                  Column(
                    mainAxisSize: MainAxisSize.min,
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: <Widget>[
                      Text(
                        'Field Planner',
                        style: TextStyle(fontSize: 16, color: scheme.onSurface),
                      ),
                      const SizedBox(height: 2),
                      Text(
                        'Feldplanung',
                        style: TextStyle(
                          fontSize: 14,
                          color: scheme.onSurfaceVariant,
                        ),
                      ),
                    ],
                  ),
                ],
              ),
            ),
          ),
          // The 8 dp bottom margin Flutter's DrawerHeader normally carries.
          const SizedBox(height: 8),
          const SizedBox(height: 4),
        ],
      ),
    );
  }

  /// Drawer surface shared by the standard and the modal variant.
  Widget _navigationDrawer(
    BuildContext context, {
    required int selectedIndex,
    required ValueChanged<int> onDestinationSelected,
    Widget? header,
  }) {
    return _stateLayerTheme(
      context,
      NavigationDrawer(
        elevation: 0,
        // The crate pads the drawer by 16 dp above its first row; Flutter's
        // NavigationDrawer starts its list right under `header`, so the
        // header carries that padding (measured: the selected pill sits at
        // 16 + 56 + 4 dp below the stage's inner top edge).
        header: header ?? const SizedBox(height: 16),
        selectedIndex: selectedIndex,
        onDestinationSelected: onDestinationSelected,
        children: _drawerChildren(),
      ),
    );
  }

  /// Stage around a statically visible drawer.
  Widget _drawerStage({required Widget child, double height = 360}) {
    final scheme = Theme.of(context).colorScheme;
    return Align(
      alignment: Alignment.centerLeft,
      child: Container(
        width: 320,
        height: height,
        clipBehavior: Clip.antiAlias,
        decoration: BoxDecoration(
          color: scheme.surfaceContainerHigh,
          borderRadius: BorderRadius.circular(12),
          border: Border.all(color: scheme.outlineVariant),
        ),
        child: Stack(
          children: <Widget>[
            Positioned(left: 0, top: 0, bottom: 0, width: 304, child: child),
          ],
        ),
      ),
    );
  }

  /// Mirrors the real drawer's open/closed state into the preview.
  ///
  /// `DrawerController` reports every transition (scrim tap, drag settle and
  /// programmatic `open()`); the gallery uses it to keep the "Open drawer"
  /// surface out of the tree while the drawer covers the stage.
  void _handleModalDrawerChanged(bool opened) {
    if (_modalDrawerOpen != opened) {
      setState(() => _modalDrawerOpen = opened);
    }
  }

  /// Modal drawer with a real [DrawerController].
  ///
  /// The drawer starts open so the static stage matches the Rust gallery
  /// (304 dp drawer on a 320 dp stage, scrim over the uncovered 16 dp).
  /// Tapping the scrim closes it over the Material 246 ms settle
  /// (`drawer.dart:68`, controller at `:523`). The "Open drawer" surface is
  /// only built once the drawer has actually been dismissed, so the resting
  /// stage never shows it behind the open drawer. The scrim keeps the crate's
  /// `0x52000000` fill.
  Widget _modalDrawerStage(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Align(
      alignment: Alignment.centerLeft,
      child: Container(
        width: 320,
        height: 360,
        clipBehavior: Clip.antiAlias,
        decoration: BoxDecoration(
          color: scheme.surfaceContainerHigh,
          borderRadius: BorderRadius.circular(12),
          border: Border.all(color: scheme.outlineVariant),
        ),
        child: Stack(
          fit: StackFit.expand,
          children: <Widget>[
            Material(
              color: scheme.surfaceContainerHigh,
              child: _modalDrawerOpen
                  ? null
                  : Center(
                      child: FilledButton.tonalIcon(
                        onPressed: () => _modalDrawerKey.currentState?.open(),
                        icon: const Icon(Icons.menu),
                        label: const Text('Open drawer'),
                      ),
                    ),
            ),
            DrawerController(
              key: _modalDrawerKey,
              alignment: DrawerAlignment.start,
              isDrawerOpen: true,
              drawerCallback: _handleModalDrawerChanged,
              scrimColor: const Color(0x52000000),
              child: _navigationDrawer(
                context,
                selectedIndex: _drawerModalSelected,
                onDestinationSelected: (index) {
                  setState(() => _drawerModalSelected = index);
                },
              ),
            ),
          ],
        ),
      ),
    );
  }

  // -------------------------------------------------------------------------
  // Top app bar
  // -------------------------------------------------------------------------

  Widget _buildTopAppBarSection(BuildContext context) {
    return _Section(
      title: 'Top app bar',
      children: <Widget>[
        const _NavCaptionFirst('Small'),
        _topAppBar(
          context,
          title: 'Workspace',
          subtitle: 'Navigation app bar',
          height: 80,
          leading: true,
          trailing: true,
        ),
        const _NavCaption('Small – scrolled'),
        _topAppBar(
          context,
          title: 'Workspace',
          subtitle: 'Navigation app bar',
          height: 80,
          leading: true,
          trailing: true,
          scrolled: true,
        ),
        const _NavCaption('Medium'),
        _topAppBar(
          context,
          title: 'Workspace',
          height: 112,
          radius: 16,
          trailing: true,
        ),
        const _NavCaption('Large'),
        _topAppBar(
          context,
          title: 'Workspace',
          height: 152,
          radius: 28,
          trailing: true,
        ),
        const _NavCaption('Center-aligned'),
        _centerAlignedAppBar(context),
        const _NavCaption('Search'),
        _searchAppBar(context),
        const _NavCaption('Medium – expanded title (bottom)'),
        _topAppBar(
          context,
          title: 'Workspace',
          height: 112,
          radius: 16,
          trailing: true,
          titleSize: 24,
          bottomAlignedTitle: true,
        ),
        const _NavCaption('Back and close buttons'),
        _backCloseButtons(),
      ],
    );
  }

  /// The real `BackButton` / `CloseButton` pair of the M3 app bar actions.
  Widget _backCloseButtons() {
    return Row(
      spacing: 12,
      children: <Widget>[
        BackButton(onPressed: () {}),
        CloseButton(onPressed: () {}),
      ],
    );
  }

  Widget _topAppBar(
    BuildContext context, {
    required String title,
    String? subtitle,
    required double height,
    double radius = 0,
    bool leading = false,
    bool trailing = false,
    bool scrolled = false,
    double titleSize = 22,
    bool bottomAlignedTitle = false,
  }) {
    final scheme = Theme.of(context).colorScheme;
    final Widget titleColumn = Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        Text(
          title,
          // M3 `titleLarge` is w400; the crate's `TypeScaleToken::TitleLarge`
          // matches, and `_AppBarDefaultsM3.titleTextStyle` inherits it.
          style: TextStyle(
            fontSize: titleSize,
            fontWeight: FontWeight.w400,
            color: scheme.onSurface,
          ),
        ),
        if (subtitle != null)
          Text(
            subtitle,
            style: TextStyle(fontSize: 14, color: scheme.onSurfaceVariant),
          ),
      ],
    );
    return ClipRRect(
      borderRadius: BorderRadius.vertical(bottom: Radius.circular(radius)),
      child: AppBar(
        primary: false,
        automaticallyImplyLeading: false,
        backgroundColor: scrolled ? scheme.surfaceContainer : scheme.surface,
        elevation: 0,
        scrolledUnderElevation: 0,
        surfaceTintColor: Colors.transparent,
        toolbarHeight: height,
        titleSpacing: leading ? 0 : 16,
        // The Rust bar reserves a 56 dp icon button plus its 16 dp padding and
        // 12 dp gap, so the title starts 78 dp from the bar edge.
        leadingWidth: 78,
        actionsPadding: const EdgeInsetsDirectional.only(end: 16),
        leading: leading
            ? IconButton(
                onPressed: () {},
                tooltip: 'Menu',
                icon: const Icon(Icons.menu),
              )
            : null,
        actions: trailing
            ? <Widget>[
                IconButton(
                  onPressed: () {},
                  tooltip: 'More',
                  icon: const Icon(Icons.more_vert),
                ),
              ]
            : null,
        // M3 flexible bars anchor their expanded title at the bottom and add
        // the variant's 20 dp expanded-title padding below it
        // (`SliverAppBar.medium`/`.large`). The full-height box keeps the
        // NavigationToolbar's vertical centring from moving it back up.
        title: bottomAlignedTitle
            ? SizedBox(
                height: height,
                child: Padding(
                  padding: const EdgeInsets.only(bottom: 20),
                  child: Align(
                    alignment: AlignmentDirectional.bottomStart,
                    child: titleColumn,
                  ),
                ),
              )
            : titleColumn,
      ),
    );
  }

  /// Center-aligned app bar with the M3 action placement.
  ///
  /// Leading and trailing actions sit in their normal slots, while
  /// `centerTitle` keeps the title optically centred across the full bar. This
  /// mirrors `Md3AppBarVariant::CenterAligned` in the crate (leading left,
  /// trailing right, title overlay in the middle).
  Widget _centerAlignedAppBar(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return AppBar(
      primary: false,
      automaticallyImplyLeading: false,
      centerTitle: true,
      backgroundColor: scheme.surface,
      elevation: 0,
      scrolledUnderElevation: 0,
      surfaceTintColor: Colors.transparent,
      toolbarHeight: 80,
      titleSpacing: 0,
      leadingWidth: 78,
      actionsPadding: const EdgeInsetsDirectional.only(end: 16),
      leading: IconButton(
        onPressed: () {},
        tooltip: 'Menu',
        icon: const Icon(Icons.menu),
      ),
      actions: <Widget>[
        IconButton(
          onPressed: () {},
          tooltip: 'More',
          icon: const Icon(Icons.more_vert),
        ),
      ],
      title: Text(
        'Workspace',
        style: TextStyle(
          fontSize: 22,
          fontWeight: FontWeight.w400,
          color: scheme.onSurface,
        ),
      ),
    );
  }

  Widget _searchAppBar(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Container(
      color: scheme.surface,
      // 9 dp top + 12 dp bottom + the text line boxes reproduce the Rust
      // bar: title, subtitle, and the 56 dp field flush under the subtitle
      // (the crate's search app bar has no extra row gap).
      padding: const EdgeInsets.fromLTRB(16, 9, 16, 12),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Text(
            'Search',
            style: TextStyle(
              fontSize: 22,
              fontWeight: FontWeight.w400,
              color: scheme.onSurface,
            ),
          ),
          Text(
            _searchSubmitted == null
                ? 'Fields, orders, machines'
                : 'Results for “$_searchSubmitted”',
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: TextStyle(fontSize: 14, color: scheme.onSurfaceVariant),
          ),
          // Real M3 search bar: 56 dp high, `surfaceContainerHigh` fill,
          // stadium shape and the default 16 dp text inset (8 dp outer + 8 dp
          // inner padding) match the crate's field. Elevation is 0 in the
          // gallery, and the field owns focus, text input and `onSubmitted`.
          SearchBar(
            controller: _searchController,
            focusNode: _searchFocusNode,
            hintText: 'Search',
            elevation: const WidgetStatePropertyAll<double>(0),
            constraints: const BoxConstraints(minWidth: 0, minHeight: 56),
            textInputAction: TextInputAction.search,
            onSubmitted: (String value) {
              setState(() => _searchSubmitted = value);
            },
          ),
        ],
      ),
    );
  }

  // -------------------------------------------------------------------------
  // Bottom app bar
  // -------------------------------------------------------------------------

  Widget _buildBottomAppBarSection(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return _Section(
      title: 'Bottom app bar',
      children: <Widget>[
        const _NavCaptionFirst('Docked toolbar with actions'),
        _dockedBottomBar(
          scheme,
          icons: <IconData>[Icons.menu, Icons.search, Icons.edit, Icons.share],
        ),
        const _NavCaption('With docked FAB'),
        _bottomAppBarWithFab(context),
      ],
    );
  }

  /// Full-width 80 dp docked bar with the crate's soft Level-2 shadow instead
  /// of Flutter's heavier elevation stack.
  Widget _dockedBottomBar(ColorScheme scheme, {required List<IconData> icons}) {
    return Container(
      height: 80,
      decoration: BoxDecoration(
        color: scheme.surfaceContainer,
        boxShadow: _toolbarShadow,
      ),
      child: Row(
        mainAxisAlignment: MainAxisAlignment.center,
        spacing: 8,
        children: <Widget>[for (final icon in icons) _toolbarIcon(icon)],
      ),
    );
  }

  /// Bottom app bar with a docked FAB.
  ///
  /// The Rust toolbar has no circular notch because Bevy UI cannot cut one out
  /// of a rectangle, so the Flutter bar uses the same straight top edge and
  /// only straddles the FAB over it. The 116 dp stage reserves 36 dp of
  /// headroom above the 80 dp bar, exactly like the Rust spacer.
  Widget _bottomAppBarWithFab(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return SizedBox(
      height: 116,
      child: Stack(
        clipBehavior: Clip.none,
        children: <Widget>[
          Positioned(
            left: 0,
            right: 0,
            bottom: 0,
            child: _dockedBottomBar(
              scheme,
              icons: <IconData>[Icons.menu, Icons.search, Icons.share],
            ),
          ),
          Positioned(
            right: 16,
            bottom: 52,
            child: FloatingActionButton(
              heroTag: null,
              tooltip: 'Edit',
              elevation: 0,
              onPressed: () {},
              shape: RoundedRectangleBorder(
                borderRadius: BorderRadius.circular(16),
              ),
              child: const Icon(Icons.edit),
            ),
          ),
        ],
      ),
    );
  }

  // -------------------------------------------------------------------------
  // Tabs
  // -------------------------------------------------------------------------

  Widget _buildTabsSection(
    BuildContext context, {
    required bool reducedMotion,
  }) {
    const labels = <String>[
      'Overview',
      'Tokens',
      'Widgets',
      'Type',
      'Color',
      'Elevation',
      'Motion',
      'Layout',
    ];
    const icons = <IconData>[
      Icons.home_outlined,
      Icons.star_outline,
      Icons.settings_outlined,
    ];
    final Duration? tunedDuration = reducedMotion ? Duration.zero : null;
    return _Section(
      title: 'Tabs',
      children: <Widget>[
        const _NavCaptionFirst('Primary – fixed'),
        _tabs(
          initialIndex: 1,
          labels: labels.take(3).toList(),
          animationDuration: tunedDuration,
        ),
        const _NavCaption('Primary – scrollable'),
        _tabs(
          initialIndex: 1,
          labels: labels,
          scrollable: true,
          animationDuration: tunedDuration,
        ),
        const _NavCaption('Secondary – fixed'),
        _tabs(
          initialIndex: 2,
          labels: labels.take(3).toList(),
          secondary: true,
          animationDuration: tunedDuration,
        ),
        const _NavCaption('Secondary – scrollable'),
        _tabs(
          initialIndex: 1,
          labels: labels,
          secondary: true,
          scrollable: true,
          animationDuration: tunedDuration,
        ),
        const _NavCaption('Primary – icons'),
        _tabs(
          initialIndex: 0,
          labels: labels.take(3).toList(),
          icons: icons,
          showLabels: false,
          animationDuration: tunedDuration,
        ),
        const _NavCaption('Primary – icon and label'),
        _tabs(
          initialIndex: 1,
          labels: labels.take(3).toList(),
          icons: icons,
          animationDuration: tunedDuration,
        ),
        const _NavCaption('Secondary – icon and label'),
        _tabs(
          initialIndex: 2,
          labels: labels.take(3).toList(),
          icons: icons,
          secondary: true,
          animationDuration: tunedDuration,
        ),
      ],
    );
  }

  Widget _tabs({
    required int initialIndex,
    required List<String> labels,
    List<IconData>? icons,
    bool showLabels = true,
    bool secondary = false,
    bool scrollable = false,
    Duration? animationDuration,
  }) {
    final scheme = Theme.of(context).colorScheme;
    final withIcons = icons != null;
    final tabs = <Widget>[
      for (var index = 0; index < labels.length; index++)
        if (withIcons && !showLabels)
          // The Rust icon-only tab centres its 24 dp icon 2 dp above the strip
          // centre and draws the primary indicator below it, like stock
          // Flutter's `_getIndicator` (no icon exception).
          Tab(
            height: 48,
            child: Padding(
              padding: const EdgeInsets.only(bottom: 4),
              child: Icon(icons[index], size: 24),
            ),
          )
        else if (withIcons)
          Tab(
            height: 72,
            child: Padding(
              padding: const EdgeInsets.only(bottom: 6),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                children: <Widget>[
                  Icon(icons[index], size: 24),
                  const SizedBox(height: 4),
                  // Tab labels stay on one line: in the narrow un-filtered
                  // grid cell the test/fallback face is wider than in the
                  // 1280 px filtered preview and would otherwise wrap onto a
                  // second line, overflowing the 72 dp tab height. `Flexible`
                  // keeps the line inside the 66 dp content box even when the
                  // font's line box is taller than the space left by the icon.
                  Flexible(
                    child: Text(
                      labels[index],
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                ],
              ),
            ),
          )
        else if (scrollable)
          // The Rust strip uses a 90 dp minimum tab width, i.e. 58 dp of
          // content plus the 16 dp label padding on each side.
          Tab(
            height: 48,
            child: Padding(
              padding: const EdgeInsets.only(bottom: 8),
              child: ConstrainedBox(
                constraints: const BoxConstraints(minWidth: 58),
                child: Center(widthFactor: 1, child: Text(labels[index])),
              ),
            ),
          )
        else
          Tab(
            height: 48,
            child: Padding(
              padding: const EdgeInsets.only(bottom: 8),
              child: Text(labels[index]),
            ),
          ),
    ];
    // The Rust primary indicator is a 24 dp bar with 3 dp top corners, the
    // secondary indicator is the full tab width (minus its 16 dp padding)
    // and square. They sit above the tab's own 8 dp bottom padding.
    final Decoration indicator = secondary
        ? UnderlineTabIndicator(
            borderSide: BorderSide(width: 2, color: scheme.primary),
            insets: const EdgeInsets.symmetric(horizontal: 16),
          )
        : _PrimaryTabIndicator(color: scheme.primary);
    final double indicatorBottom = withIcons && showLabels ? 8 : 12;
    // `DefaultTabController` recreates its `TabController` when
    // `animationDuration` changes (reduced motion). Recreating the `TabBar`
    // state at the same time keeps its indicator painter in sync with the new
    // controller; a reused painter would otherwise paint once with no tab
    // offsets (material_ui's painter is rebuilt before the first layout).
    final Key barKey = ValueKey<String>(
      'tabbar-$secondary-$scrollable-${labels.length}-$initialIndex-'
      '$animationDuration',
    );
    return DefaultTabController(
      length: labels.length,
      initialIndex: initialIndex,
      animationDuration: animationDuration,
      child: Material(
        color: scheme.surface,
        child: secondary
            ? TabBar.secondary(
                key: barKey,
                isScrollable: scrollable,
                dividerHeight: 0,
                indicator: indicator,
                indicatorSize: TabBarIndicatorSize.tab,
                indicatorWeight: 0,
                indicatorPadding: EdgeInsets.only(bottom: indicatorBottom),
                tabAlignment: scrollable ? TabAlignment.start : null,
                tabs: tabs,
              )
            : TabBar(
                key: barKey,
                isScrollable: scrollable,
                dividerHeight: 0,
                indicator: indicator,
                indicatorSize: TabBarIndicatorSize.tab,
                indicatorWeight: 0,
                indicatorPadding: EdgeInsets.only(bottom: indicatorBottom),
                tabAlignment: scrollable ? TabAlignment.start : null,
                tabs: tabs,
              ),
      ),
    );
  }

  // -------------------------------------------------------------------------
  // Toolbars
  // -------------------------------------------------------------------------

  Widget _buildToolbarsSection(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    const horizontalIcons = <IconData>[
      Icons.menu,
      Icons.search,
      Icons.edit,
      Icons.share,
    ];
    const floatingIcons = <IconData>[Icons.menu, Icons.edit, Icons.share];

    return _Section(
      title: 'Toolbars',
      children: <Widget>[
        const _NavCaptionFirst('Docked – standard'),
        _dockedToolbar(
          color: scheme.surfaceContainer,
          foreground: scheme.onSurface,
          icons: horizontalIcons,
        ),
        const _NavCaption('Docked – vibrant'),
        _dockedToolbar(
          color: scheme.primaryContainer,
          foreground: scheme.onPrimaryContainer,
          icons: horizontalIcons,
        ),
        const _NavCaption('Floating – horizontal'),
        _floatingToolbar(
          color: scheme.surfaceContainer,
          foreground: scheme.onSurface,
          icons: floatingIcons,
        ),
        const _NavCaption('Floating – vertical'),
        _floatingToolbar(
          color: scheme.primaryContainer,
          foreground: scheme.onPrimaryContainer,
          icons: floatingIcons,
          vertical: true,
        ),
      ],
    );
  }

  Widget _dockedToolbar({
    required Color color,
    required Color foreground,
    required List<IconData> icons,
  }) {
    return Container(
      height: 80,
      decoration: BoxDecoration(color: color, boxShadow: _toolbarShadow),
      child: Row(
        mainAxisAlignment: MainAxisAlignment.center,
        spacing: 8,
        children: <Widget>[
          for (final icon in icons) _toolbarIcon(icon, color: foreground),
        ],
      ),
    );
  }

  Widget _floatingToolbar({
    required Color color,
    required Color foreground,
    required List<IconData> icons,
    bool vertical = false,
  }) {
    final items = <Widget>[
      for (final icon in icons)
        _toolbarIcon(
          icon,
          color: foreground,
          width: vertical ? 40 : 48,
          height: vertical ? 56 : 40,
        ),
    ];
    return Align(
      alignment: Alignment.centerLeft,
      child: Container(
        decoration: BoxDecoration(
          color: color,
          borderRadius: BorderRadius.circular(16),
          boxShadow: _toolbarShadow,
        ),
        padding: const EdgeInsets.all(8),
        child: vertical
            ? Column(
                mainAxisSize: MainAxisSize.min,
                spacing: 8,
                children: items,
              )
            : Row(mainAxisSize: MainAxisSize.min, spacing: 8, children: items),
      ),
    );
  }

  /// Icon action matching the 48x56 dp toolbar items of the Rust crate.
  ///
  /// The floating variants override one axis so their strip stays 56 dp thick,
  /// exactly like `Md3Toolbar` does for its auto-sized placements. The
  /// `SizedBox` pins that box: `IconButton` would otherwise expand to its 48 dp
  /// minimum tap target, which made the horizontal floating bar 64 dp tall and
  /// the vertical one 64 dp wide.
  Widget _toolbarIcon(
    IconData icon, {
    Color? color,
    double width = 48,
    double height = 56,
  }) {
    return SizedBox(
      width: width,
      height: height,
      child: IconButton(
        onPressed: () {},
        color: color,
        padding: EdgeInsets.zero,
        constraints: BoxConstraints.tightFor(width: width, height: height),
        icon: Icon(icon),
      ),
    );
  }
}

/// Badge foreground of the Rust crate's `on_error_container` token.
///
/// The crate resolves the token from its error tone plan (hue 25, chroma 84):
/// tone 10 in light mode and tone 90 in dark mode. `ColorScheme.fromSeed`
/// applies the newer Material spec and maps the same token to tone 30, which
/// reads as a bright red instead of the crate's near-black maroon. Mirroring
/// the crate's tones keeps the badged bar identical in both galleries.
Color _badgeDigitColor(ColorScheme scheme) {
  return scheme.brightness == Brightness.dark
      ? const Color(0xFFFFDAD6)
      : const Color(0xFF410002);
}

/// One destination of the hand-laid-out badge navigation bar.
class _BadgeDestination {
  const _BadgeDestination(this.icon, this.label, this.badge);

  final IconData icon;
  final String label;
  final String? badge;
}

/// Caption that opens a section.
///
/// The shared [_Caption] adds 8 dp above its text, but the crate spawns the
/// first caption directly into the section column: only the 12 dp row gap
/// below the title separates the two. Removing that top padding puts the first
/// component of every section onto the Rust grid (77 dp instead of 86 dp below
/// the card edge), which keeps the section heights identical.
///
/// Finally Inter's title line box is 7 dp taller than Bevy's, so the first
/// caption glyphs would otherwise sit 7 dp low. Painting them 7 dp higher and
/// dropping the same amount from the bottom padding lands the glyphs on the
/// Rust row (55 dp) without moving the component below it.
class _NavCaptionFirst extends StatelessWidget {
  const _NavCaptionFirst(this.text);

  final String text;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Padding(
      padding: const EdgeInsets.only(bottom: 3),
      child: Transform.translate(
        offset: const Offset(0, -7),
        child: Text(
          text,
          style: TextStyle(fontSize: 11, color: scheme.onSurfaceVariant),
        ),
      ),
    );
  }
}

/// Caption with the Rust column's 10 dp trailing gap.
///
/// The shared [_Caption] leaves 4 dp below its text, while the crate's
/// `spawn_column` puts 10 dp around every caption line. Adding the missing
/// 6 dp restores the 34 dp rhythm between two stacked variants.
class _NavCaption extends StatelessWidget {
  const _NavCaption(this.text);

  final String text;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.only(bottom: 6),
      child: _Caption(text, fontWeight: FontWeight.w400),
    );
  }
}

/// One icon-and-label entry of the hand-laid-out navigation rail.
class _RailEntry {
  const _RailEntry(this.icon, this.label);

  final IconData icon;
  final String label;
}

/// Bevy renders the crate's Level-2 elevation as one soft shadow; Flutter's
/// M3 elevation stacks three much darker ones. These values are calibrated
/// against the measured Rust profile (first row below the bar ≈ 226 on a 241
/// background, ~10 px falloff, darkest side edge ≈ 229) instead of using
/// `Material`'s elevation stack.
const List<BoxShadow> _toolbarShadow = <BoxShadow>[
  BoxShadow(
    color: Color(0x1A000000),
    offset: Offset(0, 2),
    blurRadius: 6,
    spreadRadius: 1,
  ),
];

/// The primary tab indicator of the Rust crate: a centred 24 dp bar with
/// 3 dp top corners instead of Flutter's label-width underline.
class _PrimaryTabIndicator extends Decoration {
  const _PrimaryTabIndicator({required this.color});

  final Color color;

  @override
  BoxPainter createBoxPainter([VoidCallback? onChanged]) {
    return _PrimaryTabIndicatorPainter(color);
  }

  @override
  bool operator ==(Object other) {
    return other is _PrimaryTabIndicator && other.color == color;
  }

  @override
  int get hashCode => color.hashCode;
}

class _PrimaryTabIndicatorPainter extends BoxPainter {
  _PrimaryTabIndicatorPainter(this.color);

  final Color color;

  @override
  void paint(Canvas canvas, Offset offset, ImageConfiguration configuration) {
    final size = configuration.size;
    if (size == null) {
      return;
    }
    const width = 24.0;
    const height = 3.0;
    final rect = Rect.fromLTWH(
      offset.dx + (size.width - width) / 2,
      offset.dy + size.height - height,
      width,
      height,
    );
    final rrect = RRect.fromRectAndCorners(
      rect,
      topLeft: const Radius.circular(3),
      topRight: const Radius.circular(3),
    );
    canvas.drawRRect(rrect, Paint()..color = color);
  }
}
