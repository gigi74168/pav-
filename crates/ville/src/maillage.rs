//! Petit constructeur de maillages low-poly (monuments) : boîtes, cylindres, toits, voûtes…
//! Tout en coordonnées locales (x le long de `dir`, y à gauche, z vers le haut).

use pave_data::geo::{self, V2};

/// Sommet de maillage statique (20 octets) : position, normale (i8 × 3), couleur RGBA.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SommetMaillage {
    pub pos: [f32; 3],
    pub normale: u32,
    pub couleur: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Maillage {
    pub sommets: Vec<SommetMaillage>,
    pub indices: Vec<u32>,
}

fn emballer_normale(n: [f32; 3]) -> u32 {
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-9);
    let q = |v: f32| ((v / l * 127.0).round() as i32).clamp(-127, 127) as i8 as u8;
    u32::from_le_bytes([q(n[0]), q(n[1]), q(n[2]), 0])
}

fn sous3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn croix3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Repère local d'un objet posé au sol.
#[derive(Clone, Copy)]
pub struct Repere {
    pub origine: V2,
    pub dir: V2,
    pub z: f32,
}

impl Repere {
    pub fn monde(&self, p: [f32; 3]) -> [f32; 3] {
        let d = self.dir;
        [
            self.origine[0] + d[0] * p[0] - d[1] * p[1],
            self.origine[1] + d[1] * p[0] + d[0] * p[1],
            self.z + p[2],
        ]
    }
    pub fn tourner(&self, n: [f32; 3]) -> [f32; 3] {
        let d = self.dir;
        [d[0] * n[0] - d[1] * n[1], d[1] * n[0] + d[0] * n[1], n[2]]
    }
    /// Sous-repère décalé (en coordonnées locales).
    pub fn decale(&self, dx: f32, dy: f32, dz: f32) -> Repere {
        let o = self.monde([dx, dy, 0.0]);
        Repere {
            origine: [o[0], o[1]],
            dir: self.dir,
            z: self.z + dz,
        }
    }
}

impl Maillage {
    /// Polygone plan convexe (sommets locaux dans l'ordre), orienté vers l'extérieur `n`.
    pub fn polygone(&mut self, r: &Repere, pts: &[[f32; 3]], couleur: u32) {
        if pts.len() < 3 {
            return;
        }
        let n = croix3(sous3(pts[1], pts[0]), sous3(pts[2], pts[0]));
        let nm = emballer_normale(r.tourner(n));
        let base = self.sommets.len() as u32;
        for &p in pts {
            self.sommets.push(SommetMaillage {
                pos: r.monde(p),
                normale: nm,
                couleur,
            });
        }
        for k in 1..pts.len() as u32 - 1 {
            self.indices
                .extend_from_slice(&[base, base + k, base + k + 1]);
        }
    }

    /// Quadrilatère (a, b, c, d) dans le sens trigonométrique vu de l'extérieur.
    pub fn quad(
        &mut self,
        r: &Repere,
        a: [f32; 3],
        b: [f32; 3],
        c: [f32; 3],
        d: [f32; 3],
        couleur: u32,
    ) {
        self.polygone(r, &[a, b, c, d], couleur);
    }

    /// Boîte : demi-dimensions (x, y), hauteur, base à z0. Sans face du dessous.
    pub fn boite(&mut self, r: &Repere, c: [f32; 3], demi: V2, h: f32, couleur: u32) {
        let (x0, x1, y0, y1, z0, z1) = (
            c[0] - demi[0],
            c[0] + demi[0],
            c[1] - demi[1],
            c[1] + demi[1],
            c[2],
            c[2] + h,
        );
        self.quad(
            r,
            [x0, y0, z0],
            [x1, y0, z0],
            [x1, y0, z1],
            [x0, y0, z1],
            couleur,
        ); // -y
        self.quad(
            r,
            [x1, y1, z0],
            [x0, y1, z0],
            [x0, y1, z1],
            [x1, y1, z1],
            couleur,
        ); // +y
        self.quad(
            r,
            [x0, y1, z0],
            [x0, y0, z0],
            [x0, y0, z1],
            [x0, y1, z1],
            couleur,
        ); // -x
        self.quad(
            r,
            [x1, y0, z0],
            [x1, y1, z0],
            [x1, y1, z1],
            [x1, y0, z1],
            couleur,
        ); // +x
        self.quad(
            r,
            [x0, y0, z1],
            [x1, y0, z1],
            [x1, y1, z1],
            [x0, y1, z1],
            couleur,
        ); // dessus
    }

    /// Tronc de pyramide à base carrée (obélisque, piliers).
    pub fn tronc(
        &mut self,
        r: &Repere,
        c: [f32; 3],
        demi_bas: f32,
        demi_haut: f32,
        h: f32,
        couleur: u32,
    ) {
        let (b, t, z0, z1) = (demi_bas, demi_haut, c[2], c[2] + h);
        let p = |sx: f32, sy: f32, d: f32, z: f32| [c[0] + sx * d, c[1] + sy * d, z];
        let coins = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        for k in 0..4 {
            let (a, bb) = (coins[k], coins[(k + 1) % 4]);
            self.quad(
                r,
                p(a.0, a.1, b, z0),
                p(bb.0, bb.1, b, z0),
                p(bb.0, bb.1, t, z1),
                p(a.0, a.1, t, z1),
                couleur,
            );
        }
        if t > 0.0 {
            self.quad(
                r,
                p(-1.0, -1.0, t, z1),
                p(1.0, -1.0, t, z1),
                p(1.0, 1.0, t, z1),
                p(-1.0, 1.0, t, z1),
                couleur,
            );
        }
    }

