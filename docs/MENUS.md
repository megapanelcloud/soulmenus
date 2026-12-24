# Menu files

Every `.yml` file in `plugins/soulmenus/menus/` and its subfolders is a menu. Its name is the file
name without `.yml`. `/soulmenus reload` reads all of them again, `/soulmenus reload <menu>` one. A
file with a mistake is reported in the log and to whoever reloads; if it cannot be read at all, the
menu stays as it was. Players who have a menu open that was read again see it close.

- [Menu](#menu)
- [Arguments](#arguments)
- [Items](#items)
- [Requirements](#requirements)
- [Actions](#actions)
- [Texts](#texts)

## Menu

```yaml
menu_title: '&8Shop of %player_name%'
open_command: [shop, buy]
open_permission: true
size: 27
update_interval: 2
open_commands:
  - '[sound] BLOCK_CHEST_OPEN'
items:
  online:
    material: CLOCK
    slot: 13
    update: true
    display_name: '&e%server_online% players online'
```

| Key | Default | Meaning |
|---|---|---|
| `menu_title` | File name | The title |
| `size` | `54` | Slots of a chest menu: 9, 18, 27, 36, 45 or 54 |
| `inventory_type` | `CHEST` | The window, see below |
| `open_command` | | A command or a list of commands that open the menu |
| `register_command` | `true` | Make them commands of the server, with completion. With `false` they work, but are not suggested |
| `open_permission` | `false` | `true`: players need `soulmenus.menu.<menu>`. Or a permission of your own |
| `open_requirement` | | [Requirements](#requirements) to open the menu |
| `enable_open_requirements_bypass_permissions` | `false` | Players with `soulmenus.bypass.open` or `soulmenus.bypass.open.<menu>` skip `open_requirement` |
| `args`, `args_usage_message` | | See [Arguments](#arguments) |
| `open_commands` | | [Actions](#actions) when the menu opens, before its items are chosen |
| `close_commands` | | Actions when `[close]` closes it. They do not run when the player closes it |
| `refresh` | `false` | Fill in the title and all items again at intervals |
| `refresh_interval` | `10` | Seconds between two refreshes |
| `update_interval` | `10` | Seconds between two updates of the items with `update: true` |
| `items` | | See [Items](#items) |

Players cannot take or move anything while a menu is open: clicks, drags and the recipe book do
nothing but what the menu says. The buttons of a window, such as the offers of an enchanting table,
do nothing.

Window types: `CHEST`, `DISPENSER`, `DROPPER`, `HOPPER`, `SHULKER_BOX`, `FURNACE`, `SMOKER`,
`BLAST_FURNACE`, `BREWING`, `BEACON`, `ANVIL`, `WORKBENCH`, `ENCHANTING`, `GRINDSTONE`,
`STONECUTTER`, `SMITHING`, `LOOM`, `CARTOGRAPHY`. All but `CHEST` have a fixed size.

`open_permission` does not stop `/soulmenus open` for another player or from the console;
`open_requirement` does.

An `update` is cheaper than a `refresh`: it fills in the marked items, without checking view
requirements. Intervals below a second are possible (`0.05` is every tick), but cost time for every
player who has the menu open.

## Arguments

```yaml
menu_title: '&8Report {target}'
open_command: report
args:
  target:
    requirements:
      online:
        type: is object
        input: '{target}'
        object: player
        deny_commands:
          - '[message] &c{target} is not online.'
  reason: {}
args_usage_message: '&cUse: /report <player> <reason>'
items:
  send:
    material: PAPER
    slot: 4
    display_name: '&cReport {target}'
    lore: '&7{reason}'
    click_commands:
      - '[log] %player_name% reports {target}: {reason}'
      - '[close]'
```

Without checks, a list of names is enough: `args: [target, reason]`. In all texts, `{name}` is the
value. The last argument takes the rest of the line. With too few words the menu does not open and
the player gets `args_usage_message`.

A requirement of an argument needs the same keys as any [requirement](#requirements); one that
cannot be read is never met.

What a player types is not to be trusted. Before an argument goes into `[console]`, check it with
`is object`, `string equals` or `regex matches`, with `^` and `$` around the whole pattern.

## Items

```yaml
material: DIAMOND_SWORD
slots: [0, 2-4]
priority: 1
amount: 1
display_name: '<gradient:gold:yellow>Excalibur</gradient>'
lore:
  - '&7Sharp.'
enchantments:
  - SHARPNESS;5
item_flags:
  - HIDE_ENCHANTS
view_requirement:
  requirements:
    knight:
      type: has permission
      permission: example.knight
left_click_commands:
  - '[message] &aLeft'
shift_right_click_commands:
  - '[message] &aShift and right'
```

### Place and clicks

| Key | Default | Meaning |
|---|---|---|
| `slot`, `slots` | | The slots, from 0; ranges as `0-8` |
| `priority` | `1` | Of several items for a slot, the one with the lowest number whose `view_requirement` is met is shown |
| `view_requirement` | | [Requirements](#requirements) to see the item |
| `update` | `false` | Fill in the item again every `update_interval` |
| `click_commands` | | [Actions](#actions) for every click, also with number, drop and off-hand keys |
| `left_click_commands`, `right_click_commands`, `shift_left_click_commands`, `shift_right_click_commands`, `middle_click_commands` | | Actions for one kind of click, used when there are no `click_commands`. Clients send middle clicks only in creative mode |
| `click_requirement`, `left_click_requirement`, … | | Requirements for the actions of the same name |

### Materials

| `material` | The item |
|---|---|
| `DIAMOND`, `minecraft:diamond` | An item of the game |
| `head-<player>` | The head of a player, by name or UUID |
| `basehead-<value>` | A head by its Base64 texture value |
| `texture-<id>` | A head by the id behind `textures.minecraft.net/texture/` |
| `snbt-{id:"minecraft:stone",count:1}` | A whole item with its components |
| `main_hand`, `off_hand`, `armor_helmet`, `armor_chestplate`, `armor_leggings`, `armor_boots` | What the player holds or wears |
| `water_bottle` | A bottle of water |
| `air` | Nothing; the slot stays empty |
| `placeholder-%…%`, or a placeholder alone | Any of these, from a placeholder |

An item that does not exist is shown as STONE and reported.

### Look

| Key | Meaning |
|---|---|
| `amount`, `dynamic_amount` | The number of items; `dynamic_amount` can have placeholders |
| `display_name`, `lore` | [Texts](#texts) |
| `lore_append_mode` | For items with lore of their own: `OVERRIDE` (default), `TOP`, `BOTTOM` or `IGNORE` |
| `enchantments` | List of `ENCHANTMENT;level` |
| `enchantment_glint_override` | `true` or `false`: shine or not, whatever the enchantments |
| `damage` (or `data`) | Used durability |
| `unbreakable` | `true` or `false` |
| `item_flags` | List of Bukkit's item flags, such as `HIDE_ATTRIBUTES` |
| `hide_attributes`, `hide_enchantments`, `hide_unbreakable` | `true` for the flag of that name |
| `hide_tooltip` | `true`: no tooltip at all |
| `model_data` | A number for `custom_model_data` |
| `model_data_component` | Its lists `floats`, `flags`, `strings` and `colors` |
| `item_model`, `tooltip_style` | Ids from a resource pack |
| `rarity` | `common`, `uncommon`, `rare` or `epic` |
| `trim_material`, `trim_pattern` | Armour trim; both are needed |
| `banner_meta` | List of `COLOR;PATTERN` for banners and shields |
| `base_color` | The colour of a shield |
| `potion_effects` | List of `EFFECT;ticks;amplifier` |
| `rgb` | Colour of leather armour, potions and fireworks, as `255, 128, 0` |
| `light_level` | Level of a light block |
| `nbt_string`, `nbt_byte`, `nbt_short`, `nbt_int` | Custom data as `key:value`; with an `s` at the end of the key a list of them |
| `components` | Any item component: its name and its value as SNBT |

```yaml
material: LEATHER_CHESTPLATE
rgb: '255, 128, 0'
trim_material: gold
trim_pattern: coast
nbt_ints: ['level:3', 'rank:7']
components:
  max_stack_size: '16'
  'minecraft:custom_name': '{text:"Vest",color:"red"}'
```

## Requirements

Requirements appear as `open_requirement` of a menu, `view_requirement` and `…click_requirement`
of an item, and below an argument.

```yaml
click_commands:
  - '[takemoney] 100'
  - '[console] execute as %player_uuid% run give @s diamond 1'
click_requirement:
  minimum_requirements: 1
  stop_at_success: true
  requirements:
    vip:
      type: has permission
      permission: example.vip
      optional: true
    rich:
      type: has money
      amount: 100
      optional: true
      success_commands:
        - '[message] &aYou can afford it.'
  deny_commands:
    - '[message] &cOnly for VIPs or for 100 coins.'
```

| Key | Default | Meaning |
|---|---|---|
| `requirements` | | The checks, each with a name of your choice |
| `deny_commands` | | Actions when the whole is not met |
| `minimum_requirements` | | How many checks must be met. Checks with `optional: true` may fail, all others must be met in any case |
| `stop_at_success` | `false` | Do not look at the rest once enough are met |

Each check has a `type` and may have `optional`, `success_commands` and `deny_commands`. A `!` in
front of the type turns it around: `'!has permission'`. A check that cannot be read or answered is
not met, turned around or not. A requirement without a `requirements` section, or with a
`minimum_requirements` that is no number, is never met.

| `type` | Keys | Met when |
|---|---|---|
| `has permission` | `permission` | The player has it |
| `has permissions` | `permissions`, `minimum` | The player has at least `minimum` of the list; without it, all |
| `has money` | `amount` | The player has that much; needs an economy plugin |
| `has exp` | `amount`, `level` | The player has that many points, or levels with `level: true` |
| `has item` | See below | The player carries the items |
| `has meta` | `key`, `meta_type`, `value` | The stored value is at least the number, or equals the text |
| `has ephemeral cooldown` | `id` | The cooldown runs |
| `is near` | `location` as `world,x,y,z`, `distance` | The player is that near |
| `javascript` | `expression` | The [expression](#expressions) is true |
| `string equals`, `string equals ignorecase` | `input`, `output` | The texts are equal |
| `string contains`, `string contains ignorecase` | `input`, `output` | `input` contains `output` |
| `string length` | `input`, `min`, `max` | The length is in the range |
| `regex matches` | `input`, `regex` | The pattern is found in `input`. A pattern that takes too long, or a text over 4096 bytes, is not met |
| `is object` | `input`, `object` | `input` is an `int`, a `double`, a `player` on the server or a `uuid` |
| `==`, `!=`, `<`, `<=`, `>`, `>=` | `input`, `output` | The numbers compare that way |

`has item` counts the items in the inventory that match all keys given: `material`, `amount`,
`damage`, `name`, `lore`, `model_data` and `model_data_component`. `name_contains`, `name_ignorecase`,
`lore_contains` and `lore_ignorecase` loosen the comparison, `armor` and `offhand` search those
slots, too, and `strict: true` accepts only items without a name, lore and model data that are not
asked for. With `material: AIR` it asks for a free slot.

```yaml
click_commands:
  - '[takeitem] emerald 5'
  - '[console] execute as %player_uuid% run give @s elytra 1'
click_requirement:
  requirements:
    price:
      type: has item
      material: EMERALD
      amount: 5
    room:
      type: has item
      material: AIR
```

### Expressions

```yaml
view_requirement:
  requirements:
    veteran:
      type: javascript
      expression: '%player_level% >= 30 && ("%player_name%" !== "Steve" || %player_health% > 10)'
```

Expressions know numbers, texts, `true` and `false`, brackets, `||`, `&&`, `!`, `==`, `!=`, `===`, `!==`,
`<`, `<=`, `>`, `>=`, `+`, `-`, `*`, `/` and `%`; the functions `parseInt`, `parseFloat`, `Number`,
`String`, `Boolean` and `isNaN`; and for texts `includes`, `contains`, `startsWith`, `endsWith`,
`indexOf`, `toLowerCase`, `toUpperCase`, `trim`, `equals`, `equalsIgnoreCase` and `toString`, and
`.length`. There are also `test ? yes : no` and `Math.min`, `Math.max`, `Math.floor`, `Math.ceil`,
`Math.round`, `Math.abs`, `Math.pow` and `Math.sqrt`. There are no variables, no loops and no access
to the server. An expression with a placeholder nobody knows is not met.

## Actions

Actions run in the order of the list. Each can have a delay in ticks (20 are a second) and a chance
in percent, anywhere in the line: `[message] Lucky! <delay=20> <chance=50>`.

| Action | What it does |
|---|---|
| `[message] &aHello` | A chat message to the player |
| `[minimessage] <green>Hello` | The same, always MiniMessage |
| `[json] {"text":"Hello"}` | The same as a JSON text |
| `[actionbar] &aHello` | A text above the hotbar |
| `[broadcast] &aHello` | A message to everybody |
| `[minibroadcast] <green>Hello` | The same, always MiniMessage |
| `[jsonbroadcast] {"text":"Hello"}` | The same as a JSON text; also `[broadcastjson]` |
| `[chat] Hello` | The player says it in the chat. A text that starts with `/` runs as a command of the player |
| `[player] spawn` | The player runs a command, with their own permissions; also `[commandevent]` |
| `[console] execute as %player_uuid% run give @s diamond` | The console runs a command |
| `[log] INFO %player_name% bought it` | A line in the log: `INFO`, `WARN` or `ERROR` |
| `[openmenu] shop tools` | Opens a menu, with arguments; also `[openguimenu]` |
| `[close]` | Runs the `close_commands` and closes the menu |
| `[refresh]` | Fills in the open menu again |
| `[connect] lobby` | Sends the player to another server of the proxy |
| `[sound] BLOCK_NOTE_BLOCK_PLING 1 1.5` | A sound with volume and pitch; ids such as `minecraft:block.bell.use` work, too. Also `[rawsound]` |
| `[broadcastsound] ENTITY_ENDER_DRAGON_GROWL` | A sound for everybody; also `[broadcastrawsound]` |
| `[broadcastsoundworld] BLOCK_BELL_USE` | A sound for everybody in the player's world; also `[broadcastrawsoundworld]` |
| `[givemoney] 100` | Gives money |
| `[takemoney] 100` | Takes money. If that fails, the rest of the list does not run |
| `[takeitem] emerald 5` | Takes items from the inventory, all of them or none, also named or enchanted ones of that material. If the player has too few, the rest of the list does not run |
| `[giveexp] 50` | Gives experience points, or levels with an `L`: `5L` |
| `[takeexp] 5L` | Takes experience; it does not go below 0 |
| `[givepermission] example.vip` | Gives a permission |
| `[takepermission] example.vip` | Takes it back |
| `[meta] set coins INTEGER 5` | Changes a stored value, see below |
| `[ephemeralcooldown] daily 24h` | Starts a cooldown: seconds, or a number with `s`, `m`, `h` or `d`. `0` ends it |
| `[placeholder] %example_do%` | Asks for a placeholder and drops the answer |

`[console]` commands run a moment later, in the next tick. Messages, `[refresh]`, `[openmenu]` and
`[player]` commands behind them in the list wait for that, so they already show the result. When
the player leaves, console commands, payments and cooldowns of the list still run, up to the first
`[player]` or `[chat]` that did not.

A teleport to another world takes longer than a tick. Give a `[player]` command that follows such a
teleport a delay, such as `<delay=10>`, or it runs in the world the player is leaving.

A delayed `[takemoney]`, `[takeitem]`, `[givemoney]`, `[player]` or `[chat]` holds back all that
follows it in the list: nothing is handed out before the price is paid.

Take a price with `[takemoney]`, `[takeexp]` or `[takeitem]`, not with a console command such as
`clear`: the console runs a tick later, when the player may have dropped the items.

A list with a command that cannot be read, a misspelt action for example, runs nothing at all.

Menus that open each other through `open_commands` or `deny_commands` are stopped after 8 menus.

### Stored values

`[meta]` keeps values with a player, over restarts:

- `[meta] set <key> <type> <value>` with the types `INTEGER`, `LONG`, `DOUBLE`, `STRING` and `BOOLEAN`
- `[meta] add <key> <type> <number>` and `[meta] subtract <key> <type> <number>` for numbers
- `[meta] switch <key>` turns a `BOOLEAN` around
- `[meta] remove <key>`

Keys have small letters, digits, `_`, `-`, `.` and `/`, and are kept under `soulmenus:`. A key with a
namespace of its own, such as `shop:coins`, is taken as it is: it reads and changes the data that a
plugin of that name keeps with the player. Read values with the requirement `has meta`
or the placeholder `%soulmenus_meta_<key>_<TYPE>_<default>%`.

```yaml
click_commands:
  - '[meta] add clicks INTEGER 1'
  - '[message] &7Click number %soulmenus_meta_clicks_INTEGER_0%'
```

## Texts

A text or a list of commands can have a twin for players of another language, such as `lore_de`
next to `lore`, see [Languages](../README.md#languages).

- **Legacy codes:** `&6`, `&l`, `&#ff8800`.
- **MiniMessage:** `<gold>`, `<gradient:red:blue>`, `<click:run_command:'/shop'>`. With
  `text.format = "auto"` a text with a MiniMessage tag is read as MiniMessage; legacy codes work
  next to it.
- **Placeholders:** `%namespace_name%`. One that nobody knows stays as it is written.
- **Arguments:** `{name}`.

Values may bring colours into a text, but no click events or other tags.

In YAML, put texts into single quotes, since `&`, `%`, `[`, `{` and `!` at the start mean something
there. A single quote within them is written twice: `'It''s'`.
