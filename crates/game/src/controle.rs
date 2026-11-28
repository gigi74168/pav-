//! Contrôle de la caméra : souris, tactile (glisser, pincer, tourner à deux doigts) et clavier.
//! Les touches sont repérées par leur position physique (`KeyboardEvent.code`) : ZQSD sur AZERTY
//! et WASD sur QWERTY tombent sous les mêmes doigts.

use glam::Mat4;
use pave_render::Camera;

pub const T_AVANT: u32 = 1;
pub const T_ARRIERE: u32 = 2;
pub const T_GAUCHE: u32 = 4;
pub const T_DROITE: u32 = 8;
pub const T_TOURNE_G: u32 = 16;
pub const T_TOURNE_D: u32 = 32;
pub const T_INCLINE: u32 = 64;
pub const T_REDRESSE: u32 = 128;
pub const T_ZOOM_AV: u32 = 256;
pub const T_ZOOM_AR: u32 = 512;

pub fn touche(code: &str) -> u32 {
    match code {
        "KeyW" | "ArrowUp" => T_AVANT,
        "KeyS" | "ArrowDown" => T_ARRIERE,
        "KeyA" | "ArrowLeft" => T_GAUCHE,
        "KeyD" | "ArrowRight" => T_DROITE,
        "KeyQ" => T_TOURNE_G,
        "KeyE" => T_TOURNE_D,
        "KeyR" | "PageUp" => T_INCLINE,
        "KeyF" | "PageDown" => T_REDRESSE,
        "Equal" | "NumpadAdd" => T_ZOOM_AV,
        "Minus" | "Digit6" | "NumpadSubtract" => T_ZOOM_AR,
        _ => 0,
    }
}

#[derive(Clone, Copy, Debug)]
enum Geste {
    Aucun,
    /// Glisser : le point du sol saisi reste sous le doigt / la souris.
    Glisser {
        ancre: [f32; 2],
    },
    /// Bouton droit : tourner et incliner.
    Orbite,
    /// Deux doigts : pincer (zoom), tourner, glisser.
    Pincer {
        d0: f32,
        a0: f32,
        cam0: Camera,
        ancre: [f32; 2],
    },
}

#[derive(Clone, Copy)]
struct Pointeur {
    id: i32,
    x: f32,
    y: f32,
}

pub struct Controle {
    pointeurs: [Option<Pointeur>; 2],
    geste: Geste,
    pub touches: u32,
    /// Taille de l'écran en pixels CSS.
    pub ecran: [f32; 2],
}

impl Controle {
    pub fn new() -> Self {
        Controle {
            pointeurs: [None; 2],
            geste: Geste::Aucun,
            touches: 0,
            ecran: [1.0, 1.0],
        }
    }

    fn ndc(&self, x: f32, y: f32) -> (f32, f32) {
        (x / self.ecran[0] * 2.0 - 1.0, 1.0 - y / self.ecran[1] * 2.0)
    }

    fn sol(&self, cam: &Camera, x: f32, y: f32) -> Option<[f32; 2]> {
        let vp: Mat4 = cam.vue_projection(self.ecran[0] / self.ecran[1]);
        let (nx, ny) = self.ndc(x, y);
        cam.sol_sous(&vp.inverse(), nx, ny)
    }

    fn actifs(&self) -> usize {
        self.pointeurs.iter().filter(|p| p.is_some()).count()
    }

    fn deux(&self) -> Option<(Pointeur, Pointeur)> {
        match self.pointeurs {
            [Some(a), Some(b)] => Some((a, b)),
            _ => None,
        }
    }

