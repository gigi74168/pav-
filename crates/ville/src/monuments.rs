//! Monuments et bâtiments officiels en low-poly, reconnaissables à leur silhouette.

use crate::maillage::{Maillage, Repere};
use crate::masque::{BATI, Masque};
use crate::rgba;
use pave_data::carte::{Carte, Monument};
use pave_data::geo::{self, V2};

const PIERRE: u32 = rgba(232, 222, 198, 255);
const PIERRE_CLAIRE: u32 = rgba(240, 233, 214, 255);
const PIERRE_OMBRE: u32 = rgba(206, 195, 172, 255);
const ARDOISE: u32 = rgba(88, 97, 110, 255);
const BRONZE: u32 = rgba(72, 96, 84, 255);
const OR: u32 = rgba(216, 174, 72, 255);
const VERRE: u32 = rgba(128, 156, 172, 255);
const SOMBRE: u32 = rgba(58, 62, 72, 255);
const EAU: u32 = rgba(110, 156, 180, 255);
const BLEU: u32 = rgba(40, 70, 150, 255);
const BLANC: u32 = rgba(240, 240, 240, 255);
const ROUGE: u32 = rgba(200, 50, 50, 255);

/// Emprise au sol (demi-dimensions locales) réservée pour chaque monument.
fn emprise(g: Monument) -> V2 {
    match g {
        Monument::ColonneJuillet => [10.0, 10.0],
        Monument::Marianne => [11.0, 11.0],
        Monument::ArcTriomphe => [20.0, 12.0],
        Monument::PalaisBourbon => [40.0, 34.0],
        Monument::HotelDeVille => [50.0, 28.0],
        Monument::Elysee => [36.0, 32.0],
        Monument::Beauvau => [24.0, 15.0],
        Monument::Matignon => [30.0, 16.0],
        Monument::Senat => [46.0, 24.0],
        Monument::Gare => [54.0, 46.0],
        Monument::Obelisque => [4.0, 4.0],
        Monument::ColonnesNation => [8.0, 8.0],
        Monument::LionDenfert => [8.0, 5.0],
        Monument::TourMontparnasse => [30.0, 20.0],
        Monument::FontaineChatelet => [9.0, 9.0],
    }
}

