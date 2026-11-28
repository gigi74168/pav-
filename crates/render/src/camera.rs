//! Caméra orbitale inclinée : un point visé au sol, une distance, un cap et une inclinaison.

use glam::{Mat4, Vec3, Vec4};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Point visé au sol (m).
    pub cible: [f32; 2],
    /// Distance œil–cible (m).
    pub distance: f32,
    /// Cap en radians (0 : on regarde vers le nord).
    pub cap: f32,
    /// Inclinaison depuis la verticale en radians (0 : vue de dessus).
    pub inclinaison: f32,
}

pub const DISTANCE_MIN: f32 = 45.0;
pub const DISTANCE_MAX: f32 = 7_500.0;
pub const INCLINAISON_MAX: f32 = 1.15;
const FOV_Y: f32 = 0.70;

impl Camera {
    pub fn vue_d_ensemble(min: [f32; 2], max: [f32; 2], aspect: f32) -> Camera {
        let (w, h) = (max[0] - min[0], max[1] - min[1]);
        let span = (h * 0.85).max(w * 0.85 / aspect.max(0.3));
        Camera {
            cible: [(min[0] + max[0]) * 0.5, (min[1] + max[1]) * 0.5],
            distance: (span / (2.0 * (FOV_Y * 0.5).tan())).clamp(DISTANCE_MIN, DISTANCE_MAX),
            cap: 0.0,
            inclinaison: 0.62,
        }
    }

    pub fn borner(&mut self, min: [f32; 2], max: [f32; 2]) {
        self.distance = self.distance.clamp(DISTANCE_MIN, DISTANCE_MAX);
        self.inclinaison = self.inclinaison.clamp(0.0, INCLINAISON_MAX);
        self.cible[0] = self.cible[0].clamp(min[0], max[0]);
        self.cible[1] = self.cible[1].clamp(min[1], max[1]);
        self.cap = self.cap.rem_euclid(core::f32::consts::TAU);
    }

    pub fn oeil(&self) -> Vec3 {
        let (s, c) = self.cap.sin_cos();
        let (si, ci) = self.inclinaison.sin_cos();
        let h = self.distance * si;
        Vec3::new(
            self.cible[0] - s * h,
            self.cible[1] - c * h,
            self.distance * ci,
        )
    }

    /// Matrice vue × projection (convention OpenGL).
    pub fn vue_projection(&self, aspect: f32) -> Mat4 {
        let oeil = self.oeil();
        let (s, c) = self.cap.sin_cos();
        let haut = Vec3::new(s, c, 0.0); // « vers l'avant » au sol : stable même vue de dessus
        let vue = glam::camera::rh::view::look_at_mat4(
            oeil,
            Vec3::new(self.cible[0], self.cible[1], 0.0),
            haut,
        );
        let proche = (self.distance * 0.03).max(1.0);
        let loin = self.distance * 10.0 + 4_000.0;
        glam::camera::rh::proj::opengl::perspective(FOV_Y, aspect, proche, loin) * vue
    }

    /// Point du sol sous un point de l'écran (coordonnées normalisées −1..1, y vers le haut).
    pub fn sol_sous(&self, vp_inv: &Mat4, nx: f32, ny: f32) -> Option<[f32; 2]> {
        let a = *vp_inv * Vec4::new(nx, ny, -1.0, 1.0);
        let b = *vp_inv * Vec4::new(nx, ny, 1.0, 1.0);
        let (a, b) = (a.truncate() / a.w, b.truncate() / b.w);
        let d = b - a;
        if d.z >= -1e-6 {
            return None; // rayon qui ne descend pas vers le sol (au-dessus de l'horizon)
        }
        let t = -a.z / d.z;
        let p = a + d * t;
        Some([p.x, p.y])
    }
}

/// Pyramide de vision pour le découpage des tuiles.
pub struct Frustum {
    plans: [Vec4; 6],
}

impl Frustum {
    pub fn depuis(vp: &Mat4) -> Frustum {
        let (r0, r1, r2, r3) = (vp.row(0), vp.row(1), vp.row(2), vp.row(3));
        let n = |p: Vec4| p / p.truncate().length();
        Frustum {
            plans: [
                n(r3 + r0),
                n(r3 - r0),
                n(r3 + r1),
                n(r3 - r1),
                n(r3 + r2),
                n(r3 - r2),
            ],
        }
    }

    /// La boîte alignée [min, max] est-elle (au moins en partie) visible ?
    pub fn boite_visible(&self, min: Vec3, max: Vec3) -> bool {
        self.plans.iter().all(|p| {
            let v = Vec3::new(
                if p.x >= 0.0 { max.x } else { min.x },
                if p.y >= 0.0 { max.y } else { min.y },
                if p.z >= 0.0 { max.z } else { min.z },
            );
            p.truncate().dot(v) + p.w >= 0.0
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_point_vise_est_au_centre_de_l_ecran() {
        let cam = Camera {
            cible: [100.0, 200.0],
            distance: 800.0,
            cap: 0.7,
            inclinaison: 0.6,
        };
        let vp = cam.vue_projection(1.6);
        let p = vp * Vec4::new(100.0, 200.0, 0.0, 1.0);
        assert!((p.x / p.w).abs() < 1e-4 && (p.y / p.w).abs() < 1e-4);
        let sol = cam.sol_sous(&vp.inverse(), 0.0, 0.0).unwrap();
        assert!((sol[0] - 100.0).abs() < 0.05 && (sol[1] - 200.0).abs() < 0.05);
    }

    #[test]
    fn vue_de_dessus_stable() {
        let cam = Camera {
            cible: [0.0, 0.0],
            distance: 500.0,
            cap: 0.0,
            inclinaison: 0.0,
        };
        let vp = cam.vue_projection(1.0);
        assert!(vp.is_finite());
        // Le nord est en haut de l'écran.
        let p = vp * Vec4::new(0.0, 50.0, 0.0, 1.0);
        assert!(p.y / p.w > 0.0);
    }

    #[test]
    fn decoupage() {
        let cam = Camera {
            cible: [0.0, 0.0],
            distance: 500.0,
            cap: 0.0,
            inclinaison: 0.5,
        };
        let f = Frustum::depuis(&cam.vue_projection(1.5));
        assert!(f.boite_visible(Vec3::new(-10.0, -10.0, 0.0), Vec3::new(10.0, 10.0, 20.0)));
        assert!(!f.boite_visible(
            Vec3::new(5000.0, 5000.0, 0.0),
            Vec3::new(5100.0, 5100.0, 20.0)
        ));
    }
}
