# Changelog

All notable changes to this project are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [0.1.5] - 2026-12-24

### Changed

- Needs Soulshale `0.1.0-beta.39` or newer.
- Enchanting, stonecutter, loom and beacon menus are protected through the events the server now
  fires for them, instead of dropping the button packets. Enchanting menus show no offers.

### Fixed

- A modified client could use up the item in the payment slot of a beacon menu.

## [0.1.4] - 2026-12-24

### Added

- German messages, chosen by the language of the player's game.
- Menu files can have texts and commands for other languages: `menu_title_de`, `display_name_de`,
  `lore_de`, `args_usage_message_de` and `..._commands_de`.
- Clickable help and list pages, and completion of the page number.

### Changed

- Messages have the prefix `SoulMenus »`. The `[messages]` section of a new `config.toml` is
  commented out; texts you wrote stay, and old defaults are replaced by the new texts.
- The example menus of a new server have a frame, a close button, tooltips that say what a click
  does and German texts, and give items by UUID. Menus you have are not touched.
- Built against Soulshale `0.1.0-beta.38`.

## [0.1.3] - 2026-12-23

### Changed

- The README says that this is not an official Minecraft product and describes the hosting offer more
  precisely. The plugin behaves as in 0.1.2.

## [0.1.2] - 2026-12-23

### Added

- The licences and notices of the libraries compiled into the plugin, in the `.soul` package:
  `THIRD_PARTY_LICENSES` and `RUST_STANDARD_LIBRARY.html`.

## [0.1.1] - 2026-12-23

### Added

- The action `[takeitem]`, which takes a price in items.
- `config-version` in `config.toml`.
- The licence: Apache-2.0.

### Changed

- A list with a command that cannot be read runs nothing; before, the other commands ran.
- A delayed payment or `[player]` command holds back the rest of its list.
- `/soulmenus reload` closes the menus that were read again and refuses a second run meanwhile.
- An `open_permission` of your own gets no default from SoulMenus any more.

### Fixed

- The recipe book could move items of a menu into the inventory.
- The buttons of an enchanting menu could take levels.
- Values of players could add tags to texts and SNBT to items.
- Requirements and settings of menus that could not be read let players through.
- Goods could be handed out before a delayed or refused price.
- Cooldowns were lost when the server crashed.
- A regular expression could hold up the thread of a world.
- A right shift click waited only as long as a plain click.
- A refresh could rename a window that was no longer the menu.
- A command shared by two menus was reported for the wrong one.

## [0.1.0] - not released

### Added

- Menus from YAML files in the format of DeluxeMenus: 18 window types, items, priorities, view,
  click and open requirements, click actions with delay and chance, arguments, refresh and update
  intervals.
- `/soulmenus` with `open`, `list`, `refresh`, `reload`, `meta`, `execute` and `help`, each with a
  permission of its own.
- `open_permission` for menus, `components` for items and `snbt-` materials.
- Cooldowns and stored values per player, and the placeholders `%soulmenus_…%` and
  `%deluxemenus_…%`.
