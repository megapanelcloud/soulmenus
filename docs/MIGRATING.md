# Coming from DeluxeMenus

Copy the files of `plugins/DeluxeMenus/gui_menus/` to `plugins/soulmenus/menus/` and run
`/soulmenus reload`. Every file in the folder and its subfolders is a menu; there is no list of
menus in the config. The reload lists what could not be read, with file and key.

Then look at these points.

## Works differently

| Topic | DeluxeMenus | SoulMenus |
|---|---|---|
| `register_command` | Off by default | On by default, so commands have completion. `false` still opens the menu |
| Command | `/dm` | `/soulmenus`, `/sm`; set `commands.aliases = "sm, dm, deluxemenus"` to keep the old ones |
| Permissions | `deluxemenus.*` | `soulmenus.*`, see the [README](../README.md#permissions) |
| `[takemoney]` | The next commands run in any case | A refused or invalid payment stops the rest of the list |
| Delayed payments and `[player]` commands | The rest of the list runs on | The rest of the list waits for them |
| A command that cannot be read | The others run | Nothing of its list runs |
| Requirements with mistakes | Often skipped | Never met, and reported |
| `javascript` requirement | A JavaScript engine | A small evaluator for comparisons, see [Expressions](MENUS.md#expressions). Anything else is reported and never met |
| Placeholders in `javascript` | Pasted into the script | Values. Quotes around them are fine, but not needed |
| `[refresh]`, `[openmenu]` in a `view_requirement` | Run | Skipped, since each refresh would cause the next |
| `[givepermission]`, `[takepermission]` | Vault | soulshale-perms, or the commands set in the config |
| Broken file at a reload | The menu is gone | The menu stays as it was |
| Stored values (`[meta]`) | Data of the Paper server | Data of the Soulshale server; values are not taken over |

## Not available

- **Items of other plugins:** `hdb-`, `headdb-`, `itemsadder-`, `oraxen-`, `nexo-`, `mmoitems-`,
  `craftengine-`, `executableitems-`, `executableblocks-`, `score-`, `simpleitemgenerator-`,
  `itemedit-`. They show STONE and are reported. For heads use `basehead-<value>` or
  `texture-<id>`.
- **`stack-` materials** in Bukkit's own format. Use `snbt-` instead, see
  [Materials](MENUS.md#materials).
- **`arguments_support_placeholders` and `parse_placeholders_after_arguments`:** what a player types
  never becomes a placeholder.
- **The dump to a paste site and the update checker.** SoulMenus makes no network connections.

## New

- `[takeitem]`: takes items from the inventory, all of them or none, or stops the list.
- `open_permission` for menus: `true` for `soulmenus.menu.<menu>`, or a permission of your own.
- `components` for items: any item component of the game.
- `snbt-` materials: a whole item in the format of `/give` data.
- Durations with `d` for days.
- MiniMessage in every text.
