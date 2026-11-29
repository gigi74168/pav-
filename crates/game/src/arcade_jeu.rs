//! Mode Arcade côté jeu : préparation en 4 étapes (parcours, ambiance, manifs sauvages,
//! police), taps sur la carte, partie de 5 minutes et bilan de « normalité ».
//! La logique de simulation est dans [`pave_sim::arcade`].

use pave_data::geo::{self, V2};
use pave_data::graphe::Graphe;
use pave_sim::arcade::{MAX_POLICE, MAX_SAUVAGES};
use pave_sim::rng::Pcg32;
use pave_sim::{Ambiance, EtatAgent, EtatSauvage, ManifSauvage, MoteurArcade, Posture};
use pave_ville::{Maillage, Repere, rgba};
use wasm_bindgen::prelude::*;

use crate::editeur::{Editeur, Outil};
use crate::partie::{ModeJeu, PhasePartie};
use crate::{CARTE, POLICE, SOCIETE};
use crate::{COULEUR_DISPERSE, Game, avec_cap};
use pave_data::carte::Carte;
use pave_data::police::{CataloguePolice, Difficulte, Doctrine};
use pave_data::societe::CatalogueSociete;
use pave_sim::{DispositifPolice, Manif, MoteurSociete, ParamsManif};

const COULEUR_SAUVAGE: u32 = rgba(240, 122, 36, 255);
const COULEUR_ENCADREE: u32 = rgba(64, 186, 120, 255);
const COULEUR_DEBORDEMENT: u32 = rgba(214, 40, 40, 255);

/// Couleur d'une manif sauvage selon son état (agents et marqueurs).
fn couleur_etat(e: EtatSauvage) -> u32 {
    match e {
        EtatSauvage::EnRoute => COULEUR_SAUVAGE,
        EtatSauvage::Encadree | EtatSauvage::Rassemblee => COULEUR_ENCADREE,
        EtatSauvage::Bloquee => COULEUR_DISPERSE,
        EtatSauvage::Debordement => COULEUR_DEBORDEMENT,
    }
}

/// Agent `k` (indice global parmi toutes les manifs sauvages) pour le rendu : (x, y, couleur+cap).
pub(crate) fn agent_sauvage(
    sauvages: &[ManifSauvage],
    mut k: usize,
    alpha: f32,
) -> (f32, f32, u32) {
    for s in sauvages {
        let m = &s.manif;
        if k < m.len() {
            let x = m.px[k] + (m.x[k] - m.px[k]) * alpha;
            let y = m.py[k] + (m.y[k] - m.py[k]) * alpha;
            let col = if m.etat[k] == EtatAgent::Disperse {
                COULEUR_DISPERSE
            } else {
                couleur_etat(s.etat)
            };
            return (x, y, avec_cap(col, m.x[k] - m.px[k], m.y[k] - m.py[k]));
        }
        k -= m.len();
    }
    (1.0e7, 1.0e7, 0)
}

/// Marqueurs 3D : losange flottant au-dessus de chaque manif sauvage, balise rouge sur le lieu
/// sensible qu'elle vise, fanion au point de départ.
pub(crate) fn marqueurs_arcade(a: &MoteurArcade, graphe: &Graphe, temps: f32, out: &mut Maillage) {
    let pulse = 1.0 + 0.12 * (temps * 4.0).sin();
    for s in &a.sauvages {
        let col = couleur_etat(s.etat);
        // Grand losange au-dessus de la tête du petit cortège (visible même de loin).
        let r = Repere {
            origine: s.tete,
            dir: [1.0, 0.0],
            z: 26.0 + 3.0 * (temps * 3.0).sin(),
        };
        out.cone_tronque(&r, [0.0, 0.0, 0.0], 0.0, 9.0 * pulse, 10.0, 4, col);
        out.cone_tronque(&r, [0.0, 0.0, 10.0], 9.0 * pulse, 0.0, 10.0, 4, col);
        // Fanion au point de départ.
        let d = graphe.noeuds[s.depart as usize].pos;
        let rd = Repere {
            origine: d,
            dir: [1.0, 0.0],
            z: 0.0,
        };
        out.cylindre(&rd, [0.0, 0.0, 0.0], 0.8, 22.0, 6, rgba(60, 60, 66, 255));
        out.boite(&rd, [4.5, 0.0, 15.0], [4.0, 0.3], 6.5, col);
        // Balise sur le lieu sensible visé tant que le cortège n'est pas maîtrisé.
        if matches!(s.etat, EtatSauvage::EnRoute | EtatSauvage::Debordement) {
            let z = &graphe.zones_sensibles[s.zone];
            let rz = Repere {
                origine: z.centre,
                dir: [1.0, 0.0],
                z: 0.0,
            };
            out.cylindre(
                &rz,
                [0.0, 0.0, 0.0],
                9.0 * pulse,
                0.5,
                20,
                COULEUR_DEBORDEMENT,
            );
            out.cone_tronque(&rz, [0.0, 0.0, 0.5], 1.6, 0.6, 22.0, 8, COULEUR_DEBORDEMENT);
        }
    }
}

