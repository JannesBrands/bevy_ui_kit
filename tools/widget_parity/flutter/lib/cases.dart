import 'package:material_ui/material_ui.dart';

/// The widget of every case in `cases.json`.
///
/// Only stock widgets with their defaults belong here. A widget that is
/// styled until it looks like the kit hides the difference that this test
/// has to find.
final Map<String, WidgetBuilder> widgetCases = <String, WidgetBuilder>{
  'control_box': (_) => Container(
    width: 80,
    height: 40,
    decoration: BoxDecoration(
      color: const Color(0xFF6750A4),
      borderRadius: BorderRadius.circular(12),
      border: Border.all(color: const Color(0xFF1D1B20), width: 2),
    ),
  ),
  'control_text': (BuildContext context) =>
      Text('Hamburgefonstiv 123', style: Theme.of(context).textTheme.bodyLarge),
  'control_shadow': (_) => Container(
    width: 80,
    height: 40,
    decoration: const BoxDecoration(
      color: Color(0xFFFFFFFF),
      boxShadow: <BoxShadow>[
        BoxShadow(
          color: Color(0x33000000),
          offset: Offset(0, 4),
          blurRadius: 8,
        ),
      ],
    ),
  ),
  'button_filled': (_) =>
      FilledButton(onPressed: () {}, child: const Text('Save')),
  'button_filled_focus': (_) =>
      FilledButton(onPressed: () {}, child: const Text('Save')),
  'button_elevated': (_) =>
      ElevatedButton(onPressed: () {}, child: const Text('Save')),
  'card_elevation_6': (_) =>
      const Card(elevation: 6, child: SizedBox(width: 80, height: 40)),
  'card_elevation_12': (_) =>
      const Card(elevation: 12, child: SizedBox(width: 80, height: 40)),
  'button_tonal': (_) =>
      FilledButton.tonal(onPressed: () {}, child: const Text('Save')),
  'button_outlined': (_) =>
      OutlinedButton(onPressed: () {}, child: const Text('Save')),
  'button_text': (_) => TextButton(onPressed: () {}, child: const Text('Save')),
  'tabs_primary': (_) => const DefaultTabController(
    length: 3,
    child: TabBar(
      tabs: <Widget>[
        Tab(text: 'One'),
        Tab(text: 'Two'),
        Tab(text: 'Three'),
      ],
    ),
  ),
  'list_tiles_drag': (BuildContext context) => SizedBox(
    width: 312,
    height: 240,
    child: ListView(
      children: <Widget>[
        for (int i = 1; i <= 8; i++)
          GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: () {},
            child: Container(
              height: 56,
              padding: const EdgeInsets.only(left: 16),
              alignment: Alignment.centerLeft,
              child: Text(
                'Item $i',
                style: Theme.of(context).textTheme.bodyLarge,
              ),
            ),
          ),
      ],
    ),
  ),
  'dismissible_drag': (BuildContext context) => SizedBox(
    width: 312,
    height: 240,
    child: ListView(
      children: <Widget>[
        for (int i = 1; i <= 4; i++)
          Dismissible(
            key: ValueKey<int>(i),
            direction: DismissDirection.startToEnd,
            onDismissed: (_) {},
            child: Container(
              height: 72,
              padding: const EdgeInsets.only(left: 16),
              alignment: Alignment.centerLeft,
              child: Text(
                'Item $i',
                style: Theme.of(context).textTheme.bodyLarge,
              ),
            ),
          ),
      ],
    ),
  ),
  'carousel_drag': (BuildContext context) => SizedBox(
    width: 312,
    height: 160,
    child: CarouselView(
      itemExtent: 200,
      children: <Widget>[
        for (int i = 0; i < 5; i++)
          GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: () {},
            child: Container(
              color: <Color>[
                const Color(0xFFD0BCFF),
                const Color(0xFFFFD8E4),
                const Color(0xFFB9F6CA),
                const Color(0xFFFFE8A3),
                const Color(0xFFA3D8FF),
              ][i],
              child: Center(
                child: Text(
                  'Item $i',
                  style: Theme.of(context).textTheme.bodyLarge,
                ),
              ),
            ),
          ),
      ],
    ),
  ),
  'textfield_filled': (_) => const TextField(
    decoration: InputDecoration(labelText: 'Name', filled: true),
  ),
  'textfield_outlined': (_) => const TextField(
    decoration: InputDecoration(
      labelText: 'Name',
      border: OutlineInputBorder(),
    ),
  ),
  'textfield_filled_error': (_) => TextField(
    controller: TextEditingController(text: 'ada@'),
    decoration: const InputDecoration(
      labelText: 'Email',
      errorText: 'Enter a valid email',
      filled: true,
    ),
  ),
  'textfield_outlined_error': (_) => TextField(
    controller: TextEditingController(text: 'ada@'),
    decoration: const InputDecoration(
      labelText: 'Email',
      errorText: 'Enter a valid email',
      border: OutlineInputBorder(),
    ),
  ),
  'textfield_filled_disabled': (_) => TextField(
    controller: TextEditingController(text: 'ada@example.com'),
    enabled: false,
    decoration: const InputDecoration(labelText: 'Email', filled: true),
  ),
  'textfield_outlined_disabled': (_) => TextField(
    controller: TextEditingController(text: 'ada@example.com'),
    enabled: false,
    decoration: const InputDecoration(
      labelText: 'Email',
      border: OutlineInputBorder(),
    ),
  ),
  'textfield_helper_counter': (_) => const TextField(
    maxLength: 12,
    decoration: InputDecoration(
      labelText: 'Name',
      helperText: 'Your full name',
      filled: true,
    ),
  ),
  'textfield_affix_icons': (_) => const TextField(
    decoration: InputDecoration(
      labelText: 'Name',
      border: OutlineInputBorder(),
      prefixIcon: Icon(Icons.search),
      suffixIcon: Icon(Icons.close),
    ),
  ),
  'textfield_affix_text': (_) => const TextField(
    decoration: InputDecoration(
      labelText: 'Website',
      prefixText: 'https://',
      suffixText: '.com',
      filled: true,
    ),
  ),
  'textfield_hint': (_) => const TextField(
    decoration: InputDecoration(
      labelText: 'Name',
      hintText: 'e.g. Ada',
      filled: true,
    ),
  ),
  'textfield_multiline': (_) => const TextField(
    maxLines: 3,
    decoration: InputDecoration(labelText: 'Bio', filled: true),
  ),
  'textfield_label_return': (_) => const Column(
    children: <Widget>[
      TextField(decoration: InputDecoration(labelText: 'First', filled: true)),
      TextField(decoration: InputDecoration(labelText: 'Second', filled: true)),
    ],
  ),
  'textfield_searchbar': (_) => SearchAnchor(
    builder: (BuildContext context, SearchController controller) => SearchBar(
      controller: controller,
      leading: const Icon(Icons.search),
      onTap: () => controller.openView(),
      onChanged: (String value) => controller.openView(),
    ),
    suggestionsBuilder: (BuildContext context, SearchController controller) =>
        const <Widget>[],
  ),
  'button_filled_disabled': (_) =>
      FilledButton(onPressed: null, child: const Text('Save')),
  'button_filled_icon': (_) => FilledButton.icon(
    onPressed: () {},
    icon: const Icon(Icons.add),
    label: const Text('Save'),
  ),
  'icon_button': (_) =>
      IconButton(onPressed: () {}, icon: const Icon(Icons.favorite)),
  'tabs_primary_icon': (_) => const DefaultTabController(
    length: 3,
    child: TabBar(
      tabs: <Widget>[
        Tab(icon: Icon(Icons.add)),
        Tab(icon: Icon(Icons.star_border)),
        Tab(icon: Icon(Icons.favorite_border)),
      ],
    ),
  ),
  'tabs_scrollable': (_) => const DefaultTabController(
    length: 5,
    child: TabBar(
      isScrollable: true,
      tabs: <Widget>[
        Tab(text: 'Overview'),
        Tab(text: 'Components'),
        Tab(text: 'Typography'),
        Tab(text: 'Accessibility'),
        Tab(text: 'Motion'),
      ],
    ),
  ),
  'tab_bar_view': (BuildContext context) => DefaultTabController(
    length: 3,
    child: SizedBox(
      width: 312,
      height: 248,
      child: Column(
        children: <Widget>[
          const TabBar(
            tabs: <Widget>[
              Tab(text: 'One'),
              Tab(text: 'Two'),
              Tab(text: 'Three'),
            ],
          ),
          Expanded(
            child: TabBarView(
              children: <Widget>[
                ColoredBox(
                  color: const Color(0xFFD0BCFF),
                  child: Center(
                    child: Text(
                      'Page one',
                      style: Theme.of(context).textTheme.bodyLarge,
                    ),
                  ),
                ),
                ColoredBox(
                  color: const Color(0xFFFFD8E4),
                  child: Center(
                    child: Text(
                      'Page two',
                      style: Theme.of(context).textTheme.bodyLarge,
                    ),
                  ),
                ),
                ColoredBox(
                  color: const Color(0xFFB9F6CA),
                  child: Center(
                    child: Text(
                      'Page three',
                      style: Theme.of(context).textTheme.bodyLarge,
                    ),
                  ),
                ),
              ],
            ),
          ),
        ],
      ),
    ),
  ),
  'chip_assist': (_) =>
      ActionChip(label: const Text('Calendar'), onPressed: () {}),
  'chip_assist_disabled': (_) =>
      ActionChip(label: const Text('Calendar'), onPressed: null),
  'chip_filter': (_) {
    bool selected = false;
    return StatefulBuilder(
      builder: (BuildContext context, StateSetter setState) => FilterChip(
        label: const Text('Extras'),
        selected: selected,
        onSelected: (bool value) => setState(() => selected = value),
      ),
    );
  },
  'chip_filter_disabled': (_) =>
      const FilterChip(label: Text('Extras'), selected: true, onSelected: null),
  'chip_input': (_) {
    bool selected = false;
    return StatefulBuilder(
      builder: (BuildContext context, StateSetter setState) => InputChip(
        label: const Text('Ada'),
        selected: selected,
        onSelected: (bool value) => setState(() => selected = value),
      ),
    );
  },
  'chip_input_avatar': (_) {
    bool selected = false;
    return StatefulBuilder(
      builder: (BuildContext context, StateSetter setState) => InputChip(
        label: const Text('Ada'),
        avatar: const CircleAvatar(child: Text('A')),
        selected: selected,
        onSelected: (bool value) => setState(() => selected = value),
      ),
    );
  },
  'chip_choice': (_) {
    bool selected = true;
    return StatefulBuilder(
      builder: (BuildContext context, StateSetter setState) => ChoiceChip(
        label: const Text('Sharks'),
        selected: selected,
        onSelected: (bool value) => setState(() => selected = value),
      ),
    );
  },
  'fab': (_) =>
      FloatingActionButton(onPressed: () {}, child: const Icon(Icons.add)),
  'fab_small': (_) => FloatingActionButton.small(
    onPressed: () {},
    child: const Icon(Icons.add),
  ),
  'fab_large': (_) => FloatingActionButton.large(
    onPressed: () {},
    child: const Icon(Icons.add),
  ),
  'fab_extended': (_) => FloatingActionButton.extended(
    onPressed: () {},
    icon: const Icon(Icons.add),
    label: const Text('Create'),
  ),
  'fab_disabled': (_) =>
      FloatingActionButton(onPressed: null, child: const Icon(Icons.add)),
  'segmented_button': (_) {
    Set<String> selected = <String>{'day'};
    return StatefulBuilder(
      builder: (BuildContext context, StateSetter setState) =>
          SegmentedButton<String>(
            segments: const <ButtonSegment<String>>[
              ButtonSegment<String>(value: 'day', label: Text('Day')),
              ButtonSegment<String>(value: 'week', label: Text('Week')),
              ButtonSegment<String>(value: 'month', label: Text('Month')),
            ],
            selected: selected,
            onSelectionChanged: (Set<String> value) =>
                setState(() => selected = value),
          ),
    );
  },
  'segmented_button_disabled': (_) => SegmentedButton<String>(
    segments: const <ButtonSegment<String>>[
      ButtonSegment<String>(value: 'day', label: Text('Day')),
      ButtonSegment<String>(value: 'week', label: Text('Week')),
      ButtonSegment<String>(value: 'month', label: Text('Month')),
    ],
    selected: <String>{'day'},
    onSelectionChanged: null,
  ),
  'carousel': (BuildContext context) => SizedBox(
    width: 312,
    height: 160,
    child: CarouselView(
      itemExtent: 200,
      backgroundColor: Theme.of(context).colorScheme.primary,
      children: List<Widget>.filled(5, const SizedBox.shrink()),
    ),
  ),
  'carousel_infinite': (BuildContext context) => SizedBox(
    width: 312,
    height: 160,
    child: CarouselView(
      controller: CarouselController(initialItem: 2),
      infinite: true,
      itemExtent: 120,
      backgroundColor: Theme.of(context).colorScheme.primary,
      children: List<Widget>.filled(3, const SizedBox.shrink()),
    ),
  ),
  'navigation_bar': (_) => const _NavigationBarCase(),
  'navigation_rail': (_) => const _NavigationRailCase(),
  'list_tile': (_) => ListTile(
    leading: const Icon(Icons.person_outline),
    title: const Text('Ada Lovelace'),
    subtitle: const Text('ada@example.com'),
    trailing: const Icon(Icons.chevron_right),
    onTap: () {},
  ),
  'alert_dialog': (_) => Builder(
    builder: (BuildContext context) => FilledButton(
      onPressed: () => showDialog<void>(
        context: context,
        builder: (BuildContext dialogContext) => AlertDialog(
          title: const Text('Delete this file?'),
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
      ),
      child: const Text('Show dialog'),
    ),
  ),
  'snackbar_action': (_) => Builder(
    builder: (BuildContext context) => FilledButton(
      onPressed: () => ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: const Text('File deleted'),
          action: SnackBarAction(label: 'Undo', onPressed: () {}),
        ),
      ),
      child: const Text('Show snackbar'),
    ),
  ),
  'progress_linear': (_) => const LinearProgressIndicator(value: 0.6),
  'progress_circular': (_) => const CircularProgressIndicator(value: 0.6),
  'progress_linear_indeterminate': (_) => const LinearProgressIndicator(),
  'progress_circular_indeterminate': (_) => const CircularProgressIndicator(),
  'checkbox': (_) {
    bool value = false;
    return StatefulBuilder(
      builder: (BuildContext context, StateSetter setState) => Checkbox(
        value: value,
        onChanged: (bool? newValue) =>
            setState(() => value = newValue ?? false),
      ),
    );
  },
  'checkbox_disabled': (_) => const Checkbox(value: false, onChanged: null),
  'radio': (_) {
    int? selected;
    return StatefulBuilder(
      builder: (BuildContext context, StateSetter setState) => RadioGroup<int>(
        groupValue: selected,
        onChanged: (int? newValue) => setState(() => selected = newValue),
        child: const Radio<int>(value: 0),
      ),
    );
  },
  'radio_disabled': (_) => RadioGroup<int>(
    groupValue: null,
    onChanged: (int? _) {},
    child: const Radio<int>(value: 0, enabled: false),
  ),
  'switch': (_) {
    bool value = false;
    return StatefulBuilder(
      builder: (BuildContext context, StateSetter setState) => Switch(
        value: value,
        onChanged: (bool newValue) => setState(() => value = newValue),
      ),
    );
  },
  'switch_disabled': (_) => const Switch(value: false, onChanged: null),
  'slider': (_) {
    double value = 0.25;
    return StatefulBuilder(
      builder: (BuildContext context, StateSetter setState) => Slider(
        value: value,
        onChanged: (double newValue) => setState(() => value = newValue),
      ),
    );
  },
  'slider_disabled': (_) => const Slider(value: 0.25, onChanged: null),
  'snackbar_floating': (_) => Builder(
    builder: (BuildContext context) => FilledButton(
      onPressed: () => ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: const Text('File deleted'),
          action: SnackBarAction(label: 'Undo', onPressed: () {}),
          behavior: SnackBarBehavior.floating,
        ),
      ),
      child: const Text('Show snackbar'),
    ),
  ),
  'range_slider': (_) {
    RangeValues values = const RangeValues(0.25, 0.75);
    return StatefulBuilder(
      builder: (BuildContext context, StateSetter setState) => RangeSlider(
        values: values,
        onChanged: (RangeValues newValues) =>
            setState(() => values = newValues),
      ),
    );
  },
  'tooltip_plain': (_) => Tooltip(
    message: 'Favorite',
    child: FilledButton(onPressed: () {}, child: const Text('Save')),
  ),
  'tooltip_long_press': (_) => Tooltip(
    message: 'Favorite',
    child: FilledButton(onPressed: () {}, child: const Text('Save')),
  ),
  'badge_small': (_) => Badge(
    child: IconButton(onPressed: () {}, icon: const Icon(Icons.favorite)),
  ),
  'badge_count': (_) => Badge.count(
    count: 12,
    child: IconButton(onPressed: () {}, icon: const Icon(Icons.favorite)),
  ),
  'badge_count_overflow': (_) => Badge.count(
    count: 1000,
    child: IconButton(onPressed: () {}, icon: const Icon(Icons.favorite)),
  ),
  'date_picker': (_) => Builder(
    builder: (BuildContext context) => FilledButton(
      onPressed: () => showDatePicker(
        context: context,
        initialDate: DateTime(2024, 5, 17),
        firstDate: DateTime(2024, 1, 1),
        lastDate: DateTime(2024, 12, 31),
        currentDate: DateTime(2024, 5, 17),
      ),
      child: const Text('Show date picker'),
    ),
  ),
  'time_picker': (_) => Builder(
    builder: (BuildContext context) => FilledButton(
      onPressed: () => showTimePicker(
        context: context,
        initialTime: const TimeOfDay(hour: 10, minute: 30),
      ),
      child: const Text('Show time picker'),
    ),
  ),
  'app_bar_small': (_) => AppBar(
    title: const Text('Title'),
    leading: IconButton(onPressed: () {}, icon: const Icon(Icons.menu)),
    actions: <Widget>[
      IconButton(onPressed: () {}, icon: const Icon(Icons.favorite)),
    ],
  ),
  'app_bar_center': (_) => AppBar(
    centerTitle: true,
    title: const Text('Title'),
    leading: IconButton(onPressed: () {}, icon: const Icon(Icons.menu)),
    actions: <Widget>[
      IconButton(onPressed: () {}, icon: const Icon(Icons.favorite)),
    ],
  ),
  // SliverAppBar.medium needs a scroll view; the 112 dp box is exactly its
  // expanded height, so the bar rests fully expanded.
  'app_bar_medium': (_) => SizedBox(
    height: 112,
    child: CustomScrollView(
      slivers: <Widget>[
        SliverAppBar.medium(
          title: const Text('Title'),
          leading: IconButton(onPressed: () {}, icon: const Icon(Icons.menu)),
          actions: <Widget>[
            IconButton(onPressed: () {}, icon: const Icon(Icons.favorite)),
          ],
        ),
      ],
    ),
  ),
  'app_bar_large': (_) => SizedBox(
    height: 152,
    child: CustomScrollView(
      slivers: <Widget>[
        SliverAppBar.large(
          title: const Text('Title'),
          leading: IconButton(onPressed: () {}, icon: const Icon(Icons.menu)),
          actions: <Widget>[
            IconButton(onPressed: () {}, icon: const Icon(Icons.favorite)),
          ],
        ),
      ],
    ),
  ),
  // The bar scrolled-under state is driven by the list's scroll
  // notifications; only the post-drag shot is comparable, so the kit side
  // spawns the bar already scrolled and the list content below is empty
  // (its scroll offset is invisible over a blank surface).
  'app_bar_small_scrolled': (_) => SizedBox(
    height: 168,
    child: Column(
      children: <Widget>[
        AppBar(title: const Text('Title')),
        Expanded(
          child: ListView(children: <Widget>[const SizedBox(height: 400)]),
        ),
      ],
    ),
  ),
  'bottom_app_bar': (_) => BottomAppBar(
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
  'menu_popup': (_) => PopupMenuButton<String>(
    onSelected: (_) {},
    itemBuilder: (_) => const <PopupMenuEntry<String>>[
      PopupMenuItem<String>(value: 'one', child: Text('One')),
      PopupMenuItem<String>(value: 'two', child: Text('Two')),
      PopupMenuItem<String>(value: 'three', child: Text('Three')),
    ],
  ),
  'dropdown_menu': (_) => const DropdownMenu<String>(
    label: Text('Fruit'),
    initialSelection: 'Banana',
    dropdownMenuEntries: <DropdownMenuEntry<String>>[
      DropdownMenuEntry<String>(value: 'Apple', label: 'Apple'),
      DropdownMenuEntry<String>(value: 'Banana', label: 'Banana'),
      DropdownMenuEntry<String>(value: 'Cherry', label: 'Cherry'),
    ],
  ),
  'bottom_sheet_modal': (_) => Builder(
    builder: (BuildContext context) => FilledButton(
      onPressed: () => showModalBottomSheet<void>(
        context: context,
        showDragHandle: true,
        builder: (_) => const SizedBox(
          height: 120,
          child: Center(child: Text('Sheet content')),
        ),
      ),
      child: const Text('Show sheet'),
    ),
  ),
  'drawer_modal': (_) => const _DrawerCase(),
  'banner_single_action': (_) => MaterialBanner(
    content: const Text('File deleted'),
    actions: <Widget>[TextButton(onPressed: () {}, child: const Text('Undo'))],
  ),
  'banner_two_actions': (_) => MaterialBanner(
    content: const Text('A new version is available'),
    actions: <Widget>[
      TextButton(onPressed: () {}, child: const Text('Later')),
      TextButton(onPressed: () {}, child: const Text('Update')),
    ],
  ),
  'expansion_tile': (_) => const ExpansionTile(
    title: Text('Item one'),
    children: <Widget>[Text('Child one'), Text('Child two')],
  ),
  'expansion_tile_expanded': (_) => const ExpansionTile(
    title: Text('Item one'),
    initiallyExpanded: true,
    children: <Widget>[Text('Child one'), Text('Child two')],
  ),
  'expansion_panel_list': (_) => const _ExpansionPanelListCase(),
  'stepper_vertical': (_) => const _StepperCase(vertical: true),
  'stepper_horizontal': (_) => const _StepperCase(vertical: false),
  'data_table': (_) => const _DataTableCase(),
};

