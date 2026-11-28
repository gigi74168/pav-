//! Placement déterministe et maillage 3D « maquette » du mobilier urbain interactif :
//! barrières Vauban, chantiers, bennes, terrasses de café, stations de vélos et kiosques parisiens.

use crate::maillage::{Maillage, Repere};
use crate::{hacher3, rgba, unite};
use pave_data::carte::Carte;
use pave_data::geo::{self, V2};
use pave_data::graphe::{GenreArete, Graphe};
use pave_data::mobilier::{CatalogueMobilier, GenreMobilier};

/// État interactif d'un élément de mobilier urbain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EtatMobilier {
    /// En place sur le trottoir ou le bord de chaussée.
    Intact,
    /// Déployé / poussé en travers de la chaussée (barrage ou obstacle actif).
    Deploye,
    /// Replié / évacué hors de la chaussée.
    Degage,
}

impl EtatMobilier {
    pub fn libelle(self) -> &'static str {
        match self {
            EtatMobilier::Intact => "En place",
            EtatMobilier::Deploye => "Déployé sur la chaussée",
            EtatMobilier::Degage => "Dégagé",
        }
    }
}

/// Une instance de mobilier urbain posée sur un tronçon du graphe.
#[derive(Debug, Clone, PartialEq)]
pub struct ElementMobilier {
    pub id: u32,
    pub genre: GenreMobilier,
    /// Position de base (en place, le long du trottoir).
    pub pos: V2,
    /// Direction de la rue (cos, sin).
    pub dir: V2,
    /// Côté de la rue (+1 à gauche de `dir`, −1 à droite).
    pub cote: f32,
    /// Distance initiale depuis l'axe central de la rue (m).
    pub decalage_bord: f32,
    /// Indice de l'arête du graphe associée.
    pub arete: u16,
    pub etat: EtatMobilier,
    /// Vrai si posé manuellement par le joueur (barrière temporaire).
    pub personnalise: bool,
}

impl ElementMobilier {
    /// Position et orientation actuelles selon son [`EtatMobilier`].
    pub fn pose_actuelle(&self) -> (V2, V2) {
        let n = geo::perp(self.dir);
        match self.etat {
            EtatMobilier::Intact => (self.pos, self.dir),
            EtatMobilier::Deploye => {
                // Ramené vers le centre de la chaussée et pivoté en travers.
                let vers_centre = geo::mul(n, -self.cote * self.decalage_bord * 0.72);
                (geo::add(self.pos, vers_centre), n)
            }
            EtatMobilier::Degage => {
                // Poussé contre le bord extérieur du trottoir.
                let vers_bord = geo::mul(n, self.cote * 1.4);
                (geo::add(self.pos, vers_bord), self.dir)
            }
        }
    }

    /// Cet élément obstrue-t-il activement la chaussée ?
    pub fn est_obstacle_actif(&self) -> bool {
        match self.genre {
            GenreMobilier::Chantier => self.etat != EtatMobilier::Degage,
            _ => self.etat == EtatMobilier::Deploye,
        }
    }
}