impl Game {
    fn noeud_sous_ecran(&self, x: f32, y: f32) -> Option<(u16, V2)> {
        let ed = self.editeur.as_ref()?;
        let p = Editeur::sol_sous(&self.camera, self.controle.ecran, x, y)?;
        let nid = ed.graphe.noeud_le_plus_proche(p, 450.0)?;
        Some((nid, ed.graphe.noeuds[nid as usize].pos))
    }

    fn nb_police_placee(&self) -> usize {
        self.police
            .as_ref()
            .map_or(0, |p| p.unites.iter().filter(|u| !u.en_reserve).count())
    }

    /// Place immédiatement une unité de réserve sur `nid` (préparation) ou l'y envoie (en jeu).
    fn placer_police(&mut self, nid: u16, instantane: bool) -> bool {
        let posture = self.arcade_posture;
        let (Some(p), Some(ed)) = (&mut self.police, &self.editeur) else {
            return false;
        };
        let Some(u) = p.unites.iter_mut().find(|u| u.en_reserve) else {
            return false;
        };
        let id = u.id;
        if instantane {
            let pos = ed.graphe.noeuds[nid as usize].pos;
            u.en_reserve = false;
            u.pos = pos;
            u.px = pos[0];
            u.py = pos[1];
            u.noeud = nid;
            u.cible_noeud = nid;
            u.arete = ed.graphe.adjacence[nid as usize]
                .first()
                .map_or(0, |&(_, e)| e);
            u.posture = posture;
            true
        } else {
            p.ordonner_unite(id, nid, posture)
        }
    }

    fn ambiance_arcade(&self) -> Ambiance {
        self.arcade
            .as_ref()
            .map_or(Ambiance::Animee, |a| a.ambiance)
    }
}

#[wasm_bindgen]
impl Game {
    /// Étapes 1 et 2 : prépare une partie Arcade avec un parcours tout prêt et une ambiance.
    /// Peut être rappelée pour changer de parcours ou d'ambiance (repart de zéro).
    pub fn arcade_commencer(&mut self, preset: &str, ambiance: &str) {
        self.lecteur_replay = None;
        self.partie.demarrer(ModeJeu::Arcade, "rapide");
        self.camp = ModeJeu::Arcade.camp_initial();
        self.unite_sel = None;
        self.heure = self.partie.heure_debut;
        self.charger_parcours_preset(preset);
        if let Some(ed) = &mut self.editeur {
            ed.set_outil(Outil::Explorer);
        }
        self.manif_reinitialiser();
        if let Some(p) = &mut self.police {
            for u in &mut p.unites {
                u.en_reserve = true;
                u.posture = Posture::Observation;
            }
        }
        self.arcade = Some(MoteurArcade::new(
            Ambiance::depuis_str(ambiance),
            self.graine,
        ));
        self.arcade_posture = Posture::Escorte;
        self.manif_en_cours = false;
        self.partie.camera_auto = false;
    }

    /// Change seulement l'ambiance (étape 2) en gardant le reste de la préparation.
    pub fn arcade_set_ambiance(&mut self, ambiance: &str) {
        if let Some(a) = &mut self.arcade {
            a.ambiance = Ambiance::depuis_str(ambiance);
        }
    }

    pub fn arcade_actif(&self) -> bool {
        self.arcade.is_some() && self.partie.mode == ModeJeu::Arcade
    }

    /// Posture des prochaines unités : "encadrer" (escorte) ou "bloquer" (barrage).
    pub fn arcade_set_posture(&mut self, p: &str) {
        self.arcade_posture = if p == "bloquer" {
            Posture::Barrage
        } else {
            Posture::Escorte
        };
    }