fn drapeau(m: &mut Maillage, r: &Repere, x: f32, y: f32, z: f32) {
    m.cylindre(r, [x, y, z], 0.25, 9.0, 4, SOMBRE);
    for (k, c) in [BLEU, BLANC, ROUGE].into_iter().enumerate() {
        m.boite(
            r,
            [x + 0.3 + 1.0 * k as f32 + 0.5, y, z + 6.5],
            [0.5, 0.05],
            2.2,
            c,
        );
    }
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
            m.boite(r, [0.0, 0.0, 0.0], [8.0, 8.0], 4.0, PIERRE_OMBRE);
            m.cylindre(r, [0.0, 0.0, 4.0], 3.4, 4.0, 12, PIERRE);
            m.cylindre(r, [0.0, 0.0, 8.0], 2.2, 34.0, 12, BRONZE);
            m.cylindre(r, [0.0, 0.0, 42.0], 2.8, 1.2, 12, BRONZE);
            m.cone_tronque(r, [0.0, 0.0, 43.2], 1.2, 0.0, 5.5, 6, OR); // le Génie de la Liberté
        }
        Monument::Marianne => {
            m.cylindre(r, [0.0, 0.0, 0.0], 10.0, 1.5, 16, PIERRE_OMBRE);
            m.cylindre(r, [0.0, 0.0, 1.5], 4.5, 10.0, 12, PIERRE);
            for k in 0..3 {
                let (s, c) = geo::sin_cos(k as f32 * 2.094 + 0.5);
                m.cylindre(r, [c * 6.5, s * 6.5, 1.5], 1.0, 4.0, 6, BRONZE);
            }
            m.cone_tronque(r, [0.0, 0.0, 11.5], 1.9, 1.2, 7.0, 8, BRONZE);
            m.cone_tronque(r, [0.0, 0.0, 18.5], 0.9, 0.0, 2.0, 6, BRONZE);
            m.cylindre(r, [1.6, 0.0, 17.0], 0.25, 5.0, 4, BRONZE); // le rameau levé
        }
        Monument::ArcTriomphe => {
            let (w, d) = (17.0, 8.5);
            for sx in [-1.0f32, 1.0] {
                let cx = sx * 11.25;
                for sy in [-1.0f32, 1.0] {
                    m.boite(r, [cx, sy * 5.75, 0.0], [5.75, 2.75], 14.0, PIERRE_CLAIRE);
                }
                m.boite(r, [cx, 0.0, 14.0], [5.75, d], 12.0, PIERRE_CLAIRE);
            }
            m.boite(r, [0.0, 0.0, 22.0], [5.5, d], 4.0, PIERRE_CLAIRE);
            m.boite(r, [0.0, 0.0, 26.0], [w, d], 7.0, PIERRE_CLAIRE);
            m.boite(r, [0.0, 0.0, 33.0], [w + 0.6, d + 0.6], 1.4, PIERRE);
            m.boite(r, [0.0, 0.0, 34.4], [w, d], 3.6, PIERRE_CLAIRE);
        }
        Monument::PalaisBourbon => {
            m.boite(r, [0.0, 0.0, 0.0], [36.0, 22.0], 18.0, PIERRE);
            m.toit(r, [0.0, 0.0, 18.0], [36.0, 22.0], 5.0, ARDOISE);
            m.boite(r, [0.0, 26.0, 0.0], [20.0, 5.0], 2.0, PIERRE_OMBRE);
            for k in 0..12 {
                let x = -16.5 + 3.0 * k as f32;
                m.cylindre(r, [x, 27.0, 2.0], 0.9, 15.0, 8, PIERRE_CLAIRE);
            }
            m.boite(r, [0.0, 26.0, 17.0], [18.5, 3.6], 2.4, PIERRE_CLAIRE);
            // Fronton triangulaire
            let (y0, y1, z0, z1) = (22.4, 29.6, 19.4, 26.0);
            m.polygone(
                r,
                &[[18.5, y1, z0], [-18.5, y1, z0], [0.0, y1, z1]],
                PIERRE_CLAIRE,
            );
            m.quad(
                r,
                [18.5, y1, z0],
                [0.0, y1, z1],
                [0.0, y0, z1],
                [18.5, y0, z0],
                ARDOISE,
            );
            m.quad(
                r,
                [0.0, y1, z1],
                [-18.5, y1, z0],
                [-18.5, y0, z0],
                [0.0, y0, z1],
                ARDOISE,
            );
            m.boite(r, [0.0, 33.0, 0.0], [21.0, 2.0], 0.8, PIERRE_OMBRE);
            drapeau(m, r, 0.0, 0.0, 23.0);
        }
        Monument::HotelDeVille => {
            m.boite(r, [0.0, 0.0, 0.0], [44.0, 22.0], 19.0, PIERRE_CLAIRE);
            m.toit(r, [0.0, 0.0, 19.0], [44.0, 22.0], 9.0, ARDOISE);
            for sx in [-1.0f32, 1.0] {
                for sy in [-1.0f32, 1.0] {
                    m.boite(
                        r,
                        [sx * 40.0, sy * 17.0, 0.0],
                        [8.0, 8.0],
                        23.0,
                        PIERRE_CLAIRE,
                    );
                    m.pyramide(r, [sx * 40.0, sy * 17.0, 23.0], [8.0, 8.0], 11.0, ARDOISE);
                }
            }
            m.boite(r, [0.0, 0.0, 0.0], [10.0, 23.0], 24.0, PIERRE_CLAIRE);
            m.pyramide(r, [0.0, 0.0, 24.0], [10.0, 10.0], 9.0, ARDOISE);
            m.boite(r, [0.0, 0.0, 30.0], [2.6, 2.6], 7.0, PIERRE_CLAIRE);
            m.pyramide(r, [0.0, 0.0, 37.0], [3.2, 3.2], 6.0, ARDOISE);
            drapeau(m, r, 0.0, 0.0, 43.0);
        }
        Monument::Elysee => {
            m.boite(r, [0.0, -6.0, 0.0], [32.0, 8.0], 15.0, PIERRE_CLAIRE);
            m.toit(r, [0.0, -6.0, 15.0], [32.0, 8.0], 5.0, ARDOISE);
            for sx in [-1.0f32, 1.0] {
                m.boite(r, [sx * 27.0, 12.0, 0.0], [5.0, 12.0], 12.0, PIERRE_CLAIRE);
                m.toit(r, [sx * 27.0, 12.0, 12.0], [5.0, 12.0], 3.5, ARDOISE);
            }
            m.boite(r, [0.0, 26.0, 0.0], [22.0, 0.8], 5.0, PIERRE);
            m.boite(r, [0.0, 26.0, 0.0], [4.0, 1.2], 8.0, PIERRE_CLAIRE); // le portail
            drapeau(m, r, 0.0, -6.0, 20.0);
        }
        Monument::Beauvau => {
            m.boite(r, [0.0, 0.0, 0.0], [22.0, 12.0], 16.0, PIERRE);
            m.toit(r, [0.0, 0.0, 16.0], [22.0, 12.0], 5.0, ARDOISE);
            drapeau(m, r, 0.0, -12.5, 16.0);
        }
        Monument::Matignon => {
            m.boite(r, [0.0, 0.0, 0.0], [26.0, 10.0], 15.0, PIERRE_CLAIRE);
            m.toit(r, [0.0, 0.0, 15.0], [26.0, 10.0], 5.0, ARDOISE);
            for sx in [-1.0f32, 1.0] {
                m.boite(r, [sx * 22.0, 12.0, 0.0], [4.0, 6.0], 10.0, PIERRE);
            }
            drapeau(m, r, 0.0, 0.0, 20.0);
        }
        Monument::Senat => {
            m.boite(r, [0.0, 0.0, 0.0], [38.0, 18.0], 19.0, PIERRE);
            m.toit(r, [0.0, 0.0, 19.0], [38.0, 18.0], 6.0, ARDOISE);
            for sx in [-1.0f32, 1.0] {
                m.boite(r, [sx * 38.0, 0.0, 0.0], [8.0, 22.0], 21.0, PIERRE);
                m.pyramide(r, [sx * 38.0, 0.0, 21.0], [8.0, 22.0], 7.0, ARDOISE);
            }
            m.boite(r, [0.0, 0.0, 0.0], [10.0, 20.0], 24.0, PIERRE_CLAIRE);
            m.cylindre(r, [0.0, 0.0, 24.0], 8.0, 3.0, 8, PIERRE_CLAIRE);
            m.dome(r, [0.0, 0.0, 27.0], 8.0, 9.0, 8, 3, ARDOISE);
            m.cylindre(r, [0.0, 0.0, 35.5], 1.4, 3.0, 6, PIERRE_CLAIRE);
            drapeau(m, r, 0.0, 0.0, 38.0);
        }
        Monument::Gare => {
            // Façade côté parvis (local -y), grande halle vitrée derrière.
            m.boite(r, [0.0, -38.0, 0.0], [52.0, 7.0], 21.0, PIERRE_CLAIRE);
            m.boite(r, [0.0, -38.0, 21.0], [14.0, 7.0], 6.0, PIERRE_CLAIRE);
            m.voute(r, 0.0, -31.0, -31.0 + 0.1, 12.0, 4.0, 13.0, 8, VERRE); // rosace
            m.boite(r, [0.0, 8.0, 0.0], [40.0, 40.0], 10.0, PIERRE_OMBRE);
            m.voute(r, 0.0, -31.0, 46.0, 38.0, 10.0, 18.0, 10, VERRE);
            m.boite(r, [0.0, 4.0, 0.0], [0.8, 4.0], 2.0, SOMBRE); // horloge
        }
        Monument::Obelisque => {
            m.boite(r, [0.0, 0.0, 0.0], [3.2, 3.2], 3.2, PIERRE_OMBRE);
            m.tronc(
                r,
                [0.0, 0.0, 3.2],
                1.25,
                0.85,
                20.0,
                rgba(206, 176, 136, 255),
            );
            m.tronc(r, [0.0, 0.0, 23.2], 0.85, 0.0, 2.4, OR);
            for sy in [-1.0f32, 1.0] {
                m.cylindre(r, [0.0, sy * 48.0, 0.0], 8.0, 1.2, 14, PIERRE_OMBRE);
                m.cylindre(r, [0.0, sy * 48.0, 1.2], 7.0, 0.05, 14, EAU);
                m.cylindre(r, [0.0, sy * 48.0, 0.0], 1.2, 7.0, 8, BRONZE);
            }
        }
        Monument::ColonnesNation => {
            m.cylindre(r, [0.0, 0.0, 0.0], 15.0, 1.0, 16, PIERRE_OMBRE);
            m.cylindre(r, [0.0, 0.0, 1.0], 13.5, 0.05, 16, EAU);
            m.boite(r, [0.0, 0.0, 1.0], [3.0, 3.0], 3.0, PIERRE);
            m.cone_tronque(r, [0.0, 0.0, 4.0], 2.4, 1.0, 6.0, 8, BRONZE);
            for sy in [-1.0f32, 1.0] {
                m.boite(r, [58.0, sy * 22.0, 0.0], [4.0, 4.0], 6.0, PIERRE);
                m.cylindre(r, [58.0, sy * 22.0, 6.0], 2.2, 24.0, 10, PIERRE_CLAIRE);
                m.cone_tronque(r, [58.0, sy * 22.0, 30.0], 1.2, 0.6, 4.0, 6, BRONZE);
            }
        }
        Monument::LionDenfert => {
            m.boite(r, [0.0, 0.0, 0.0], [7.0, 3.5], 4.0, PIERRE);
            m.boite(r, [-0.5, 0.0, 4.0], [4.0, 1.6], 2.6, BRONZE);
            m.boite(r, [3.4, 0.0, 5.0], [1.3, 1.5], 2.6, BRONZE);
        }
        Monument::TourMontparnasse => {
            m.boite(
                r,
                [0.0, 0.0, 0.0],
                [28.0, 17.0],
                118.0,
                rgba(52, 58, 68, 255),
            );
            m.boite(
                r,
                [0.0, 0.0, 118.0],
                [26.0, 15.0],
                4.0,
                rgba(80, 88, 100, 255),
            );
        }
        Monument::FontaineChatelet => {
            m.cylindre(r, [0.0, 0.0, 0.0], 8.0, 1.0, 14, PIERRE_OMBRE);
            m.cylindre(r, [0.0, 0.0, 1.0], 7.0, 0.05, 14, EAU);
            m.cylindre(r, [0.0, 0.0, 0.0], 2.0, 4.0, 8, PIERRE);
            m.cylindre(r, [0.0, 0.0, 4.0], 1.0, 12.0, 8, PIERRE_CLAIRE);
            m.cone_tronque(r, [0.0, 0.0, 16.0], 0.9, 0.0, 3.0, 6, OR);
        }
    }
}
