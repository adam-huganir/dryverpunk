//! What each surface material is like: a roughness level (`0..=1`) for telemetry
//! ([`super::road::surface_level`]) and how strong its road texture is (`road.rs`).
//!
//! Every entry comes from the game's `base\physics\physicsmaterials.physmatlib`
//! (`default_material` plus all 83 named materials), stored without the `.physmat` suffix.
//! Materials not listed here (for example from a mod) fall back to [`SURFACE_UNKNOWN`] and
//! [`TEXTURE_UNKNOWN`] and are recorded to the triage file.

/// Roughness level and texture strength for a non-empty surface name not in [`SURFACES`].
pub(super) const SURFACE_UNKNOWN: f32 = 0.2;
pub const TEXTURE_UNKNOWN: f32 = 0.5;

/// Every Cyberpunk 2077 physics material: its roughness level and texture strength. The damper
/// force follows the ground's shape more than its material, so the texture comes from the name.
/// A strength not felt in a drive is that of the nearest material that was, else
/// [`TEXTURE_UNKNOWN`].
const SURFACES: [(&str, f32, f32); 84] = [
    // Smooth roads and wet or slick surfaces.
    ("asphalt", 0.08, 0.4),
    ("concrete", 0.1, 0.6),
    ("concrete_water_puddles", 0.12, 0.6),
    ("default_material", 0.08, 0.4),
    ("metal_road", 0.3, 0.7),
    ("oil_spill", 0.05, 0.4),
    ("plastic_road", 0.1, 0.5),
    ("tarmac", 0.08, 0.4),
    ("water", 0.15, 0.5),
    // Off-road, loose ground and masonry.
    ("brick", 0.35, 1.3),
    ("dirt", 0.45, 2.0),
    ("grass", 0.35, 2.0),
    ("leaves", 0.25, 0.5),
    ("leaves_semitransparent", 0.25, 0.5),
    ("leaves_stealth", 0.25, 0.5),
    ("mud", 0.5, 2.0),
    ("sand", 0.55, 2.0),
    ("stone", 0.4, 1.3),
    // Indoor floors, soft materials and debris.
    ("cardboard", 0.2, 0.5),
    ("carpet", 0.12, 0.5),
    ("carpet_techpiercable", 0.12, 0.5),
    ("ceramic", 0.15, 0.5),
    ("fabrics", 0.1, 0.5),
    ("food", 0.1, 0.5),
    ("furniture_leather", 0.1, 0.5),
    ("furniture_upholstery", 0.1, 0.5),
    ("leather", 0.1, 0.5),
    ("linoleum", 0.08, 0.5),
    ("paper", 0.15, 0.5),
    ("plaster", 0.2, 0.5),
    ("plastic", 0.2, 0.5),
    ("plastic_electronics", 0.2, 0.5),
    ("rubber", 0.1, 0.5),
    ("tiles", 0.15, 0.8),
    ("trash", 0.2, 0.8),
    ("trash_bag", 0.2, 0.8),
    // Wood and foliage structures.
    ("wood", 0.25, 0.5),
    ("wood_bamboo_poles", 0.3, 0.5),
    ("wood_crown", 0.25, 0.5),
    ("wood_hedge", 0.3, 0.5),
    ("wood_player_npc_semitransparent", 0.25, 0.5),
    ("wood_tree", 0.3, 0.5),
    // Glass and neon.
    ("glass", 0.12, 0.5),
    ("glass_bulletproof", 0.12, 0.5),
    ("glass_dst", 0.15, 0.5),
    ("glass_electronics", 0.15, 0.5),
    ("glass_opaque", 0.12, 0.5),
    ("glass_semitransparent", 0.12, 0.5),
    ("neon", 0.15, 0.5),
    ("plexiglass", 0.12, 0.5),
    // Metal structures.
    ("metal", 0.25, 0.7),
    ("metal_catwalk", 0.5, 1.0),
    ("metal_heavypiercable", 0.25, 0.7),
    ("metal_hollow", 0.25, 1.0),
    ("metal_painted", 0.25, 0.7),
    ("metal_pipe_steam", 0.25, 0.7),
    ("metal_pipe_water", 0.25, 0.7),
    ("metal_ricochet", 0.25, 0.7),
    ("metal_semitransparent", 0.25, 0.7),
    ("metal_techpiercable", 0.25, 0.7),
    ("metal_transparent", 0.25, 0.7),
    // Vehicle parts (driving over other cars).
    ("glass_car", 0.15, 0.5),
    ("metal_car", 0.3, 0.7),
    ("metal_car_electronics", 0.3, 0.7),
    ("metal_car_pipe_steam", 0.3, 0.7),
    ("metal_car_pipe_water", 0.3, 0.7),
    ("metal_car_ricochet", 0.3, 0.7),
    ("plastic_car", 0.2, 0.5),
    ("plastic_car_electronics", 0.2, 0.5),
    ("tire_car", 0.15, 0.5),
    ("upholstery_car", 0.1, 0.5),
    ("vehicle_chassis", 0.3, 0.5),
    // Characters and organic materials: impact cues cover them.
    ("character_armor", 0.0, 0.0),
    ("character_cyberflesh", 0.0, 0.0),
    ("character_flesh", 0.0, 0.0),
    ("character_flesh_head", 0.0, 0.0),
    ("character_metal", 0.0, 0.0),
    ("character_vr", 0.0, 0.0),
    ("cyberware_flesh", 0.0, 0.0),
    ("cyberware_metal", 0.0, 0.0),
    ("cyberware_metal_head", 0.0, 0.0),
    ("flesh", 0.0, 0.0),
    ("meat", 0.0, 0.0),
    ("meatbag", 0.0, 0.0),
];

/// A surface material's row in [`SURFACES`] (level, texture), with or without `.physmat`.
pub(super) fn surface(name: &str) -> Option<(f32, f32)> {
    let name = name.strip_suffix(".physmat").unwrap_or(name);
    SURFACES
        .iter()
        .find(|(n, ..)| *n == name)
        .map(|&(_, level, texture)| (level, texture))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn surface_table_is_unique_normalized_and_in_range() {
        let mut seen = HashSet::with_capacity(SURFACES.len());
        for (name, level, texture) in SURFACES {
            assert!(!name.is_empty());
            assert!(
                !name.ends_with(".physmat"),
                "{name} should omit .physmat suffix"
            );
            assert!(seen.insert(name), "duplicate surface entry: {name}");
            assert!(
                (0.0..=1.0).contains(&level),
                "{name} level out of range: {level}"
            );
            assert!(
                (0.0..=2.0).contains(&texture),
                "{name} texture out of range: {texture}"
            );
        }
        assert_eq!(seen.len(), 84);
    }

    #[test]
    fn lookup_strips_physmat_suffix() {
        assert_eq!(surface("asphalt.physmat"), Some((0.08, 0.4)));
        assert_eq!(surface("tarmac.physmat"), Some((0.08, 0.4)));
        assert_eq!(surface("dirt"), Some((0.45, 2.0)));
        assert_eq!(surface("default_material.physmat"), Some((0.08, 0.4)));
        assert_eq!(surface("gravel.physmat"), None);
    }
}
