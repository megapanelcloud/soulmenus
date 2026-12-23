# Changelog

All notable changes to this project are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [0.1.0] - Unreleased

### Added

- Menus from YAML files in the format of DeluxeMenus: 18 window types, items, priorities, view,
  click and open requirements, click actions with delay and chance, arguments, refresh and update
  intervals.
- `/soulmenus` with `open`, `list`, `refresh`, `reload`, `meta`, `execute` and `help`, each with a
  permission of its own.
- `open_permission` for menus, `components` for items and `snbt-` materials.
- The action `[takeitem]`, which takes a price in items.
- `config-version` in `config.toml`.
- Cooldowns and stored values per player, and the placeholders `%soulmenus_…%` and
  `%deluxemenus_…%`.

### Security

- While a menu is open, the recipe book does nothing: it could move items of a menu into the
  inventory.
- The buttons of a window do nothing while a menu is open: an enchanting menu could take levels.
- Values of players add no tags to texts and no SNBT to items.
- What cannot be read is refused: requirements are not met and command lists do not run.
- No list hands out goods before its delayed or refused price.
