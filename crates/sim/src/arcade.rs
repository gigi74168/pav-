//! Mode Arcade : une partie courte et simple où le joueur tient les deux camps.
//!
//! - Un cortège principal (la [`Manif`] habituelle) suit un parcours tout prêt.
//! - Jusqu'à [`MAX_SAUVAGES`] **manifs sauvages** : petits cortèges indépendants (chacun sa propre
//!   [`Manif`]) qui filent vers le lieu sensible le plus proche de leur point de départ.
//! - Le joueur place la police : une unité proche d'une manif sauvage **l'encadre** (posture
//!   Escorte) ou **la bloque** (Barrage/Refoulement). Une sauvage non encadrée qui atteint son
//!   lieu sensible provoque un **débordement** (tension en hausse, opinion en baisse).
//! - Le but est la **normalité** (0–100) : cortège qui avance, calme, revendications entendues,
//!   sauvages encadrées, peu de heurts.
//!
//! Tout est déterministe (mêmes règles que le reste du crate) et n'altère pas la simulation
//! existante : les empreintes de référence des autres modes ne changent pas.

use pave_data::geo::{self, V2};
use pave_data::graphe::Graphe;

use crate::TICK_HZ;
use crate::hash::Fnv64;
use crate::manif::{EtatAgent, Manif, ParamsManif};
use crate::police::{DispositifPolice, Posture};
use crate::societe::MoteurSociete;

/// Nombre maximal de manifs sauvages.
pub const MAX_SAUVAGES: usize = 3;
/// Nombre maximal d'unités de police placées par le joueur.
pub const MAX_POLICE: usize = 6;
/// Distance tête de cortège ↔ unité de police pour encadrer ou bloquer une manif sauvage (m).
pub const RAYON_INTERVENTION: f32 = 110.0;

/// Ambiance choisie par le joueur : plus ou moins de risque de violence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ambiance {
    Calme,
    Animee,
    Tendue,
}

impl Ambiance {
    pub fn depuis_str(s: &str) -> Self {
        match s {
            "calme" => Ambiance::Calme,
            "tendue" => Ambiance::Tendue,
            _ => Ambiance::Animee,
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Ambiance::Calme => "calme",
            Ambiance::Animee => "animee",
            Ambiance::Tendue => "tendue",
        }
    }
    /// Tolérance aux groupes radicaux fictifs (plus haute = plus visibles et plus d'escalade).
    pub fn tolerance_radicaux(self) -> f32 {
        match self {
            Ambiance::Calme => 0.2,
            Ambiance::Animee => 0.5,
            Ambiance::Tendue => 0.85,
        }
    }
    /// Tension de départ (0–100).
    pub fn tension_initiale(self) -> f32 {
        match self {
            Ambiance::Calme => 8.0,
            Ambiance::Animee => 18.0,
            Ambiance::Tendue => 32.0,
        }
    }
    /// Nombre de personnes dans chaque manif sauvage.
    pub fn taille_sauvage(self) -> u32 {
        match self {
            Ambiance::Calme => 250,
            Ambiance::Animee => 400,
            Ambiance::Tendue => 600,
        }
    }
    /// Multiplicateur des effets négatifs (débordements, marches non encadrées).
    fn severite(self) -> f32 {
        match self {
            Ambiance::Calme => 0.7,
            Ambiance::Animee => 1.0,
            Ambiance::Tendue => 1.45,
        }
    }
}

/// Situation d'une manif sauvage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EtatSauvage {
    /// Elle marche librement vers son lieu sensible.
    EnRoute,
    /// La police l'accompagne : elle arrivera sans débordement.
    Encadree,
    /// Arrivée encadrée : rassemblement autorisé, revendications entendues.
    Rassemblee,
    /// Stoppée par un barrage : elle se disperse.
    Bloquee,
    /// Arrivée sans encadrement au lieu sensible : débordement.
    Debordement,
}

impl EtatSauvage {
    pub fn id(self) -> &'static str {
        match self {
            EtatSauvage::EnRoute => "en_route",
            EtatSauvage::Encadree => "encadree",
            EtatSauvage::Rassemblee => "rassemblee",
            EtatSauvage::Bloquee => "bloquee",
            EtatSauvage::Debordement => "debordement",
        }
    }
}

