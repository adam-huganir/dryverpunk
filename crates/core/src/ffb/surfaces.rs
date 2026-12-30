//! Per-surface road texture floors (`0..=1` of the road cue's full scale).
//!
//! Every entry comes from the game's `base\physics\physicsmaterials.physmatlib`
//! (`default_material` plus all 83 named materials), stored without the `.physmat` suffix.
//! Materials not listed here (for example from a mod) fall back to [`SURFACE_UNKNOWN`] and are
//! recorded to the triage file.

/// Fallback texture floor for a non-empty surface name not in [`SURFACES`].
pub const SURFACE_UNKNOWN: f32 = 0.2;

/// Complete table of Cyberpunk 2077 physics materials and their steady road texture floor (`0..=1`).
pub const SURFACES: [(&str, f32); 84] = [
    // Smooth roads and wet or slick surfaces.
    ("asphalt", 0.08),
    ("concrete", 0.1),
    ("concrete_water_puddles", 0.12),
    ("default_material", 0.08),
    ("metal_road", 0.3),
    ("oil_spill", 0.05),
    ("plastic_road", 0.1),
    ("tarmac", 0.08),
    ("water", 0.15),
    // Off-road, loose ground and masonry.
    ("brick", 0.35),
    ("dirt", 0.45),
    ("grass", 0.35),
    ("leaves", 0.25),
    ("leaves_semitransparent", 0.25),
    ("leaves_stealth", 0.25),
    ("mud", 0.5),
    ("sand", 0.55),
    ("stone", 0.4),
    // Indoor floors, soft materials and debris.
    ("cardboard", 0.2),
    ("carpet", 0.12),
    ("carpet_techpiercable", 0.12),
    ("ceramic", 0.15),
    ("fabrics", 0.1),
    ("food", 0.1),
    ("furniture_leather", 0.1),
    ("furniture_upholstery", 0.1),
    ("leather", 0.1),
    ("linoleum", 0.08),
    ("paper", 0.15),
    ("plaster", 0.2),
    ("plastic", 0.2),
    ("plastic_electronics", 0.2),
    ("rubber", 0.1),
    ("tiles", 0.15),
    ("trash", 0.2),
    ("trash_bag", 0.2),
    // Wood and foliage structures.
    ("wood", 0.25),
    ("wood_bamboo_poles", 0.3),
    ("wood_crown", 0.25),
    ("wood_hedge", 0.3),
    ("wood_player_npc_semitransparent", 0.25),
    ("wood_tree", 0.3),
    // Glass and neon.
    ("glass", 0.12),
    ("glass_bulletproof", 0.12),
    ("glass_dst", 0.15),
    ("glass_electronics", 0.15),
    ("glass_opaque", 0.12),
    ("glass_semitransparent", 0.12),
    ("neon", 0.15),
    ("plexiglass", 0.12),
    // Metal structures.
    ("metal", 0.25),
    ("metal_catwalk", 0.5),
    ("metal_heavypiercable", 0.25),
    ("metal_hollow", 0.25),
    ("metal_painted", 0.25),
    ("metal_pipe_steam", 0.25),
    ("metal_pipe_water", 0.25),
    ("metal_ricochet", 0.25),
    ("metal_semitransparent", 0.25),
    ("metal_techpiercable", 0.25),
    ("metal_transparent", 0.25),
    // Vehicle parts (driving over other cars).
    ("glass_car", 0.15),
    ("metal_car", 0.3),
    ("metal_car_electronics", 0.3),
    ("metal_car_pipe_steam", 0.3),
    ("metal_car_pipe_water", 0.3),
    ("metal_car_ricochet", 0.3),
    ("plastic_car", 0.2),
    ("plastic_car_electronics", 0.2),
    ("tire_car", 0.15),
    ("upholstery_car", 0.1),
    ("vehicle_chassis", 0.3),
    // Characters and organic materials: impact cues cover them.
    ("character_armor", 0.0),
    ("character_cyberflesh", 0.0),
    ("character_flesh", 0.0),
    ("character_flesh_head", 0.0),
    ("character_metal", 0.0),
    ("character_vr", 0.0),
    ("cyberware_flesh", 0.0),
    ("cyberware_metal", 0.0),
    ("cyberware_metal_head", 0.0),
    ("flesh", 0.0),
    ("meat", 0.0),
    ("meatbag", 0.0),
];

/// A surface material's texture floor from [`SURFACES`], matching with or without `.physmat`.
pub(super) fn texture(name: &str) -> Option<f32> {
    let name = name.strip_suffix(".physmat").unwrap_or(name);
    SURFACES.iter().find(|(n, _)| *n == name).map(|(_, t)| *t)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn surface_table_is_unique_normalized_and_in_range() {
        let mut seen = HashSet::with_capacity(SURFACES.len());
        for (name, level) in SURFACES {
            assert!(!name.is_empty());
            assert!(
                !name.ends_with(".physmat"),
                "{name} should omit .physmat suffix"
            );
            assert!(seen.insert(name), "duplicate surface entry: {name}");
            assert!(
                (0.0..=1.0).contains(&level),
                "{name} texture floor out of range: {level}"
            );
        }
        assert_eq!(seen.len(), 84);
    }

    #[test]
    fn lookup_strips_physmat_suffix() {
        assert_eq!(texture("asphalt.physmat"), Some(0.08));
        assert_eq!(texture("tarmac.physmat"), Some(0.08));
        assert_eq!(texture("dirt"), Some(0.45));
        assert_eq!(texture("default_material.physmat"), Some(0.08));
        assert_eq!(texture("gravel.physmat"), None);
    }
}
