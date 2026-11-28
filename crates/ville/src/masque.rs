//! Masque d'occupation du sol (grille de 4 m) : où l'on peut bâtir, où passent les rues,
//! la Seine, les places et les jardins.

use pave_data::carte::{Carte, FormeCompilee};
use pave_data::geo::{self, V2};

pub const OUVERT: u8 = 1; // rue, place, jardin, eau : pas d'immeuble
pub const EAU: u8 = 2;
pub const BATI: u8 = 4; // déjà occupé par un immeuble ou un monument
pub const CHAUSSEE: u8 = 8; // bitume d'un axe (pas d'arbre)

pub const CASE: f32 = 4.0;
/// Largeur des trottoirs des axes (m).
pub const TROTTOIR: f32 = 5.5;

pub struct Masque {
    pub min: V2,
    pub nx: usize,
    pub ny: usize,
    pub cases: Vec<u8>,
}

impl Masque {
    pub fn new(c: &Carte) -> Self {
        let nx = ((c.max[0] - c.min[0]) / CASE) as usize + 1;
        let ny = ((c.max[1] - c.min[1]) / CASE) as usize + 1;
        Masque {
            min: c.min,
            nx,
            ny,
            cases: vec![0; nx * ny],
        }
    }

    #[inline]
    fn indice(&self, p: V2) -> Option<usize> {
        let i = ((p[0] - self.min[0]) / CASE).floor();
        let j = ((p[1] - self.min[1]) / CASE).floor();
        if i < 0.0 || j < 0.0 || i >= self.nx as f32 || j >= self.ny as f32 {
            return None;
        }
        Some(j as usize * self.nx + i as usize)
    }

    /// Drapeaux de la case qui contient `p` (hors carte : ouvert).
    #[inline]
    pub fn lire(&self, p: V2) -> u8 {
        self.indice(p).map_or(OUVERT, |k| self.cases[k])
    }

    #[inline]
    pub fn ouvert(&self, p: V2) -> bool {
        self.lire(p) & OUVERT != 0
    }

    /// Marque toutes les cases dont le centre vérifie `dedans`, dans la boîte `[a, b]`.
    pub fn marquer_si(&mut self, a: V2, b: V2, drapeau: u8, dedans: impl Fn(V2) -> bool) {
        let i0 = (((a[0] - self.min[0]) / CASE).floor().max(0.0)) as usize;
        let j0 = (((a[1] - self.min[1]) / CASE).floor().max(0.0)) as usize;
        let i1 = ((((b[0] - self.min[0]) / CASE).ceil()) as usize).min(self.nx);
        let j1 = ((((b[1] - self.min[1]) / CASE).ceil()) as usize).min(self.ny);
        for j in j0..j1 {
            for i in i0..i1 {
                let p = [
                    self.min[0] + (i as f32 + 0.5) * CASE,
                    self.min[1] + (j as f32 + 0.5) * CASE,
                ];
                if dedans(p) {
                    self.cases[j * self.nx + i] |= drapeau;
                }
            }
        }
    }

    pub fn marquer_polyligne(&mut self, pts: &[V2], demi: f32, drapeau: u8) {
        for s in pts.windows(2) {
            let (a, b) = (s[0], s[1]);
            let lo = [a[0].min(b[0]) - demi, a[1].min(b[1]) - demi];
            let hi = [a[0].max(b[0]) + demi, a[1].max(b[1]) + demi];
            self.marquer_si(lo, hi, drapeau, |p| geo::dist_segment(p, a, b).0 <= demi);
        }
    }

    pub fn marquer_forme(&mut self, centre: V2, forme: &FormeCompilee, marge: f32, drapeau: u8) {
        let r = match *forme {
            FormeCompilee::Cercle { rayon } => rayon,
            FormeCompilee::Rect { demi, .. } => geo::len(demi),
        } + marge;
        self.marquer_si(
            [centre[0] - r, centre[1] - r],
            [centre[0] + r, centre[1] + r],
            drapeau,
            |p| forme.contient(geo::sub(p, centre), marge),
        );
    }

    /// Rectangle orienté (centre, demi-dimensions, direction de l'axe local x).
    pub fn marquer_rect(&mut self, c: V2, demi: V2, dir: V2, drapeau: u8) {
        let r = geo::len(demi);
        self.marquer_si([c[0] - r, c[1] - r], [c[0] + r, c[1] + r], drapeau, |p| {
            let d = geo::sub(p, c);
            geo::dot(d, dir).abs() <= demi[0] && geo::dot(d, geo::perp(dir)).abs() <= demi[1]
        });
    }

    /// Le rectangle orienté est-il entièrement libre (aucun drapeau de `interdit`) ?
    /// Teste le centre, les coins et les milieux des côtés.
    pub fn rect_libre(&self, c: V2, demi: V2, dir: V2, interdit: u8) -> bool {
        let (ax, ay) = (geo::mul(dir, demi[0]), geo::mul(geo::perp(dir), demi[1]));
        for (kx, ky) in [
            (0.0, 0.0),
            (1.0, 1.0),
            (1.0, -1.0),
            (-1.0, 1.0),
            (-1.0, -1.0),
            (1.0, 0.0),
            (-1.0, 0.0),
            (0.0, 1.0),
            (0.0, -1.0),
        ] {
            let p = geo::add(
                c,
                geo::add(geo::mul(ax, kx * 0.92), geo::mul(ay, ky * 0.92)),
            );
            if self.lire(p) & interdit != 0 {
                return false;
            }
        }
        true
    }

    /// Marque rues, places, jardins et Seine à partir de la carte.
    pub fn marquer_carte(&mut self, c: &Carte) {
        let s = &c.seine;
        self.marquer_polyligne(&s.points, s.largeur / 2.0, OUVERT | EAU);
        for a in &c.axes {
            self.marquer_polyligne(&a.points, a.largeur / 2.0, OUVERT);
            self.marquer_polyligne(&a.points, (a.largeur / 2.0 - TROTTOIR).max(2.0), CHAUSSEE);
        }
        for l in &c.lieux {
            if let Some(p) = &l.place {
                self.marquer_forme(p.pos, &p.forme, 6.0, OUVERT);
            }
        }
        for p in &c.parcs {
            let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
            for q in &p.points {
                lo = [lo[0].min(q[0]), lo[1].min(q[1])];
                hi = [hi[0].max(q[0]), hi[1].max(q[1])];
            }
            let pts = p.points.clone();
            self.marquer_si(lo, hi, OUVERT, |q| geo::dans_convexe(q, &pts));
        }
    }
}