/// A [NavigationBar] whose selection follows the taps, like an app would
/// wire it (`selectedIndex` plus `onDestinationSelected`).
class _NavigationBarCase extends StatefulWidget {
  const _NavigationBarCase();

  @override
  State<_NavigationBarCase> createState() => _NavigationBarCaseState();
}

class _NavigationBarCaseState extends State<_NavigationBarCase> {
  int _selectedIndex = 0;

  @override
  Widget build(BuildContext context) => NavigationBar(
    selectedIndex: _selectedIndex,
    onDestinationSelected: (int index) =>
        setState(() => _selectedIndex = index),
    destinations: const <Widget>[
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
  );
}

/// A [NavigationRail] whose selection follows the taps, like an app would
/// wire it (`selectedIndex` plus `onDestinationSelected`).
class _NavigationRailCase extends StatefulWidget {
  const _NavigationRailCase();

  @override
  State<_NavigationRailCase> createState() => _NavigationRailCaseState();
}

/// A [Scaffold] with a modal [Drawer] holding a [NavigationDrawer] whose
/// selection follows the taps; the button opens the drawer.
class _DrawerCase extends StatefulWidget {
  const _DrawerCase();

  @override
  State<_DrawerCase> createState() => _DrawerCaseState();
}

class _DrawerCaseState extends State<_DrawerCase> {
  int _selectedIndex = 0;

