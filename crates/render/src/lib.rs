//! # pave-render
//!
//! Rendu WebGL2 direct via `web-sys` (choix mesuré à l'étape 0 : ≈ 16 Ko brotli contre
//! ≈ 533 Ko pour wgpu, et ~4× moins de CPU par image). Tout est instancié : un appel de
//! dessin par type d'objet, quel que soit le nombre d'agents.
//!
//! Les tampons d'instances sont pré-alloués : aucune allocation par image.

mod gl;
mod shaders;

pub use gl::{ErreurRendu, Renderer};

/// Vue caméra 2D (étape 1) : transforme les coordonnées monde (mètres) en coordonnées écran.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    /// Centre de la vue, en mètres.
    pub cx: f32,
    pub cy: f32,
    /// Mètres visibles sur la hauteur de l'écran.
    pub span: f32,
}

impl Camera {
    /// Cadre un rectangle monde `w × h` dans un écran de rapport `aspect` (largeur/hauteur).
    pub fn fit(w: f32, h: f32, aspect: f32) -> Self {
        let span = if w / h > aspect { w / aspect } else { h } * 1.05;
        Camera {
            cx: w * 0.5,
            cy: h * 0.5,
            span,
        }
    }

    /// Paramètres du shader : échelle x, y puis décalage x, y (monde → coordonnées de découpe).
    pub fn uniform(&self, aspect: f32) -> [f32; 4] {
        let sy = 2.0 / self.span;
        let sx = sy / aspect;
        // y monde vers le bas de l'écran (nord en haut une fois la carte orientée).
        [sx, -sy, -self.cx * sx, self.cy * sy]
    }
}

/// Couleur RGBA 8 bits empaquetée comme attendue par le GPU (ordre mémoire r, g, b, a).
#[inline]
pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> u32 {
    u32::from_le_bytes([r, g, b, a])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_camera_cadre_le_monde() {
        let cam = Camera::fit(400.0, 250.0, 16.0 / 9.0);
        let u = cam.uniform(16.0 / 9.0);
        // Coin haut-gauche du monde (0,0) doit être dans l'écran [-1, 1].
        let (x, y) = (0.0 * u[0] + u[2], 0.0 * u[1] + u[3]);
        assert!((-1.0..=1.0).contains(&x) && (-1.0..=1.0).contains(&y));
        let (x, y) = (400.0 * u[0] + u[2], 250.0 * u[1] + u[3]);
        assert!((-1.0..=1.0).contains(&x) && (-1.0..=1.0).contains(&y));
    }

    #[test]
    fn ordre_des_octets_de_couleur() {
        assert_eq!(rgba(1, 2, 3, 4).to_le_bytes(), [1, 2, 3, 4]);
    }
}
