//! Moteur sociétal, médiatique, événements surprise, scénarios asymétriques,
//! options Métro et Fausses pistes (étapes 6 et 7).
//!
//! 100 % déterministe (`+ - * / sqrt`, [`Pcg32`], [`Fnv64`]), **zéro allocation dans [`MoteurSociete::step`]**.

use pave_data::carte::Carte;
use pave_data::geo::{self, V2};
use pave_data::graphe::Graphe;
use pave_data::police::Doctrine;
use pave_data::societe::{CatalogueSociete, GenreEvenement, Scenario};

use crate::DT;
use crate::hash::Fnv64;
use crate::manif::{EtatAgent, Manif};
use crate::police::DispositifPolice;
use crate::rng::Pcg32;

/// Catégorie éditoriale de la « une » courante d'un média (évite toute allocation dans `step`).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypeUne {
    Calme = 0,
    Tension = 1,
    Nasse = 2,
    Sensible = 3,
}

#[derive(Clone, Debug)]
pub struct ZoneTension {
    pub nom: String,
    pub centre: V2,
    pub rayon: f32,
    pub sensible: bool,
    pub tension: f32,
}

#[derive(Clone, Debug)]
pub struct Journaliste {
    pub media_idx: u8,
    pub pos: V2,
    pub dir: V2,
    pub couverture: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct EvenementActif {
    pub idx: usize,
    pub genre: GenreEvenement,
    pub ticks_restants: u32,
}

#[derive(Clone, Debug)]
pub struct StationMetro {
    pub id: String,
    pub nom: String,
    pub noeud: u16,
    pub pos: V2,
    pub ouverte: bool,
    pub cooldown_ticks: u16,
}

/// Mesures synthétiques société / médias / objectifs (zéro allocation).
#[derive(Clone, Copy, Debug, Default)]
pub struct StatsSociete {
    /// Tension globale (0..100).
    pub tension_globale: f32,
    /// Tension maximale sur une zone (0..100).
    pub tension_max: f32,
    /// Opinion publique (-100 = pro-ordre, +100 = pro-manifestants).
    pub opinion: f32,
    /// Part d'indécis encore mobilisables (0..100).
    pub indecis: f32,
    /// Niveau d'agitation des groupes radicaux fictifs (0..100).
    pub activite_radicale: f32,
    /// Friction instantanée entre groupes de la foule (0..100).
    pub friction_groupes: f32,
    /// Score tactique Manifestants (0..100).
    pub score_manif: f32,
    /// Score tactique Police (0..100).
    pub score_police: f32,
    /// Nombre de ticks passés à haute densité dans une zone sensible.
    pub ticks_sensibles: u32,
    pub objectif_manif_atteint: bool,
    pub objectif_police_atteint: bool,
    pub alerte_sensible: bool,
}

pub struct MoteurSociete {
    pub catalogue: CatalogueSociete,
    pub zones: Vec<ZoneTension>,
    pub journalistes: Vec<Journaliste>,
    pub stations: Vec<StationMetro>,
    /// Index de la une courante par média (même longueur que `catalogue.medias`).
    pub unes_types: Vec<TypeUne>,
    /// Tolérance policière envers les radicaux fictifs (0 = tolérance zéro, 1 = désescalade).
    pub tolerance_radicaux: f32,
    pub scenario_idx: usize,
    pub option_metro: bool,
    pub option_fausses_pistes: bool,
    pub evenement_actif: Option<EvenementActif>,
    prochain_evenement_tick: u32,
    /// État de l'option Fausses pistes.
    pub leurre_pos: Option<V2>,
    pub leurre_ticks: u32,
    pub leurre_cooldown: u32,
    /// Inertie lissée de l'opinion publique.
    vitesse_opinion: f32,
    /// Compteur pré-alloué de groupes présents dans la zone tendue (zéro alloc).
    compteur_groupes: [u32; 4],
    pub stats: StatsSociete,
    rng: Pcg32,
}

const STATIONS_ID: &[(&str, &str)] = &[
    ("republique", "Métro République"),
    ("bastille", "Métro Bastille"),
    ("chatelet", "Métro Châtelet"),
    ("nation", "Métro Nation"),
    ("montparnasse", "Métro Montparnasse"),
    ("gare_est", "Métro Gare de l'Est"),
];

impl MoteurSociete {
    pub fn new(carte: &Carte, graphe: &Graphe, catalogue: CatalogueSociete, graine: u64) -> Self {
        let mut rng = Pcg32::new(graine, 0x736f_6369);
        let mut zones = Vec::with_capacity(graphe.zones_sensibles.len() + 6);
        for z in &graphe.zones_sensibles {
            zones.push(ZoneTension {
                nom: z.nom.clone(),
                centre: z.centre,
                rayon: z.rayon_alerte,
                sensible: true,
                tension: 8.0,
            });
        }
        for &(id, _) in STATIONS_ID {
            if let Some(nid) = graphe.noeud_du_lieu(carte, id) {
                let nd = &graphe.noeuds[nid as usize];
                zones.push(ZoneTension {
                    nom: nd.nom.clone().unwrap_or_else(|| id.to_string()),
                    centre: nd.pos,
                    rayon: 160.0,
                    sensible: false,
                    tension: 10.0,
                });
            }
        }

        let mut stations = Vec::with_capacity(STATIONS_ID.len());
        for &(id, label) in STATIONS_ID {
            if let Some(nid) = graphe.noeud_du_lieu(carte, id) {
                stations.push(StationMetro {
                    id: id.to_string(),
                    nom: label.to_string(),
                    noeud: nid,
                    pos: graphe.noeuds[nid as usize].pos,
                    ouverte: true,
                    cooldown_ticks: 0,
                });
            }
        }

        let n_medias = catalogue.medias.len().max(1);
        let mut journalistes = Vec::with_capacity(6);
        let base_pos = stations.first().map_or([0.0, 0.0], |s| s.pos);
        for k in 0..6 {
            let ang = k as f32 * 1.05;
            let (s, c) = geo::sin_cos(ang);
            journalistes.push(Journaliste {
                media_idx: (k % n_medias) as u8,
                pos: [base_pos[0] + c * 90.0, base_pos[1] + s * 90.0],
                dir: [c, s],
                couverture: 0.5,
            });
        }

        let scenario_idx = (rng.below(catalogue.scenarios.len().max(1) as u32)) as usize;
        let prochain_evenement_tick = 260 + rng.below(240);
        let unes_types = vec![TypeUne::Calme; catalogue.medias.len()];

        let mut m = MoteurSociete {
            catalogue,
            zones,
            journalistes,
            stations,
            unes_types,
            tolerance_radicaux: 0.5,
            scenario_idx,
            option_metro: true,
            option_fausses_pistes: true,
            evenement_actif: None,
            prochain_evenement_tick,
            leurre_pos: None,
            leurre_ticks: 0,
            leurre_cooldown: 0,
            vitesse_opinion: 0.0,
            compteur_groupes: [0; 4],
            stats: StatsSociete {
                tension_globale: 12.0,
                tension_max: 12.0,
                opinion: 4.0,
                indecis: 42.0,
                activite_radicale: 5.0,
                friction_groupes: 4.0,
                score_manif: 50.0,
                score_police: 50.0,
                ticks_sensibles: 0,
                objectif_manif_atteint: false,
                objectif_police_atteint: true,
                alerte_sensible: false,
            },
            rng,
        };
        m.maj_unes();
        m
    }