  @override
  Widget build(BuildContext context) => Scaffold(
    drawer: Drawer(
      child: NavigationDrawer(
        selectedIndex: _selectedIndex,
        onDestinationSelected: (int index) =>
            setState(() => _selectedIndex = index),
        children: const <Widget>[
          NavigationDrawerDestination(
            icon: Icon(Icons.home_outlined),
            selectedIcon: Icon(Icons.home),
            label: Text('Home'),
          ),
          NavigationDrawerDestination(
            icon: Icon(Icons.search),
            label: Text('Search'),
          ),
          NavigationDrawerDestination(
            icon: Icon(Icons.favorite_border),
            selectedIcon: Icon(Icons.favorite),
            label: Text('Favorites'),
          ),
        ],
      ),
    ),
    body: Builder(
      builder: (BuildContext context) => FilledButton(
        onPressed: () => Scaffold.of(context).openDrawer(),
        child: const Text('Open drawer'),
      ),
    ),
  );
}

class _NavigationRailCaseState extends State<_NavigationRailCase> {
  int _selectedIndex = 0;

  @override
  Widget build(BuildContext context) => NavigationRail(
    selectedIndex: _selectedIndex,
    onDestinationSelected: (int index) =>
        setState(() => _selectedIndex = index),
    destinations: const <NavigationRailDestination>[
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
  );
}

/// An [ExpansionPanelList] whose panels follow their expansion callbacks,
/// like an app would wire it.
class _ExpansionPanelListCase extends StatefulWidget {
  const _ExpansionPanelListCase();

