//! Graphe déterministe des rues : carrefours, tronçons (largeurs, capacités, ponts, goulets),
//! zones sensibles et calcul d'itinéraires pour l'éditeur de parcours et la simulation (étape 4).
//!
//! N'utilise que `+ - * / sqrt` et des tris déterministes : identique en natif et en wasm.

use crate::carte::{Carte, FormeCompilee, GenreAxe};
use crate::geo::{self, V2};

/// Distance max pour rattacher un carrefour à un lieu nommé (m).
const RAYON_FUSION_LIEU: f32 = 22.0;
/// Distance max pour fusionner deux intersections proches (m).
const RAYON_FUSION_NOEUD: f32 = 14.0;
/// Distance max pour raccorder une extrémité d'axe en T sur un autre axe (m).
const RAYON_JONCTION_T: f32 = 22.0;
/// Rayon d'alerte autour d'un lieu sensible (tension en hausse, m).
pub const RAYON_SENSIBLE_ALERTE: f32 = 175.0;
/// Rayon critique autour d'un lieu sensible (périmètre rouge, m).
pub const RAYON_SENSIBLE_CRITIQUE: f32 = 85.0;
/// Largeur de trottoir retranchée de la largeur d'axe pour estimer la largeur utile de foule (m).
const LARGEUR_TROTTOIRS: f32 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GenreArete {
    /// Grand boulevard ou avenue (≥ 30 m).
    Avenue,
    /// Rue intermédiaire (17–29 m).
    Rue,
    /// Quai en bord de Seine.
    Quai,
    /// Pont franchissant la Seine (goulet stratégique).
    Pont,
    /// Rue étroite (≤ 16 m) : goulet d'étranglement.
    Goulet,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Noeud {
    pub id: u16,
    pub pos: V2,
    pub lieu: Option<u16>,
    pub nom: Option<String>,
    pub sensible: bool,
    pub rayon_place: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Arete {
    pub id: u16,
    pub a: u16,
    pub b: u16,
    pub nom: String,
    pub axe: u16,
    pub longueur: f32,
    pub largeur: f32,
    /// Largeur utile de chaussée / cortège (m).
    pub largeur_utile: f32,
    /// Capacité simultanée confortable (agents) sur le tronçon.
    pub capacite: u32,
    /// Débit maximal estimé (agents / seconde).
    pub debit: f32,
    pub genre: GenreArete,
    pub pont: bool,
    pub goulet: bool,
    pub sensible: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZoneSensible {
    pub lieu: u16,
    pub nom: String,
    pub centre: V2,
    pub rayon_alerte: f32,
    pub rayon_critique: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Graphe {
    pub noeuds: Vec<Noeud>,
    pub aretes: Vec<Arete>,
    /// Pour chaque nœud : liste triée de `(voisin, arete_id)`.
    pub adjacence: Vec<Vec<(u16, u16)>>,
    pub zones_sensibles: Vec<ZoneSensible>,
}

/// Parcours calculé à partir d'une suite de points d'étape (nœuds du graphe).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Parcours {
    pub etapes: Vec<u16>,
    pub noeuds: Vec<u16>,
    pub aretes: Vec<u16>,
    /// Pour chaque arête du parcours, indice du tronçon d'étape `0..etapes.len()-1`.
    pub troncon_par_arete: Vec<u16>,
    pub longueur_m: f32,
    pub largeur_min_m: f32,
    pub nb_ponts: u32,
    pub nb_goulets: u32,
    pub nb_obstacles: u32,
    pub zones_sensibles: Vec<String>,
    /// Durée estimée pour un cortège de 5 000 personnes (minutes).
    pub temps_estime_min: f32,
    pub valide: bool,
}

struct SegBrut {
    axe: u16,
    a: V2,
    b: V2,
    largeur: f32,
    genre: GenreAxe,
}

impl Graphe {
    /// Construit le graphe planaire des rues depuis une [`Carte`] compilée.
    pub fn depuis_carte(carte: &Carte) -> Graphe {
        let zones_sensibles: Vec<ZoneSensible> = carte
            .lieux
            .iter()
            .enumerate()
            .filter(|(_, l)| l.sensible)
            .map(|(i, l)| ZoneSensible {
                lieu: i as u16,
                nom: l.nom.clone(),
                centre: l.pos,
                rayon_alerte: RAYON_SENSIBLE_ALERTE,
                rayon_critique: RAYON_SENSIBLE_CRITIQUE,
            })
            .collect();

        // 1. Collecte des segments bruts de tous les axes (rues + quais).
        let mut segs = Vec::with_capacity(256);
        for (ia, axe) in carte.axes.iter().enumerate() {
            for w in axe.points.windows(2) {
                if geo::len(geo::sub(w[1], w[0])) > 1.0 {
                    segs.push(SegBrut {
                        axe: ia as u16,
                        a: w[0],
                        b: w[1],
                        largeur: axe.largeur,
                        genre: axe.genre,
                    });
                }
            }
        }

        // 2. Calcul des points de découpe (intersections entre axes, jonctions en T, lieux proches).
        let n = segs.len();
        let mut coupes: Vec<Vec<f32>> = vec![vec![0.0, 1.0]; n];
        for i in 0..n {
            for j in (i + 1)..n {
                if segs[i].axe == segs[j].axe {
                    continue;
                }
                if let Some((ti, tj, _)) =
                    geo::inter_segments(segs[i].a, segs[i].b, segs[j].a, segs[j].b)
                {
                    coupes[i].push(ti);
                    coupes[j].push(tj);
                } else {
                    // Jonctions en T (extrémité d'un segment proche de l'autre segment).
                    for ep in [segs[j].a, segs[j].b] {
                        let (d, t) = geo::dist_segment(ep, segs[i].a, segs[i].b);
                        if d <= RAYON_JONCTION_T && t > 0.02 && t < 0.98 {
                            coupes[i].push(t);
                        }
                    }
                    for ep in [segs[i].a, segs[i].b] {
                        let (d, t) = geo::dist_segment(ep, segs[j].a, segs[j].b);
                        if d <= RAYON_JONCTION_T && t > 0.02 && t < 0.98 {
                            coupes[j].push(t);
                        }
                    }
                }
            }
            // Rattache les lieux proches (places / carrefours nommés) le long du segment.
            for l in &carte.lieux {
                let (d, t) = geo::dist_segment(l.pos, segs[i].a, segs[i].b);
                if d <= RAYON_FUSION_LIEU && t > 0.01 && t < 0.99 {
                    coupes[i].push(t);
                }
            }
        }

        // 3. Création et fusion des nœuds.
        let mut noeuds: Vec<Noeud> = Vec::with_capacity(256);
        // On pré-enregistre les lieux qui touchent un axe (pour qu'ils gardent leur position exacte).
        for (il, l) in carte.lieux.iter().enumerate() {
            let proche_axe = segs
                .iter()
                .any(|s| geo::dist_segment(l.pos, s.a, s.b).0 <= RAYON_FUSION_LIEU);
            if proche_axe {
                let rayon_place = match l.place.as_ref().map(|p| p.forme) {
                    Some(FormeCompilee::Cercle { rayon }) => rayon,
                    Some(FormeCompilee::Rect { demi, .. }) => demi[0].min(demi[1]),
                    None => 0.0,
                };
                noeuds.push(Noeud {
                    id: noeuds.len() as u16,
                    pos: l.pos,
                    lieu: Some(il as u16),
                    nom: Some(l.nom.clone()),
                    sensible: l.sensible,
                    rayon_place,
                });
            }
        }

        let obtenir_noeud = |noeuds: &mut Vec<Noeud>, p: V2| -> u16 {
            // Priorité aux nœuds de lieux existants dans le rayon de fusion.
            let mut best: Option<(u16, f32)> = None;
            for nd in noeuds.iter() {
                let d = geo::len(geo::sub(p, nd.pos));
                let seuil = if nd.lieu.is_some() {
                    RAYON_FUSION_LIEU
                } else {
                    RAYON_FUSION_NOEUD
                };
                if d <= seuil && best.is_none_or(|(_, bd)| d < bd) {
                    best = Some((nd.id, d));
                }
            }
            if let Some((id, _)) = best {
                return id;
            }
            let id = noeuds.len() as u16;
            noeuds.push(Noeud {
                id,
                pos: p,
                lieu: None,
                nom: None,
                sensible: false,
                rayon_place: 0.0,
            });
            id
        };

        // 4. Construction des arêtes entre coupes consécutives.
        let mut aretes: Vec<Arete> = Vec::with_capacity(512);
        for (si, seg) in segs.iter().enumerate() {
            let mut ts = core::mem::take(&mut coupes[si]);
            ts.sort_by(|a, b| a.total_cmp(b));
            let lg_seg = geo::len(geo::sub(seg.b, seg.a));
            let mut propre = Vec::with_capacity(ts.len());
            for t in ts {
                if propre
                    .last()
                    .is_none_or(|&prev: &f32| (t - prev) * lg_seg > 4.0)
                {
                    propre.push(t);
                }
            }
            if propre.len() < 2 {
                continue;
            }
            for w in propre.windows(2) {
                let pa = geo::add(seg.a, geo::mul(geo::sub(seg.b, seg.a), w[0]));
                let pb = geo::add(seg.a, geo::mul(geo::sub(seg.b, seg.a), w[1]));
                let na = obtenir_noeud(&mut noeuds, pa);
                let nb = obtenir_noeud(&mut noeuds, pb);
                if na == nb {
                    continue;
                }
                // Dédoublonnage des arêtes parallèles (on conserve la plus large).
                if let Some(ex) = aretes
                    .iter_mut()
                    .find(|e| (e.a == na && e.b == nb) || (e.a == nb && e.b == na))
                {
                    if seg.largeur > ex.largeur {
                        ex.largeur = seg.largeur;
                        ex.nom = carte.axes[seg.axe as usize].nom.clone();
                        ex.axe = seg.axe;
                    }
                    continue;
                }
                let p_na = noeuds[na as usize].pos;
                let p_nb = noeuds[nb as usize].pos;
                let longueur = geo::len(geo::sub(p_nb, p_na)).max(1.0);
                let pont = seg.genre != GenreAxe::Quai && traverse_seine(p_na, p_nb, carte);
                let goulet = pont || seg.largeur <= 16.0;
                let genre = if pont {
                    GenreArete::Pont
                } else if seg.genre == GenreAxe::Quai {
                    GenreArete::Quai
                } else if seg.largeur <= 16.0 {
                    GenreArete::Goulet
                } else if seg.largeur >= 30.0 {
                    GenreArete::Avenue
                } else {
                    GenreArete::Rue
                };
                let largeur_utile = (seg.largeur - LARGEUR_TROTTOIRS).max(5.0);
                let capacite = (longueur * largeur_utile * 1.2) as u32;
                let debit = largeur_utile * 1.1;
                let sensible = zones_sensibles
                    .iter()
                    .any(|z| geo::dist_segment(z.centre, p_na, p_nb).0 <= z.rayon_alerte);
                let id = aretes.len() as u16;
                aretes.push(Arete {
                    id,
                    a: na,
                    b: nb,
                    nom: carte.axes[seg.axe as usize].nom.clone(),
                    axe: seg.axe,
                    longueur,
                    largeur: seg.largeur,
                    largeur_utile,
                    capacite,
                    debit,
                    genre,
                    pont,
                    goulet,
                    sensible,
                });
            }
        }

        // 5. Listes d'adjacence triées (déterminisme strict).
        let mut adjacence: Vec<Vec<(u16, u16)>> = vec![Vec::new(); noeuds.len()];
        for e in &aretes {
            adjacence[e.a as usize].push((e.b, e.id));
            adjacence[e.b as usize].push((e.a, e.id));
        }
        for adj in &mut adjacence {
            adj.sort_unstable();
        }

        Graphe {
            noeuds,
            aretes,
            adjacence,
            zones_sensibles,
        }
    }

    /// Retrouve le nœud correspondant à l'identifiant d'un lieu (`"republique"`, `"bastille"`…).
    pub fn noeud_du_lieu(&self, carte: &Carte, id: &str) -> Option<u16> {
        let idx = carte.lieux.iter().position(|l| l.id == id)? as u16;
        self.noeuds
            .iter()
            .find(|n| n.lieu == Some(idx))
            .map(|n| n.id)
    }

    /// Nœud le plus proche d'une position au sol (dans `rayon_max` m).
    pub fn noeud_le_plus_proche(&self, p: V2, rayon_max: f32) -> Option<u16> {
        let mut best: Option<(u16, f32)> = None;
        for n in &self.noeuds {
            if self.adjacence[n.id as usize].is_empty() {
                continue;
            }
            let d = geo::len(geo::sub(p, n.pos));
            if d <= rayon_max && best.is_none_or(|(_, bd)| d < bd) {
                best = Some((n.id, d));
            }
        }
        best.map(|(id, _)| id)
    }

    /// Arête la plus proche d'une position au sol (dans `rayon_max` m) : `(arete_id, t, point_projete)`.
    pub fn arete_la_plus_proche(&self, p: V2, rayon_max: f32) -> Option<(u16, f32, V2)> {
        let mut best: Option<(u16, f32, V2, f32)> = None;
        for e in &self.aretes {
            let a = self.noeuds[e.a as usize].pos;
            let b = self.noeuds[e.b as usize].pos;
            let (d, t) = geo::dist_segment(p, a, b);
            if d <= rayon_max && best.is_none_or(|(_, _, _, bd)| d < bd) {
                let pt = geo::add(a, geo::mul(geo::sub(b, a), t));
                best = Some((e.id, t, pt, d));
            }
        }
        best.map(|(id, t, pt, _)| (id, t, pt))
    }

    /// Plus court chemin déterministe (Dijkstra sans tas non déterministe) entre deux nœuds.
    /// `malus_aretes` : facteur multiplicatif (≥ 1.0) par arête (ex. obstacles mobilier, goulets).
    /// Un malus ≤ 0.0 signifie que l'arête est impraticable.
    pub fn plus_court_chemin(
        &self,
        depart: u16,
        arrivee: u16,
        malus_aretes: &[f32],
    ) -> Option<Vec<u16>> {
        let n = self.noeuds.len();
        if depart as usize >= n || arrivee as usize >= n {
            return None;
        }
        if depart == arrivee {
            return Some(vec![depart]);
        }
        let mut dist = vec![f32::INFINITY; n];
        let mut prec = vec![u16::MAX; n];
        let mut visite = vec![false; n];
        dist[depart as usize] = 0.0;

        for _ in 0..n {
            // Choix du nœud non visité le plus proche (égalité tranchée par plus petit indice).
            let mut u = usize::MAX;
            let mut best = f32::INFINITY;
            for i in 0..n {
                if !visite[i] && dist[i] < best {
                    best = dist[i];
                    u = i;
                }
            }
            if u == usize::MAX || u == arrivee as usize {
                break;
            }
            visite[u] = true;
            for &(v, eid) in &self.adjacence[u] {
                if visite[v as usize] {
                    continue;
                }
                let e = &self.aretes[eid as usize];
                let malus = malus_aretes.get(eid as usize).copied().unwrap_or(1.0);
                if malus <= 0.0 {
                    continue;
                }
                // Légère préférence pour les axes larges (meilleur confort de cortège).
                let confort = if e.largeur >= 28.0 {
                    0.92
                } else if e.goulet {
                    1.15
                } else {
                    1.0
                };
                let nd = best + e.longueur * confort * malus;
                if nd < dist[v as usize] {
                    dist[v as usize] = nd;
                    prec[v as usize] = u as u16;
                }
            }
        }

        if !dist[arrivee as usize].is_finite() {
            return None;
        }
        let mut chemin = Vec::new();
        let mut cur = arrivee;
        while cur != depart {
            chemin.push(cur);
            cur = prec[cur as usize];
            if cur == u16::MAX {
                return None;
            }
        }
        chemin.push(depart);
        chemin.reverse();
        Some(chemin)
    }

    /// Trouve l'identifiant d'arête reliant deux nœuds adjacents.
    pub fn arete_entre(&self, u: u16, v: u16) -> Option<u16> {
        self.adjacence
            .get(u as usize)?
            .iter()
            .find(|&&(voisin, _)| voisin == v)
            .map(|&(_, eid)| eid)
    }

    /// Calcule et analyse un parcours passant par `etapes` (liste de nœuds).
    /// `malus_aretes` : malus de routage (≥ 1.0).
    /// `largeur_effective` : largeur utile réelle de chaque arête (après obstacles mobilier).
    /// `obstacles_par_arete` : nombre d'obstacles actifs sur chaque arête.
    pub fn analyser_parcours(
        &self,
        etapes: &[u16],
        malus_aretes: &[f32],
        largeur_effective: &[f32],
        obstacles_par_arete: &[u16],
    ) -> Parcours {
        let mut p = Parcours {
            etapes: etapes.to_vec(),
            ..Default::default()
        };
        if etapes.is_empty() {
            return p;
        }
        if etapes.len() == 1 {
            p.noeuds.push(etapes[0]);
            p.valide = true;
            return p;
        }
        p.valide = true;
        p.largeur_min_m = f32::INFINITY;
        let mut debit_min = f32::INFINITY;
        let mut sensibles_vues = vec![false; self.zones_sensibles.len()];

        for (ti, w) in etapes.windows(2).enumerate() {
            let Some(seg) = self.plus_court_chemin(w[0], w[1], malus_aretes) else {
                p.valide = false;
                continue;
            };
            if p.noeuds.is_empty() {
                p.noeuds.push(seg[0]);
            }
            for pair in seg.windows(2) {
                let (u, v) = (pair[0], pair[1]);
                p.noeuds.push(v);
                if let Some(eid) = self.arete_entre(u, v) {
                    let e = &self.aretes[eid as usize];
                    p.aretes.push(eid);
                    p.troncon_par_arete.push(ti as u16);
                    p.longueur_m += e.longueur;
                    let larg = largeur_effective
                        .get(eid as usize)
                        .copied()
                        .unwrap_or(e.largeur_utile);
                    p.largeur_min_m = p.largeur_min_m.min(larg);
                    debit_min = debit_min.min((larg * 1.1).max(2.0));
                    if e.pont {
                        p.nb_ponts += 1;
                    }
                    if e.goulet {
                        p.nb_goulets += 1;
                    }
                    p.nb_obstacles +=
                        obstacles_par_arete.get(eid as usize).copied().unwrap_or(0) as u32;
                    let pa = self.noeuds[e.a as usize].pos;
                    let pb = self.noeuds[e.b as usize].pos;
                    for (zi, z) in self.zones_sensibles.iter().enumerate() {
                        if !sensibles_vues[zi]
                            && geo::dist_segment(z.centre, pa, pb).0 <= z.rayon_alerte
                        {
                            sensibles_vues[zi] = true;
                            p.zones_sensibles.push(z.nom.clone());
                        }
                    }
                }
            }
        }
        if !p.largeur_min_m.is_finite() {
            p.largeur_min_m = 0.0;
        } else {
            // Marche à ~1.1 m/s + temps d'écoulement d'un cortège de 5 000 personnes au goulet le plus étroit.
            let marche_s = p.longueur_m / 1.1;
            let ecoulement_s = 5_000.0 / debit_min.max(2.0);
            p.temps_estime_min = (marche_s + ecoulement_s * 0.35) / 60.0;
        }
        p
    }

    /// Empreinte FNV-1a déterministe du graphe (vérifiée natif = wasm).
    pub fn empreinte(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut mix = |b: &[u8]| {
            for &x in b {
                h ^= x as u64;
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
        };
        for n in &self.noeuds {
            mix(&n.pos[0].to_bits().to_le_bytes());
            mix(&n.pos[1].to_bits().to_le_bytes());
        }
        for e in &self.aretes {
            mix(&e.a.to_le_bytes());
            mix(&e.b.to_le_bytes());
            mix(&e.longueur.to_bits().to_le_bytes());
            mix(&e.largeur.to_bits().to_le_bytes());
            mix(&[e.pont as u8, e.goulet as u8, e.sensible as u8]);
        }
        h
    }
}

/// Le segment `[a, b]` franchit-il la Seine ?
fn traverse_seine(a: V2, b: V2, carte: &Carte) -> bool {
    let milieu = geo::mul(geo::add(a, b), 0.5);
    if geo::dist_polyligne(milieu, &carte.seine.points) < carte.seine.largeur * 0.52 {
        return true;
    }
    carte
        .seine
        .points
        .windows(2)
        .any(|s| geo::inter_segments(a, b, s[0], s[1]).is_some())
}

#[cfg(all(test, feature = "source"))]
mod tests {
    use super::*;
    use crate::carte::CarteSource;

    fn carte() -> Carte {
        CarteSource::depuis_ron(include_str!("../../../data/carte.ron"))
            .unwrap()
            .compiler()
            .unwrap()
    }

    #[test]
    fn graphe_paris_connexe_et_detecte_ponts_goulets_sensibles() {
        let c = carte();
        let g = Graphe::depuis_carte(&c);
        assert!(
            g.noeuds.len() > 60,
            "trop peu de nœuds : {}",
            g.noeuds.len()
        );
        assert!(
            g.aretes.len() > 90,
            "trop peu d'arêtes : {}",
            g.aretes.len()
        );

        let ponts = g.aretes.iter().filter(|e| e.pont).count();
        let goulets = g.aretes.iter().filter(|e| e.goulet).count();
        assert!(ponts >= 5, "au moins 5 ponts attendus, trouvé {ponts}");
        assert!(
            goulets >= 8,
            "au moins 8 goulets attendus, trouvé {goulets}"
        );
        assert_eq!(g.zones_sensibles.len(), 4);

        // Toutes les grandes places de manif doivent être reliées entre elles.
        let rep = g.noeud_du_lieu(&c, "republique").expect("République");
        for id in [
            "bastille",
            "nation",
            "hotel_de_ville",
            "chatelet",
            "concorde",
            "etoile",
            "italie",
            "denfert",
            "montparnasse",
            "gare_est",
            "gare_nord",
            "assemblee",
            "senat",
            "matignon",
            "beauvau",
        ] {
            let dst = g
                .noeud_du_lieu(&c, id)
                .unwrap_or_else(|| panic!("lieu {id} absent du graphe"));
            let ch = g
                .plus_court_chemin(rep, dst, &[])
                .unwrap_or_else(|| panic!("aucun chemin République → {id}"));
            assert!(ch.len() >= 2);
        }
    }

    #[test]
    fn parcours_republique_bastille_nation_et_malus() {
        let c = carte();
        let g = Graphe::depuis_carte(&c);
        let rep = g.noeud_du_lieu(&c, "republique").unwrap();
        let bas = g.noeud_du_lieu(&c, "bastille").unwrap();
        let nat = g.noeud_du_lieu(&c, "nation").unwrap();
        let p = g.analyser_parcours(&[rep, bas, nat], &[], &[], &[]);
        assert!(p.valide);
        assert!(
            p.longueur_m > 1500.0 && p.longueur_m < 6000.0,
            "{}",
            p.longueur_m
        );
        assert!(p.temps_estime_min > 20.0);

        // Un parcours qui franchit la Seine (Concorde → Assemblée) compte au moins un pont et une zone sensible.
        let conc = g.noeud_du_lieu(&c, "concorde").unwrap();
        let ass = g.noeud_du_lieu(&c, "assemblee").unwrap();
        let p2 = g.analyser_parcours(&[conc, ass], &[], &[], &[]);
        assert!(p2.valide);
        assert!(p2.nb_ponts >= 1);
        assert!(!p2.zones_sensibles.is_empty());

        // Déterminisme strict.
        let g2 = Graphe::depuis_carte(&c);
        assert_eq!(g.empreinte(), g2.empreinte());
    }
}