    pub fn reinitialiser(&mut self, graine: u64) {
        self.rng = Pcg32::new(graine, 0x736f_6369);
        for z in &mut self.zones {
            z.tension = if z.sensible { 8.0 } else { 10.0 };
        }
        for st in &mut self.stations {
            st.ouverte = true;
            st.cooldown_ticks = 0;
        }
        self.evenement_actif = None;
        self.prochain_evenement_tick = 260 + self.rng.below(240);
        self.leurre_pos = None;
        self.leurre_ticks = 0;
        self.leurre_cooldown = 0;
        self.vitesse_opinion = 0.0;
        self.stats = StatsSociete {
            tension_globale: 12.0,
            tension_max: 12.0,
            opinion: 4.0,
            indecis: 42.0,
            activite_radicale: 5.0,
            friction_groupes: 4.0,
            score_manif: 50.0,
            score_police: 50.0,
            ticks_sensibles: 0,
            objectif_manif_atteint: false,
            objectif_police_atteint: true,
            alerte_sensible: false,
        };
        self.maj_unes();
    }

    pub fn scenario(&self) -> &Scenario {
        &self.catalogue.scenarios[self.scenario_idx % self.catalogue.scenarios.len()]
    }

    pub fn set_scenario_par_id(&mut self, id: &str) -> bool {
        if let Some(idx) = self.catalogue.scenarios.iter().position(|s| s.id == id) {
            self.scenario_idx = idx;
            true
        } else {
            false
        }
    }

