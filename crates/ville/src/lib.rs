//! # pave-ville
//!
//! Génère le Paris haussmannien à partir de la carte compilée : sol (rues, Seine, places,
//! jardins), immeubles (instances d'un gabarit unique : façade en pierre, balcons filants,
//! toit mansardé en zinc), arbres d'alignement et monuments low-poly.
//!
//! Tout est **procédural** (rien à télécharger) et **déterministe** : même carte = même ville,
//! au bit près, sur toutes les plateformes (uniquement `+ - * / sqrt` et des hachages entiers).
//! La simulation pourra donc s'appuyer sur le même découpage (étapes 3-4).

mod batiments;
mod maillage;
mod masque;
pub mod mobilier;
mod monuments;
mod sol;

pub use maillage::{Maillage, Repere, SommetMaillage};
pub use masque::Masque;
pub use mobilier::{ElementMobilier, EtatMobilier};

use pave_data::carte::Carte;
use pave_data::geo::V2;

/// Sommet du sol : position, couleur RGBA, matériau (0 uni, 1 eau, 2 herbe, 3 bitume, 4 pavés).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SommetSol {
    pub x: f32,
    pub y: f32,
    pub couleur: u32,
    pub materiau: u32,
}

/// Un immeuble = une instance du gabarit (32 octets).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Immeuble {
    pub pos: V2,
    /// Demi-largeur (le long de la rue) et demi-profondeur.
    pub demi: V2,
    /// Direction de la façade (cos, sin) : le côté local -y donne sur la rue.
    pub dir: V2,
    /// Hauteur jusqu'à la corniche (m).
    pub hauteur: f32,
    /// Octets : teinte de pierre, couleur de boutique, drapeaux (bit 0 : annexe sans mansarde), graine.
    pub style: u32,
}

pub const STYLE_ANNEXE: u32 = 1 << 16;

/// Un arbre d'alignement ou de jardin (16 octets).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Arbre {
    pub pos: V2,
    pub rayon: f32,
    pub couleur: u32,
}

/// Tuile de découpage spatial : plages d'immeubles et d'arbres, pour ne dessiner que le visible.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tuile {
    pub min: V2,
    pub max: V2,
    pub hauteur_max: f32,
    pub immeubles: (u32, u32),
    pub arbres: (u32, u32),
}

/// Étiquette d'un lieu (nom affiché au-dessus de la carte).
#[derive(Clone, Debug, PartialEq)]
pub struct Etiquette {
    pub nom: String,
    pub pos: [f32; 3],
    pub importance: u8,
    pub sensible: bool,
}

pub struct Ville {
    pub min: V2,
    pub max: V2,
    pub sol: Vec<SommetSol>,
    pub immeubles: Vec<Immeuble>,
    pub arbres: Vec<Arbre>,
    pub tuiles: Vec<Tuile>,
    pub monuments: Maillage,
    pub etiquettes: Vec<Etiquette>,
    pub masque: Masque,
}

/// Taille des tuiles de découpage (m).
pub const TUILE: f32 = 400.0;