  @override
  State<_ExpansionPanelListCase> createState() =>
      _ExpansionPanelListCaseState();
}

class _ExpansionPanelListCaseState extends State<_ExpansionPanelListCase> {
  final List<bool> _expanded = <bool>[false, false];

  // ExpansionPanelList needs unbounded height, so an app mounts it in a
  // scroll view.
  @override
  Widget build(BuildContext context) => SingleChildScrollView(
    child: ExpansionPanelList(
      expansionCallback: (int index, bool isExpanded) =>
          setState(() => _expanded[index] = isExpanded),
      children: <ExpansionPanel>[
        ExpansionPanel(
          headerBuilder: (BuildContext context, bool isExpanded) =>
              const ListTile(title: Text('Shipping')),
          body: const Text('Main Street 1'),
          isExpanded: _expanded[0],
        ),
        ExpansionPanel(
          headerBuilder: (BuildContext context, bool isExpanded) =>
              const ListTile(title: Text('Payment')),
          body: const Text('Card 1234'),
          isExpanded: _expanded[1],
        ),
      ],
    ),
  );
}

/// A [Stepper] with two steps whose Continue/Cancel follow the taps.
class _StepperCase extends StatefulWidget {
  const _StepperCase({required this.vertical});

  final bool vertical;

  @override
  State<_StepperCase> createState() => _StepperCaseState();
}

class _StepperCaseState extends State<_StepperCase> {
  int _currentStep = 0;