/// Place le mobilier urbain de manière déterministe sur le graphe des rues.
pub fn generer(carte: &Carte, graphe: &Graphe) -> Vec<ElementMobilier> {
    let mut out = Vec::with_capacity(260);
    let mut next_id = 1u32;

    let mut ajouter = |genre: GenreMobilier, arete: u16, t: f32, cote: f32, etat: EtatMobilier| {
        let e = &graphe.aretes[arete as usize];
        let pa = graphe.noeuds[e.a as usize].pos;
        let pb = graphe.noeuds[e.b as usize].pos;
        let dir = geo::norm(geo::sub(pb, pa));
        let n = geo::perp(dir);
        let decalage_bord = (e.largeur * 0.5 - 2.4).max(3.0);
        let centre = geo::add(pa, geo::mul(geo::sub(pb, pa), t));
        let pos = geo::add(centre, geo::mul(n, cote * decalage_bord));
        // Ne rien poser dans la Seine.
        if geo::dist_polyligne(pos, &carte.seine.points) < carte.seine.largeur * 0.52 {
            return;
        }
        out.push(ElementMobilier {
            id: next_id,
            genre,
            pos,
            dir,
            cote,
            decalage_bord,
            arete,
            etat,
            personnalise: false,
        });
        next_id += 1;
    };

    // 1. Barrières Vauban aux abords des zones sensibles (déjà en place, prêtes à être déployées).
    for e in &graphe.aretes {
        if e.pont || e.longueur < 36.0 {
            continue;
        }
        if e.sensible {
            let h = hacher3(e.id as i32, 11, 0xba11);
            let cote = if h & 1 == 0 { 1.0 } else { -1.0 };
            ajouter(
                GenreMobilier::Barriere,
                e.id,
                0.5,
                cote,
                EtatMobilier::Intact,
            );
        }
    }

    // 2. Chantiers (quelques travaux bien espacés sur des tronçons non-ponts assez longs).
    let mut nb_chantiers = 0u32;
    let mut a_chantier = vec![false; graphe.aretes.len()];
    for e in &graphe.aretes {
        if e.pont || e.sensible || e.longueur < 110.0 || e.genre == GenreArete::Quai {
            continue;
        }
        let h = hacher3(e.id as i32, 23, 0xc4a7);
        if unite(h) < 0.14 && nb_chantiers < 12 {
            let cote = if h & 1 == 0 { 1.0 } else { -1.0 };
            let t = 0.35 + unite(h ^ 0x55) * 0.30;
            ajouter(GenreMobilier::Chantier, e.id, t, cote, EtatMobilier::Intact);
            a_chantier[e.id as usize] = true;
            nb_chantiers += 1;
        }
    }

    // 3. Terrasses, bennes, stations de vélos et kiosques le long des rues et boulevards.
    for e in &graphe.aretes {
        if e.pont || e.longueur < 55.0 {
            continue;
        }
        let deja_chantier = a_chantier[e.id as usize];
        let slots: usize = if e.longueur > 220.0 {
            3
        } else if e.longueur > 110.0 {
            2
        } else {
            1
        };
        for s in 0..slots {
            let t = (s as f32 + 0.5) / slots as f32;
            let h = hacher3(e.id as i32, s as i32, 0x7e44);
            let u = unite(h);
            let cote = if (h >> 2) & 1 == 0 { 1.0 } else { -1.0 };
            if e.genre == GenreArete::Quai {
                if u < 0.38 {
                    ajouter(GenreMobilier::Velos, e.id, t, cote, EtatMobilier::Intact);
                } else if u < 0.58 {
                    ajouter(GenreMobilier::Kiosque, e.id, t, cote, EtatMobilier::Intact);
                }
                continue;
            }
            if e.largeur >= 28.0 {
                if u < 0.34 {
                    ajouter(GenreMobilier::Terrasse, e.id, t, cote, EtatMobilier::Intact);
                } else if u < 0.54 {
                    ajouter(GenreMobilier::Kiosque, e.id, t, cote, EtatMobilier::Intact);
                } else if u < 0.74 {
                    ajouter(GenreMobilier::Velos, e.id, t, cote, EtatMobilier::Intact);
                } else if u < 0.88 && !deja_chantier {
                    ajouter(GenreMobilier::Barriere, e.id, t, cote, EtatMobilier::Intact);
                }
            } else if e.largeur >= 20.0 {
                if u < 0.35 {
                    ajouter(GenreMobilier::Terrasse, e.id, t, cote, EtatMobilier::Intact);
                } else if u < 0.65 {
                    ajouter(GenreMobilier::Benne, e.id, t, cote, EtatMobilier::Intact);
                } else if u < 0.85 {
                    ajouter(GenreMobilier::Velos, e.id, t, cote, EtatMobilier::Intact);
                }
            } else if u < 0.55 {
                ajouter(GenreMobilier::Benne, e.id, t, cote, EtatMobilier::Intact);
            } else if u < 0.78 {
                ajouter(GenreMobilier::Barriere, e.id, t, cote, EtatMobilier::Intact);
            }
        }
    }

    out
}

/// Calcule l'effet du mobilier actuel sur chaque arête du graphe :
/// `(malus_routage, largeur_effective_m, nb_obstacles_actifs)`.
pub fn effets_sur_graphe(
    graphe: &Graphe,
    elements: &[ElementMobilier],
    catalogue: &CatalogueMobilier,
) -> (Vec<f32>, Vec<f32>, Vec<u16>) {
    let n = graphe.aretes.len();
    let mut malus = vec![1.0f32; n];
    let mut largeur: Vec<f32> = graphe.aretes.iter().map(|e| e.largeur_utile).collect();
    let mut obstacles = vec![0u16; n];

    for el in elements {
        let idx = el.arete as usize;
        if idx >= n || !el.est_obstacle_actif() {
            continue;
        }
        let m = catalogue.modele(el.genre);
        obstacles[idx] = obstacles[idx].saturating_add(1);
        // Un élément déployé réduit la largeur utile et augmente fortement le coût de passage.
        let facteur = (1.0 - m.cout_passage * 0.75).clamp(0.25, 1.0);
        largeur[idx] = (largeur[idx] * facteur).max(3.0);
        malus[idx] += m.cout_passage * 2.4;
    }

    (malus, largeur, obstacles)
}

