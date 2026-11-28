//! Géométrie des calques tactiques affichés sur la carte :
//! - zones sensibles (périmètres d'alerte et critique)
//! - réseau des rues (largeurs, ponts, goulets, obstacles mobilier)
//! - parcours de manifestation (ruban animé, étapes, départ/arrivée)

use pave_data::geo::{self, V2};
use pave_data::graphe::{GenreArete, Graphe, Parcours};

use crate::rgba;

/// Sommet d'un calque tactique (24 octets) : position 3D, couleur RGBA, coordonnée de flux, mode animé.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SommetCalque {
    pub pos: [f32; 3],
    pub couleur: u32,
    /// Position le long du ruban (m) pour les chevrons animés, ou coordonnée transversale emballée.
    pub u: f32,
    /// `0.0` : aplat translucide ; `1.0` : ruban de parcours animé.
    pub anim: f32,
}

/// Options de construction du calque tactique.
#[derive(Clone, Copy, Debug, Default)]
pub struct OptionsCalque {
    pub voir_reseau: bool,
    pub voir_sensibles: bool,
    /// Indice d'étape en cours de déplacement (ou survolée) pour l'anneau de mise en valeur.
    pub etape_active: Option<usize>,
    /// Nœud survolé / magnétisé lors d'un glisser.
    pub noeud_survole: Option<u16>,
}

struct Constructeur(Vec<SommetCalque>);

impl Constructeur {
    fn tri(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3], couleur: u32, u: [f32; 3], anim: f32) {
        let pts = [(a, u[0]), (b, u[1]), (c, u[2])];
        for (pos, uu) in pts {
            self.0.push(SommetCalque {
                pos,
                couleur,
                u: uu,
                anim,
            });
        }
    }

    fn ruban(&mut self, seg: [V2; 2], demi: f32, z: f32, couleur: u32, flux: Option<(f32, f32)>) {
        let [a, b] = seg;
        let ab = geo::sub(b, a);
        let l = geo::len(ab);
        if l < 0.2 {
            return;
        }
        let n = geo::mul(geo::perp(geo::mul(ab, 1.0 / l)), demi);
        let p0 = [a[0] - n[0], a[1] - n[1], z];
        let p1 = [b[0] - n[0], b[1] - n[1], z];
        let p2 = [b[0] + n[0], b[1] + n[1], z];
        let p3 = [a[0] + n[0], a[1] + n[1], z];
        let (u0, u1, anim) = flux.map_or((0.0, 0.0, 0.0), |(u0, u1)| (u0, u1, 1.0));
        self.tri(p0, p1, p2, couleur, [u0, u1, u1], anim);
        self.tri(p0, p2, p3, couleur, [u0, u1, u0], anim);
    }

    fn disque(&mut self, c: V2, r: f32, z: f32, n: usize, couleur: u32) {
        let ctr = [c[0], c[1], z];
        let pt = |k: usize| {
            let (s, co) = geo::sin_cos(k as f32 * core::f32::consts::TAU / n as f32);
            [c[0] + co * r, c[1] + s * r, z]
        };
        for k in 0..n {
            self.tri(ctr, pt(k), pt(k + 1), couleur, [0.0; 3], 0.0);
        }
    }

    fn anneau(&mut self, c: V2, r0: f32, r1: f32, z: f32, n: usize, couleur: u32) {
        let pt = |k: usize, r: f32| {
            let (s, co) = geo::sin_cos(k as f32 * core::f32::consts::TAU / n as f32);
            [c[0] + co * r, c[1] + s * r, z]
        };
        for k in 0..n {
            let a0 = pt(k, r0);
            let b0 = pt(k + 1, r0);
            let a1 = pt(k, r1);
            let b1 = pt(k + 1, r1);
            self.tri(a0, b0, b1, couleur, [0.0; 3], 0.0);
            self.tri(a0, b1, a1, couleur, [0.0; 3], 0.0);
        }
    }
}