/// Un petit cortège indépendant parti d'un point choisi par le joueur.
pub struct ManifSauvage {
    pub manif: Manif,
    pub depart: u16,
    pub cible: u16,
    /// Indice dans `graphe.zones_sensibles` du lieu visé.
    pub zone: usize,
    pub etat: EtatSauvage,
    /// Position moyenne de la tête (agents encore en marche).
    pub tete: V2,
}

/// Résultat détaillé de la normalité (points par critère).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StatsArcade {
    /// Score total 0–100.
    pub normalite: f32,
    /// 0 à 3 étoiles.
    pub etoiles: u8,
    /// Avancée du cortège principal (0–30).
    pub pts_avancee: f32,
    /// Calme : tension moyenne basse (0–25).
    pub pts_calme: f32,
    /// Revendications entendues : opinion publique favorable (0–25).
    pub pts_revendications: f32,
    /// Manifs sauvages encadrées (0–10).
    pub pts_encadrement: f32,
    /// Peu de heurts : faible part de dispersés / nassés (0–10).
    pub pts_sans_heurts: f32,
    pub debordements: u32,
    pub encadrees: u32,
    pub tension_moyenne: f32,
}

pub struct MoteurArcade {
    pub ambiance: Ambiance,
    pub sauvages: Vec<ManifSauvage>,
    graine: u64,
    tick: u32,
    somme_tension: f32,
    n_mesures: u32,
    /// « Écoute » des revendications (0–100) : monte quand le cortège défile dans le calme,
    /// baisse avec les débordements, les nasses et la casse.
    ecoute: f32,
    pub stats: StatsArcade,
}

impl MoteurArcade {
    pub fn new(ambiance: Ambiance, graine: u64) -> Self {
        MoteurArcade {
            ambiance,
            sauvages: Vec::with_capacity(MAX_SAUVAGES),
            graine,
            tick: 0,
            somme_tension: 0.0,
            n_mesures: 0,
            ecoute: 40.0,
            stats: StatsArcade::default(),
        }
    }

    /// Règle la société selon l'ambiance (à appeler au lancement de la partie).
    pub fn appliquer_ambiance(&self, societe: &mut MoteurSociete) {
        societe.set_tolerance_radicaux(self.ambiance.tolerance_radicaux());
        societe.stats.tension_globale = self.ambiance.tension_initiale();
    }

    /// Lieu sensible le plus proche d'une position : (indice de zone, nœud du graphe).
    pub fn zone_la_plus_proche(graphe: &Graphe, p: V2) -> Option<(usize, u16)> {
        let mut best: Option<(usize, u16, f32)> = None;
        for (zi, z) in graphe.zones_sensibles.iter().enumerate() {
            let Some(nid) = graphe.noeud_le_plus_proche(z.centre, 320.0) else {
                continue;
            };
            let d = geo::len(geo::sub(p, z.centre));
            if best.is_none_or(|(_, _, bd)| d < bd) {
                best = Some((zi, nid, d));
            }
        }
        best.map(|(zi, nid, _)| (zi, nid))
    }

    /// Ajoute une manif sauvage partant de `depart`. Renvoie faux si le maximum est atteint ou
    /// si le départ est déjà sur un lieu sensible.
    pub fn ajouter_sauvage(&mut self, graphe: &Graphe, depart: u16) -> bool {
        if self.sauvages.len() >= MAX_SAUVAGES || depart as usize >= graphe.noeuds.len() {
            return false;
        }
        let p = graphe.noeuds[depart as usize].pos;
        let Some((zone, cible)) = Self::zone_la_plus_proche(graphe, p) else {
            return false;
        };
        if cible == depart || self.sauvages.iter().any(|s| s.depart == depart) {
            return false;
        }
        let k = self.sauvages.len() as u64;
        let manif = Manif::new(
            graphe.clone(),
            &[depart, cible],
            ParamsManif {
                graine: self.graine ^ (0x5a5a_0000 + k * 7919),
                agents: self.ambiance.taille_sauvage(),
            },
        );
        self.sauvages.push(ManifSauvage {
            manif,
            depart,
            cible,
            zone,
            etat: EtatSauvage::EnRoute,
            tete: p,
        });
        true
    }

