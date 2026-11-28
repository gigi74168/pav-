//! Dispositif policier, renseignement (drones, caméras, civils), communications (saturation
//! radio et réseau mobile), brouillard d'information par camp et IA des deux camps (4 difficultés).
//!
//! Déterministe au bit près (`+ - * / sqrt`, [`pave_data::geo::sin_cos`]), zéro allocation dans [`DispositifPolice::step`].

use pave_data::geo::{self, V2};
use pave_data::graphe::Graphe;
use pave_data::police::{CataloguePolice, Difficulte, Doctrine, GenreUnite};

use crate::DT;
use crate::hash::Fnv64;
use crate::manif::{EtatAgent, Manif};
use crate::rng::Pcg32;

/// Camp observé / contrôlé.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Camp {
    Manifestants,
    Police,
    Spectateur,
}

impl Camp {
    pub fn depuis_str(s: &str) -> Self {
        match s {
            "police" => Camp::Police,
            "spectateur" => Camp::Spectateur,
            _ => Camp::Manifestants,
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Camp::Manifestants => "manifestants",
            Camp::Police => "police",
            Camp::Spectateur => "spectateur",
        }
    }
}

/// Posture tactique d'une unité de police.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Posture {
    Observation = 0,
    Barrage = 1,
    Escorte = 2,
    Refoulement = 3,
    Repli = 4,
}

