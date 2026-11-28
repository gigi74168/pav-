//! Monuments et bâtiments officiels parisiens reconstruits de A à Z :
//! colonnades, frontons sculptés, voûtes, bas-reliefs, fontaines à vasques,
//! verrières, horloges, grilles d'honneur et statues en bronze / or.

use crate::maillage::{Maillage, Repere};
use crate::masque::{BATI, Masque};
use crate::rgba;
use pave_data::carte::{Carte, Monument};
use pave_data::geo::{self, V2};

const PIERRE: u32 = rgba(216, 204, 180, 255);
const PIERRE_CLAIRE: u32 = rgba(228, 218, 196, 255);
const PIERRE_CHAUDE: u32 = rgba(208, 190, 160, 255);
const PIERRE_OMBRE: u32 = rgba(176, 164, 144, 255);
const GRANIT_ROSE: u32 = rgba(212, 174, 140, 255);
const ARDOISE: u32 = rgba(76, 86, 102, 255);
const ARDOISE_CLAIRE: u32 = rgba(98, 110, 128, 255);
const BRONZE: u32 = rgba(66, 94, 80, 255);
const BRONZE_CLAIR: u32 = rgba(92, 126, 108, 255);
const OR: u32 = rgba(232, 188, 68, 255);
const VERRE: u32 = rgba(108, 146, 172, 255);
const VERRE_SOMBRE: u32 = rgba(44, 54, 68, 255);
const FER: u32 = rgba(38, 42, 50, 255);
const EAU: u32 = rgba(72, 128, 152, 255);
const FLAMME: u32 = rgba(246, 152, 42, 255);
const BLEU: u32 = rgba(36, 72, 162, 255);
const BLANC: u32 = rgba(244, 244, 244, 255);
const ROUGE: u32 = rgba(208, 48, 48, 255);

/// Emprise au sol (demi-dimensions locales) réservée pour chaque monument.
fn emprise(g: Monument) -> V2 {
    match g {
        Monument::ColonneJuillet => [14.0, 14.0],
        Monument::Marianne => [15.0, 15.0],
        Monument::ArcTriomphe => [26.0, 16.0],
        Monument::PalaisBourbon => [46.0, 40.0],
        Monument::HotelDeVille => [56.0, 32.0],
        Monument::Elysee => [40.0, 36.0],
        Monument::Beauvau => [28.0, 18.0],
        Monument::Matignon => [34.0, 20.0],
        Monument::Senat => [52.0, 28.0],
        Monument::Gare => [58.0, 50.0],
        Monument::Obelisque => [7.0, 7.0],
        Monument::ColonnesNation => [18.0, 18.0],
        Monument::LionDenfert => [11.0, 7.0],
        Monument::TourMontparnasse => [34.0, 22.0],
        Monument::FontaineChatelet => [12.0, 12.0],
    }
}

fn drapeau(m: &mut Maillage, r: &Repere, x: f32, y: f32, z: f32) {
    m.cylindre(r, [x, y, z], 0.22, 10.5, 6, FER);
    m.cylindre(r, [x, y, z + 10.5], 0.36, 0.5, 6, OR);
    for (k, c) in [BLEU, BLANC, ROUGE].into_iter().enumerate() {
        m.boite(
            r,
            [x + 0.35 + 1.15 * k as f32 + 0.55, y, z + 7.6],
            [0.58, 0.08],
            2.4,
            c,
        );
    }
}

