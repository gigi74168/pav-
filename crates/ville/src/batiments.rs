//! Placement des immeubles haussmanniens et des arbres.
//!
//! 1. Façades continues autour des places et le long des grands axes (alignées sur la rue).
//! 2. Remplissage des quartiers : une trame de rues secondaires orientée selon les axes du
//!    quartier (Voronoï des lieux), îlots bâtis sur deux rangs, cours intérieures au centre.

use crate::masque::{BATI, CHAUSSEE, EAU, Masque, OUVERT};
use crate::{Arbre, Immeuble, STYLE_ANNEXE, hacher, hacher3, rgba, unite};
use pave_data::carte::{Carte, FormeCompilee};
use pave_data::geo::{self, V2};

/// Largeur de façade et profondeur d'un immeuble (m).
const LARG: f32 = 15.0;
const PROF: f32 = 15.0;
/// Taille d'une case de la trame des quartiers (m).
const CASE: f32 = 15.0;

/// Hauteur à la corniche : 5 niveaux (16,2 m), 6 (19,2 m, le plus courant) ou 7 (22,2 m).
fn hauteur(h: u32) -> f32 {
    let u = unite(h);
    if u < 0.12 {
        16.2
    } else if u < 0.86 {
        19.2
    } else {
        22.2
    }
}

fn style(h: u32, drapeaux: u32) -> u32 {
    let teinte = h % 6;
    let boutique = (h >> 8) % 8;
    let graine = (h >> 20) & 0xff;
    teinte | (boutique << 8) | drapeaux | (graine << 24)
}

/// Hauteur d'un immeuble dans une « série » (les voisins ont souvent la même hauteur).
fn hauteur_serie(serie: u32, individu: u32) -> f32 {
    if unite(hacher(individu ^ 0x51ed)) < 0.15 {
        hauteur(hacher(individu))
    } else {
        hauteur(serie)
    }
}

fn essayer(
    m: &mut Masque,
    out: &mut Vec<Immeuble>,
    c: V2,
    demi: V2,
    dir: V2,
    h: f32,
    st: u32,
) -> bool {
    if !m.rect_libre(c, demi, dir, OUVERT | BATI) {
        return false;
    }
    m.marquer_rect(c, geo::mul(demi, 0.75), dir, BATI);
    out.push(Immeuble {
        pos: c,
        demi,
        dir,
        hauteur: h,
        style: st,
    });
    true
}

/// Façades continues le long des deux côtés de chaque axe, avec largeurs haussmanniennes variées.
pub fn facades_des_axes(carte: &Carte, m: &mut Masque, out: &mut Vec<Immeuble>) {
    for (ia, a) in carte.axes.iter().enumerate() {
        for (cote, signe) in [(0u32, 1.0f32), (1, -1.0)] {
            let off = a.largeur / 2.0 + PROF / 2.0 + 0.8;
            let pts = geo::decaler(&a.points, off * signe);
            let mut parcouru = 0.0f32;
            for (is, s) in pts.windows(2).enumerate() {
                let v = geo::sub(s[1], s[0]);
                let lg = geo::len(v);
                if lg < 12.0 {
                    parcouru += lg;
                    continue;
                }
                let d = geo::mul(v, 1.0 / lg);
                let dir = if signe > 0.0 { d } else { geo::mul(d, -1.0) };
                let mut t = 0.0f32;
                let mut k = 0u32;
                while t + 12.0 <= lg {
                    let ind = hacher3(ia as i32 * 31 + is as i32, cote as i32, k ^ 0xabc0_0000);
                    let larg = (13.0 + 4.5 * unite(hacher(ind ^ 0x41a))).min(lg - t);
                    if larg < 11.0 {
                        break;
                    }
                    let c = geo::add(s[0], geo::mul(d, t + larg * 0.5));
                    let serie = hacher3(ia as i32, cote as i32, ((parcouru + t) / 65.0) as u32);
                    let h = hauteur_serie(serie, ind);
                    essayer(m, out, c, [larg * 0.5, PROF * 0.5], dir, h, style(ind, 0));
                    t += larg + 0.25;
                    k += 1;
                }
                parcouru += lg;
            }
        }
    }
}