    pub fn set_tolerance_radicaux(&mut self, tol: f32) {
        self.tolerance_radicaux = tol.clamp(0.0, 1.0);
    }

    /// Renvoie `(nom_media, titre_une)` pour le média `idx`.
    pub fn une_media(&self, idx: usize) -> Option<(&str, &str)> {
        let m = self.catalogue.medias.get(idx)?;
        let t = self.unes_types.get(idx).copied().unwrap_or(TypeUne::Calme);
        let titre = match t {
            TypeUne::Calme => m.une_calme.as_str(),
            TypeUne::Tension => m.une_tension.as_str(),
            TypeUne::Nasse => m.une_nasse.as_str(),
            TypeUne::Sensible => m.une_sensible.as_str(),
        };
        Some((m.nom.as_str(), titre))
    }

    /// Option Métro (côté Manifestants) : déploie des renforts à une station ouverte.
    pub fn action_metro_renfort(&mut self, station_idx: usize, manif: &mut Manif) -> u32 {
        if !self.option_metro {
            return 0;
        }
        let Some(st) = self.stations.get_mut(station_idx) else {
            return 0;
        };
        if !st.ouverte || st.cooldown_ticks > 0 {
            return 0;
        }
        let n = manif.renforcer_a_noeud(st.noeud, 350);
        if n > 0 {
            st.cooldown_ticks = 400; // 20 s de recharge
            self.stats.tension_globale = (self.stats.tension_globale + 3.5).min(100.0);
        }
        n
    }

    /// Option Métro (côté Police) : ferme ou rouvre une station.
    pub fn action_metro_basculer(&mut self, station_idx: usize) -> bool {
        if !self.option_metro {
            return false;
        }
        let Some(st) = self.stations.get_mut(station_idx) else {
            return false;
        };
        st.ouverte = !st.ouverte;
        if !st.ouverte {
            // Fermer le métro irrite légèrement les usagers.
            self.stats.opinion = (self.stats.opinion + 2.0).clamp(-100.0, 100.0);
        }
        true
    }

    /// Option Fausses pistes (côté Manifestants) : lance un leurre qui trompe temporairement l'IA Police.
    pub fn declencher_fausse_piste(&mut self, cible: V2, police: &mut DispositifPolice) -> bool {
        if !self.option_fausses_pistes || self.leurre_cooldown > 0 {
            return false;
        }
        self.leurre_pos = Some(cible);
        self.leurre_ticks = 360; // 18 s
        self.leurre_cooldown = 720; // 36 s
        police.set_leurre_front(Some(cible));
        true
    }