    /// Retire la dernière manif sauvage posée.
    pub fn retirer_derniere_sauvage(&mut self) -> bool {
        self.sauvages.pop().is_some()
    }

    /// Nombre total d'agents des manifs sauvages.
    pub fn nb_agents_sauvages(&self) -> usize {
        self.sauvages.iter().map(|s| s.manif.len()).sum()
    }

    /// Un tick de jeu arcade (à appeler après le tick du cortège principal et de la société).
    pub fn step(
        &mut self,
        principale: &Manif,
        police: &DispositifPolice,
        societe: &mut MoteurSociete,
        graphe: &Graphe,
    ) {
        self.tick += 1;
        let sev = self.ambiance.severite();
        for s in &mut self.sauvages {
            s.manif.step();
            if !self.tick.is_multiple_of(5) {
                continue;
            }
            // Tête de la sauvage : moyenne des agents encore en marche (échantillon déterministe).
            let n = s.manif.len();
            let pas = (n / 60).max(1);
            let (mut sx, mut sy, mut c) = (0.0f32, 0.0f32, 0u32);
            // Distance au carrefour visé du manifestant le plus avancé (front du cortège).
            let pc = graphe.noeuds[s.cible as usize].pos;
            let mut front2 = f32::INFINITY;
            let mut i = 0;
            while i < n {
                if s.manif.etat[i] != EtatAgent::Disperse {
                    let dx = s.manif.x[i] - pc[0];
                    let dy = s.manif.y[i] - pc[1];
                    front2 = front2.min(dx * dx + dy * dy);
                }
                if !matches!(s.manif.etat[i], EtatAgent::Disperse | EtatAgent::Arrive) {
                    sx += s.manif.x[i];
                    sy += s.manif.y[i];
                    c += 1;
                }
                i += pas;
            }
            if c > 0 {
                s.tete = [sx / c as f32, sy / c as f32];
            }

            if s.etat == EtatSauvage::EnRoute {
                // Intervention de la police la plus proche de la tête.
                let mut proche: Option<(Posture, f32)> = None;
                for u in &police.unites {
                    if u.en_reserve {
                        continue;
                    }
                    let d = geo::len(geo::sub(u.pos, s.tete));
                    if d <= RAYON_INTERVENTION && proche.is_none_or(|(_, bd)| d < bd) {
                        proche = Some((u.posture, d));
                    }
                }
                match proche {
                    Some((Posture::Barrage | Posture::Refoulement, _)) => {
                        s.etat = EtatSauvage::Bloquee;
                        self.ecoute = (self.ecoute - 3.0).max(0.0);
                        s.manif.disperser_zone(s.tete, 140.0);
                        societe.stats.tension_globale =
                            (societe.stats.tension_globale + 2.5 * sev).min(100.0);
                    }
                    Some(_) => {
                        s.etat = EtatSauvage::Encadree;
                        societe.stats.tension_globale =
                            (societe.stats.tension_globale - 1.5).max(0.0);
                    }
                    None => {
                        // Marche non déclarée et non encadrée : la tension grimpe doucement.
                        if self.tick.is_multiple_of(20) {
                            societe.stats.tension_globale =
                                (societe.stats.tension_globale + 0.35 * sev).min(100.0);
                        }
                    }
                }
            }

            // Arrivée au lieu sensible.
            if matches!(s.etat, EtatSauvage::EnRoute | EtatSauvage::Encadree) {
                let z = &graphe.zones_sensibles[s.zone];
                let d = geo::len(geo::sub(s.tete, z.centre));
                // La tête du cortège atteint le carrefour visé, ou le gros du cortège les abords du lieu.
                if front2 <= 60.0 * 60.0 || d <= z.rayon_alerte.max(60.0) + 120.0 {
                    if s.etat == EtatSauvage::Encadree {
                        s.etat = EtatSauvage::Rassemblee;
                        self.ecoute = (self.ecoute + 8.0).min(100.0);
                        societe.stats.opinion = (societe.stats.opinion + 3.0).min(100.0);
                    } else {
                        s.etat = EtatSauvage::Debordement;
                        self.ecoute = (self.ecoute - 15.0 * sev).max(0.0);
                        societe.stats.tension_globale =
                            (societe.stats.tension_globale + 12.0 * sev).min(100.0);
                        societe.stats.opinion = (societe.stats.opinion - 6.0 * sev).max(-100.0);
                        for zt in &mut societe.zones {
                            if geo::len(geo::sub(zt.centre, z.centre)) < 120.0 {
                                zt.tension = (zt.tension + 30.0 * sev).min(100.0);
                            }
                        }
                    }
                }
            } else if s.etat == EtatSauvage::Rassemblee && self.tick.is_multiple_of(20) {
                societe.stats.tension_globale = (societe.stats.tension_globale - 0.08).max(0.0);
            }
        }

        // Normalité, mesurée une fois par seconde.
        if self.tick.is_multiple_of(TICK_HZ) {
            self.mesurer(principale, societe);
        }
    }