/// Couronne d'immeubles autour des places (rondes ou rectangulaires).
pub fn facades_des_places(carte: &Carte, m: &mut Masque, out: &mut Vec<Immeuble>) {
    for (il, l) in carte.lieux.iter().enumerate() {
        let Some(p) = &l.place else { continue };
        let serie = hacher3(il as i32, 77, 0);
        match p.forme {
            FormeCompilee::Cercle { rayon } => {
                let r = rayon + 6.0 + PROF / 2.0 + 0.5;
                let n = ((core::f32::consts::TAU * r) / LARG).floor().max(6.0) as u32;
                let larg = core::f32::consts::TAU * r / n as f32;
                for k in 0..n {
                    let (s, c) = geo::sin_cos(k as f32 * core::f32::consts::TAU / n as f32);
                    let u = [c, s];
                    let dir = [u[1], -u[0]]; // perp(dir) = u : le dos vers l'extérieur
                    let ind = hacher3(il as i32, k as i32, 91);
                    essayer(
                        m,
                        out,
                        geo::add(p.pos, geo::mul(u, r)),
                        [larg / 2.0, PROF / 2.0],
                        dir,
                        hauteur_serie(serie, ind),
                        style(ind, 0),
                    );
                }
            }
            FormeCompilee::Rect { demi, dir } => {
                let n = geo::perp(dir);
                // (normale extérieure, tangente, demi-dimension normale, demi-dimension tangente)
                for (cote, (nrm, tan, dn, dt)) in [
                    (n, dir, demi[1], demi[0]),
                    (geo::mul(n, -1.0), geo::mul(dir, -1.0), demi[1], demi[0]),
                    (dir, geo::mul(n, -1.0), demi[0], demi[1]),
                    (geo::mul(dir, -1.0), n, demi[0], demi[1]),
                ]
                .into_iter()
                .enumerate()
                {
                    let base = geo::add(p.pos, geo::mul(nrm, dn + 6.0 + PROF / 2.0 + 0.5));
                    let fdir = [nrm[1], -nrm[0]];
                    let etendue = dt + PROF;
                    let mut t = -etendue + LARG / 2.0;
                    let mut k = 0;
                    while t <= etendue - LARG / 2.0 {
                        let ind = hacher3(il as i32, cote as i32 * 1000 + k, 93);
                        let c = geo::add(base, geo::mul(tan, t));
                        essayer(
                            m,
                            out,
                            c,
                            [LARG / 2.0, PROF / 2.0],
                            fdir,
                            hauteur_serie(serie, ind),
                            style(ind, 0),
                        );
                        t += LARG;
                        k += 1;
                    }
                }
            }
        }
    }
}

/// Segment de rue secondaire à dessiner au sol.
#[derive(Clone, Copy, Debug)]
pub struct RueSecondaire {
    pub a: V2,
    pub b: V2,
    pub demi_largeur: f32,
}

/// Grille grossière « quel lieu est le plus proche ? » (Voronoï approché).
struct Voronoi {
    min: V2,
    pas: f32,
    nx: usize,
    ny: usize,
    proprio: Vec<u16>,
}

impl Voronoi {
    fn new(carte: &Carte) -> Self {
        let pas = 40.0;
        let nx = ((carte.max[0] - carte.min[0]) / pas) as usize + 1;
        let ny = ((carte.max[1] - carte.min[1]) / pas) as usize + 1;
        let mut proprio = vec![0u16; nx * ny];
        for j in 0..ny {
            for i in 0..nx {
                let p = [
                    carte.min[0] + (i as f32 + 0.5) * pas,
                    carte.min[1] + (j as f32 + 0.5) * pas,
                ];
                let mut best = (f32::MAX, 0u16);
                for (k, l) in carte.lieux.iter().enumerate() {
                    let d = geo::sub(p, l.pos);
                    let d2 = geo::dot(d, d);
                    if d2 < best.0 {
                        best = (d2, k as u16);
                    }
                }
                proprio[j * nx + i] = best.1;
            }
        }
        Voronoi {
            min: carte.min,
            pas,
            nx,
            ny,
            proprio,
        }
    }