    /// Pyramide à base rectangulaire (toits de pavillon).
    pub fn pyramide(&mut self, r: &Repere, c: [f32; 3], demi: V2, h: f32, couleur: u32) {
        let s = [c[0], c[1], c[2] + h];
        let q = [
            [c[0] - demi[0], c[1] - demi[1], c[2]],
            [c[0] + demi[0], c[1] - demi[1], c[2]],
            [c[0] + demi[0], c[1] + demi[1], c[2]],
            [c[0] - demi[0], c[1] + demi[1], c[2]],
        ];
        for k in 0..4 {
            self.polygone(r, &[q[k], q[(k + 1) % 4], s], couleur);
        }
    }

    /// Toit à deux pans (faîtage le long de x) posé sur un rectangle.
    pub fn toit(&mut self, r: &Repere, c: [f32; 3], demi: V2, h: f32, couleur: u32) {
        let (x0, x1, y0, y1, z0, z1) = (
            c[0] - demi[0],
            c[0] + demi[0],
            c[1] - demi[1],
            c[1] + demi[1],
            c[2],
            c[2] + h,
        );
        self.quad(
            r,
            [x0, y0, z0],
            [x1, y0, z0],
            [x1, c[1], z1],
            [x0, c[1], z1],
            couleur,
        );
        self.quad(
            r,
            [x1, y1, z0],
            [x0, y1, z0],
            [x0, c[1], z1],
            [x1, c[1], z1],
            couleur,
        );
        self.polygone(r, &[[x0, y1, z0], [x0, y0, z0], [x0, c[1], z1]], couleur);
        self.polygone(r, &[[x1, y0, z0], [x1, y1, z0], [x1, c[1], z1]], couleur);
    }

    /// Cylindre vertical à `n` côtés, avec couvercle.
    pub fn cylindre(
        &mut self,
        r: &Repere,
        c: [f32; 3],
        rayon: f32,
        h: f32,
        n: usize,
        couleur: u32,
    ) {
        self.cone_tronque(r, c, rayon, rayon, h, n, couleur);
    }

    /// Cône tronqué vertical (rayon_haut = 0 : cône).
    #[allow(clippy::too_many_arguments)]
    pub fn cone_tronque(
        &mut self,
        r: &Repere,
        c: [f32; 3],
        r0: f32,
        r1: f32,
        h: f32,
        n: usize,
        couleur: u32,
    ) {
        let pt = |k: usize, rr: f32, z: f32| {
            let (s, co) = geo::sin_cos(k as f32 * core::f32::consts::TAU / n as f32);
            [c[0] + co * rr, c[1] + s * rr, z]
        };
        for k in 0..n {
            let (a0, b0) = (pt(k, r0, c[2]), pt(k + 1, r0, c[2]));
            let (a1, b1) = (pt(k, r1, c[2] + h), pt(k + 1, r1, c[2] + h));
            if r1 > 0.0 {
                self.quad(r, a0, b0, b1, a1, couleur);
            } else {
                self.polygone(r, &[a0, b0, a1], couleur);
            }
        }
        if r1 > 0.0 {
            let haut: Vec<[f32; 3]> = (0..n).map(|k| pt(k, r1, c[2] + h)).collect();
            self.polygone(r, &haut, couleur);
        }
    }

    /// Dôme (demi-sphère aplatie) à `n` côtés et `anneaux` étages.
    #[allow(clippy::too_many_arguments)]
    pub fn dome(
        &mut self,
        r: &Repere,
        c: [f32; 3],
        rayon: f32,
        h: f32,
        n: usize,
        anneaux: usize,
        couleur: u32,
    ) {
        for a in 0..anneaux {
            let t0 = a as f32 / anneaux as f32 * core::f32::consts::FRAC_PI_2;
            let t1 = (a + 1) as f32 / anneaux as f32 * core::f32::consts::FRAC_PI_2;
            let (s0, c0) = geo::sin_cos(t0);
            let (s1, c1) = geo::sin_cos(t1);
            self.cone_tronque(
                r,
                [c[0], c[1], c[2] + s0 * h],
                rayon * c0,
                rayon * c1,
                (s1 - s0) * h,
                n,
                couleur,
            );
        }
    }

    /// Voûte en berceau (demi-cylindre) le long de y, largeur 2·demi_x, de y0 à y1.
    #[allow(clippy::too_many_arguments)]
    pub fn voute(
        &mut self,
        r: &Repere,
        cx: f32,
        y0: f32,
        y1: f32,
        demi_x: f32,
        z0: f32,
        h: f32,
        n: usize,
        couleur: u32,
    ) {
        let pt = |k: usize| {
            let (s, c) = geo::sin_cos(k as f32 / n as f32 * core::f32::consts::PI);
            [cx + c * demi_x, z0 + s * h]
        };
        for k in 0..n {
            let (a, b) = (pt(k), pt(k + 1));
            self.quad(
                r,
                [a[0], y0, a[1]],
                [a[0], y1, a[1]],
                [b[0], y1, b[1]],
                [b[0], y0, b[1]],
                couleur,
            );
        }
        // Pignons
        let arc: Vec<V2> = (0..=n).map(pt).collect();
        let avant: Vec<[f32; 3]> = arc.iter().map(|p| [p[0], y0, p[1]]).collect();
        let arriere: Vec<[f32; 3]> = arc.iter().rev().map(|p| [p[0], y1, p[1]]).collect();
        self.polygone(r, &avant, couleur);
        self.polygone(r, &arriere, couleur);
    }
}
