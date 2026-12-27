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
};