    #[inline]
    fn de(&self, p: V2) -> Option<u16> {
        let i = ((p[0] - self.min[0]) / self.pas).floor();
        let j = ((p[1] - self.min[1]) / self.pas).floor();
        if i < 0.0 || j < 0.0 || i >= self.nx as f32 || j >= self.ny as f32 {
            return None;
        }
        Some(self.proprio[j as usize * self.nx + i as usize])
    }
}

/// Remplit chaque quartier d'îlots haussmanniens.
pub fn quartiers(
    carte: &Carte,
    m: &mut Masque,
    out: &mut Vec<Immeuble>,
    rues: &mut Vec<RueSecondaire>,
) {
    let vor = Voronoi::new(carte);
    for (d, l) in carte.lieux.iter().enumerate() {
        let d16 = d as u16;
        let t = l.trame;
        let n = geo::perp(t);
        let h = hacher3(d as i32, 5, 0x9a1);
        let (pi, pj) = (7 + (h % 3) as i32, 6 + ((h >> 4) % 3) as i32);
        let (oi, oj) = (
            ((h >> 8) % pi as u32) as i32,
            ((h >> 12) % pj as u32) as i32,
        );

        // Étendue du quartier dans le repère de sa trame.
        let (mut i0, mut i1, mut j0, mut j1) = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
        for jj in 0..vor.ny {
            for ii in 0..vor.nx {
                if vor.proprio[jj * vor.nx + ii] != d16 {
                    continue;
                }
                let p = [
                    vor.min[0] + (ii as f32 + 0.5) * vor.pas,
                    vor.min[1] + (jj as f32 + 0.5) * vor.pas,
                ];
                let q = geo::sub(p, l.pos);
                let (u, v) = (geo::dot(q, t) / CASE, geo::dot(q, n) / CASE);
                let r = vor.pas / CASE;
                i0 = i0.min((u - r).floor() as i32);
                i1 = i1.max((u + r).ceil() as i32);
                j0 = j0.min((v - r).floor() as i32);
                j1 = j1.max((v + r).ceil() as i32);
            }
        }
        if i0 > i1 {
            continue;
        }
        let centre = |i: i32, j: i32| -> V2 {
            geo::add(
                l.pos,
                geo::add(
                    geo::mul(t, (i as f32 + 0.5) * CASE),
                    geo::mul(n, (j as f32 + 0.5) * CASE),
                ),
            )
        };
        let est_rue = |i: i32, j: i32| (i - oi).rem_euclid(pi) == 0 || (j - oj).rem_euclid(pj) == 0;
        let dans = |c: V2| -> bool {
            let a = geo::mul(t, CASE * 0.5);
            let b = geo::mul(n, CASE * 0.5);
            [
                c,
                geo::add(c, geo::add(a, b)),
                geo::add(c, geo::sub(a, b)),
                geo::sub(c, geo::add(a, b)),
                geo::sub(c, geo::sub(a, b)),
            ]
            .iter()
            .all(|&p| vor.de(p) == Some(d16))
        };
        let rue_visible = |m: &Masque, i: i32, j: i32| -> bool {
            let c = centre(i, j);
            (est_rue(i, j) && dans(c) && m.lire(c) & (BATI | EAU) == 0) || m.lire(c) & OUVERT != 0
        };

        // Rues secondaires (tronçons fusionnés le long de la trame).
        for axe in 0..2 {
            let (a_lo, a_hi, b_lo, b_hi) = if axe == 0 {
                (j0, j1, i0, i1)
            } else {
                (i0, i1, j0, j1)
            };
            for a in a_lo..=a_hi {
                let ligne = if axe == 0 {
                    (a - oj).rem_euclid(pj) == 0
                } else {
                    (a - oi).rem_euclid(pi) == 0
                };
                if !ligne {
                    continue;
                }
                let mut debut: Option<i32> = None;
                for b in b_lo..=b_hi + 1 {
                    let (i, j) = if axe == 0 { (b, a) } else { (a, b) };
                    let c = centre(i, j);
                    let ok = b <= b_hi && dans(c) && m.lire(c) & (OUVERT | BATI) == 0;
                    match (ok, debut) {
                        (true, None) => debut = Some(b),
                        (false, Some(b0)) => {
                            let (ia, ja, ib, jb) = if axe == 0 {
                                (b0, a, b - 1, a)
                            } else {
                                (a, b0, a, b - 1)
                            };
                            let dirv = if axe == 0 { t } else { n };
                            let pa = geo::sub(centre(ia, ja), geo::mul(dirv, CASE * 0.5));
                            let pb = geo::add(centre(ib, jb), geo::mul(dirv, CASE * 0.5));
                            rues.push(RueSecondaire {
                                a: pa,
                                b: pb,
                                demi_largeur: 5.0,
                            });
                            debut = None;
                        }
                        _ => {}
                    }
                }
            }
        }

        // Îlots
        for j in j0..=j1 {
            for i in i0..=i1 {
                if est_rue(i, j) {
                    continue;
                }
                let c = centre(i, j);
                if !dans(c) {
                    continue;
                }
                let ind = hacher3(i, j, 0x7700 + d as u32);
                let bloc = hacher3(
                    (i - oi).div_euclid(pi),
                    (j - oj).div_euclid(pj),
                    0x3300 + d as u32,
                );
                let demi = [CASE / 2.0, CASE / 2.0];
                // Façade sur rue : orientée pour que le dos (local +y) s'éloigne de la rue.
                let dir = if rue_visible(m, i, j - 1) {
                    Some(t)
                } else if rue_visible(m, i, j + 1) {
                    Some(geo::mul(t, -1.0))
                } else if rue_visible(m, i - 1, j) {
                    Some(geo::mul(n, -1.0))
                } else if rue_visible(m, i + 1, j) {
                    Some(n)
                } else {
                    None
                };
                if let Some(dir) = dir {
                    essayer(
                        m,
                        out,
                        c,
                        demi,
                        dir,
                        hauteur_serie(bloc, ind),
                        style(ind, 0),
                    );
                    continue;
                }
                let deuxieme_rang =
                    (-2..=2).any(|dj| (-2..=2).any(|di| rue_visible(m, i + di, j + dj)));
                if deuxieme_rang {
                    essayer(
                        m,
                        out,
                        c,
                        demi,
                        t,
                        hauteur_serie(bloc, ind) - 3.0 * (unite(ind) < 0.3) as u32 as f32,
                        style(ind, 0),
                    );
                } else if unite(hacher(ind)) < 0.3 {
                    let hh = 4.0 + 3.0 * unite(hacher(ind ^ 3));
                    essayer(
                        m,
                        out,
                        c,
                        [CASE * 0.4, CASE * 0.4],
                        t,
                        hh,
                        style(ind, STYLE_ANNEXE),
                    );
                }
            }
        }
    }
}