    /// Tap sur la carte. `quoi` : "sauvage" (étape 3), "police" (étape 4) ou "jeu" (partie).
    /// Renvoie un court message pour l'interface (vide si rien ne s'est passé).
    pub fn arcade_tap(&mut self, quoi: &str, x: f32, y: f32) -> String {
        if self.arcade.is_none() {
            return String::new();
        }
        let Some((nid, _)) = self.noeud_sous_ecran(x, y) else {
            return "Touche une rue ou une place.".into();
        };
        match quoi {
            "sauvage" => {
                let (Some(a), Some(ed)) = (&mut self.arcade, &self.editeur) else {
                    return String::new();
                };
                if a.sauvages.len() >= MAX_SAUVAGES {
                    return format!("Maximum {MAX_SAUVAGES} manifs sauvages.");
                }
                if a.ajouter_sauvage(&ed.graphe, nid) {
                    let s = a.sauvages.last().unwrap();
                    let nom = ed.graphe.zones_sensibles[s.zone].nom.clone();
                    format!("Manif sauvage posée : elle file vers {nom} !")
                } else {
                    "Trop près d'un lieu sensible, choisis un autre endroit.".into()
                }
            }
            "police" => {
                if self.nb_police_placee() >= MAX_POLICE {
                    return format!("Maximum {MAX_POLICE} unités de police.");
                }
                if self.placer_police(nid, true) {
                    if self.arcade_posture == Posture::Barrage {
                        "🚧 Barrage posé.".into()
                    } else {
                        "🛡 Unité d'encadrement posée.".into()
                    }
                } else {
                    "Plus d'unité disponible.".into()
                }
            }
            _ => {
                // En partie : l'unité placée la plus proche se rend au point touché.
                let posture = self.arcade_posture;
                let (Some(p), Some(ed)) = (&mut self.police, &self.editeur) else {
                    return String::new();
                };
                let cpos = ed.graphe.noeuds[nid as usize].pos;
                let best = p
                    .unites
                    .iter()
                    .filter(|u| !u.en_reserve)
                    .min_by(|a, b| {
                        geo::len(geo::sub(a.pos, cpos)).total_cmp(&geo::len(geo::sub(b.pos, cpos)))
                    })
                    .map(|u| u.id);
                match best {
                    Some(id) => {
                        p.ordonner_unite(id, nid, posture);
                        self.unite_sel = Some(id);
                        "🚓 Unité en route !".into()
                    }
                    None => {
                        if self.placer_police(nid, false) {
                            "🚓 Unité en route !".into()
                        } else {
                            String::new()
                        }
                    }
                }
            }
        }
    }

    /// Retire la dernière manif sauvage ("sauvage") ou la dernière unité posée ("police").
    pub fn arcade_retirer_dernier(&mut self, quoi: &str) {
        if quoi == "sauvage" {
            if let Some(a) = &mut self.arcade {
                a.retirer_derniere_sauvage();
            }
        } else if let Some(p) = &mut self.police
            && let Some(u) = p.unites.iter_mut().rev().find(|u| !u.en_reserve)
        {
            u.en_reserve = true;
            u.posture = Posture::Observation;
        }
    }

    /// Efface toutes les manifs sauvages ou toute la police posée.
    pub fn arcade_vider(&mut self, quoi: &str) {
        if quoi == "sauvage" {
            if let Some(a) = &mut self.arcade {
                a.sauvages.clear();
            }
        } else if let Some(p) = &mut self.police {
            for u in &mut p.unites {
                u.en_reserve = true;
                u.posture = Posture::Observation;
            }
        }
    }

    /// Pose 2 ou 3 manifs sauvages au hasard (selon l'ambiance), sur des places éloignées du départ.
    pub fn arcade_auto_sauvages(&mut self) {
        let graine = self.graine;
        let nb = match self.ambiance_arcade() {
            Ambiance::Calme => 1,
            Ambiance::Animee => 2,
            Ambiance::Tendue => 3,
        };
        let (Some(a), Some(ed)) = (&mut self.arcade, &self.editeur) else {
            return;
        };
        a.sauvages.clear();
        let depart = ed.etapes.first().copied().unwrap_or(0);
        let p_dep = ed.graphe.noeuds[depart as usize].pos;
        let mut candidats: Vec<u16> = ed
            .graphe
            .noeuds
            .iter()
            .filter(|n| {
                n.lieu.is_some()
                    && !n.sensible
                    && !ed.graphe.adjacence[n.id as usize].is_empty()
                    && geo::len(geo::sub(n.pos, p_dep)) > 400.0
                    && !ed.etapes.contains(&n.id)
                    // Assez près de son lieu sensible pour l'atteindre en 5 minutes.
                    && MoteurArcade::zone_la_plus_proche(&ed.graphe, n.pos).is_some_and(|(zi, _)| {
                        let d = geo::len(geo::sub(n.pos, ed.graphe.zones_sensibles[zi].centre));
                        (350.0..=1100.0).contains(&d)
                    })
            })
            .map(|n| n.id)
            .collect();
        let mut rng = Pcg32::new(graine ^ 0xa4ca_de00, 7);
        // Mélange déterministe, puis on vise d'abord des lieux sensibles tous différents.
        for i in (1..candidats.len()).rev() {
            let j = rng.below(i as u32 + 1) as usize;
            candidats.swap(i, j);
        }
        for distinctes in [true, false] {
            for &nid in &candidats {
                if a.sauvages.len() >= nb {
                    break;
                }
                let pos = ed.graphe.noeuds[nid as usize].pos;
                let zone = MoteurArcade::zone_la_plus_proche(&ed.graphe, pos).map(|z| z.0);
                if distinctes && a.sauvages.iter().any(|s| Some(s.zone) == zone) {
                    continue;
                }
                let _ = a.ajouter_sauvage(&ed.graphe, nid);
            }
        }
    }

