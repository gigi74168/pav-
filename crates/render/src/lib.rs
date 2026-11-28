//! # pave-render
//!
//! Rendu WebGL2 direct via `web-sys` (choix mesuré : ≈ 16 Ko brotli contre ≈ 533 Ko pour
//! wgpu, et ~4× moins de CPU par image). Vue inclinée façon « maquette » : sol coloré,
//! immeubles instanciés (un seul gabarit, façades dessinées dans le shader), ombres
//! projetées, arbres, monuments low-poly, brume et cycle jour/soir.
//!
//! Tout est pré-alloué : aucune allocation par image.

pub mod calque;
mod camera;
mod gl;
mod lumiere;
mod shaders;

pub use calque::{OptionsCalque, SommetCalque};
pub use camera::{Camera, Frustum};

/// Bornes de distance de la caméra (min, max), en mètres.
pub fn camera_limites() -> (f32, f32) {
    (camera::DISTANCE_MIN, camera::DISTANCE_MAX)
}
pub use gl::{ErreurRendu, Qualite, Renderer, Stats};
pub use lumiere::Lumiere;

/// Couleur RGBA 8 bits empaquetée comme attendue par le GPU (ordre mémoire r, g, b, a).
#[inline]
pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> u32 {
    u32::from_le_bytes([r, g, b, a])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordre_des_octets_de_couleur() {
        assert_eq!(rgba(1, 2, 3, 4).to_le_bytes(), [1, 2, 3, 4]);
    }
}