const VERTS: [u32; 5] = [
    rgba(98, 138, 76, 255),
    rgba(112, 150, 82, 255),
    rgba(86, 126, 70, 255),
    rgba(124, 156, 88, 255),
    rgba(104, 144, 92, 255),
];

/// Arbres d'alignement (axes) et de jardins.
pub fn arbres(carte: &Carte, m: &Masque) -> Vec<Arbre> {
    let mut out = Vec::with_capacity(16_000);
    let dans_place = |p: V2| {
        carte.lieux.iter().any(|l| {
            l.place
                .as_ref()
                .is_some_and(|pl| pl.forme.contient(geo::sub(p, pl.pos), 10.0))
        })
    };
    let planter = |p: V2, h: u32, out: &mut Vec<Arbre>| {
        out.push(Arbre {
            pos: p,
            rayon: 3.0 + 1.6 * unite(h),
            couleur: VERTS[(h % 5) as usize],
        });
    };
    for (ia, a) in carte.axes.iter().enumerate().filter(|(_, a)| a.arbres) {
        for signe in [1.0f32, -1.0] {
            let pts = geo::decaler(&a.points, (a.largeur / 2.0 - 3.0) * signe);
            for (is, s) in pts.windows(2).enumerate() {
                let v = geo::sub(s[1], s[0]);
                let lg = geo::len(v);
                let d = geo::mul(v, 1.0 / lg.max(1e-3));
                let mut t = 6.0;
                while t < lg - 6.0 {
                    let p = geo::add(s[0], geo::mul(d, t));
                    if m.lire(p) & (EAU | BATI | CHAUSSEE) == 0 && !dans_place(p) {
                        planter(
                            p,
                            hacher3(ia as i32, is as i32, t as u32 ^ (signe > 0.0) as u32),
                            &mut out,
                        );
                    }
                    t += 10.0;
                }
            }
        }
    }
    for (ip, parc) in carte.parcs.iter().enumerate() {
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for q in &parc.points {
            lo = [lo[0].min(q[0]), lo[1].min(q[1])];
            hi = [hi[0].max(q[0]), hi[1].max(q[1])];
        }
        let pas = 13.0;
        let (nx, ny) = (
            ((hi[0] - lo[0]) / pas) as i32,
            ((hi[1] - lo[1]) / pas) as i32,
        );
        for j in 0..=ny {
            for i in 0..=nx {
                let h = hacher3(i, j, 0x5a5a + ip as u32);
                if unite(h) < 0.4 {
                    continue;
                }
                let p = [
                    lo[0] + (i as f32 + unite(hacher(h)) * 0.8) * pas,
                    lo[1] + (j as f32 + unite(hacher(h ^ 9)) * 0.8) * pas,
                ];
                if geo::dans_convexe(p, &parc.points) && m.lire(p) & (EAU | BATI | CHAUSSEE) == 0 {
                    planter(p, h, &mut out);
                }
            }
        }
    }
    out
}