/// Hachage entier rapide et déterministe (variante de « lowbias32 »).
#[inline]
pub fn hacher(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

#[inline]
pub(crate) fn hacher3(a: i32, b: i32, c: u32) -> u32 {
    hacher(
        (a as u32).wrapping_mul(0x9e37_79b9)
            ^ hacher((b as u32).wrapping_mul(0x85eb_ca6b) ^ hacher(c)),
    )
}

/// Valeur dans [0, 1) tirée d'un hachage.
#[inline]
pub(crate) fn unite(h: u32) -> f32 {
    (h >> 8) as f32 * (1.0 / 16_777_216.0)
}

#[inline]
pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> u32 {
    u32::from_le_bytes([r, g, b, a])
}

impl Ville {
    /// Génère toute la ville. Prend quelques dizaines de millisecondes.
    pub fn generer(carte: &Carte) -> Ville {
        let mut masque = Masque::new(carte);
        masque.marquer_carte(carte);
        let monuments = monuments::generer(carte, &mut masque);
        let mut immeubles = Vec::with_capacity(60_000);
        let mut rues_secondaires = Vec::with_capacity(4096);
        batiments::facades_des_axes(carte, &mut masque, &mut immeubles);
        batiments::facades_des_places(carte, &mut masque, &mut immeubles);
        batiments::quartiers(carte, &mut masque, &mut immeubles, &mut rues_secondaires);
        let mut arbres = batiments::arbres(carte, &masque);
        batiments::couronne_grand_paris(carte, &mut immeubles, &mut arbres);
        let sol = sol::generer(carte, &rues_secondaires);
        let m = batiments::MARGE_HORIZON;
        let tuiles = trier_en_tuiles(
            [carte.min[0] - m, carte.min[1] - m],
            [carte.max[0] + m, carte.max[1] + m],
            &mut immeubles,
            &mut arbres,
        );
        let etiquettes = carte
            .lieux
            .iter()
            .filter(|l| l.importance <= 2)
            .map(|l| Etiquette {
                nom: l.nom.clone(),
                pos: [
                    l.pos[0],
                    l.pos[1],
                    if l.monument.is_some() { 38.0 } else { 20.0 },
                ],
                importance: l.importance,
                sensible: l.sensible,
            })
            .collect();
        Ville {
            min: carte.min,
            max: carte.max,
            sol,
            immeubles,
            arbres,
            tuiles,
            monuments,
            etiquettes,
            masque,
        }
    }
}

/// Trie immeubles et arbres par tuile (ordre ligne par ligne) et renvoie les tuiles.
fn trier_en_tuiles(min: V2, max: V2, imm: &mut [Immeuble], arbres: &mut [Arbre]) -> Vec<Tuile> {
    let nx = (((max[0] - min[0]) / TUILE) as usize).max(1) + 1;
    let ny = (((max[1] - min[1]) / TUILE) as usize).max(1) + 1;
    let idx = |p: V2| -> usize {
        let i = (((p[0] - min[0]) / TUILE) as isize).clamp(0, nx as isize - 1) as usize;
        let j = (((p[1] - min[1]) / TUILE) as isize).clamp(0, ny as isize - 1) as usize;
        j * nx + i
    };
    imm.sort_by_key(|b| idx(b.pos));
    arbres.sort_by_key(|a| idx(a.pos));
    let mut tuiles: Vec<Tuile> = (0..nx * ny)
        .map(|k| {
            let (i, j) = ((k % nx) as f32, (k / nx) as f32);
            Tuile {
                min: [min[0] + i * TUILE, min[1] + j * TUILE],
                max: [min[0] + (i + 1.0) * TUILE, min[1] + (j + 1.0) * TUILE],
                hauteur_max: 0.0,
                immeubles: (0, 0),
                arbres: (0, 0),
            }
        })
        .collect();
    let mut plages =
        |n: usize, cle: &dyn Fn(usize) -> usize, set: &mut dyn FnMut(&mut Tuile, (u32, u32))| {
            let mut debut = 0;
            while debut < n {
                let t = cle(debut);
                let mut fin = debut;
                while fin < n && cle(fin) == t {
                    fin += 1;
                }
                set(&mut tuiles[t], (debut as u32, fin as u32));
                debut = fin;
            }
        };
    plages(imm.len(), &|k| idx(imm[k].pos), &mut |t, r| t.immeubles = r);
    plages(arbres.len(), &|k| idx(arbres[k].pos), &mut |t, r| {
        t.arbres = r
    });
    for t in tuiles.iter_mut() {
        let r = t.immeubles;
        t.hauteur_max = imm[r.0 as usize..r.1 as usize]
            .iter()
            .map(|b| b.hauteur + 6.0)
            .fold(14.0, f32::max);
        // Les immeubles débordent un peu de leur tuile : on élargit la boîte de découpage.
        t.min = [t.min[0] - 20.0, t.min[1] - 20.0];
        t.max = [t.max[0] + 20.0, t.max[1] + 20.0];
    }
    tuiles
}

#[cfg(test)]
mod tests {
    use super::*;
    use pave_data::carte::CarteSource;

    pub(crate) fn carte() -> Carte {
        CarteSource::depuis_ron(include_str!("../../../data/carte.ron"))
            .unwrap()
            .compiler()
            .unwrap()
    }

    #[test]
    fn generation_deterministe_et_raisonnable() {
        let c = carte();
        let a = Ville::generer(&c);
        let b = Ville::generer(&c);
        assert_eq!(a.immeubles, b.immeubles);
        assert_eq!(a.sol, b.sol);
        let n = a.immeubles.len();
        assert!((8_000..120_000).contains(&n), "{n} immeubles");
        assert!(a.arbres.len() > 1_000, "{} arbres", a.arbres.len());
        assert!(!a.monuments.indices.is_empty());
    }

    #[test]
    fn aucun_immeuble_sur_la_seine_ni_sur_les_boulevards() {
        let c = carte();
        let v = Ville::generer(&c);
        for b in &v.immeubles {
            if b.pos[0] < v.min[0]
                || b.pos[0] > v.max[0]
                || b.pos[1] < v.min[1]
                || b.pos[1] > v.max[1]
            {
                continue;
            }
            assert!(
                !v.masque.ouvert(b.pos),
                "immeuble sur une rue ou dans l'eau en {:?}",
                b.pos
            );
        }
    }

    #[test]
    fn tuiles_couvrent_tout() {
        let v = Ville::generer(&carte());
        let total: u32 = v.tuiles.iter().map(|t| t.immeubles.1 - t.immeubles.0).sum();
        assert_eq!(total as usize, v.immeubles.len());
        let total: u32 = v.tuiles.iter().map(|t| t.arbres.1 - t.arbres.0).sum();
        assert_eq!(total as usize, v.arbres.len());
    }
}