    fn demarrer_geste(&mut self, cam: &Camera, bouton: i32) {
        self.geste = if let Some((a, b)) = self.deux() {
            let (mx, my) = ((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
            match self.sol(cam, mx, my) {
                Some(ancre) => Geste::Pincer {
                    d0: ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt().max(1.0),
                    a0: (b.y - a.y).atan2(b.x - a.x),
                    cam0: *cam,
                    ancre,
                },
                None => Geste::Aucun,
            }
        } else if let Some(p) = self.pointeurs.iter().flatten().next().copied() {
            if bouton == 2 || bouton == 1 {
                Geste::Orbite
            } else {
                self.sol(cam, p.x, p.y)
                    .map_or(Geste::Aucun, |ancre| Geste::Glisser { ancre })
            }
        } else {
            Geste::Aucun
        };
    }

    pub fn bas(&mut self, cam: &Camera, id: i32, x: f32, y: f32, bouton: i32) {
        if let Some(slot) = self.pointeurs.iter_mut().find(|p| p.is_none()) {
            *slot = Some(Pointeur { id, x, y });
        }
        self.demarrer_geste(cam, bouton);
    }

    pub fn haut(&mut self, cam: &Camera, id: i32) {
        for p in self.pointeurs.iter_mut() {
            if p.is_some_and(|q| q.id == id) {
                *p = None;
            }
        }
        if self.actifs() > 0 {
            self.demarrer_geste(cam, 0);
        } else {
            self.geste = Geste::Aucun;
        }
    }

    pub fn bouge(&mut self, cam: &mut Camera, id: i32, x: f32, y: f32) {
        let mut ancien = None;
        for p in self.pointeurs.iter_mut().flatten() {
            if p.id == id {
                ancien = Some((p.x, p.y));
                p.x = x;
                p.y = y;
            }
        }
        let Some((ax, ay)) = ancien else { return };
        match self.geste {
            Geste::Aucun => {}
            Geste::Glisser { ancre } => {
                if let Some(s) = self.sol(cam, x, y) {
                    cam.cible[0] += ancre[0] - s[0];
                    cam.cible[1] += ancre[1] - s[1];
                }
            }
            Geste::Orbite => {
                cam.cap += (x - ax) * 0.006;
                cam.inclinaison -= (y - ay) * 0.004;
            }
            Geste::Pincer {
                d0,
                a0,
                cam0,
                ancre,
            } => {
                if let Some((a, b)) = self.deux() {
                    let d = ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt().max(1.0);
                    let ang = (b.y - a.y).atan2(b.x - a.x);
                    cam.distance = cam0.distance * d0 / d;
                    cam.cap = cam0.cap - (ang - a0);
                    let (mx, my) = ((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
                    if let Some(s) = self.sol(cam, mx, my) {
                        cam.cible[0] += ancre[0] - s[0];
                        cam.cible[1] += ancre[1] - s[1];
                    }
                }
            }
        }
    }

    /// Molette : zoom vers le point sous la souris.
    pub fn molette(&self, cam: &mut Camera, dy: f32, x: f32, y: f32) {
        let avant = self.sol(cam, x, y);
        cam.distance *= (dy * 0.0015).clamp(-0.5, 0.5).exp();
        cam.distance = cam.distance.clamp(
            pave_render::camera_limites().0,
            pave_render::camera_limites().1,
        );
        if let (Some(a), Some(b)) = (avant, self.sol(cam, x, y)) {
            cam.cible[0] += a[0] - b[0];
            cam.cible[1] += a[1] - b[1];
        }
    }

    /// Déplacements au clavier (dt en secondes).
    pub fn clavier(&self, cam: &mut Camera, dt: f32) {
        let t = self.touches;
        if t == 0 {
            return;
        }
        let v = cam.distance * 0.9 * dt;
        let (s, c) = cam.cap.sin_cos();
        let (av, dr) = ([s, c], [c, -s]);
        let mut d = [0.0f32; 2];
        let mut ajoute = |v2: [f32; 2], k: f32| {
            d[0] += v2[0] * k;
            d[1] += v2[1] * k;
        };
        if t & T_AVANT != 0 {
            ajoute(av, v);
        }
        if t & T_ARRIERE != 0 {
            ajoute(av, -v);
        }
        if t & T_DROITE != 0 {
            ajoute(dr, v);
        }
        if t & T_GAUCHE != 0 {
            ajoute(dr, -v);
        }
        cam.cible[0] += d[0];
        cam.cible[1] += d[1];
        if t & T_TOURNE_G != 0 {
            cam.cap -= 1.4 * dt;
        }
        if t & T_TOURNE_D != 0 {
            cam.cap += 1.4 * dt;
        }
        if t & T_INCLINE != 0 {
            cam.inclinaison += 0.8 * dt;
        }
        if t & T_REDRESSE != 0 {
            cam.inclinaison -= 0.8 * dt;
        }
        if t & T_ZOOM_AV != 0 {
            cam.distance *= (-1.5 * dt).exp();
        }
        if t & T_ZOOM_AR != 0 {
            cam.distance *= (1.5 * dt).exp();
        }
    }
}

impl Default for Controle {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glisser_garde_le_point_sous_le_doigt() {
        let mut cam = Camera {
            cible: [0.0, 0.0],
            distance: 1000.0,
            cap: 0.3,
            inclinaison: 0.6,
        };
        let mut c = Controle::new();
        c.ecran = [1000.0, 600.0];
        let avant = c.sol(&cam, 300.0, 200.0).unwrap();
        c.bas(&cam, 1, 300.0, 200.0, 0);
        for k in 1..=10 {
            c.bouge(&mut cam, 1, 300.0 + 20.0 * k as f32, 200.0 + 8.0 * k as f32);
        }
        let apres = c.sol(&cam, 500.0, 280.0).unwrap();
        assert!(
            (avant[0] - apres[0]).abs() < 1.0 && (avant[1] - apres[1]).abs() < 1.0,
            "{avant:?} {apres:?}"
        );
    }

    #[test]
    fn pincer_zoome() {
        let mut cam = Camera {
            cible: [0.0, 0.0],
            distance: 1000.0,
            cap: 0.0,
            inclinaison: 0.5,
        };
        let mut c = Controle::new();
        c.ecran = [1000.0, 600.0];
        c.bas(&cam, 1, 400.0, 300.0, 0);
        c.bas(&cam, 2, 600.0, 300.0, 0);
        c.bouge(&mut cam, 2, 800.0, 300.0);
        assert!(cam.distance < 700.0, "{}", cam.distance);
    }

    #[test]
    fn touches_azerty_et_qwerty() {
        assert_eq!(touche("KeyW"), T_AVANT);
        assert_eq!(touche("ArrowLeft"), T_GAUCHE);
        assert_eq!(touche("Space"), 0);
    }
}