/// Extension géante autour de la zone jouable (horizon parisien continu sur 2,8 km dans chaque direction).
/// Ces îlots extérieurs habillent l'horizon sans jamais interférer avec la zone tactique jouable.
pub const MARGE_HORIZON: f32 = 2_800.0;

pub fn couronne_grand_paris(carte: &Carte, out: &mut Vec<Immeuble>, arbres: &mut Vec<Arbre>) {
    let (lo, hi) = (carte.min, carte.max);
    let pas = 58.0f32;
    let i0 = ((lo[0] - MARGE_HORIZON) / pas).floor() as i32;
    let i1 = ((hi[0] + MARGE_HORIZON) / pas).ceil() as i32;
    let j0 = ((lo[1] - MARGE_HORIZON) / pas).floor() as i32;
    let j1 = ((hi[1] + MARGE_HORIZON) / pas).ceil() as i32;
    for j in j0..=j1 {
        for i in i0..=i1 {
            let cx = (i as f32 + 0.5) * pas;
            let cy = (j as f32 + 0.5) * pas;
            // Garde la zone jouable + un boulevard périphérique de 42 m libre.
            if cx >= lo[0] - 42.0 && cx <= hi[0] + 42.0 && cy >= lo[1] - 42.0 && cy <= hi[1] + 42.0
            {
                continue;
            }
            // Grands axes radiaux de banlieue laissés ouverts.
            if i.rem_euclid(7) == 0 || j.rem_euclid(6) == 0 {
                let h = hacher3(i, j, 0x9911);
                if unite(h) < 0.35 {
                    arbres.push(Arbre {
                        pos: [cx, cy],
                        rayon: 4.5 + 2.5 * unite(hacher(h)),
                        couleur: VERTS[(h % 5) as usize],
                    });
                }
                continue;
            }
            let h = hacher3(i, j, 0x44cc);
            let u = unite(h);
            if u < 0.14 {
                // Petits squares / parcs de périphérie
                arbres.push(Arbre {
                    pos: [cx, cy],
                    rayon: 6.0 + 4.0 * unite(hacher(h ^ 7)),
                    couleur: VERTS[(h % 5) as usize],
                });
                continue;
            }
            let ang = ((h >> 12) % 4) as f32 * 0.22 - 0.33;
            let (s, c) = geo::sin_cos(ang);
            let demi_x = 16.0 + 7.5 * unite(hacher(h ^ 13));
            let demi_y = 14.0 + 6.5 * unite(hacher(h ^ 29));
            let haut = 12.0 + 11.5 * unite(hacher(h ^ 53));
            out.push(Immeuble {
                pos: [cx, cy],
                demi: [demi_x, demi_y],
                dir: [c, s],
                hauteur: haut,
                style: style(h, 0),
            });
        }
    }
}
