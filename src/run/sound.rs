//! `[sound]` and its relatives.

use soulshale_plugin::abi::players::sound_source;
use soulshale_plugin::{Player, Result, World};

use crate::logic::actions::To;
use crate::logic::names;

/// A sound by its id or by its name of Bukkit (`BLOCK_NOTE_BLOCK_PLING`).
pub(crate) fn sound_name(name: &str) -> String {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static BUKKIT: OnceLock<HashMap<String, String>> = OnceLock::new();
    let name = name.trim();
    if name.contains([':', '.']) {
        return names::resource(name);
    }
    let known = BUKKIT.get_or_init(|| {
        soulshale_plugin::registry_entries("minecraft:sound_event")
            .unwrap_or_default()
            .into_iter()
            .map(|sound| (names::sound_index(&sound), sound))
            .collect()
    });
    known
        .get(&name.to_ascii_uppercase())
        .cloned()
        .unwrap_or_else(|| names::resource(name))
}

pub(crate) fn play(player: Player, sound: &str, volume: f32, pitch: f32, to: To) -> Result<()> {
    let at = player.position()?;
    match to {
        To::Player => player.sound(sound, sound_source::MASTER, at.pos, volume, pitch)?,
        // Everybody hears it where they are.
        To::World | To::Everybody => {
            for other in Player::positions()? {
                if to == To::Everybody || World(other.world) == World(at.world) {
                    let _ = Player::new(other.player).sound(
                        sound,
                        sound_source::MASTER,
                        other.pos,
                        volume,
                        pitch,
                    );
                }
            }
        }
    }
    Ok(())
}