    /// Pose automatiquement la police : une unité d'encadrement sur le trajet de chaque manif
    /// sauvage, puis le long du cortège principal.
    pub fn arcade_auto_police(&mut self) {
        self.arcade_vider("police");
        let sauvee = self.arcade_posture;
        self.arcade_posture = Posture::Escorte;
        let mut cibles: Vec<u16> = Vec::new();
        if let (Some(a), Some(ed)) = (&self.arcade, &self.editeur) {
            // Une unité d'encadrement au départ de chaque manif sauvage : elle l'accompagne.
            for s in &a.sauvages {
                cibles.push(s.depart);
            }
            for &e in ed.etapes.iter() {
                cibles.push(e);
            }
        }
        for n in cibles.into_iter().take(MAX_POLICE) {
            self.placer_police(n, true);
        }
        self.arcade_posture = sauvee;
    }

    /// Lance la partie Arcade (5 min).
    pub fn arcade_lancer(&mut self) {
        if let (Some(a), Some(s)) = (&self.arcade, &mut self.societe) {
            a.appliquer_ambiance(s);
        }
        self.partie.phase = PhasePartie::EnCours;
        self.manif_en_cours = true;
        self.partie.camera_auto = true;
    }

    pub fn arcade_nb_sauvages(&self) -> u32 {
        self.arcade.as_ref().map_or(0, |a| a.sauvages.len() as u32)
    }
    pub fn arcade_nb_police(&self) -> u32 {
        self.nb_police_placee() as u32
    }
    pub fn arcade_max_sauvages(&self) -> u32 {
        MAX_SAUVAGES as u32
    }
    pub fn arcade_max_police(&self) -> u32 {
        MAX_POLICE as u32
    }
    /// État de la manif sauvage `i` ("en_route", "encadree", "rassemblee", "bloquee", "debordement").
    pub fn arcade_sauvage_etat(&self, i: usize) -> String {
        self.arcade
            .as_ref()
            .and_then(|a| a.sauvages.get(i))
            .map_or(String::new(), |s| s.etat.id().to_string())
    }
    /// Nom du lieu sensible visé par la manif sauvage `i`.
    pub fn arcade_sauvage_cible(&self, i: usize) -> String {
        match (&self.arcade, &self.editeur) {
            (Some(a), Some(ed)) => a.sauvages.get(i).map_or(String::new(), |s| {
                ed.graphe.zones_sensibles[s.zone].nom.clone()
            }),
            _ => String::new(),
        }
    }
    pub fn arcade_normalite(&self) -> f32 {
        self.arcade.as_ref().map_or(0.0, |a| a.stats.normalite)
    }
    pub fn arcade_etoiles(&self) -> u32 {
        self.arcade.as_ref().map_or(0, |a| a.stats.etoiles as u32)
    }
    /// Points par critère : 0 avancée (/30), 1 calme (/25), 2 revendications (/25),
    /// 3 encadrement (/10), 4 sans heurts (/10).
    pub fn arcade_points(&self, i: u32) -> f32 {
        self.arcade.as_ref().map_or(0.0, |a| match i {
            0 => a.stats.pts_avancee,
            1 => a.stats.pts_calme,
            2 => a.stats.pts_revendications,
            3 => a.stats.pts_encadrement,
            _ => a.stats.pts_sans_heurts,
        })
    }
    pub fn arcade_debordements(&self) -> u32 {
        self.arcade.as_ref().map_or(0, |a| a.stats.debordements)
    }
    pub fn arcade_encadrees(&self) -> u32 {
        self.arcade.as_ref().map_or(0, |a| a.stats.encadrees)
    }
    /// Une du lendemain selon le résultat.
    pub fn arcade_une(&self) -> String {
        let Some(a) = &self.arcade else {
            return String::new();
        };
        let st = &a.stats;
        let txt = if st.debordements >= 2 {
            "Journée chaotique : les manifs sauvages débordent devant les institutions"
        } else if st.normalite >= 85.0 {
            "Une manifestation exemplaire : les revendications au cœur du débat"
        } else if st.normalite >= 70.0 {
            "Cortège massif et serein, le gouvernement promet de recevoir les syndicats"
        } else if st.normalite >= 50.0 {
            "Une journée de mobilisation contrastée, quelques tensions en marge"
        } else if st.pts_calme < 10.0 {
            "Heurts et gaz : le message des manifestants noyé dans la confusion"
        } else {
            "Un cortège qui peine à se faire entendre"
        };
        txt.to_string()
    }
}