/// Statue drapée en pied (Marianne, allégories) : robe évasée, buste, épaules, bras,
/// tête et coiffe. `h` = hauteur totale, `bras_leve` : bras droit tendu vers le ciel.
fn statue_drapee(
    m: &mut Maillage,
    r: &Repere,
    c: [f32; 3],
    h: f32,
    coul: u32,
    clair: u32,
    bras_leve: bool,
) {
    let [x, y, z] = c;
    // Robe drapée : cône évasé + plis verticaux
    m.cone_tronque(r, [x, y, z], 0.19 * h, 0.105 * h, 0.50 * h, 14, coul);
    for k in 0..7 {
        let (sn, cs) = geo::sin_cos(k as f32 * 0.898 + 0.3);
        m.boite(
            r,
            [x + cs * 0.15 * h, y + sn * 0.15 * h, z],
            [0.018 * h, 0.018 * h],
            0.40 * h,
            clair,
        );
    }
    // Ceinture, buste et épaules
    m.cylindre(r, [x, y, z + 0.50 * h], 0.11 * h, 0.025 * h, 12, clair);
    m.tronc(
        r,
        [x, y, z + 0.52 * h],
        0.085 * h,
        0.075 * h,
        0.21 * h,
        coul,
    );
    m.boite(
        r,
        [x, y, z + 0.70 * h],
        [0.06 * h, 0.13 * h],
        0.05 * h,
        coul,
    );
    // Cou, tête, coiffe
    m.cylindre(r, [x, y, z + 0.75 * h], 0.030 * h, 0.04 * h, 8, coul);
    m.dome(r, [x, y, z + 0.785 * h], 0.055 * h, 0.075 * h, 10, 3, clair);
    m.cylindre(r, [x, y, z + 0.765 * h], 0.056 * h, 0.022 * h, 10, clair);
    // Bonnet phrygien (cône incliné vers l'avant)
    m.cone_tronque(
        r,
        [x + 0.012 * h, y, z + 0.835 * h],
        0.05 * h,
        0.012 * h,
        0.07 * h,
        8,
        coul,
    );
    // Bras gauche le long du corps (tient la table des Droits de l'Homme)
    m.boite(
        r,
        [x + 0.02 * h, y + 0.125 * h, z + 0.48 * h],
        [0.025 * h, 0.025 * h],
        0.24 * h,
        coul,
    );
    m.boite(
        r,
        [x + 0.07 * h, y + 0.12 * h, z + 0.40 * h],
        [0.02 * h, 0.07 * h],
        0.13 * h,
        clair,
    );
    if bras_leve {
        // Bras droit levé, rameau d'olivier en or
        m.boite(
            r,
            [x + 0.01 * h, y - 0.13 * h, z + 0.70 * h],
            [0.025 * h, 0.025 * h],
            0.30 * h,
            coul,
        );
        m.cone_tronque(
            r,
            [x + 0.01 * h, y - 0.13 * h, z + 1.0 * h],
            0.035 * h,
            0.0,
            0.14 * h,
            6,
            OR,
        );
        for k in 0..3 {
            let dz = 0.95 * h + k as f32 * 0.04 * h;
            m.boite(
                r,
                [x + 0.01 * h, y - 0.13 * h, z + dz],
                [0.06 * h, 0.012 * h],
                0.012 * h,
                OR,
            );
        }
    } else {
        m.boite(
            r,
            [x + 0.03 * h, y - 0.125 * h, z + 0.48 * h],
            [0.025 * h, 0.025 * h],
            0.24 * h,
            coul,
        );
    }
}

/// Lion couché en bronze (corps, pattes, tête à crinière, queue).
fn lion(m: &mut Maillage, r: &Repere, c: [f32; 3], l: f32, coul: u32, clair: u32) {
    let [x, y, z] = c;
    m.boite(
        r,
        [x, y, z + 0.10 * l],
        [0.42 * l, 0.17 * l],
        0.24 * l,
        coul,
    ); // corps
    m.boite(
        r,
        [x - 0.36 * l, y, z + 0.10 * l],
        [0.10 * l, 0.15 * l],
        0.26 * l,
        coul,
    ); // arrière-train
    for sy in [-1.0f32, 1.0] {
        m.boite(
            r,
            [x + 0.42 * l, y + sy * 0.09 * l, z],
            [0.16 * l, 0.05 * l],
            0.09 * l,
            clair,
        ); // pattes avant
        m.boite(
            r,
            [x - 0.30 * l, y + sy * 0.15 * l, z],
            [0.14 * l, 0.05 * l],
            0.12 * l,
            coul,
        ); // pattes arrière
    }
    m.dome(
        r,
        [x + 0.36 * l, y, z + 0.22 * l],
        0.17 * l,
        0.26 * l,
        10,
        3,
        clair,
    ); // crinière
    m.boite(
        r,
        [x + 0.50 * l, y, z + 0.30 * l],
        [0.08 * l, 0.07 * l],
        0.12 * l,
        coul,
    ); // museau
    m.boite(
        r,
        [x - 0.52 * l, y + 0.10 * l, z + 0.02 * l],
        [0.12 * l, 0.025 * l],
        0.04 * l,
        coul,
    ); // queue
}

/// Rangée de fenêtres en relief sur une façade monumentale (côté -y et +y).
fn fenetres_facade(
    m: &mut Maillage,
    r: &Repere,
    x0: f32,
    x1: f32,
    y_face: f32,
    z_niveaux: &[f32],
    nb: usize,
) {
    if nb == 0 {
        return;
    }
    let pas = (x1 - x0) / nb as f32;
    for &z in z_niveaux {
        for k in 0..nb {
            let x = x0 + (k as f32 + 0.5) * pas;
            m.boite(r, [x, y_face, z], [0.85, 0.28], 2.5, VERRE_SOMBRE);
            m.boite(r, [x, y_face, z + 2.5], [1.05, 0.42], 0.32, PIERRE_CLAIRE);
        }
    }
}