    /// Avance tension, opinion, radicaux fictifs, journalistes, événements et objectifs d'un tick.
    /// **Zéro allocation.**
    pub fn step(&mut self, manif: &mut Manif, police: &mut DispositifPolice) {
        let tick = manif.tick();
        let n_agents = manif.len();

        // 1. Cooldowns Métro & Fausses pistes.
        for st in &mut self.stations {
            if st.cooldown_ticks > 0 {
                st.cooldown_ticks -= 1;
            }
        }
        if self.leurre_cooldown > 0 {
            self.leurre_cooldown -= 1;
        }
        if self.leurre_ticks > 0 {
            self.leurre_ticks -= 1;
            // Si la couverture drone est très forte (> 65 %), le leurre est déjoué plus vite.
            if police.stats.couverture_renseignement_pct > 65.0 && self.leurre_ticks > 2 {
                self.leurre_ticks -= 2;
            }
            if self.leurre_ticks == 0 {
                self.leurre_pos = None;
                police.set_leurre_front(None);
            }
        }

        // 2. Événements surprise déterministes tirés depuis la graine.
        let mut mult_opinion_ev = 1.0f32;
        let mut delta_tension_ev = 0.0f32;
        if let Some(ev) = &mut self.evenement_actif {
            match ev.genre {
                GenreEvenement::Averse => delta_tension_ev = -0.05,
                GenreEvenement::DirectTv => mult_opinion_ev = 1.85,
                GenreEvenement::PanneMetro => delta_tension_ev = 0.04,
                GenreEvenement::CoupureMobile => police.ajouter_saturation_mobile(0.25),
                GenreEvenement::AgitationRadicale => delta_tension_ev = 0.09,
                GenreEvenement::DeclarationOfficielle => {}
            }
            if ev.ticks_restants > 0 {
                ev.ticks_restants -= 1;
            } else {
                self.evenement_actif = None;
            }
        } else if tick >= self.prochain_evenement_tick && !self.catalogue.evenements.is_empty() {
            let idx = self.rng.below(self.catalogue.evenements.len() as u32) as usize;
            let ev = &self.catalogue.evenements[idx];
            self.evenement_actif = Some(EvenementActif {
                idx,
                genre: ev.genre,
                ticks_restants: ev.duree_ticks,
            });
            self.stats.tension_globale =
                (self.stats.tension_globale + ev.delta_tension).clamp(0.0, 100.0);
            self.stats.opinion = (self.stats.opinion + ev.delta_opinion).clamp(-100.0, 100.0);
            self.prochain_evenement_tick = tick + ev.duree_ticks + 420 + self.rng.below(360);
        }

        // 3. Échantillonnage rapide de la foule (zéro alloc) : centre, groupes, proximité zones.
        self.compteur_groupes = [0; 4];
        let pas = (n_agents / 180).max(1);
        let mut sx = 0.0f32;
        let mut sy = 0.0f32;
        let mut n_ech = 0u32;
        let mut alerte_sensible = false;
        let mut max_zone_tension = 0.0f32;
        let mut sum_zone_tension = 0.0f32;
        let mut idx_hot = 0usize;

        // Réinitialisation douce de la charge par zone à chaque 4 ticks.
        let maj_zones = tick.is_multiple_of(4);
        let mut i = 0usize;
        while i < n_agents {
            let p = [manif.x[i], manif.y[i]];
            sx += p[0];
            sy += p[1];
            n_ech += 1;
            let g = (manif.groupe[i] as usize) & 3;
            if manif.etat[i] == EtatAgent::Bouchon || manif.etat[i] == EtatAgent::Nasse {
                self.compteur_groupes[g] += 1;
            }
            if maj_zones {
                for z in &mut self.zones {
                    let d2 = geo::dot(geo::sub(p, z.centre), geo::sub(p, z.centre));
                    if d2 <= z.rayon * z.rayon {
                        let inc = if z.sensible { 0.48 } else { 0.22 };
                        z.tension = (z.tension + inc).min(100.0);
                    }
                }
            }
            i += pas;
        }
        let centre_foule = if n_ech > 0 {
            [sx / n_ech as f32, sy / n_ech as f32]
        } else {
            [0.0, 0.0]
        };

        // Décroissance naturelle des zones + détection zone sensible / point chaud.
        for (zi, z) in self.zones.iter_mut().enumerate() {
            if maj_zones {
                z.tension = (z.tension - 0.35 + delta_tension_ev * 2.5).clamp(4.0, 100.0);
            }
            if z.sensible && z.tension >= 38.0 {
                alerte_sensible = true;
            }
            if z.tension > max_zone_tension {
                max_zone_tension = z.tension;
                idx_hot = zi;
            }
            sum_zone_tension += z.tension;
        }
        if alerte_sensible {
            self.stats.ticks_sensibles = self.stats.ticks_sensibles.saturating_add(1);
        }

        // 4. Matrice de frictions entre groupes lorsqu'ils sont comprimés.
        let total_comp: u32 = self.compteur_groupes.iter().sum();
        let mut friction = 0.0f32;
        if total_comp > 4 {
            let inv = 1.0 / total_comp as f32;
            for a in 0..4 {
                let fa = self.compteur_groupes[a] as f32 * inv;
                for b in 0..4 {
                    let fb = self.compteur_groupes[b] as f32 * inv;
                    friction += fa * fb * self.catalogue.frictions[a][b];
                }
            }
        }
        self.stats.friction_groupes =
            self.stats.friction_groupes * 0.94 + (friction * 220.0).clamp(0.0, 100.0) * 0.06;

        // 5. Tension globale & groupes radicaux fictifs + tolérance policière.
        let doc_prof = self.catalogue_doctrine_agressivite(police.doctrine);
        let ratio_nasse = manif.stats.nasse as f32 / n_agents.max(1) as f32;
        let ratio_disp = manif.stats.disperses as f32 / n_agents.max(1) as f32;
        let moy_zones = if self.zones.is_empty() {
            10.0
        } else {
            sum_zone_tension / self.zones.len() as f32
        };

        let mut activite_rad = 0.0f32;
        let mut impact_op_rad = 0.0f32;
        for rad in &self.catalogue.radicaux_fictifs {
            if self.stats.tension_globale >= rad.seuil_tension {
                let dep = (self.stats.tension_globale - rad.seuil_tension) / 50.0;
                // Tolérance élevée -> moins d'escalade directe mais les radicaux restent plus visibles.
                let facteur_tol = 0.65 + 0.55 * self.tolerance_radicaux;
                let act = (dep * rad.intensite * facteur_tol * 42.0).clamp(0.0, 100.0);
                activite_rad += act;
                impact_op_rad += act * rad.impact_opinion_manif * 0.0014;
            }
        }
        self.stats.activite_radicale =
            self.stats.activite_radicale * 0.92 + activite_rad.clamp(0.0, 100.0) * 0.08;

        // Une tolérance zéro (0.0) augmente fortement la tension immédiate si des barrages poussent.
        let tension_tol = (1.0 - self.tolerance_radicaux) * doc_prof * 18.0;
        let cible_tension = (moy_zones * 0.55
            + max_zone_tension * 0.25
            + self.stats.friction_groupes * 0.30
            + ratio_nasse * 65.0
            + ratio_disp * 45.0
            + tension_tol
            + self.stats.activite_radicale * 0.22)
            .clamp(5.0, 100.0);
        self.stats.tension_globale = (self.stats.tension_globale
            + (cible_tension - self.stats.tension_globale) * 0.03
            + delta_tension_ev)
            .clamp(0.0, 100.0);
        self.stats.tension_max = max_zone_tension;
        self.stats.alerte_sensible = alerte_sensible;

        // 6. Déplacement des journalistes vers le point chaud ou la tête de cortège.
        let cible_presse = if max_zone_tension > 30.0 && !self.zones.is_empty() {
            self.zones[idx_hot].centre
        } else {
            centre_foule
        };
        let mut couv_media_moy = 0.0f32;
        for (k, j) in self.journalistes.iter_mut().enumerate() {
            let ang = k as f32 * 1.05 + tick as f32 * 0.004;
            let (s, c) = geo::sin_cos(ang);
            let target = [cible_presse[0] + c * 55.0, cible_presse[1] + s * 55.0];
            let dv = geo::sub(target, j.pos);
            let d = geo::len(dv);
            if d > 3.0 {
                let step_len = (7.5 * DT).min(d);
                j.dir = [dv[0] / d, dv[1] / d];
                j.pos[0] += j.dir[0] * step_len;
                j.pos[1] += j.dir[1] * step_len;
            }
            j.couverture = (1.0 - (d / 320.0)).clamp(0.2, 1.0);
            couv_media_moy += j.couverture;
        }
        if !self.journalistes.is_empty() {
            couv_media_moy /= self.journalistes.len() as f32;
        }

        // 7. Opinion publique (-100..+100) avec inertie et indécis.
        let mut force_opinion = 0.0f32;
        let ratio_marche = manif.stats.en_marche as f32 / n_agents.max(1) as f32;
        // Cortège pacifique qui avance : positif pour les manifestants.
        if self.stats.tension_globale < 54.0 && ratio_marche > 0.15 {
            force_opinion += 0.055 * (1.0 - self.stats.tension_globale / 66.0).max(0.0);
        }
        // Nasse, dispersion ou dispositif lourd sous les caméras : coût médiatique pour la police.
        if ratio_nasse > 0.05 {
            force_opinion += ratio_nasse * 0.85 * (0.6 + couv_media_moy);
        }
        if matches!(police.doctrine, Doctrine::Dispersion | Doctrine::Nasse)
            && self.stats.tension_globale > 42.0
        {
            force_opinion += 0.032 * (1.15 - self.tolerance_radicaux * 0.5) * couv_media_moy;
        }
        if police.doctrine == Doctrine::Dispersion && ratio_disp > 0.08 {
            force_opinion += 0.14 * (1.2 - self.tolerance_radicaux);
        }
        // Zones sensibles menacées ou agitation radicale forte : coûte aux manifestants.
        if alerte_sensible {
            force_opinion -= 0.14;
        }
        force_opinion += impact_op_rad;
        if self.stats.tension_globale > 68.0 {
            force_opinion -= 0.08;
        }

        // Pondération par les médias (sensationnalisme + biais) et le réservoir d'indécis.
        let facteur_indecis = 0.35 + (self.stats.indecis / 100.0) * 0.9;
        let delta_op =
            force_opinion * mult_opinion_ev * (0.65 + couv_media_moy * 0.7) * facteur_indecis;
        self.vitesse_opinion = self.vitesse_opinion * 0.88 + delta_op * 0.12;
        self.stats.opinion = (self.stats.opinion + self.vitesse_opinion).clamp(-100.0, 100.0);
        // Les événements polarisants réduisent progressivement les indécis.
        let baisse_ind = (self.vitesse_opinion.abs() * 0.08).clamp(0.0, 0.04);
        self.stats.indecis = (self.stats.indecis - baisse_ind).clamp(8.0, 100.0);

        // 8. Mise à jour des « unes » des médias toutes les 20 ticks (1 s).
        if tick.is_multiple_of(20) {
            self.maj_unes();
        }

        // 9. Évaluation des objectifs du scénario asymétrique.
        let sc = &self.catalogue.scenarios[self.scenario_idx % self.catalogue.scenarios.len()];
        let avancee = manif.stats.avancee_pct;
        self.stats.objectif_manif_atteint =
            avancee >= sc.cible_avancee_pct && self.stats.opinion >= sc.opinion_min_manif;
        self.stats.objectif_police_atteint =
            self.stats.tension_globale <= sc.tension_max_police && self.stats.ticks_sensibles < 200;

        let score_m = (14.0
            + avancee * 0.45
            + ((self.stats.opinion + 100.0) * 0.5) * 0.50
            + ratio_marche * 15.0
            - (ratio_disp * 35.0))
            .clamp(0.0, 100.0);
        let score_p = ((100.0 - self.stats.tension_globale) * 0.38
            + ((100.0 - self.stats.opinion) * 0.5) * 0.42
            + (100.0 - avancee).max(0.0) * 0.16
            - (self.stats.ticks_sensibles as f32 * 0.08).min(30.0))
        .clamp(0.0, 100.0);
        self.stats.score_manif = score_m;
        self.stats.score_police = score_p;
    }