impl Posture {
    pub fn depuis_str(s: &str) -> Self {
        match s {
            "barrage" => Posture::Barrage,
            "escorte" => Posture::Escorte,
            "refoulement" => Posture::Refoulement,
            "repli" => Posture::Repli,
            _ => Posture::Observation,
        }
    }
    pub fn libelle(self) -> &'static str {
        match self {
            Posture::Observation => "Observation",
            Posture::Barrage => "Barrage",
            Posture::Escorte => "Escorte",
            Posture::Refoulement => "Refoulement",
            Posture::Repli => "Repli",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenreRenseignement {
    Camera,
    Drone,
    Civil,
}

#[derive(Clone, Debug)]
pub struct MoyenRenseignement {
    pub genre: GenreRenseignement,
    pub pos: V2,
    pub rayon_vision: f32,
    pub angle: f32,
}

/// Ordre radio en transit (retardé par la saturation radio).
#[derive(Clone, Copy, Debug)]
struct OrdreDiffere {
    cible_noeud: u16,
    posture: Posture,
    ticks_restants: u16,
}

#[derive(Clone, Debug)]
pub struct UnitePolice {
    pub id: u32,
    pub genre: GenreUnite,
    pub pos: V2,
    pub px: f32,
    pub py: f32,
    pub dir: V2,
    pub noeud: u16,
    pub arete: u16,
    pub cible_noeud: u16,
    pub posture: Posture,
    pub en_reserve: bool,
    pub fatigue: f32,
    pub effectif: u16,
    ordre: Option<OrdreDiffere>,
}

/// Mesures instantanées du dispositif (zéro allocation).
#[derive(Clone, Copy, Debug, Default)]
pub struct StatsPolice {
    pub unites_actives: u32,
    pub reserves_dispo: u32,
    pub barrages_actifs: u32,
    pub drones_actifs: u32,
    /// Saturation radio police (0..1) : allonge les délais d'ordre.
    pub saturation_radio: f32,
    /// Saturation réseau mobile foule (0..1) : ralentit la coordination des manifestants.
    pub saturation_mobile: f32,
    /// Pourcentage d'agents vus par le renseignement policier.
    pub couverture_renseignement_pct: f32,
    /// Nombre d'unités policières repérées par les manifestants.
    pub unites_reperees: u32,
}

pub struct DispositifPolice {
    pub catalogue: CataloguePolice,
    pub difficulte: Difficulte,
    pub doctrine: Doctrine,
    pub unites: Vec<UnitePolice>,
    pub renseignement: Vec<MoyenRenseignement>,
    /// Brouillard d'information : la police voit-elle chaque nœud ?
    pub noeud_vu_police: Vec<bool>,
    /// Brouillard d'information : les manifestants ont-ils repéré chaque unité ?
    pub unite_vue_manif: Vec<bool>,
    /// Malus de base (mobilier) + surcharge police (pré-alloué, zéro alloc dans step).
    malus_base: Vec<f32>,
    largeur_base: Vec<f32>,
    malus_effectif: Vec<f32>,
    largeur_effective: Vec<f32>,
    pub stats: StatsPolice,
    dernier_tick_ia_police: u32,
    dernier_tick_ia_manif: u32,
    front_detecte: Option<V2>,
    leurre_front: Option<V2>,
    #[allow(dead_code)]
    rng: Pcg32,
}

impl DispositifPolice {
    pub fn new(
        graphe: &Graphe,
        catalogue: CataloguePolice,
        difficulte: Difficulte,
        doctrine: Doctrine,
        graine: u64,
    ) -> Self {
        let n_ar = graphe.aretes.len();
        let malus_base = vec![1.0; n_ar];
        let largeur_base: Vec<f32> = graphe.aretes.iter().map(|e| e.largeur_utile).collect();
        let mut d = DispositifPolice {
            catalogue,
            difficulte,
            doctrine,
            unites: Vec::with_capacity(20),
            renseignement: Vec::with_capacity(16),
            noeud_vu_police: vec![false; graphe.noeuds.len()],
            unite_vue_manif: Vec::with_capacity(20),
            malus_base: malus_base.clone(),
            largeur_base: largeur_base.clone(),
            malus_effectif: malus_base,
            largeur_effective: largeur_base,
            stats: StatsPolice::default(),
            dernier_tick_ia_police: 0,
            dernier_tick_ia_manif: 0,
            front_detecte: None,
            leurre_front: None,
            rng: Pcg32::new(graine, 0x706f_6c69),
        };
        d.deployer_initial(graphe);
        d
    }

    /// Positionne les unités initiales (zones sensibles, ponts, réserves) et le renseignement.
    pub fn deployer_initial(&mut self, graphe: &Graphe) {
        self.unites.clear();
        self.renseignement.clear();
        let prof = self.catalogue.difficulte(self.difficulte).clone();

        // Caméras fixes sur les zones sensibles et grands carrefours.
        for z in &graphe.zones_sensibles {
            self.renseignement.push(MoyenRenseignement {
                genre: GenreRenseignement::Camera,
                pos: z.centre,
                rayon_vision: 230.0,
                angle: 0.0,
            });
        }
        // 2 drones de surveillance mobiles.
        for k in 0..2 {
            let p = graphe
                .zones_sensibles
                .get(k)
                .map_or([0.0, 0.0], |z| z.centre);
            self.renseignement.push(MoyenRenseignement {
                genre: GenreRenseignement::Drone,
                pos: p,
                rayon_vision: 380.0,
                angle: k as f32 * core::f32::consts::PI,
            });
        }
        // 2 observateurs en civil.
        for k in 0..2 {
            let nid = (k * 7) % graphe.noeuds.len().max(1);
            self.renseignement.push(MoyenRenseignement {
                genre: GenreRenseignement::Civil,
                pos: graphe.noeuds[nid].pos,
                rayon_vision: 180.0,
                angle: 0.0,
            });
        }

        // Sélection de nœuds stratégiques (zones sensibles, ponts, places majeures).
        let mut points_cles: Vec<u16> = Vec::with_capacity(24);
        for z in &graphe.zones_sensibles {
            if let Some(nid) = graphe.noeud_le_plus_proche(z.centre, 240.0)
                && !points_cles.contains(&nid)
            {
                points_cles.push(nid);
            }
        }
        for e in &graphe.aretes {
            if e.pont && !points_cles.contains(&e.a) {
                points_cles.push(e.a);
            }
        }
        for n in &graphe.noeuds {
            if n.lieu.is_some() && !points_cles.contains(&n.id) {
                points_cles.push(n.id);
            }
        }
        if points_cles.is_empty() && !graphe.noeuds.is_empty() {
            points_cles.push(0);
        }

        let genres = [
            GenreUnite::Crs,
            GenreUnite::Mobile,
            GenreUnite::Vehicule,
            GenreUnite::Brav,
        ];
        let total = prof.nb_unites_actives as usize + prof.nb_reserves as usize;
        for k in 0..total {
            let en_reserve = k >= prof.nb_unites_actives as usize;
            let nid = points_cles[k % points_cles.len()];
            let p = graphe.noeuds[nid as usize].pos;
            let ar = graphe.adjacence[nid as usize]
                .first()
                .map_or(0, |&(_, eid)| eid);
            let genre = genres[k % genres.len()];
            let posture = if en_reserve {
                Posture::Observation
            } else if k < graphe.zones_sensibles.len() {
                Posture::Barrage
            } else {
                match self.doctrine {
                    Doctrine::Escorte => Posture::Escorte,
                    Doctrine::Contention | Doctrine::Nasse => Posture::Barrage,
                    Doctrine::Dispersion => Posture::Refoulement,
                }
            };
            self.unites.push(UnitePolice {
                id: (k + 1) as u32,
                genre,
                pos: p,
                px: p[0],
                py: p[1],
                dir: [1.0, 0.0],
                noeud: nid,
                arete: ar,
                cible_noeud: nid,
                posture,
                en_reserve,
                fatigue: 0.0,
                effectif: if genre == GenreUnite::Vehicule {
                    24
                } else {
                    65
                },
                ordre: None,
            });
        }
        self.unite_vue_manif.resize(self.unites.len(), false);
        self.dernier_tick_ia_police = 0;
        self.dernier_tick_ia_manif = 0;
        self.front_detecte = None;
    }

    /// Met à jour les contraintes de base venant du mobilier urbain.
    pub fn maj_contraintes_base(&mut self, malus: &[f32], largeur: &[f32]) {
        for i in 0..self.malus_base.len() {
            self.malus_base[i] = malus.get(i).copied().unwrap_or(1.0);
            self.largeur_base[i] = largeur.get(i).copied().unwrap_or(10.0);
        }
    }

    pub fn set_doctrine(&mut self, doctrine: Doctrine) {
        self.doctrine = doctrine;
    }

    pub fn set_difficulte(&mut self, graphe: &Graphe, difficulte: Difficulte) {
        if self.difficulte != difficulte {
            self.difficulte = difficulte;
            self.deployer_initial(graphe);
        }
    }

    /// Envoie un ordre à une unité (retardé par la saturation radio).
    pub fn ordonner_unite(&mut self, id: u32, cible_noeud: u16, posture: Posture) -> bool {
        let delai = (4.0 + self.stats.saturation_radio * 50.0) as u16;
        if let Some(u) = self.unites.iter_mut().find(|u| u.id == id) {
            u.en_reserve = false;
            u.ordre = Some(OrdreDiffere {
                cible_noeud,
                posture,
                ticks_restants: delai,
            });
            true
        } else {
            false
        }
    }

    /// Engage la première unité de réserve disponible vers `cible_noeud`.
    pub fn engager_reserve(&mut self, cible_noeud: u16) -> Option<u32> {
        let delai = (8.0 + self.stats.saturation_radio * 60.0) as u16;
        let posture = match self.doctrine {
            Doctrine::Escorte => Posture::Escorte,
            Doctrine::Dispersion => Posture::Refoulement,
            Doctrine::Contention | Doctrine::Nasse => Posture::Barrage,
        };
        let u = self.unites.iter_mut().find(|u| u.en_reserve)?;
        u.en_reserve = false;
        u.ordre = Some(OrdreDiffere {
            cible_noeud,
            posture,
            ticks_restants: delai,
        });
        Some(u.id)
    }

    /// L'agent `i` de `manif` est-il visible pour le camp `camp` (brouillard d'information) ?
    pub fn agent_visible(&self, camp: Camp, pos: V2) -> bool {
        match camp {
            Camp::Manifestants | Camp::Spectateur => true,
            Camp::Police => {
                for r in &self.renseignement {
                    let d2 = geo::dot(geo::sub(pos, r.pos), geo::sub(pos, r.pos));
                    if d2 <= r.rayon_vision * r.rayon_vision {
                        return true;
                    }
                }
                for u in &self.unites {
                    if u.en_reserve {
                        continue;
                    }
                    let rv = self.catalogue.unite(u.genre).rayon_vision;
                    let d2 = geo::dot(geo::sub(pos, u.pos), geo::sub(pos, u.pos));
                    if d2 <= rv * rv {
                        return true;
                    }
                }
                false
            }
        }
    }

    /// L'unité policière `idx` est-elle visible pour le camp `camp` ?
    pub fn unite_visible(&self, camp: Camp, idx: usize) -> bool {
        match camp {
            Camp::Police | Camp::Spectateur => true,
            Camp::Manifestants => self.unite_vue_manif.get(idx).copied().unwrap_or(false),
        }
    }

    /// Avance la police, le renseignement, le brouillard et les IA d'un tick. **Zéro allocation.**
    pub fn step(&mut self, manif: &mut Manif, ia_police: bool, ia_manif: bool) {
        let tick = manif.tick();
        let prof_diff = self.catalogue.difficulte(self.difficulte).clone();
        let prof_doc = self.catalogue.doctrine(self.doctrine).clone();

        // 1. Saturation radio / réseau mobile selon la densité et la taille de la foule.
        let dens = manif.stats.densite_max;
        let nb_actifs = (manif.stats.en_marche
            + manif.stats.ralentis
            + manif.stats.bouchon
            + manif.stats.nasse) as f32;
        let cible_mobile = ((dens * 0.45) + (nb_actifs / 9_000.0)).clamp(0.05, 0.95);
        let cible_radio = (cible_mobile * 0.65
            + (manif.stats.bouchon + manif.stats.nasse) as f32 / 12_000.0)
            .clamp(0.05, 0.90);
        self.stats.saturation_mobile += (cible_mobile - self.stats.saturation_mobile) * 0.04;
        self.stats.saturation_radio += (cible_radio - self.stats.saturation_radio) * 0.04;

        // 2. Exécution des ordres radio différés + déplacement des unités sur le graphe.
        let mut actives = 0u32;
        let mut reserves = 0u32;
        let mut barrages = 0u32;

        // Position moyenne de la tête de cortège (pour orienter drones et IA).
        let centre_foule = estimer_front_foule(manif);

        for u in &mut self.unites {
            u.px = u.pos[0];
            u.py = u.pos[1];
            if let Some(mut ord) = u.ordre {
                if ord.ticks_restants == 0 {
                    u.cible_noeud = ord.cible_noeud;
                    u.posture = ord.posture;
                    u.ordre = None;
                } else {
                    ord.ticks_restants -= 1;
                    u.ordre = Some(ord);
                }
            }
            if u.en_reserve {
                reserves += 1;
                continue;
            }
            actives += 1;
            if u.posture == Posture::Barrage {
                barrages += 1;
            }

            // Déplacement le long des arêtes du graphe vers `u.cible_noeud`.
            let g = manif.graphe();
            if u.noeud != u.cible_noeud {
                let target_pos = g.noeuds[u.cible_noeud as usize].pos;
                // Choisit le voisin du nœud courant le plus proche de la cible (glouton O(deg), zéro alloc).
                let mut best_v = u.cible_noeud;
                let mut best_ar = u.arete;
                let mut best_d2 = geo::dot(
                    geo::sub(g.noeuds[u.noeud as usize].pos, target_pos),
                    geo::sub(g.noeuds[u.noeud as usize].pos, target_pos),
                );
                for &(v, eid) in &g.adjacence[u.noeud as usize] {
                    let vp = g.noeuds[v as usize].pos;
                    let d2 = geo::dot(geo::sub(vp, target_pos), geo::sub(vp, target_pos));
                    if d2 < best_d2 {
                        best_d2 = d2;
                        best_v = v;
                        best_ar = eid;
                    }
                }
                let next_pos = g.noeuds[best_v as usize].pos;
                let diff = geo::sub(next_pos, u.pos);
                let dist = geo::len(diff);
                let vit = self.catalogue.unite(u.genre).vitesse_ms * prof_doc.vitesse_deploiement;
                if dist <= vit * DT * 1.5 {
                    u.pos = next_pos;
                    u.noeud = best_v;
                    u.arete = best_ar;
                } else {
                    let d = [diff[0] / dist, diff[1] / dist];
                    u.dir = d;
                    u.pos[0] += d[0] * vit * DT;
                    u.pos[1] += d[1] * vit * DT;
                    u.arete = best_ar;
                }
                u.fatigue = (u.fatigue + 0.0008).min(1.0);
            } else {
                u.fatigue = (u.fatigue - 0.0004).max(0.0);
            }
        }

        // 3. Déplacement des drones et observateurs civils.
        let mut drones = 0u32;
        for r in &mut self.renseignement {
            match r.genre {
                GenreRenseignement::Drone => {
                    drones += 1;
                    r.angle += 0.32 * DT;
                    let (s, c) = geo::sin_cos(r.angle);
                    let cible = [centre_foule[0] + c * 150.0, centre_foule[1] + s * 150.0];
                    let diff = geo::sub(cible, r.pos);
                    let d = geo::len(diff).max(1.0);
                    let pas = (18.0 * DT).min(d);
                    r.pos[0] += diff[0] / d * pas;
                    r.pos[1] += diff[1] / d * pas;
                }
                GenreRenseignement::Civil => {
                    let diff = geo::sub(centre_foule, r.pos);
                    let d = geo::len(diff).max(1.0);
                    if d > 85.0 {
                        let pas = (3.4 * DT).min(d);
                        r.pos[0] += diff[0] / d * pas;
                        r.pos[1] += diff[1] / d * pas;
                    }
                }
                GenreRenseignement::Camera => {}
            }
        }

        // 4. Mise à jour du brouillard d'information (échantillonné tous les 5 ticks).
        if tick.is_multiple_of(5) {
            let g = manif.graphe();
            for (ni, nd) in g.noeuds.iter().enumerate() {
                self.noeud_vu_police[ni] = self.agent_visible(Camp::Police, nd.pos);
            }
            // Échantillon de 200 agents pour la couverture renseignement + repérage des unités par la foule.
            let n = manif.len();
            let pas = (n / 200).max(1);
            let mut vus = 0u32;
            let mut total_ech = 0u32;
            let mut sum_x = 0.0f32;
            let mut sum_y = 0.0f32;
            self.unite_vue_manif.fill(false);

            let mut idx = 0;
            while idx < n {
                let p = [manif.x[idx], manif.y[idx]];
                total_ech += 1;
                if self.agent_visible(Camp::Police, p) {
                    vus += 1;
                    sum_x += p[0];
                    sum_y += p[1];
                }
                for (ui, u) in self.unites.iter().enumerate() {
                    if u.en_reserve || self.unite_vue_manif[ui] {
                        continue;
                    }
                    let d2 = geo::dot(geo::sub(p, u.pos), geo::sub(p, u.pos));
                    if d2 <= 210.0 * 210.0 {
                        self.unite_vue_manif[ui] = true;
                    }
                }
                idx += pas;
            }
            self.stats.couverture_renseignement_pct = if total_ech > 0 {
                (vus as f32 / total_ech as f32) * 100.0
            } else {
                0.0
            };
            self.front_detecte = if vus > 0 {
                Some([sum_x / vus as f32, sum_y / vus as f32])
            } else {
                None
            };
            self.stats.unites_reperees = self.unite_vue_manif.iter().filter(|&&v| v).count() as u32;
        }

        // 5. Effet physique des unités policières sur les rues et la foule.
        self.malus_effectif.copy_from_slice(&self.malus_base);
        self.largeur_effective.copy_from_slice(&self.largeur_base);
        let mut contraintes_modifiees = false;

        for u in &self.unites {
            if u.en_reserve {
                continue;
            }
            let pu = self.catalogue.unite(u.genre);
            let ar = u.arete as usize;
            if ar >= self.malus_effectif.len() {
                continue;
            }
            match u.posture {
                Posture::Barrage if pu.peut_barrer => {
                    let force =
                        pu.solidite * prof_doc.facteur_barrage * prof_diff.efficacite_barrage;
                    if force >= 0.78 {
                        // Barrage étanche : bloque le tronçon (déviation ou nasse !).
                        self.malus_effectif[ar] = 0.0;
                        self.largeur_effective[ar] = 2.5;
                    } else {
                        self.malus_effectif[ar] += 3.2 * force;
                        self.largeur_effective[ar] = (self.largeur_effective[ar] * 0.42).max(3.0);
                    }
                    contraintes_modifiees = true;
                }
                Posture::Refoulement => {
                    self.malus_effectif[ar] += 1.6;
                    if tick.is_multiple_of(15) && prof_doc.facteur_poussee > 0.2 {
                        let r = pu.rayon_action * (0.7 + 0.5 * prof_doc.facteur_poussee);
                        manif.disperser_zone(u.pos, r);
                    }
                    contraintes_modifiees = true;
                }
                Posture::Escorte => {
                    self.largeur_effective[ar] = (self.largeur_effective[ar] * 0.85).max(4.0);
                }
                _ => {}
            }
        }
        if contraintes_modifiees && tick.is_multiple_of(10) {
            manif.maj_contraintes(&self.malus_effectif, &self.largeur_effective);
        }

        // 6. IA Police (selon difficulté, doctrine et brouillard d'information).
        let delai_ia = (prof_diff.delai_reaction_ticks as f32
            * (1.0 + self.stats.saturation_radio * 0.9)) as u32;
        if ia_police && tick.saturating_sub(self.dernier_tick_ia_police) >= delai_ia.max(10) {
            self.dernier_tick_ia_police = tick;
            self.step_ia_police(manif.graphe(), &prof_diff, &prof_doc);
        }

        // 7. IA Manifestants (active quand le joueur joue Police ou en mode Spectateur).
        let delai_manif = (60.0
            * (1.5 - prof_diff.agilite_ia_manif * 0.6)
            * (1.0 + self.stats.saturation_mobile * 0.8)) as u32;
        if ia_manif && tick.saturating_sub(self.dernier_tick_ia_manif) >= delai_manif.max(25) {
            self.dernier_tick_ia_manif = tick;
            // Lorsque la foule rencontre des barrages étanches, les champs de flux la dévient déjà
            // automatiquement via `maj_contraintes` ; l'IA manifestante peut relâcher un peu la pression.
            if manif.stats.nasse > 400 && prof_diff.agilite_ia_manif > 0.6 {
                manif.disperser_zone(centre_foule, 70.0);
            }
        }

        self.stats.unites_actives = actives;
        self.stats.reserves_dispo = reserves;
        self.stats.barrages_actifs = barrages;
        self.stats.drones_actifs = drones;
    }

    /// Active ou désactive un leurre de front pour l'option « Fausses pistes ».
    pub fn set_leurre_front(&mut self, pos: Option<V2>) {
        self.leurre_front = pos;
    }

    /// Ajoute une sur-saturation mobile (ex. événement « Saturation d'une antenne relais »).
    pub fn ajouter_saturation_mobile(&mut self, delta: f32) {
        self.stats.saturation_mobile = (self.stats.saturation_mobile + delta).clamp(0.05, 0.98);
    }

    fn step_ia_police(
        &mut self,
        graphe: &Graphe,
        prof_diff: &pave_data::police::ProfilDifficulte,
        prof_doc: &pave_data::police::ProfilDoctrine,
    ) {
        let Some(front) = self.leurre_front.or(self.front_detecte) else {
            return;
        };
        let Some(noeud_front) = graphe.noeud_le_plus_proche(front, 420.0) else {
            return;
        };

        // Si le front s'approche d'une zone sensible, engage une réserve.
        let alerte_sensible = graphe.zones_sensibles.iter().any(|z| {
            geo::len(geo::sub(front, z.centre)) <= z.rayon_alerte + prof_diff.anticipation_m
        });
        if alerte_sensible {
            let _ = self.engager_reserve(noeud_front);
        }

        // Affecte les unités mobiles vers les carrefours autour du front selon la doctrine.
        let adj = &graphe.adjacence[noeud_front as usize];
        let posture_cible = match self.doctrine {
            Doctrine::Escorte => Posture::Escorte,
            Doctrine::Contention => Posture::Barrage,
            Doctrine::Dispersion => Posture::Refoulement,
            Doctrine::Nasse => Posture::Barrage,
        };
        let mut affectees = 0usize;
        let delai = (4.0 + self.stats.saturation_radio * 45.0) as u16;
        for u in &mut self.unites {
            if u.en_reserve || u.ordre.is_some() {
                continue;
            }
            // Les 2 premières unités restent en garde sur les zones sensibles.
            if u.id <= 2 && !alerte_sensible {
                continue;
            }
            let cible = if !adj.is_empty() && affectees < adj.len() {
                adj[affectees].0
            } else {
                noeud_front
            };
            let d = geo::len(geo::sub(u.pos, graphe.noeuds[cible as usize].pos));
            if d > 40.0 && (affectees < 4 || prof_doc.facteur_barrage > 0.7) {
                u.ordre = Some(OrdreDiffere {
                    cible_noeud: cible,
                    posture: posture_cible,
                    ticks_restants: delai,
                });
                affectees += 1;
            }
        }
    }

    pub fn empreinte(&self) -> u64 {
        let mut h = Fnv64::default();
        for u in &self.unites {
            h.u32(u.id);
            h.f32s(&[u.pos[0], u.pos[1], u.fatigue]);
            h.u32(u.posture as u32);
            h.u32(u.en_reserve as u32);
        }
        h.f32s(&[self.stats.saturation_radio, self.stats.saturation_mobile]);
        h.finish()
    }
}

/// Position moyenne de la tête du cortège (agents actifs non dispersés, échantillonnés).
fn estimer_front_foule(manif: &Manif) -> V2 {
    let n = manif.len();
    if n == 0 {
        return [0.0, 0.0];
    }
    let pas = (n / 120).max(1);
    let mut sx = 0.0f32;
    let mut sy = 0.0f32;
    let mut c = 0u32;
    let mut i = 0;
    while i < n {
        if manif.etat[i] != EtatAgent::Disperse {
            sx += manif.x[i];
            sy += manif.y[i];
            c += 1;
        }
        i += pas;
    }
    if c > 0 {
        [sx / c as f32, sy / c as f32]
    } else {
        [manif.x[0], manif.y[0]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manif::ParamsManif;
    use pave_data::carte::CarteSource;

    #[test]
    fn police_ia_brouillard_et_determinisme() {
        let carte = CarteSource::depuis_ron(include_str!("../../../data/carte.ron"))
            .unwrap()
            .compiler()
            .unwrap();
        let g = Graphe::depuis_carte(&carte);
        let cat = CataloguePolice::depuis_ron(include_str!("../../../data/police.ron")).unwrap();
        let rep = g.noeud_du_lieu(&carte, "republique").unwrap();
        let bas = g.noeud_du_lieu(&carte, "bastille").unwrap();

        let simuler = |diff| {
            let mut m = Manif::new(
                g.clone(),
                &[rep, bas],
                ParamsManif {
                    graine: 11,
                    agents: 1_500,
                },
            );
            let mut pol = DispositifPolice::new(&g, cat.clone(), diff, Doctrine::Contention, 11);
            for _ in 0..80 {
                pol.step(&mut m, true, true);
                m.step();
            }
            (m.empreinte(), pol.empreinte(), pol.stats)
        };

        let (m1, p1, st1) = simuler(Difficulte::Normal);
        let (m2, p2, _) = simuler(Difficulte::Normal);
        assert_eq!(m1, m2);
        assert_eq!(p1, p2);
        assert!(st1.unites_actives >= 7);
        assert!(st1.drones_actifs == 2);
        assert!(st1.saturation_radio > 0.0);

        let (_, _, st_ultra) = simuler(Difficulte::UltraDifficile);
        assert!(st_ultra.unites_actives > st1.unites_actives);
    }
}