    fn mesurer(&mut self, m: &Manif, societe: &MoteurSociete) {
        let tension = societe.stats.tension_globale;
        self.somme_tension += tension;
        self.n_mesures += 1;
        let tension_moy = self.somme_tension / self.n_mesures as f32;
        let n = m.len().max(1) as f32;
        let st = &mut self.stats;
        st.tension_moyenne = tension_moy;
        // En 5 minutes, un cortège parcourt environ un tiers d'un grand parcours : 30 % = plein score.
        st.pts_avancee = (m.stats.avancee_pct / 30.0).clamp(0.0, 1.0) * 30.0;
        // Calme : moitié moyenne, moitié situation actuelle (on peut se rattraper).
        let t_mix = tension_moy * 0.5 + tension * 0.5;
        st.pts_calme = ((80.0 - t_mix) / 45.0).clamp(0.0, 1.0) * 25.0;
        // Revendications entendues : le cortège défile dans le calme, sans nasse ni dispersion.
        // Ralentir dans une foule dense n'empêche pas d'être entendu : on compte aussi les ralentis.
        let ratio_marche = (m.stats.en_marche + m.stats.ralentis) as f32 / n;
        let ratio_heurts = (m.stats.nasse + m.stats.disperses) as f32 / n;
        if tension < 58.0 {
            self.ecoute += 0.2 * ratio_marche;
        }
        if tension > 68.0 {
            self.ecoute -= 0.5;
        }
        self.ecoute = (self.ecoute - ratio_heurts * 1.2).clamp(0.0, 100.0);
        st.pts_revendications = self.ecoute / 100.0 * 25.0;
        let (mut enc, mut deb, mut bloq) = (0u32, 0u32, 0u32);
        for s in &self.sauvages {
            match s.etat {
                EtatSauvage::Encadree | EtatSauvage::Rassemblee => enc += 1,
                EtatSauvage::Debordement => deb += 1,
                EtatSauvage::Bloquee => bloq += 1,
                EtatSauvage::EnRoute => {}
            }
        }
        st.encadrees = enc;
        st.debordements = deb;
        st.pts_encadrement = if self.sauvages.is_empty() {
            10.0
        } else {
            let nb = self.sauvages.len() as f32;
            ((enc as f32 + bloq as f32 * 0.5 - deb as f32 * 0.5) / nb).clamp(0.0, 1.0) * 10.0
        };
        st.pts_sans_heurts = (1.0 - ratio_heurts * 2.0).clamp(0.0, 1.0) * 10.0;
        st.normalite = (st.pts_avancee
            + st.pts_calme
            + st.pts_revendications
            + st.pts_encadrement
            + st.pts_sans_heurts)
            .clamp(0.0, 100.0);
        st.etoiles = if st.normalite >= 85.0 {
            3
        } else if st.normalite >= 70.0 {
            2
        } else if st.normalite >= 50.0 {
            1
        } else {
            0
        };
    }

    /// Empreinte déterministe (vérifiée natif = wasm).
    pub fn empreinte(&self) -> u64 {
        let mut h = Fnv64::default();
        h.u32(self.tick);
        h.f32s(&[
            self.stats.normalite,
            self.stats.tension_moyenne,
            self.somme_tension,
            self.ecoute,
        ]);
        for s in &self.sauvages {
            h.u32(s.etat as u32);
            h.u32(s.manif.empreinte() as u32);
            h.u32((s.manif.empreinte() >> 32) as u32);
            h.f32s(&s.tete);
        }
        h.finish()
    }
}
