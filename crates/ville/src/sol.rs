//! Sol de la ville en triangles colorés, dessinés dans l'ordre (le dernier recouvre).

use crate::batiments::RueSecondaire;
use crate::masque::TROTTOIR;
use crate::{SommetSol, rgba};
use pave_data::carte::{Carte, FormeCompilee};
use pave_data::geo::{self, V2};

pub const BANLIEUE: u32 = rgba(201, 194, 176, 255);
pub const BASE: u32 = rgba(223, 215, 197, 255);
pub const PARC: u32 = rgba(150, 178, 112, 255);
pub const QUAI: u32 = rgba(172, 162, 142, 255);
pub const EAU: u32 = rgba(98, 142, 166, 255);
pub const TROTTOIR_C: u32 = rgba(212, 204, 186, 255);
pub const BITUME: u32 = rgba(112, 115, 122, 255);
pub const BITUME_CLAIR: u32 = rgba(136, 137, 141, 255);
pub const PAVES: u32 = rgba(190, 180, 161, 255);

pub const MAT_UNI: u32 = 0;
pub const MAT_EAU: u32 = 1;
pub const MAT_HERBE: u32 = 2;
pub const MAT_BITUME: u32 = 3;
pub const MAT_PAVES: u32 = 4;

struct Sol(Vec<SommetSol>);

impl Sol {
    fn tri(&mut self, a: V2, b: V2, c: V2, couleur: u32, mat: u32) {
        for p in [a, b, c] {
            self.0.push(SommetSol {
                x: p[0],
                y: p[1],
                couleur,
                materiau: mat,
            });
        }
    }
    fn quad(&mut self, a: V2, b: V2, c: V2, d: V2, couleur: u32, mat: u32) {
        self.tri(a, b, c, couleur, mat);
        self.tri(a, c, d, couleur, mat);
    }
    fn rect(&mut self, lo: V2, hi: V2, couleur: u32, mat: u32) {
        self.quad(lo, [hi[0], lo[1]], hi, [lo[0], hi[1]], couleur, mat);
    }
    fn disque(&mut self, c: V2, r: f32, n: usize, couleur: u32, mat: u32) {
        let pt = |k: usize| {
            let (s, co) = geo::sin_cos(k as f32 * core::f32::consts::TAU / n as f32);
            [c[0] + co * r, c[1] + s * r]
        };
        for k in 0..n {
            self.tri(c, pt(k), pt(k + 1), couleur, mat);
        }
    }
    fn segment(&mut self, a: V2, b: V2, demi: f32, couleur: u32, mat: u32) {
        let d = geo::norm(geo::sub(b, a));
        let n = geo::mul(geo::perp(d), demi);
        self.quad(
            geo::sub(a, n),
            geo::sub(b, n),
            geo::add(b, n),
            geo::add(a, n),
            couleur,
            mat,
        );
    }
    fn polyligne(&mut self, pts: &[V2], demi: f32, couleur: u32, mat: u32) {
        for s in pts.windows(2) {
            self.segment(s[0], s[1], demi, couleur, mat);
        }
        for &p in pts {
            self.disque(p, demi, 12, couleur, mat);
        }
    }
    fn convexe(&mut self, pts: &[V2], couleur: u32, mat: u32) {
        for k in 1..pts.len() - 1 {
            self.tri(pts[0], pts[k], pts[k + 1], couleur, mat);
        }
    }
    fn forme(&mut self, c: V2, f: &FormeCompilee, couleur: u32, mat: u32) {
        match *f {
            FormeCompilee::Cercle { rayon } => self.disque(c, rayon + 6.0, 36, couleur, mat),
            FormeCompilee::Rect { demi, dir } => {
                let (a, b) = (
                    geo::mul(dir, demi[0] + 6.0),
                    geo::mul(geo::perp(dir), demi[1] + 6.0),
                );
                self.quad(
                    geo::sub(geo::sub(c, a), b),
                    geo::sub(geo::add(c, a), b),
                    geo::add(geo::add(c, a), b),
                    geo::add(geo::sub(c, a), b),
                    couleur,
                    mat,
                );
            }
        }
    }
}

pub fn generer(carte: &Carte, rues: &[RueSecondaire]) -> Vec<SommetSol> {
    let mut s = Sol(Vec::with_capacity(200_000));
    let (lo, hi) = (carte.min, carte.max);
    s.rect(
        [lo[0] - 6000.0, lo[1] - 6000.0],
        [hi[0] + 6000.0, hi[1] + 6000.0],
        BANLIEUE,
        MAT_UNI,
    );
    s.rect(lo, hi, BASE, MAT_UNI);
    for p in &carte.parcs {
        s.convexe(&p.points, PARC, MAT_HERBE);
    }
    let seine = &carte.seine;
    s.polyligne(&seine.points, seine.largeur / 2.0 + 4.0, QUAI, MAT_UNI);
    s.polyligne(&seine.points, seine.largeur / 2.0, EAU, MAT_EAU);
    for r in rues {
        s.segment(r.a, r.b, r.demi_largeur, BITUME_CLAIR, MAT_BITUME);
    }
    for a in &carte.axes {
        s.polyligne(&a.points, a.largeur / 2.0, TROTTOIR_C, MAT_UNI);
    }
    for a in &carte.axes {
        s.polyligne(
            &a.points,
            (a.largeur / 2.0 - TROTTOIR).max(2.0),
            BITUME,
            MAT_BITUME,
        );
    }
    for l in &carte.lieux {
        if let Some(p) = &l.place {
            s.forme(p.pos, &p.forme, PAVES, MAT_PAVES);
        }
    }
    s.0
}