/// Grille d'honneur en fer forgé à pointes dorées.
fn grille_honneur(m: &mut Maillage, r: &Repere, x0: f32, x1: f32, y: f32, h: f32) {
    m.boite(
        r,
        [(x0 + x1) * 0.5, y, 0.0],
        [(x1 - x0) * 0.5, 0.45],
        1.1,
        PIERRE_OMBRE,
    );
    m.boite(
        r,
        [(x0 + x1) * 0.5, y, h - 0.3],
        [(x1 - x0) * 0.5, 0.12],
        0.2,
        FER,
    );
    let nb = ((x1 - x0) / 2.2).max(4.0) as usize;
    let pas = (x1 - x0) / nb as f32;
    for k in 0..=nb {
        let x = x0 + k as f32 * pas;
        m.boite(r, [x, y, 1.1], [0.12, 0.12], h - 1.1, FER);
        m.cone_tronque(r, [x, y, h], 0.18, 0.0, 0.45, 4, OR);
    }
}

/// Fontaine parisienne à deux vasques (Concorde / Nation).
fn fontaine_vasques(m: &mut Maillage, r: &Repere, cx: f32, cy: f32, rayon: f32) {
    m.cylindre(r, [cx, cy, 0.0], rayon + 0.9, 0.45, 20, PIERRE_OMBRE);
    m.cylindre(r, [cx, cy, 0.45], rayon, 1.1, 20, PIERRE);
    m.cylindre(r, [cx, cy, 1.52], rayon - 0.8, 0.10, 20, EAU);
    m.cylindre(r, [cx, cy, 1.0], rayon * 0.28, 2.2, 12, BRONZE);
    m.cone_tronque(
        r,
        [cx, cy, 3.2],
        rayon * 0.22,
        rayon * 0.52,
        1.4,
        16,
        BRONZE_CLAIR,
    );
    m.cylindre(r, [cx, cy, 4.6], rayon * 0.48, 0.12, 16, EAU);
    m.cylindre(r, [cx, cy, 4.6], rayon * 0.16, 2.4, 10, BRONZE);
    m.cone_tronque(
        r,
        [cx, cy, 7.0],
        rayon * 0.12,
        rayon * 0.30,
        1.0,
        12,
        BRONZE_CLAIR,
    );
    m.cone_tronque(r, [cx, cy, 8.0], rayon * 0.09, 0.0, 1.8, 8, OR);
}

pub fn generer(carte: &Carte, masque: &mut Masque) -> Maillage {
    let mut m = Maillage::default();
    for l in &carte.lieux {
        let Some(p) = &l.monument else { continue };
        let e = emprise(p.genre);
        masque.marquer_rect(p.pos, [e[0] + 4.0, e[1] + 4.0], p.dir, BATI);
        let r = Repere {
            origine: p.pos,
            dir: p.dir,
            z: 0.0,
        };
        construire(&mut m, &r, p.genre);
    }
    m
}