/// Construit le maillage low-poly de tous les éléments de mobilier (1 appel de dessin GPU).
pub fn construire_maillage(
    elements: &[ElementMobilier],
    catalogue: &CatalogueMobilier,
    selection: Option<u32>,
) -> Maillage {
    let mut m = Maillage::default();
    let col = |(r, g, b): (u8, u8, u8)| rgba(r, g, b, 255);
    let metal = rgba(168, 174, 184, 255);
    let sombre = rgba(52, 56, 64, 255);
    let alerte = rgba(232, 132, 34, 255);
    let sel_or = rgba(246, 206, 56, 255);
    let jaune_engin = rgba(232, 184, 42, 255);
    let terre = rgba(154, 134, 108, 255);

    for el in elements {
        let (pos, dir) = el.pose_actuelle();
        let r = Repere {
            origine: pos,
            dir,
            z: 0.0,
        };
        let modl = catalogue.modele(el.genre);
        let c1 = col(modl.couleur_principale);
        let c2 = col(modl.couleur_accent);
        let echelle = if el.etat == EtatMobilier::Degage {
            0.55
        } else {
            1.0
        };

        if selection == Some(el.id) {
            let (dx, dy) = (modl.demi.0 * echelle + 1.2, modl.demi.1 * echelle + 1.2);
            m.boite(&r, [0.0, 0.0, 0.05], [dx, dy], 0.35, sel_or);
        }

        match el.genre {
            GenreMobilier::Barriere => {
                let barre = if el.etat == EtatMobilier::Deploye {
                    alerte
                } else {
                    c1
                };
                let pied = c2;
                let n_pan = if el.etat == EtatMobilier::Degage {
                    2
                } else {
                    3
                };
                for k in 0..n_pan {
                    let x = (k as f32 - (n_pan as f32 - 1.0) * 0.5) * 3.1 * echelle;
                    m.boite(&r, [x, 0.0, 0.3], [1.35 * echelle, 0.16], 1.1, barre);
                    m.boite(&r, [x - 1.1 * echelle, 0.0, 0.0], [0.15, 0.65], 0.28, pied);
                    m.boite(&r, [x + 1.1 * echelle, 0.0, 0.0], [0.15, 0.65], 0.28, pied);
                }
            }
            GenreMobilier::Chantier => {
                let (dx, dy) = (modl.demi.0 * echelle, modl.demi.1 * echelle);
                // Palissade bicolore orange / blanc.
                for sx in [-1.0f32, 1.0] {
                    m.boite(&r, [sx * dx, 0.0, 0.0], [0.22, dy], 1.4, c1);
                }
                for sy in [-1.0f32, 1.0] {
                    m.boite(&r, [0.0, sy * dy, 0.0], [dx, 0.22], 1.4, c1);
                    m.boite(&r, [0.0, sy * dy, 0.5], [dx * 0.65, 0.25], 0.45, c2);
                }
                // 4 cônes de chantier aux coins.
                for sx in [-1.0f32, 1.0] {
                    for sy in [-1.0f32, 1.0] {
                        m.cone_tronque(
                            &r,
                            [sx * (dx + 0.5), sy * (dy + 0.5), 0.0],
                            0.45,
                            0.1,
                            1.1,
                            6,
                            c1,
                        );
                    }
                }
                // Tas de gravats + petit engin jaune.
                m.pyramide(
                    &r,
                    [-dx * 0.35, 0.0, 0.0],
                    [2.0 * echelle, 1.4 * echelle],
                    1.6,
                    terre,
                );
                m.boite(
                    &r,
                    [dx * 0.32, 0.0, 0.0],
                    [1.5 * echelle, 1.0 * echelle],
                    1.2,
                    jaune_engin,
                );
                m.boite(
                    &r,
                    [dx * 0.25, 0.0, 1.2],
                    [0.9 * echelle, 0.85 * echelle],
                    1.1,
                    sombre,
                );
            }
            GenreMobilier::Benne => {
                let corps = if el.etat == EtatMobilier::Deploye {
                    alerte
                } else {
                    c1
                };
                for sx in [-1.45f32, 1.45] {
                    let x = sx * echelle;
                    m.boite(
                        &r,
                        [x, 0.0, 0.2],
                        [1.15 * echelle, 1.0 * echelle],
                        1.35,
                        corps,
                    );
                    m.boite(
                        &r,
                        [x, 0.0, 1.55],
                        [1.2 * echelle, 1.05 * echelle],
                        0.25,
                        c2,
                    );
                    m.boite(
                        &r,
                        [x, 0.0, 0.0],
                        [0.95 * echelle, 0.85 * echelle],
                        0.2,
                        sombre,
                    );
                }
            }
            GenreMobilier::Terrasse => {
                let (dx, dy) = (modl.demi.0 * echelle, modl.demi.1 * echelle);
                if el.etat != EtatMobilier::Degage {
                    // Auvent bordeaux/crème sur 4 poteaux.
                    for sx in [-1.0f32, 1.0] {
                        for sy in [-1.0f32, 1.0] {
                            m.cylindre(
                                &r,
                                [sx * (dx - 0.3), sy * (dy - 0.3), 0.0],
                                0.12,
                                2.5,
                                6,
                                sombre,
                            );
                        }
                    }
                    m.toit(&r, [0.0, 0.0, 2.5], [dx, dy], 0.75, c1);
                    // 3 tables rondes dessous.
                    for k in -1..=1 {
                        let tx = k as f32 * (dx * 0.58);
                        m.cylindre(&r, [tx, 0.0, 0.0], 0.14, 0.85, 6, sombre);
                        m.cylindre(&r, [tx, 0.0, 0.85], 0.72, 0.12, 8, c2);
                    }
                } else {
                    // Terrasse repliée : pile de tables contre le mur.
                    m.boite(&r, [0.0, 0.0, 0.0], [dx * 0.7, dy * 0.5], 1.1, c1);
                }
            }
            GenreMobilier::Velos => {
                let dx = modl.demi.0 * echelle;
                m.boite(&r, [0.0, -0.5, 0.0], [dx, 0.2], 0.75, metal);
                let n_velos = if el.etat == EtatMobilier::Degage {
                    2
                } else {
                    5
                };
                for k in 0..n_velos {
                    let x = (k as f32 - (n_velos as f32 - 1.0) * 0.5) * 1.55 * echelle;
                    let col_v = if k % 2 == 0 { c1 } else { c2 };
                    m.boite(&r, [x, 0.25, 0.25], [0.16, 0.85], 0.85, col_v);
                    m.cylindre(&r, [x, -0.35, 0.0], 0.32, 0.18, 6, sombre);
                    m.cylindre(&r, [x, 0.8, 0.0], 0.32, 0.18, 6, sombre);
                }
            }
            GenreMobilier::Kiosque => {
                // Kiosque à journaux parisien vert bronze avec dôme et flèche dorée.
                m.cylindre(&r, [0.0, 0.0, 0.0], 2.3, 0.3, 8, sombre);
                m.cylindre(&r, [0.0, 0.0, 0.3], 2.0, 2.7, 8, c1);
                m.cylindre(&r, [0.0, 0.0, 3.0], 2.5, 0.35, 8, c1);
                m.dome(&r, [0.0, 0.0, 3.35], 2.1, 1.3, 8, 3, c1);
                m.cone_tronque(&r, [0.0, 0.0, 4.6], 0.3, 0.0, 0.8, 6, c2);
            }
        }
    }

    m
}