    fn catalogue_doctrine_agressivite(&self, d: Doctrine) -> f32 {
        match d {
            Doctrine::Escorte => 0.15,
            Doctrine::Contention => 0.45,
            Doctrine::Nasse => 0.75,
            Doctrine::Dispersion => 0.95,
        }
    }

    fn maj_unes(&mut self) {
        let tension = self.stats.tension_globale;
        let nasse = self.stats.tension_max > 48.0 && self.stats.opinion > 12.0;
        let sens = self.stats.alerte_sensible;
        for (i, media) in self.catalogue.medias.iter().enumerate() {
            let seuil = 38.0 - media.sensationnalisme * 14.0;
            let ty = if sens {
                TypeUne::Sensible
            } else if nasse && media.biais >= -0.15 {
                TypeUne::Nasse
            } else if tension >= seuil {
                TypeUne::Tension
            } else {
                TypeUne::Calme
            };
            if let Some(slot) = self.unes_types.get_mut(i) {
                *slot = ty;
            }
        }
    }

    pub fn empreinte(&self) -> u64 {
        let mut h = Fnv64::default();
        h.f32s(&[
            self.stats.tension_globale,
            self.stats.tension_max,
            self.stats.opinion,
            self.stats.indecis,
            self.stats.activite_radicale,
            self.stats.friction_groupes,
            self.stats.score_manif,
            self.stats.score_police,
        ]);
        h.u32(self.stats.ticks_sensibles);
        h.u32(self.scenario_idx as u32);
        for z in &self.zones {
            h.f32s(&[z.tension]);
        }
        for j in &self.journalistes {
            h.f32s(&[j.pos[0], j.pos[1]]);
        }
        if let Some(ev) = self.evenement_actif {
            h.u32(ev.idx as u32);
            h.u32(ev.ticks_restants);
        }
        h.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manif::ParamsManif;
    use pave_data::carte::CarteSource;
    use pave_data::police::{CataloguePolice, Difficulte};

    #[test]
    fn societe_deterministe_et_interactions() {
        let carte = CarteSource::depuis_ron(include_str!("../../../data/carte.ron"))
            .unwrap()
            .compiler()
            .unwrap();
        let cat_pol =
            CataloguePolice::depuis_ron(include_str!("../../../data/police.ron")).unwrap();
        let cat_soc =
            CatalogueSociete::depuis_ron(include_str!("../../../data/societe.ron")).unwrap();
        let g = Graphe::depuis_carte(&carte);
        let rep = g.noeud_du_lieu(&carte, "republique").unwrap();
        let bas = g.noeud_du_lieu(&carte, "bastille").unwrap();

        let lancer = || {
            let mut m = Manif::new(
                g.clone(),
                &[rep, bas],
                ParamsManif {
                    graine: 42,
                    agents: 800,
                },
            );
            let mut p = DispositifPolice::new(
                &g,
                cat_pol.clone(),
                Difficulte::Normal,
                Doctrine::Contention,
                42,
            );
            let mut s = MoteurSociete::new(&carte, &g, cat_soc.clone(), 42);
            for t in 0..320 {
                if t == 100 {
                    let _ = s.action_metro_renfort(1, &mut m);
                }
                if t == 150 {
                    let _ = s.declencher_fausse_piste([400.0, 200.0], &mut p);
                }
                p.step(&mut m, true, true);
                m.step();
                s.step(&mut m, &mut p);
            }
            (s.empreinte(), s.stats)
        };

        let (h1, st1) = lancer();
        let (h2, st2) = lancer();
        assert_eq!(h1, h2, "MoteurSociete doit être 100 % déterministe");
        assert!(st1.tension_globale >= 0.0 && st1.tension_globale <= 100.0);
        assert!(st1.opinion >= -100.0 && st1.opinion <= 100.0);
        assert_eq!(st1.opinion, st2.opinion);
    }
}