  static const List<Step> _steps = <Step>[
    Step(title: Text('Account'), content: Text('Enter your name')),
    Step(title: Text('Address'), content: Text('Enter your address')),
  ];

  @override
  Widget build(BuildContext context) => Stepper(
    type: widget.vertical ? StepperType.vertical : StepperType.horizontal,
    steps: <Step>[
      for (int i = 0; i < _steps.length; i += 1)
        Step(
          title: _steps[i].title,
          content: _steps[i].content,
          isActive: i == _currentStep,
        ),
    ],
    currentStep: _currentStep,
    onStepTapped: (int step) => setState(() => _currentStep = step),
    onStepContinue: _currentStep < _steps.length - 1
        ? () => setState(() => _currentStep += 1)
        : null,
    onStepCancel: _currentStep > 0
        ? () => setState(() => _currentStep -= 1)
        : null,
  );
}

/// A [DataTable] whose rows sort on heading taps, like the gallery wires it.
class _DataTableCase extends StatefulWidget {
  const _DataTableCase();

  @override
  State<_DataTableCase> createState() => _DataTableCaseState();
}

class _DataTableCaseState extends State<_DataTableCase> {
  int? _sortColumn;
  bool _sortAscending = true;

  final List<(String, String, bool)> _rows = <(String, String, bool)>[
    ('Ice cream', '237', false),
    ('Frozen yoghurt', '159', true),
    ('Eclair', '262', false),
  ];

  void _sort(int column, bool ascending) {
    setState(() {
      _sortColumn = column;
      _sortAscending = ascending;
      _rows.sort((a, b) {
        final int ordering;
        if (column == 1) {
          ordering = double.parse(a.$2).compareTo(double.parse(b.$2));
        } else {
          ordering = a.$1.toLowerCase().compareTo(b.$1.toLowerCase());
        }
        return ascending ? ordering : -ordering;
      });
    });
  }

  @override
  Widget build(BuildContext context) => DataTable(
    sortColumnIndex: _sortColumn,
    sortAscending: _sortAscending,
    columns: <DataColumn>[
      DataColumn(
        label: const Text('Dessert'),
        onSort: (int column, bool ascending) => _sort(column, ascending),
      ),
      DataColumn(
        label: const Text('Calories'),
        numeric: true,
        onSort: (int column, bool ascending) => _sort(column, ascending),
      ),
    ],
    rows: <DataRow>[
      for (final (String dessert, String calories, bool selected) in _rows)
        DataRow(
          selected: selected,
          cells: <DataCell>[DataCell(Text(dessert)), DataCell(Text(calories))],
        ),
    ],
  );
}