fn construire(m: &mut Maillage, r: &Repere, g: Monument) {
    match g {
        Monument::ColonneJuillet => {
            // Embase circulaire à degrés (Bastille)
            m.cylindre(r, [0.0, 0.0, 0.0], 13.0, 0.7, 24, PIERRE_OMBRE);
            m.cylindre(r, [0.0, 0.0, 0.7], 11.2, 0.7, 24, PIERRE);
            m.cylindre(r, [0.0, 0.0, 1.4], 9.4, 2.4, 20, PIERRE_CLAIRE);
            // Piédestal carré avec médaillons en bronze
            m.boite(r, [0.0, 0.0, 3.8], [5.8, 5.8], 4.8, PIERRE_CLAIRE);
            m.boite(r, [0.0, 0.0, 8.6], [6.2, 6.2], 0.8, PIERRE_OMBRE);
            for (dx, dy) in [(5.9, 0.0), (-5.9, 0.0), (0.0, 5.9), (0.0, -5.9)] {
                m.boite(r, [dx, dy, 5.2], [0.4, 2.2], 2.4, BRONZE);
            }
            // Tambour circulaire et fût en bronze avec anneaux dorés
            m.cylindre(r, [0.0, 0.0, 9.4], 3.8, 2.2, 16, BRONZE);
            m.cylindre(r, [0.0, 0.0, 11.6], 2.45, 34.0, 18, BRONZE);
            for z in [19.0f32, 27.5, 36.0] {
                m.cylindre(r, [0.0, 0.0, z], 2.65, 0.7, 18, OR);
            }
            // Chapiteau corinthien + balustrade d'observation
            m.cone_tronque(r, [0.0, 0.0, 45.6], 2.45, 3.6, 2.4, 16, BRONZE_CLAIR);
            m.boite(r, [0.0, 0.0, 48.0], [3.9, 3.9], 1.0, BRONZE);
            m.boite(r, [0.0, 0.0, 49.0], [3.5, 3.5], 0.9, FER);
            // Globe et Génie de la Liberté ailé en or
            m.dome(r, [0.0, 0.0, 49.8], 1.6, 1.6, 12, 4, OR);
            m.cylindre(r, [0.0, 0.0, 51.3], 0.55, 3.8, 8, OR);
            m.boite(r, [0.0, 1.4, 53.0], [0.25, 1.8], 2.2, OR);
            m.boite(r, [0.0, -1.4, 53.0], [0.25, 1.8], 2.2, OR);
            m.cylindre(r, [0.7, 0.0, 54.5], 0.16, 2.2, 6, OR); // flambeau
        }
        Monument::Marianne => {
            // Bassin octogonal et marches monumentales (Place de la République)
            m.cylindre(r, [0.0, 0.0, 0.0], 14.2, 0.6, 16, PIERRE_OMBRE);
            m.cylindre(r, [0.0, 0.0, 0.6], 12.6, 0.9, 16, PIERRE);
            m.cylindre(r, [0.0, 0.0, 1.48], 11.4, 0.12, 16, EAU);
            // Piédestal cylindrique sculpté
            m.cylindre(r, [0.0, 0.0, 1.5], 6.4, 2.8, 16, PIERRE_CLAIRE);
            m.cylindre(r, [0.0, 0.0, 4.3], 4.8, 8.8, 16, PIERRE_CLAIRE);
            m.cylindre(r, [0.0, 0.0, 13.1], 5.3, 0.9, 16, PIERRE_OMBRE);
            // Lion de bronze gardant l'urne du suffrage universel
            lion(m, r, [0.0, -8.2, 1.5], 4.6, BRONZE, BRONZE_CLAIR);
            m.cylindre(r, [0.0, -5.6, 1.5], 0.9, 1.6, 10, BRONZE_CLAIR);
            m.dome(r, [0.0, -5.6, 3.1], 0.9, 0.6, 10, 2, BRONZE);
            // Douze bas-reliefs en bronze autour du piédestal
            for k in 0..12 {
                let (s, c) = geo::sin_cos(k as f32 * core::f32::consts::FRAC_PI_6);
                m.boite(r, [c * 4.85, s * 4.85, 6.0], [0.35, 1.05], 2.6, BRONZE);
            }
            // Trois allégories assises au pied (Liberté, Égalité, Fraternité)
            for k in 0..3 {
                let (s, c) = geo::sin_cos(k as f32 * 2.094 + 0.52);
                m.boite(r, [c * 6.6, s * 6.6, 1.5], [1.5, 1.5], 1.8, PIERRE_OMBRE);
                statue_drapee(
                    m,
                    &r.decale(c * 6.6, s * 6.6, 0.0),
                    [0.0, 0.0, 3.3],
                    4.6,
                    PIERRE_CLAIRE,
                    PIERRE,
                    k == 0,
                );
            }
            // Marianne en bronze (9,5 m) : robe drapée, bonnet phrygien, rameau d'olivier levé
            statue_drapee(m, r, [0.0, 0.0, 14.0], 9.5, BRONZE, BRONZE_CLAIR, true);
        }
        Monument::ArcTriomphe => {
            // Socle dallé + flamme du Soldat Inconnu au centre
            m.boite(r, [0.0, 0.0, 0.0], [24.5, 13.5], 0.9, PIERRE_OMBRE);
            m.cylindre(r, [0.0, 0.0, 0.9], 2.6, 0.35, 12, BRONZE);
            m.cone_tronque(r, [0.0, 0.0, 1.25], 0.65, 0.0, 1.4, 6, FLAMME);
            let (w, d) = (21.5, 10.5);
            // Quatre piliers massifs + hauts-reliefs sculptés (La Marseillaise…)
            for sx in [-1.0f32, 1.0] {
                let cx = sx * 14.2;
                for sy in [-1.0f32, 1.0] {
                    m.boite(r, [cx, sy * 7.0, 0.9], [7.2, 3.5], 21.0, PIERRE_CLAIRE);
                    // Bas-reliefs sur les faces avant et arrière
                    m.boite(r, [cx, sy * 10.7, 5.5], [4.2, 0.45], 9.5, PIERRE_CHAUDE);
                    m.boite(r, [cx, sy * 10.9, 6.5], [2.4, 0.4], 7.0, PIERRE_CLAIRE);
                }
                // Imposte et arche latérale
                m.boite(r, [cx, 0.0, 16.5], [7.2, d], 5.4, PIERRE_CLAIRE);
                m.boite(r, [cx, 0.0, 21.9], [7.6, d + 0.5], 1.1, PIERRE_OMBRE);
            }
            // Grande voûte centrale cintrée + massif supérieur
            m.voute(r, 0.0, -d, d, 7.0, 21.0, 6.8, 12, PIERRE_CHAUDE);
            m.boite(r, [0.0, 0.0, 26.8], [w, d], 7.8, PIERRE_CLAIRE);
            // Grande corniche sculptée + frise + attique aux 30 boucliers
            m.boite(r, [0.0, 0.0, 34.6], [w + 1.4, d + 1.4], 1.8, PIERRE_OMBRE);
            m.boite(r, [0.0, 0.0, 36.4], [w + 0.4, d + 0.4], 5.6, PIERRE_CLAIRE);
            m.boite(r, [0.0, 0.0, 42.0], [w + 0.9, d + 0.9], 1.1, PIERRE_OMBRE);
            for k in -4..=4 {
                for sy in [-1.0f32, 1.0] {
                    m.cylindre(
                        r,
                        [k as f32 * 4.4, sy * (d + 0.6), 38.2],
                        0.9,
                        1.8,
                        8,
                        PIERRE_CHAUDE,
                    );
                }
            }
        }
        Monument::PalaisBourbon => {
            // Corps principal + ailes latérales + toitures ardoise
            m.boite(r, [0.0, -2.0, 0.0], [42.0, 24.0], 19.0, PIERRE);
            m.toit(r, [0.0, -2.0, 19.0], [42.0, 24.0], 6.5, ARDOISE);
            fenetres_facade(m, r, -36.0, 36.0, -26.2, &[4.0, 10.5], 12);
            // Grand escalier monumental en gradins
            for k in 0..5 {
                let z = k as f32 * 0.55;
                m.boite(
                    r,
                    [0.0, 29.0 + (4 - k) as f32 * 1.4, z],
                    [22.5 + (4 - k) as f32 * 0.8, 2.2],
                    0.55,
                    PIERRE_OMBRE,
                );
            }
            // Péristyle : 12 colonnes corinthiennes cannelées
            m.boite(r, [0.0, 26.5, 0.0], [22.5, 5.5], 2.8, PIERRE_OMBRE);
            for k in 0..12 {
                let x = -19.25 + 3.5 * k as f32;
                m.boite(r, [x, 28.0, 2.8], [1.15, 1.15], 0.8, PIERRE);
                m.cylindre(r, [x, 28.0, 3.6], 0.95, 15.2, 10, PIERRE_CLAIRE);
                m.boite(r, [x, 28.0, 18.8], [1.25, 1.25], 0.9, PIERRE_CLAIRE);
            }
            // Entablement et fronton triangulaire sculpté
            m.boite(r, [0.0, 26.5, 19.7], [22.2, 4.4], 2.4, PIERRE_CLAIRE);
            let (y0, y1, z0, z1) = (22.1, 30.9, 22.1, 29.8);
            m.polygone(
                r,
                &[[22.2, y1, z0], [-22.2, y1, z0], [0.0, y1, z1]],
                PIERRE_CLAIRE,
            );
            m.polygone(
                r,
                &[
                    [19.2, y1 + 0.25, z0 + 0.7],
                    [-19.2, y1 + 0.25, z0 + 0.7],
                    [0.0, y1 + 0.25, z1 - 1.0],
                ],
                PIERRE_CHAUDE,
            );
            m.quad(
                r,
                [22.2, y1, z0],
                [0.0, y1, z1],
                [0.0, y0, z1],
                [22.2, y0, z0],
                ARDOISE,
            );
            m.quad(
                r,
                [0.0, y1, z1],
                [-22.2, y1, z0],
                [-22.2, y0, z0],
                [0.0, y0, z1],
                ARDOISE,
            );
            drapeau(m, r, 0.0, 0.0, 25.5);
        }
        Monument::HotelDeVille => {
            // Grand palais néo-Renaissance avec 4 pavillons d'angle, beffroi horloge et crêtes dorées
            m.boite(r, [0.0, 0.0, 0.0], [48.0, 24.0], 20.5, PIERRE_CLAIRE);
            m.boite(r, [0.0, 0.0, 20.5], [48.6, 24.6], 1.0, PIERRE_OMBRE);
            m.toit(r, [0.0, 0.0, 21.5], [48.0, 24.0], 10.5, ARDOISE);
            m.boite(r, [0.0, 0.0, 31.8], [46.0, 0.5], 0.9, OR); // crête faîtière dorée
            fenetres_facade(m, r, -36.0, 36.0, -24.2, &[4.0, 10.0, 15.5], 14);
            fenetres_facade(m, r, -36.0, 36.0, 24.2, &[4.0, 10.0, 15.5], 14);
            for sx in [-1.0f32, 1.0] {
                for sy in [-1.0f32, 1.0] {
                    m.boite(
                        r,
                        [sx * 44.0, sy * 19.0, 0.0],
                        [9.5, 9.5],
                        25.0,
                        PIERRE_CLAIRE,
                    );
                    m.boite(
                        r,
                        [sx * 44.0, sy * 19.0, 25.0],
                        [10.0, 10.0],
                        0.9,
                        PIERRE_OMBRE,
                    );
                    m.pyramide(
                        r,
                        [sx * 44.0, sy * 19.0, 25.9],
                        [9.5, 9.5],
                        13.0,
                        ARDOISE_CLAIRE,
                    );
                    m.cylindre(r, [sx * 44.0, sy * 19.0, 38.9], 0.35, 3.0, 6, OR);
                }
            }
            // Pavillon central + beffroi horloge
            m.boite(r, [0.0, 0.0, 0.0], [12.5, 25.5], 26.5, PIERRE_CLAIRE);
            m.cylindre(r, [0.0, -25.8, 22.0], 2.2, 0.5, 12, OR); // cadran d'horloge
            m.pyramide(r, [0.0, 0.0, 26.5], [12.5, 12.5], 11.0, ARDOISE);
            m.boite(r, [0.0, 0.0, 35.0], [3.2, 3.2], 8.5, PIERRE_CLAIRE);
            m.pyramide(r, [0.0, 0.0, 43.5], [3.8, 3.8], 8.0, ARDOISE_CLAIRE);
            drapeau(m, r, 0.0, 0.0, 51.0);
        }
        Monument::Elysee => {
            // Corps de logis classique + ailes + cour d'honneur + grille monumentale
            m.boite(r, [0.0, -8.0, 0.0], [36.0, 10.0], 17.0, PIERRE_CLAIRE);
            m.toit(r, [0.0, -8.0, 17.0], [36.0, 10.0], 6.0, ARDOISE);
            fenetres_facade(m, r, -30.0, 30.0, 2.2, &[4.0, 10.5], 11);
            // Avant-corps central à fronton
            m.boite(r, [0.0, 2.5, 0.0], [9.5, 2.5], 18.0, PIERRE_CLAIRE);
            m.boite(r, [0.0, 5.2, 0.0], [9.5, 2.0], 1.2, PIERRE_OMBRE);
            for sx in [-1.0f32, 1.0] {
                m.boite(r, [sx * 31.0, 12.0, 0.0], [6.0, 14.0], 13.5, PIERRE_CLAIRE);
                m.toit(r, [sx * 31.0, 12.0, 13.5], [6.0, 14.0], 4.2, ARDOISE);
            }
            grille_honneur(m, r, -26.0, -5.0, 27.0, 4.6);
            grille_honneur(m, r, 5.0, 26.0, 27.0, 4.6);
            m.boite(r, [0.0, 27.0, 0.0], [5.2, 1.6], 9.2, PIERRE_CLAIRE); // porche d'honneur
            m.boite(r, [0.0, 27.0, 9.2], [5.8, 2.0], 1.0, PIERRE_OMBRE);
            drapeau(m, r, 0.0, -8.0, 23.0);
        }
        Monument::Beauvau => {
            m.boite(r, [0.0, 0.0, 0.0], [25.0, 13.0], 17.5, PIERRE_CLAIRE);
            m.toit(r, [0.0, 0.0, 17.5], [25.0, 13.0], 5.8, ARDOISE);
            fenetres_facade(m, r, -20.0, 20.0, -13.2, &[4.0, 10.5], 8);
            grille_honneur(m, r, -24.0, 24.0, -16.0, 4.0);
            drapeau(m, r, 0.0, -13.0, 17.5);
        }
        Monument::Matignon => {
            m.boite(r, [0.0, 0.0, 0.0], [29.0, 11.5], 16.5, PIERRE_CLAIRE);
            m.toit(r, [0.0, 0.0, 16.5], [29.0, 11.5], 5.5, ARDOISE);
            fenetres_facade(m, r, -23.0, 23.0, 11.7, &[3.8, 10.0], 9);
            for sx in [-1.0f32, 1.0] {
                m.boite(r, [sx * 24.0, 14.0, 0.0], [5.0, 7.0], 11.5, PIERRE);
                m.toit(r, [sx * 24.0, 14.0, 11.5], [5.0, 7.0], 3.5, ARDOISE);
            }
            grille_honneur(m, r, -19.0, 19.0, 20.5, 4.2);
            drapeau(m, r, 0.0, 0.0, 22.0);
        }
        Monument::Senat => {
            // Palais du Luxembourg : grands pavillons, dôme central à lanternon
            m.boite(r, [0.0, 0.0, 0.0], [44.0, 20.0], 20.5, PIERRE_CHAUDE);
            m.toit(r, [0.0, 0.0, 20.5], [44.0, 20.0], 7.0, ARDOISE);
            fenetres_facade(m, r, -34.0, 34.0, 20.2, &[4.2, 10.5, 16.0], 12);
            for sx in [-1.0f32, 1.0] {
                m.boite(r, [sx * 43.0, 0.0, 0.0], [9.5, 24.0], 23.0, PIERRE_CLAIRE);
                m.pyramide(r, [sx * 43.0, 0.0, 23.0], [9.5, 24.0], 9.0, ARDOISE_CLAIRE);
            }
            m.boite(r, [0.0, 0.0, 0.0], [11.5, 22.0], 26.0, PIERRE_CLAIRE);
            m.cylindre(r, [0.0, 0.0, 26.0], 9.0, 3.8, 14, PIERRE_CLAIRE);
            m.dome(r, [0.0, 0.0, 29.8], 9.0, 10.5, 14, 5, ARDOISE_CLAIRE);
            m.cylindre(r, [0.0, 0.0, 40.0], 1.8, 3.6, 8, PIERRE_CLAIRE);
            m.dome(r, [0.0, 0.0, 43.6], 1.8, 2.0, 8, 3, OR);
            drapeau(m, r, 0.0, 0.0, 45.2);
        }
        Monument::Gare => {
            // Grande gare haussmannienne : façade néo-classique, verrière en berceau nervurée, horloge
            m.boite(r, [0.0, -40.0, 0.0], [56.0, 8.0], 22.5, PIERRE_CLAIRE);
            m.boite(r, [0.0, -40.0, 22.5], [16.5, 8.2], 7.5, PIERRE_CLAIRE);
            m.cylindre(r, [0.0, -48.4, 26.2], 2.8, 0.5, 14, OR); // grande horloge de gare
            // Pavillons latéraux
            for sx in [-1.0f32, 1.0] {
                m.boite(r, [sx * 46.0, -40.0, 0.0], [10.0, 9.5], 25.5, PIERRE_CLAIRE);
                m.pyramide(r, [sx * 46.0, -40.0, 25.5], [10.0, 9.5], 7.5, ARDOISE);
            }
            // Grande halle vitrée + arcs métalliques
            m.boite(r, [0.0, 8.0, 0.0], [44.0, 42.0], 11.0, PIERRE_OMBRE);
            m.voute(r, 0.0, -32.0, 48.0, 42.0, 11.0, 20.5, 14, VERRE);
            for k in 0..6 {
                let y = -28.0 + k as f32 * 14.5;
                m.voute(r, 0.0, y, y + 1.4, 42.5, 11.0, 21.0, 14, FER);
            }
            // Marquise vitrée devant le parvis
            m.boite(r, [0.0, -50.5, 7.5], [42.0, 3.5], 0.6, VERRE);
        }
        Monument::Obelisque => {
            // Obélisque de Louxor sur piédestal en granit + 2 grandes fontaines de la Concorde
            m.boite(r, [0.0, 0.0, 0.0], [5.8, 5.8], 1.1, PIERRE_OMBRE);
            m.boite(r, [0.0, 0.0, 1.1], [4.2, 4.2], 3.8, PIERRE);
            m.boite(r, [0.0, 0.0, 2.2], [4.35, 2.4], 1.8, OR);
            m.boite(r, [0.0, 0.0, 2.2], [2.4, 4.35], 1.8, OR);
            m.tronc(r, [0.0, 0.0, 4.9], 1.45, 0.92, 23.0, GRANIT_ROSE);
            m.tronc(r, [0.0, 0.0, 27.9], 0.92, 0.0, 3.2, OR); // pyramidion doré
            for sy in [-1.0f32, 1.0] {
                fontaine_vasques(m, r, 0.0, sy * 58.0, 11.5);
            }
        }
        Monument::ColonnesNation => {
            // Bassin + Triomphe de la République (char tiré par des lions) + 2 colonnes de la Barrière du Trône
            m.cylindre(r, [0.0, 0.0, 0.0], 19.0, 1.2, 24, PIERRE_OMBRE);
            m.cylindre(r, [0.0, 0.0, 1.15], 17.4, 0.1, 24, EAU);
            m.boite(r, [0.0, 0.0, 1.2], [5.2, 4.2], 3.4, PIERRE_CLAIRE);
            // Char et statue de Marianne triomphante en bronze
            m.boite(r, [0.0, 0.0, 4.6], [3.6, 2.4], 1.8, BRONZE);
            m.cone_tronque(r, [-0.5, 0.0, 6.4], 1.5, 0.85, 5.8, 10, BRONZE_CLAIR);
            m.cylindre(r, [0.0, 0.0, 12.2], 0.7, 1.4, 8, OR);
            for sy in [-1.0f32, 1.0] {
                m.boite(r, [3.6, sy * 1.4, 4.6], [1.8, 0.7], 1.7, BRONZE_CLAIR); // lions
            }
            for sy in [-1.0f32, 1.0] {
                // Pavillons octroyés + hautes colonnes cannelées
                m.boite(r, [66.0, sy * 26.0, 0.0], [6.5, 6.5], 7.5, PIERRE_CLAIRE);
                m.boite(r, [66.0, sy * 26.0, 7.5], [7.0, 7.0], 0.9, PIERRE_OMBRE);
                m.cylindre(r, [66.0, sy * 26.0, 8.4], 2.5, 28.0, 14, PIERRE_CLAIRE);
                m.cylindre(r, [66.0, sy * 26.0, 36.4], 3.1, 1.1, 14, PIERRE_OMBRE);
                m.cone_tronque(r, [66.0, sy * 26.0, 37.5], 1.2, 0.5, 4.8, 8, BRONZE_CLAIR);
            }
        }
        Monument::LionDenfert => {
            // Piédestal à degrés + Lion de Belfort couché reconnaissable
            m.boite(r, [0.0, 0.0, 0.0], [9.5, 5.0], 1.0, PIERRE_OMBRE);
            m.boite(r, [0.0, 0.0, 1.0], [8.2, 4.0], 4.2, PIERRE_CLAIRE);
            m.boite(r, [0.0, 0.0, 5.2], [8.6, 4.4], 0.6, PIERRE_OMBRE);
            // Corps, crinière, tête et pattes avant en bronze
            m.boite(r, [-1.2, 0.0, 5.8], [4.6, 1.9], 2.8, BRONZE);
            m.boite(r, [3.2, 0.0, 6.2], [2.2, 2.2], 3.4, BRONZE_CLAIR); // crinière
            m.boite(r, [5.1, 0.0, 7.2], [1.4, 1.3], 1.9, BRONZE_CLAIR); // museau
            m.boite(r, [4.6, -1.2, 5.8], [2.4, 0.55], 0.9, BRONZE);
            m.boite(r, [4.6, 1.2, 5.8], [2.4, 0.55], 0.9, BRONZE);
        }
        Monument::TourMontparnasse => {
            // Gratte-ciel en verre fumé avec nervures métalliques, couronne technique et antennes
            m.boite(r, [0.0, 0.0, 0.0], [33.0, 21.0], 10.0, PIERRE_OMBRE); // socle
            m.boite(r, [0.0, 0.0, 10.0], [28.0, 16.5], 122.0, VERRE_SOMBRE);
            for k in -4..=4 {
                m.boite(r, [k as f32 * 6.0, 0.0, 10.0], [0.55, 17.0], 122.0, FER);
            }
            for z in [40.0f32, 70.0, 100.0] {
                m.boite(r, [0.0, 0.0, z], [28.3, 16.8], 1.4, ARDOISE_CLAIRE);
            }
            m.boite(r, [0.0, 0.0, 132.0], [26.0, 14.5], 4.5, ARDOISE_CLAIRE);
            m.cylindre(r, [6.0, 0.0, 136.5], 0.45, 14.0, 6, BLANC);
            m.cylindre(r, [-8.0, 0.0, 136.5], 0.35, 10.0, 6, BLANC);
        }
        Monument::FontaineChatelet => {
            // Fontaine du Palmier avec 4 sphinx en bronze et Victoire dorée
            m.cylindre(r, [0.0, 0.0, 0.0], 10.2, 0.7, 20, PIERRE_OMBRE);
            m.cylindre(r, [0.0, 0.0, 0.7], 9.0, 1.0, 20, PIERRE);
            m.cylindre(r, [0.0, 0.0, 1.6], 8.2, 0.08, 20, EAU);
            m.boite(r, [0.0, 0.0, 1.2], [3.0, 3.0], 4.2, PIERRE_CLAIRE);
            for k in 0..4 {
                let (s, c) = geo::sin_cos(k as f32 * core::f32::consts::FRAC_PI_2 + 0.785);
                m.boite(r, [c * 4.4, s * 4.4, 1.7], [1.1, 1.1], 1.8, BRONZE);
            }
            m.cylindre(r, [0.0, 0.0, 5.4], 1.15, 14.5, 12, PIERRE_CLAIRE);
            for z in [9.0f32, 13.0, 17.0] {
                m.cylindre(r, [0.0, 0.0, z], 1.32, 0.55, 12, OR);
            }
            m.cone_tronque(r, [0.0, 0.0, 19.9], 1.15, 1.8, 1.4, 12, BRONZE_CLAIR);
            m.cone_tronque(r, [0.0, 0.0, 21.3], 0.85, 0.0, 3.6, 8, OR);
        }
    }
}
