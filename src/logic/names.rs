//! Names as Bukkit and older versions write them, as the ones the game uses today.

/// An id with its namespace: `Diamond Sword` is `minecraft:diamond_sword`.
pub fn resource(name: &str) -> String {
    let name = name.trim().to_lowercase().replace(' ', "_");
    if name.contains(':') {
        name
    } else {
        format!("minecraft:{name}")
    }
}

/// An enchantment, also by its name of Bukkit before 1.20.5 (`DAMAGE_ALL`).
pub fn enchantment(name: &str) -> String {
    resource(match name.trim().to_ascii_uppercase().as_str() {
        "PROTECTION_ENVIRONMENTAL" => "protection",
        "PROTECTION_FIRE" => "fire_protection",
        "PROTECTION_FALL" => "feather_falling",
        "PROTECTION_EXPLOSIONS" => "blast_protection",
        "PROTECTION_PROJECTILE" => "projectile_protection",
        "OXYGEN" => "respiration",
        "WATER_WORKER" => "aqua_affinity",
        "DAMAGE_ALL" => "sharpness",
        "DAMAGE_UNDEAD" => "smite",
        "DAMAGE_ARTHROPODS" => "bane_of_arthropods",
        "LOOT_BONUS_MOBS" => "looting",
        "SWEEPING_EDGE" | "SWEEPING" => "sweeping_edge",
        "DIG_SPEED" => "efficiency",
        "DURABILITY" => "unbreaking",
        "LOOT_BONUS_BLOCKS" => "fortune",
        "ARROW_DAMAGE" => "power",
        "ARROW_KNOCKBACK" => "punch",
        "ARROW_FIRE" => "flame",
        "ARROW_INFINITE" => "infinity",
        "LUCK" => "luck_of_the_sea",
        _ => name,
    })
}

/// A status effect, also by its name of Bukkit before 1.20.5 (`SLOW`).
pub fn effect(name: &str) -> String {
    resource(match name.trim().to_ascii_uppercase().as_str() {
        "SLOW" => "slowness",
        "FAST_DIGGING" => "haste",
        "SLOW_DIGGING" => "mining_fatigue",
        "INCREASE_DAMAGE" => "strength",
        "HEAL" => "instant_health",
        "HARM" => "instant_damage",
        "JUMP" => "jump_boost",
        "CONFUSION" => "nausea",
        "DAMAGE_RESISTANCE" => "resistance",
        _ => name,
    })
}

/// A banner pattern, also by its name of Bukkit before 1.20.5 (`STRIPE_SMALL`).
pub fn pattern(name: &str) -> String {
    resource(match name.trim().to_ascii_uppercase().as_str() {
        "STRIPE_SMALL" => "small_stripes",
        "DIAGONAL_LEFT_MIRROR" => "diagonal_up_left",
        "DIAGONAL_RIGHT_MIRROR" => "diagonal_up_right",
        "CIRCLE_MIDDLE" => "circle",
        "RHOMBUS_MIDDLE" => "rhombus",
        "HALF_VERTICAL_MIRROR" => "half_vertical_right",
        "HALF_HORIZONTAL_MIRROR" => "half_horizontal_bottom",
        _ => name,
    })
}

/// The components an item flag of Bukkit hides from the tooltip; none for an unknown flag.
pub fn hidden_by(flag: &str) -> &'static [&'static str] {
    match flag.trim().to_ascii_uppercase().as_str() {
        "HIDE_ENCHANTS" => &["minecraft:enchantments"],
        "HIDE_ATTRIBUTES" => &["minecraft:attribute_modifiers"],
        "HIDE_UNBREAKABLE" => &["minecraft:unbreakable"],
        "HIDE_DESTROYS" => &["minecraft:can_break"],
        "HIDE_PLACED_ON" => &["minecraft:can_place_on"],
        "HIDE_DYE" => &["minecraft:dyed_color"],
        "HIDE_ARMOR_TRIM" => &["minecraft:trim"],
        "HIDE_STORED_ENCHANTS" => &["minecraft:stored_enchantments"],
        "HIDE_ADDITIONAL_TOOLTIP" | "HIDE_POTION_EFFECTS" => &[
            "minecraft:banner_patterns",
            "minecraft:bundle_contents",
            "minecraft:charged_projectiles",
            "minecraft:container",
            "minecraft:firework_explosion",
            "minecraft:fireworks",
            "minecraft:instrument",
            "minecraft:jukebox_playable",
            "minecraft:map_id",
            "minecraft:potion_contents",
            "minecraft:written_book_content",
        ],
        _ => &[],
    }
}

/// How sounds are looked up by Bukkit's names: `entity.player.levelup` is
/// `ENTITY_PLAYER_LEVELUP`, whose underscores do not tell where the dots were.
pub fn sound_index(sound: &str) -> String {
    sound
        .trim_start_matches("minecraft:")
        .replace('.', "_")
        .to_ascii_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_and_new_names_mean_the_same() {
        assert_eq!(resource("Diamond Sword"), "minecraft:diamond_sword");
        assert_eq!(resource("mod:Thing"), "mod:thing");
        assert_eq!(enchantment("DAMAGE_ALL"), enchantment("sharpness"));
        assert_eq!(effect("JUMP"), "minecraft:jump_boost");
        assert_eq!(pattern("CIRCLE_MIDDLE"), "minecraft:circle");
        assert_eq!(hidden_by("hide_enchants"), ["minecraft:enchantments"]);
        assert!(hidden_by("HIDE_NOTHING").is_empty());
        assert_eq!(
            sound_index("minecraft:block.note_block.pling"),
            "BLOCK_NOTE_BLOCK_PLING"
        );
    }
}