/// Sonde de déterminisme du mode Arcade (cortège + manif sauvage encadrée + société) : natif = wasm.
#[wasm_bindgen]
pub fn sonde_arcade(graine: u32, agents: u32, ticks: u32) -> String {
    format!("{:016x}", simuler(graine as u64, agents, ticks, true).0)
}

/// Partie arcade complète et sans rendu (sondes et tests).
fn simuler(graine: u64, agents: u32, ticks: u32, avec_police: bool) -> (u64, f32, u32) {
    let carte = Carte::depuis_binaire(CARTE).unwrap();
    let g = Graphe::depuis_carte(&carte);
    let rep = g.noeud_du_lieu(&carte, "republique").unwrap();
    let bas = g.noeud_du_lieu(&carte, "bastille").unwrap();
    let nat = g.noeud_du_lieu(&carte, "nation").unwrap();
    let mut m = Manif::new(g.clone(), &[rep, bas, nat], ParamsManif { graine, agents });
    let mut p = DispositifPolice::new(
        &g,
        CataloguePolice::depuis_binaire(POLICE).unwrap(),
        Difficulte::Normal,
        Doctrine::Escorte,
        graine,
    );
    p.deployer_initial(&g);
    for u in &mut p.unites {
        u.en_reserve = true;
    }
    let mut s = MoteurSociete::new(
        &carte,
        &g,
        CatalogueSociete::depuis_binaire(SOCIETE).unwrap(),
        graine,
    );
    let mut a = MoteurArcade::new(Ambiance::Animee, graine);
    // Départ à 500–800 m d'un lieu sensible, comme le tirage « au hasard » du jeu.
    let depart = g
        .noeuds
        .iter()
        .filter(|n| !n.sensible && !g.adjacence[n.id as usize].is_empty())
        .find(|n| {
            MoteurArcade::zone_la_plus_proche(&g, n.pos).is_some_and(|(zi, _)| {
                let d = geo::len(geo::sub(n.pos, g.zones_sensibles[zi].centre));
                (500.0..=800.0).contains(&d)
            })
        })
        .map(|n| n.id)
        .unwrap();
    assert!(a.ajouter_sauvage(&g, depart));
    if avec_police {
        // Une unité d'encadrement posée sur le départ de la manif sauvage.
        let d = a.sauvages[0].depart;
        let u = &mut p.unites[0];
        u.en_reserve = false;
        u.pos = g.noeuds[d as usize].pos;
        u.noeud = d;
        u.cible_noeud = d;
        u.posture = Posture::Escorte;
    }
    a.appliquer_ambiance(&mut s);
    for _ in 0..ticks {
        p.step(&mut m, false, false);
        m.step();
        s.step(&mut m, &mut p);
        a.step(&m, &p, &mut s, &g);
    }
    (a.empreinte(), a.stats.normalite, a.stats.encadrees)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arcade_deterministe_et_borne() {
        let (h1, n1, _) = simuler(7, 1500, 1600, false);
        let (h2, n2, _) = simuler(7, 1500, 1600, false);
        assert_eq!(h1, h2);
        assert_eq!(n1.to_bits(), n2.to_bits());
        assert!((0.0..=100.0).contains(&n1));
    }

    #[test]
    fn police_au_depart_encadre_la_sauvage() {
        let (_, _, enc) = simuler(3, 1500, 1600, true);
        assert_eq!(enc, 1, "la manif sauvage devrait être encadrée");
    }

    /// Empreinte de référence : identique en natif et dans le wasm (vérifié en CI).
    #[test]
    fn arcade_golden() {
        assert_eq!(
            sonde_arcade(12345, 1200, 300),
            include_str!("../../../scripts/golden-arcade.txt").trim()
        );
    }
}