/// Empreinte FNV-1a déterministe du mobilier généré.
pub fn empreinte(elements: &[ElementMobilier]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |b: &[u8]| {
        for &x in b {
            h ^= x as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    };
    for el in elements {
        mix(&el.id.to_le_bytes());
        mix(&[el.genre as u8, el.etat as u8]);
        mix(&el.pos[0].to_bits().to_le_bytes());
        mix(&el.pos[1].to_bits().to_le_bytes());
        mix(&el.arete.to_le_bytes());
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::carte;

    #[test]
    fn mobilier_deterministe_et_effets_sur_graphe() {
        let c = carte();
        let g = Graphe::depuis_carte(&c);
        let cat =
            CatalogueMobilier::depuis_ron(include_str!("../../../data/mobilier.ron")).unwrap();
        let a = generer(&c, &g);
        let b = generer(&c, &g);
        assert_eq!(a, b);
        assert!(
            a.len() >= 100,
            "au moins 100 éléments attendus : {}",
            a.len()
        );
        // Tous les 6 genres doivent être présents sur la carte.
        for genre in GenreMobilier::TOUS {
            assert!(
                a.iter().any(|e| e.genre == genre),
                "aucun élément de genre {genre:?}"
            );
        }
        // Déployer une barrière doit réduire la largeur utile de son arête.
        let mut elems = a;
        let idx = elems
            .iter()
            .position(|e| e.genre == GenreMobilier::Barriere)
            .unwrap();
        let ar = elems[idx].arete as usize;
        let (_, larg_avant, obs_avant) = effets_sur_graphe(&g, &elems, &cat);
        elems[idx].etat = EtatMobilier::Deploye;
        let (malus_apres, larg_apres, obs_apres) = effets_sur_graphe(&g, &elems, &cat);
        assert!(larg_apres[ar] < larg_avant[ar]);
        assert!(malus_apres[ar] > 1.0);
        assert_eq!(obs_apres[ar], obs_avant[ar] + 1);
        // Maillage non vide.
        let mesh = construire_maillage(&elems, &cat, Some(elems[idx].id));
        assert!(!mesh.indices.is_empty());
    }
}