/// Construit les triangles des calques tactiques (zones sensibles, graphe des rues, parcours).
pub fn construire(
    graphe: &Graphe,
    parcours: &Parcours,
    obstacles_aretes: &[u16],
    opts: OptionsCalque,
) -> Vec<SommetCalque> {
    let mut b = Constructeur(Vec::with_capacity(4096));

    // 1. Zones sensibles (périmètres d'alerte et critique).
    if opts.voir_sensibles {
        let rempl_alerte = rgba(188, 36, 46, 38);
        let bord_alerte = rgba(196, 42, 52, 165);
        let rempl_crit = rgba(188, 28, 38, 68);
        let bord_crit = rgba(220, 46, 56, 215);
        for z in &graphe.zones_sensibles {
            b.disque(z.centre, z.rayon_alerte, 0.25, 36, rempl_alerte);
            b.anneau(
                z.centre,
                z.rayon_alerte - 3.5,
                z.rayon_alerte,
                0.30,
                36,
                bord_alerte,
            );
            b.disque(z.centre, z.rayon_critique, 0.32, 28, rempl_crit);
            b.anneau(
                z.centre,
                z.rayon_critique - 3.0,
                z.rayon_critique,
                0.35,
                28,
                bord_crit,
            );
        }
    }

    // 2. Graphe des rues (largeurs, ponts, goulets, obstacles mobilier).
    if opts.voir_reseau {
        for e in &graphe.aretes {
            let pa = graphe.noeuds[e.a as usize].pos;
            let pb = graphe.noeuds[e.b as usize].pos;
            let obs = obstacles_aretes.get(e.id as usize).copied().unwrap_or(0);
            let (couleur, demi) = if obs > 0 {
                (rgba(222, 58, 44, 195), (e.largeur * 0.28).clamp(4.0, 9.0))
            } else {
                match e.genre {
                    GenreArete::Pont => {
                        (rgba(32, 168, 224, 215), (e.largeur * 0.34).clamp(5.0, 10.0))
                    }
                    GenreArete::Goulet => {
                        (rgba(232, 128, 36, 200), (e.largeur * 0.34).clamp(4.0, 7.0))
                    }
                    GenreArete::Avenue => {
                        (rgba(48, 164, 114, 155), (e.largeur * 0.24).clamp(5.0, 9.5))
                    }
                    GenreArete::Rue => {
                        (rgba(218, 182, 58, 155), (e.largeur * 0.26).clamp(4.0, 7.5))
                    }
                    GenreArete::Quai => {
                        (rgba(72, 146, 176, 150), (e.largeur * 0.26).clamp(4.0, 7.0))
                    }
                }
            };
            b.ruban([pa, pb], demi, 0.42, couleur, None);
        }
        // Carrefours et places.
        for n in &graphe.noeuds {
            if graphe.adjacence[n.id as usize].is_empty() {
                continue;
            }
            let r = if n.lieu.is_some() { 8.5 } else { 4.8 };
            let col = if n.sensible {
                rgba(205, 42, 48, 225)
            } else if n.lieu.is_some() {
                rgba(44, 58, 76, 215)
            } else {
                rgba(245, 240, 228, 190)
            };
            b.disque(n.pos, r, 0.48, 12, col);
        }
    }

    // 3. Nœud magnétisé / survolé.
    if let Some(nid) = opts.noeud_survole
        && let Some(nd) = graphe.noeuds.get(nid as usize)
    {
        b.anneau(nd.pos, 11.0, 16.0, 0.65, 20, rgba(252, 214, 62, 220));
    }

    // 4. Parcours de manifestation (ruban directionnel animé + jalons).
    if parcours.noeuds.len() >= 2 {
        let fond = rgba(32, 38, 48, 210);
        let ruban_col = if parcours.valide {
            rgba(224, 68, 54, 232)
        } else {
            rgba(180, 92, 54, 210)
        };
        let mut dist = 0.0f32;
        for w in parcours.noeuds.windows(2) {
            let pa = graphe.noeuds[w[0] as usize].pos;
            let pb = graphe.noeuds[w[1] as usize].pos;
            let lg = geo::len(geo::sub(pb, pa));
            b.ruban([pa, pb], 10.5, 0.56, fond, None);
            b.ruban([pa, pb], 7.6, 0.62, ruban_col, Some((dist, dist + lg)));
            b.disque(pa, 10.5, 0.56, 12, fond);
            b.disque(pa, 7.6, 0.62, 12, ruban_col);
            dist += lg;
        }
        if let Some(&dernier) = parcours.noeuds.last() {
            let p = graphe.noeuds[dernier as usize].pos;
            b.disque(p, 10.5, 0.56, 12, fond);
            b.disque(p, 7.6, 0.62, 12, ruban_col);
        }
    }

    // 5. Jalons (Départ vert, Étapes dorées, Arrivée rouge vif).
    let n_et = parcours.etapes.len();
    for (i, &nid) in parcours.etapes.iter().enumerate() {
        let Some(nd) = graphe.noeuds.get(nid as usize) else {
            continue;
        };
        let (r_ext, col) = if i == 0 {
            (16.0, rgba(46, 168, 92, 250))
        } else if i + 1 == n_et {
            (16.0, rgba(214, 52, 46, 250))
        } else {
            (13.0, rgba(242, 188, 46, 250))
        };
        let blanc = rgba(250, 247, 240, 250);
        let encre = rgba(30, 36, 46, 245);
        b.disque(nd.pos, r_ext + 3.5, 0.72, 18, encre);
        b.disque(nd.pos, r_ext + 1.5, 0.76, 18, blanc);
        b.disque(nd.pos, r_ext - 2.0, 0.80, 18, col);
        if opts.etape_active == Some(i) {
            b.anneau(
                nd.pos,
                r_ext + 5.0,
                r_ext + 10.0,
                0.84,
                24,
                rgba(255, 224, 72, 235),
            );
        }
    }

    b.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use pave_data::carte::CarteSource;

    #[test]
    fn calque_genere_des_triangles_pour_reseau_sensibles_et_parcours() {
        let c = CarteSource::depuis_ron(include_str!("../../../data/carte.ron"))
            .unwrap()
            .compiler()
            .unwrap();
        let g = Graphe::depuis_carte(&c);
        let rep = g.noeud_du_lieu(&c, "republique").unwrap();
        let bas = g.noeud_du_lieu(&c, "bastille").unwrap();
        let p = g.analyser_parcours(&[rep, bas], &[], &[], &[]);
        let v = construire(
            &g,
            &p,
            &[],
            OptionsCalque {
                voir_reseau: true,
                voir_sensibles: true,
                etape_active: Some(0),
                noeud_survole: Some(bas),
            },
        );
        assert!(v.len() > 500);
        assert_eq!(v.len() % 3, 0);
    }
}
