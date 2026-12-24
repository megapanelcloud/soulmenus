# SoulMenus

[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue)](LICENSE)

GUI menus from YAML files for [Soulshale](https://soulshale.org) servers: items with
placeholders, requirements to open, see and click, and click actions.

SoulMenus is a native Soulshale plugin written in Rust. It is a new implementation that reads the
menu files of [DeluxeMenus](https://github.com/HelpChat/DeluxeMenus); it shares no code with it and
is not affiliated with its authors. What differs is listed in [docs/MIGRATING.md](docs/MIGRATING.md).

![The example main menu, profile and shop](docs/images/menus.png)

*The example menus `/menu`, the profile and `/levelshop` on a test server.*

> [!TIP]
> **Need a Minecraft server?** Host your Soulshale server at [MegaPanel](https://megapanel.cloud/): free Soulshale package, plugins, console and backups in one panel.

Version 0.1.5, built and tested with Soulshale `0.1.0-beta.39` for Minecraft 26.4.1 (plugin API
1.0). It needs `0.1.0-beta.39` or newer.

## Features

- One YAML file per menu, with chest menus of any size and 17 other window types.
- Items with names, lore, heads, model data, enchantments, trims, banners, potions and any other
  item component. Several items can share a slot; the first one whose requirement is met is shown.
- Requirements for permissions, money, experience, items, places, cooldowns, stored values, texts,
  numbers, regular expressions and small expressions.
- 28 click actions, each with an optional delay and chance.
- Commands with arguments that open a menu, with completion.
- Cooldowns and stored values per player that survive a restart.
- Placeholders of every plugin that offers them to the server, for example
  [soulshale-placeholders](https://github.com/MobilGame06/soulshale-placeholders).
- Legacy colour codes and MiniMessage.
- Messages in English and German, chosen by the language of the player's game; menu files can
  bring German texts of their own.

## Installation

1. Download `soulmenus-<version>.soul` from the
   [releases page](https://github.com/megapanelcloud/soulmenus/releases) and put it into the
   `plugins/` folder of the server. The released file is built for Linux on x86-64; for other
   platforms see [Building](#building).
2. Optional, but recommended:
   - **soulshale-placeholders** for `%player_name%`, `%player_level%`, `%server_online%` and many
     more. Without it only the placeholders of SoulMenus and of your other plugins have values;
     unknown ones are shown as they are written.
   - **soulshale-perms** (or another permission plugin) to give permissions to players who are not
     operators.
   - An economy plugin for `has money`, `[givemoney]` and `[takemoney]`.
3. Start the server. The folder `plugins/soulmenus/` gets `config.toml` and `menus/` with three
   example menus in English and German. Type `/menu` to see them. Menus that are there already are
   never overwritten.

## A first menu

Save this as `plugins/soulmenus/menus/warps.yml` and run `/soulmenus reload`:

```yaml
menu_title: '&8Warps'
open_command: warps
size: 9

items:
  spawn:
    material: COMPASS
    slot: 4
    display_name: '&aSpawn'
    lore:
      - '&7Hello %player_name%, click to go there.'
    click_commands:
      - '[close]'
      - '[console] tp %player_uuid% 0 100 0'
```

`/warps` opens it. [docs/MENUS.md](docs/MENUS.md) describes everything a menu file can hold.

## Commands

`/soulmenus` has the alias `/sm`; more can be set in `config.toml`.

| Command | What it does | Permission |
|---|---|---|
| `/soulmenus` or `/soulmenus help` | Lists the commands you may use | `soulmenus.command` |
| `/soulmenus open <menu>` | Opens a menu for you | `soulmenus.command.open` |
| `/soulmenus open <menu> <player> [arguments]` | Opens a menu for a player | `soulmenus.command.open.others` |
| `/soulmenus open <menu> <player> as <other> [arguments]` | Opens it with the placeholders of another player | `soulmenus.command.open.as` |
| `/soulmenus list [page\|all]` | Lists the menus | `soulmenus.command.list` |
| `/soulmenus refresh <menu>` | Refreshes a menu for everybody who has it open | `soulmenus.command.refresh` |
| `/soulmenus reload [menu]` | Reads the config and all menus again, or one menu | `soulmenus.command.reload` |
| `/soulmenus meta <player> list` | Shows the stored values of a player | `soulmenus.command.meta` |
| `/soulmenus meta <player> show <key>` | Shows one of them | `soulmenus.command.meta` |
| `/soulmenus meta <player> <change>` | Changes one, for example `set coins INTEGER 5` | `soulmenus.command.meta` |
| `/soulmenus execute <player> <action>` | Runs an action, for example `[message] Hi` | `soulmenus.command.execute` |

Every subcommand needs `soulmenus.command` next to its own permission, and `open.others` and
`open.as` need `soulmenus.command.open`. The console may do everything. To open a menu that has
arguments, name the player as well: `/soulmenus open shop Steve tools`.

With `as <other>` the placeholders are those of the other player, also in `[console]` commands: a
`give %player_name%` then gives to them.

The commands of a menu (`open_command`) open that menu only. For players they go before commands
of the same name of the server and of other plugins; the log says so when a menu is loaded.

## Languages

Players read the plugin's own messages in the language of their game: German for any German
locale, English for everybody else and for the console. The texts are in [lang/](lang/) and built
into the plugin. To replace one of the six messages about opening menus, set it under `[messages]`
in `config.toml`; everybody then reads your text. A config from version 0.1.3 or earlier that
still holds the old English defaults counts as unchanged.

Menu files are yours, so their texts are shown as written. A text or a list of commands can have
a twin for another language:

```yaml
size: 9
menu_title: '&8Warps'
menu_title_de: '&8Orte'
items:
  spawn:
    material: COMPASS
    slot: 4
    display_name: '&6Spawn'
    lore:
      - '&7Click to go there.'
    lore_de:
      - '&7Klicke, um dorthin zu reisen.'
```

The language is the two letters of the player's locale, so `_de` is also used for `de_at` and
`de_ch`. It works for `menu_title`, `display_name`, `lore`, `args_usage_message` and every key
that ends in `commands`. A list of commands with a twin is replaced as a whole, so keep prices and
rewards the same in both.

## Permissions

| Permission | Default | What it allows |
|---|---|---|
| `soulmenus.command` | operators | `/soulmenus` itself |
| `soulmenus.command.open`, `.open.others`, `.open.as`, `.list`, `.refresh`, `.reload`, `.meta`, `.execute` | operators | The subcommands in the table above |
| `soulmenus.menu.<menu>` | operators | Opening a menu that sets `open_permission: true` |
| `soulmenus.bypass.open` | operators | Skipping the `open_requirement` of all menus that set `enable_open_requirements_bypass_permissions: true` |
| `soulmenus.bypass.open.<menu>` | operators | The same for one menu |
| `soulmenus.placeholders.exempt` | nobody | Nobody but the console can open a menu `as` this player |

A menu without `open_permission` and `open_requirement` can be opened by everybody who types its
command. With soulshale-perms:

```
/perms group default permission set soulmenus.menu.shop true
/perms group moderator permission set soulmenus.command true
/perms group moderator permission set soulmenus.command.open.* true
```

Two of them reach far: `soulmenus.command.execute` can run `[console]` commands and so everything
the console can, and `soulmenus.command.reload` puts changed menu files into effect. Give them only
to people who may also use the console. `soulmenus.command.meta` also reads and changes what other
plugins keep with a player, when the key names their namespace.

## Placeholders

Menus can use the placeholders of every plugin. SoulMenus itself offers these, in menus and to
other plugins. With
[soulshale-placeholders](https://github.com/MobilGame06/soulshale-placeholders) installed, try one
with `/papi parse <player> %soulmenus_meta_coins_INTEGER_0%`, which answers `0` until a menu stores
`coins`.

| Placeholder | Value |
|---|---|
| `%soulmenus_is_in_menu%` | `yes` or `no` |
| `%soulmenus_opened_menu%` | The menu the player has open, or nothing |
| `%soulmenus_last_menu%` | The menu the player had open last |
| `%soulmenus_has_ephemeral_cooldown_<id>%` | `yes` while the cooldown runs, else `no` |
| `%soulmenus_ephemeral_cooldown_<id>%` | Seconds left |
| `%soulmenus_ephemeral_cooldown_millis_<id>%` | Milliseconds left |
| `%soulmenus_ephemeral_cooldown_formatted_<id>%` | Time left as `1h 2m 3s` |
| `%soulmenus_meta_<key>_<TYPE>_<default>%` | A stored value, or the default |
| `%soulmenus_meta_has_value_<key>%` | `yes` if there is a value; `_<TYPE>` behind the key asks for a type |

`%deluxemenus_…%` means the same, unless another plugin provides it or
`placeholders.deluxemenus_names` is off.

Some values of soulshale-placeholders, such as `%player_level%`, are updated at intervals and can be
a moment old. That is fine to show; to check something at a click, use a requirement such as
`has exp`, which asks the server.

## Configuration

`plugins/soulmenus/config.toml`; `/soulmenus reload` applies changes.

| Key | Default | Meaning |
|---|---|---|
| `general.debug` | `false` | Log clicks, requirements and actions |
| `text.format` | `"auto"` | `auto`: MiniMessage for texts with a MiniMessage tag, legacy codes for others. `legacy` and `minimessage` fix one of them |
| `text.suppress_default_italics` | `true` | Names and lore are not italic unless the text says so |
| `clicks.cooldown_ms` | `75` | Clicks sooner after the last one are ignored |
| `clicks.shift_cooldown_ms` | `200` | The same for shift clicks |
| `cooldowns.max_seconds` | `-1` | Longest cooldown `[ephemeralcooldown]` can start; `-1` for no limit |
| `commands.aliases` | `"sm"` | More names for `/soulmenus`, separated by commas. Needs a restart |
| `commands.list_page_size` | `10` | Menus on a page of `/soulmenus list` |
| `permissions.give_command`, `permissions.take_command` | empty | Console commands of `[givepermission]` and `[takepermission]`, with `{player}`, `{uuid}` and `{permission}`. Empty: soulshale-perms if installed, else a grant that lasts until the player leaves |
| `placeholders.deluxemenus_names` | `true` | Answer `%deluxemenus_…%`, too |
| `messages.*` | not set | Your own text for a message, in MiniMessage format; an empty text sends nothing. See [Languages](#languages) |

Running cooldowns are written to `cooldowns.txt` shortly after they change. Stored values belong to
the player data of the server.

## Safety of menus

- **Check at the click.** A `view_requirement` only decides what is shown. Prices and permissions
  belong into the `click_requirement`, which is checked at every click.
- **Take first, then give.** Put `[takemoney]`, `[takeexp]` or `[takeitem]` before the goods: when
  the player cannot pay, the rest of the list does not run. Do not take a price with a console
  command such as `clear`, which runs a tick later.
- **UUIDs in console commands.** Use `%player_uuid%`, not `%player_name%`: on a server without
  online mode a player can be called `@a`, which a command reads as every player. `give` and other commands for
  players only do not take a UUID; write `execute as %player_uuid% run give @s diamond`.
- **Mutes do not reach menus.** A `[player]` command runs without the server seeing it typed, so
  `[player] me ...` or `[player] msg ...` in a menu gets past the mute of
  [SoulBans](https://github.com/megapanelcloud/soulbans) and of other chat plugins. Do not put
  commands that write to others with text of the player into a menu.
- **Nothing leaves a menu.** Clicks, drags and the recipe book are blocked while a menu is open.
  Enchanting, stonecutter, loom and beacon windows take no levels, lapis or items either: an
  enchanting menu shows no offers, and nothing can be selected or confirmed.
- **Texts of players stay texts.** The values of placeholders and arguments are never read as
  placeholders, expressions, click events or further commands.
- **Mind arguments in commands.** In `[console] give %player_name% {item}` the player writes the rest
  of the command. Check arguments with requirements first, see
  [Arguments](docs/MENUS.md#arguments).
- **A mistake closes.** A requirement that cannot be read or answered counts as not met, and a list
  with a command that cannot be read runs nothing.

## Building

Rust 1.99 is needed (`rust-toolchain.toml` picks it).

```
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
scripts/package.sh
```

The script builds the plugin for your own platform and writes `dist/soulmenus-<version>.soul` and
`dist/SHA256SUMS`. The package runs on that platform only; on Linux the server needs a glibc at least
as new as the one the plugin was built with uses (2.34 on Ubuntu 22.04).

## License

SoulMenus is licensed under the [Apache License 2.0](LICENSE). The licences of the libraries
compiled into it are in [THIRD_PARTY_LICENSES](THIRD_PARTY_LICENSES); the `.soul` package also
carries the notices of the Rust standard library. The MegaPanel name and logo are not covered by
the Apache-2.0 license.

---
Made by [MegaPanel](https://megapanel.cloud/) · Host your Soulshale server now at [megapanel.cloud](https://megapanel.cloud/)

Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.
