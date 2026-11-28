//! Simulation de foule sur le graphe des rues (étape 4) :
//! - Champs de flux en cache par destination avec recalcul étalé ([`CacheFlux`])
//! - Steering, séparation spatiale ([`HashGrid`]), densité locale et par tronçon
//! - Bouchons, étirement du cortège, nasses et dispersion
//! - LOD de simulation strictement déterministe et **indépendant de la caméra**
//! - Zéro allocation dans [`Manif::step`], budget ≤ 4 ms/tick pour 5 000 agents.

use pave_data::geo::{self, V2};
use pave_data::graphe::Graphe;

use crate::DT;
use crate::flux::CacheFlux;
use crate::hash::Fnv64;
use crate::hash_grid::HashGrid;
use crate::rng::Pcg32;

/// État comportemental d'un manifestant.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EtatAgent {
    Marche = 0,
    Ralenti = 1,
    Bouchon = 2,
    Nasse = 3,
    Disperse = 4,
    Arrive = 5,
}

/// Paramètres de création d'une manifestation sur le graphe des rues.
#[derive(Clone, Debug)]
pub struct ParamsManif {
    pub graine: u64,
    pub agents: u32,
}

impl Default for ParamsManif {
    fn default() -> Self {
        ParamsManif {
            graine: 1,
            agents: 5_000,
        }
    }
}

/// Statistiques instantanées de la foule (calculées à chaque tick sans allocation).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StatsManif {
    pub en_marche: u32,
    pub ralentis: u32,
    pub bouchon: u32,
    pub nasse: u32,
    pub disperses: u32,
    pub arrives: u32,
    /// Longueur d'étirement du cortège entre la tête et la queue (m).
    pub etirement_m: f32,
    /// Avancée moyenne vers l'arrivée (0..100).
    pub avancee_pct: f32,
    /// Densité maximale mesurée sur un tronçon (0..2+).
    pub densite_max: f32,
}

/// Nombre maximal d'étapes d'un parcours supportées sans réallocation pendant `step`.
const MAX_ETAPES: usize = 16;
/// Rayon d'espace personnel entre manifestants (m).
const RAYON_PERSO: f32 = 1.15;
const RAYON_PERSO2: f32 = RAYON_PERSO * RAYON_PERSO;
/// Rayon de mesure de densité locale (m).
const RAYON_DENS2: f32 = 3.2 * 3.2;
/// Nombre maximal de voisins examinés par agent (borne O(1) même dans les nasses compactes).
const MAX_VOISINS: u32 = 10;
/// Vitesse maximale d'un agent (m/s) : légère accélération visuelle par rapport à la marche réelle.
const VITESSE_MAX: f32 = 3.6;

/// Vitesses de base par groupe (Syndicats, Étudiants, Collectifs, Cortège de tête).
const VITESSE_GROUPE: [f32; 4] = [1.85, 2.25, 2.05, 2.60];

/// Données pré-calculées par arête du graphe (accès O(1) contigu dans la boucle chaude).
#[derive(Clone, Copy)]
struct AreteGeom {
    a: u16,
    b: u16,
    pa: V2,
    pb: V2,
    dir: V2,
    perp: V2,
    longueur: f32,
    inv_longueur: f32,
    largeur_base: f32,
    capacite_base: f32,
}

pub struct Manif {
    tick: u32,
    graphe: Graphe,
    aretes_geom: Vec<AreteGeom>,
    cache_flux: CacheFlux,
    /// Étapes du parcours (nœuds du graphe).
    etapes: Vec<u16>,
    /// Indices dans `cache_flux` correspondant à chaque étape.
    slots_etapes: Vec<usize>,
    /// Coûts de routage par arête (≤ 0.0 = tronçon bloqué / barrage étanche).
    couts_aretes: Vec<f32>,
    /// Largeur utile effective par arête (m).
    largeur_eff: Vec<f32>,
    /// Compteur d'agents sur chaque arête au tick courant (pré-alloué).
    compteur_arete: Vec<u32>,
    /// Densité normalisée par arête (agents / capacité effective).
    densite_arete: Vec<f32>,

    // ---- Foule en Structure of Arrays (SoA) pour la localité cache ----
    pub x: Vec<f32>,
    pub y: Vec<f32>,
    pub px: Vec<f32>,
    pub py: Vec<f32>,
    pub vx: Vec<f32>,
    pub vy: Vec<f32>,
    sep_x: Vec<f32>,
    sep_y: Vec<f32>,
    pub groupe: Vec<u8>,
    pub etat: Vec<EtatAgent>,
    etape: Vec<u8>,
    arete: Vec<u16>,
    /// Direction de fuite (nœud cible temporaire) pour les agents dispersés.
    fuite_noeud: Vec<u16>,
    vitesse_indiv: Vec<f32>,

    grid: HashGrid,
    rng: Pcg32,
    pub stats: StatsManif,
}

impl Manif {
    /// Crée une manifestation prête à partir sur `etapes` (au moins 1 nœud).
    pub fn new(graphe: Graphe, etapes: &[u16], params: ParamsManif) -> Self {
        let n_ar = graphe.aretes.len();
        let mut aretes_geom = Vec::with_capacity(n_ar);
        let mut largeur_eff = Vec::with_capacity(n_ar);
        for e in &graphe.aretes {
            let pa = graphe.noeuds[e.a as usize].pos;
            let pb = graphe.noeuds[e.b as usize].pos;
            let v = geo::sub(pb, pa);
            let lg = geo::len(v).max(1.0);
            let dir = [v[0] / lg, v[1] / lg];
            aretes_geom.push(AreteGeom {
                a: e.a,
                b: e.b,
                pa,
                pb,
                dir,
                perp: [-dir[1], dir[0]],
                longueur: lg,
                inv_longueur: 1.0 / lg,
                largeur_base: e.largeur_utile,
                capacite_base: (e.capacite.max(25)) as f32,
            });
            largeur_eff.push(e.largeur_utile);
        }
        let couts_aretes = vec![1.0f32; n_ar];
        let cache_flux = CacheFlux::new(&graphe);
        let n = params.agents as usize;
        let mut m = Manif {
            tick: 0,
            graphe,
            aretes_geom,
            cache_flux,
            etapes: Vec::with_capacity(MAX_ETAPES),
            slots_etapes: Vec::with_capacity(MAX_ETAPES),
            couts_aretes,
            largeur_eff,
            compteur_arete: vec![0; n_ar],
            densite_arete: vec![0.0; n_ar],
            x: vec![0.0; n],
            y: vec![0.0; n],
            px: vec![0.0; n],
            py: vec![0.0; n],
            vx: vec![0.0; n],
            vy: vec![0.0; n],
            sep_x: vec![0.0; n],
            sep_y: vec![0.0; n],
            groupe: vec![0; n],
            etat: vec![EtatAgent::Marche; n],
            etape: vec![0; n],
            arete: vec![0; n],
            fuite_noeud: vec![u16::MAX; n],
            vitesse_indiv: vec![2.0; n],
            grid: HashGrid::new(4.0, n),
            rng: Pcg32::new(params.graine, 0x6d61_6e69),
            stats: StatsManif::default(),
        };
        m.definir_parcours(etapes);
        m.reinitialiser_positions();
        m
    }

    pub fn tick(&self) -> u32 {
        self.tick
    }

    pub fn len(&self) -> usize {
        self.x.len()
    }

    pub fn is_empty(&self) -> bool {
        self.x.is_empty()
    }

    pub fn graphe(&self) -> &Graphe {
        &self.graphe
    }

    pub fn densite_arete(&self) -> &[f32] {
        &self.densite_arete
    }

    /// Met à jour le parcours (hors boucle chaude) et prépare les champs de flux des étapes.
    pub fn definir_parcours(&mut self, etapes: &[u16]) {
        self.etapes.clear();
        self.slots_etapes.clear();
        for &n in etapes.iter().take(MAX_ETAPES) {
            if (n as usize) < self.graphe.noeuds.len() {
                self.etapes.push(n);
            }
        }
        if self.etapes.is_empty() && !self.graphe.noeuds.is_empty() {
            self.etapes.push(0);
        }
        for i in 0..self.etapes.len() {
            let cible = self.etapes[i];
            let slot = self
                .cache_flux
                .obtenir_ou_creer(&self.graphe, cible, &self.couts_aretes);
            self.slots_etapes.push(slot);
        }
        let max_et = self.etapes.len().saturating_sub(1) as u8;
        for e in &mut self.etape {
            if *e > max_et {
                *e = max_et;
            }
        }
    }

    /// Met à jour les malus de routage et largeurs effectives (ex. mobilier déployé, barrages).
    /// Invalide le cache : les champs de flux se recalculeront de façon étalée sans pic CPU.
    pub fn maj_contraintes(&mut self, malus: &[f32], largeur_eff: &[f32]) {
        let n = self.aretes_geom.len();
        for i in 0..n {
            self.couts_aretes[i] = malus.get(i).copied().unwrap_or(1.0);
            self.largeur_eff[i] = largeur_eff
                .get(i)
                .copied()
                .unwrap_or(self.aretes_geom[i].largeur_base)
                .max(2.5);
        }
        self.cache_flux.invalider();
    }

    /// Bloque ou rouvre complètement une arête (barrage étanche / nasse).
    pub fn set_bloque_arete(&mut self, arete: u16, bloque: bool) {
        if let Some(c) = self.couts_aretes.get_mut(arete as usize) {
            *c = if bloque { 0.0 } else { 1.0 };
            self.cache_flux.invalider();
        }
    }

    /// Disperse localement les agents dans un rayon autour de `centre` (ex. incident / sommation).
    pub fn disperser_zone(&mut self, centre: V2, rayon: f32) {
        let r2 = rayon * rayon;
        for i in 0..self.x.len() {
            let dx = self.x[i] - centre[0];
            let dy = self.y[i] - centre[1];
            if dx * dx + dy * dy <= r2 {
                self.etat[i] = EtatAgent::Disperse;
                self.fuite_noeud[i] = self.choisir_fuite(self.arete[i], centre);
            }
        }
    }

    /// Fait arriver des renforts / retardataires par le métro à un nœud du graphe (zéro allocation).
    pub fn renforcer_a_noeud(&mut self, noeud: u16, quantite: usize) -> u32 {
        let Some(nd) = self.graphe.noeuds.get(noeud as usize) else {
            return 0;
        };
        let centre = nd.pos;
        let rayon = nd.rayon_place.max(18.0);
        let adj = &self.graphe.adjacence[noeud as usize];
        let arete_def = adj.first().map_or(0, |&(_, e)| e);
        let etape_cible = self.etapes.len().saturating_sub(1) as u8;
        let mut deplaces = 0u32;
        let n = self.x.len();
        // Priorise d'abord les dispersés / retardataires, puis la queue du cortège.
        for passe in 0..2 {
            for i in (0..n).rev() {
                if deplaces as usize >= quantite {
                    return deplaces;
                }
                let eligible = if passe == 0 {
                    self.etat[i] == EtatAgent::Disperse || self.etat[i] == EtatAgent::Bouchon
                } else {
                    self.etat[i] != EtatAgent::Arrive
                };
                if !eligible {
                    continue;
                }
                let ang = self.rng.next_f32() * core::f32::consts::TAU;
                let (s, c) = pave_data::geo::sin_cos(ang);
                let r = rayon * self.rng.next_f32().sqrt();
                self.x[i] = centre[0] + c * r;
                self.y[i] = centre[1] + s * r;
                self.px[i] = self.x[i];
                self.py[i] = self.y[i];
                self.vx[i] = 0.0;
                self.vy[i] = 0.0;
                self.arete[i] = arete_def;
                self.etat[i] = EtatAgent::Marche;
                self.fuite_noeud[i] = u16::MAX;
                if self.etape[i] < etape_cible {
                    self.etape[i] = etape_cible;
                }
                deplaces += 1;
            }
        }
        deplaces
    }

    /// Regroupe tous les agents sur la place de départ et les rues adjacentes.
    pub fn reinitialiser_positions(&mut self) {
        self.tick = 0;
        let depart = self.etapes.first().copied().unwrap_or(0);
        let nd = &self.graphe.noeuds[depart as usize];
        let centre = nd.pos;
        let rayon_place = nd.rayon_place.max(24.0);
        let adj = &self.graphe.adjacence[depart as usize];
        let premiere_arete = if self.etapes.len() >= 2 {
            let slot1 = self.slots_etapes[1];
            let a = self.cache_flux.get(slot1).arete_suiv[depart as usize];
            if a != u16::MAX {
                a
            } else {
                adj.first().map_or(0, |&(_, e)| e)
            }
        } else {
            adj.first().map_or(0, |&(_, e)| e)
        };

        let n = self.x.len();
        let cible_etape = if self.etapes.len() >= 2 { 1u8 } else { 0u8 };
        for i in 0..n {
            // Ordre de cortège : Cortège de tête (3) devant, Syndicats (0), Étudiants (1), Collectifs (2).
            let frac = i as f32 / n.max(1) as f32;
            let grp: u8 = if frac < 0.14 {
                3
            } else if frac < 0.54 {
                0
            } else if frac < 0.80 {
                1
            } else {
                2
            };
            self.groupe[i] = grp;
            self.etat[i] = EtatAgent::Marche;
            self.etape[i] = cible_etape;
            self.fuite_noeud[i] = u16::MAX;
            self.vitesse_indiv[i] =
                VITESSE_GROUPE[grp as usize] * (0.85 + self.rng.next_f32() * 0.30);

            // Répartition autour de la place de départ et sur les premiers mètres des rues voisines.
            let (px, py, eid) = if frac < 0.55 || adj.is_empty() {
                let ang = self.rng.next_f32() * core::f32::consts::TAU;
                let (s, c) = pave_data::geo::sin_cos(ang);
                let r = rayon_place * self.rng.next_f32().sqrt();
                (centre[0] + c * r, centre[1] + s * r, premiere_arete)
            } else {
                let pick = adj[(i + self.rng.below(adj.len() as u32) as usize) % adj.len()].1;
                let g = &self.aretes_geom[pick as usize];
                let d_dep = if g.a == depart { 0.0 } else { 1.0 };
                let u = self.rng.next_f32() * 0.45;
                let t = if d_dep == 0.0 { u } else { 1.0 - u };
                let demi = (self.largeur_eff[pick as usize] * 0.42).max(2.0);
                let lat = self.rng.range_f32(-demi, demi);
                let x = g.pa[0] + (g.pb[0] - g.pa[0]) * t + g.perp[0] * lat;
                let y = g.pa[1] + (g.pb[1] - g.pa[1]) * t + g.perp[1] * lat;
                (x, y, pick)
            };
            self.x[i] = px;
            self.y[i] = py;
            self.px[i] = px;
            self.py[i] = py;
            self.vx[i] = 0.0;
            self.vy[i] = 0.0;
            self.sep_x[i] = 0.0;
            self.sep_y[i] = 0.0;
            self.arete[i] = eid;
        }
    }

    /// Choisit un nœud d'échappatoire ouvert le moins encombré pour un agent dispersé.
    fn choisir_fuite(&self, eid: u16, danger: V2) -> u16 {
        let g = &self.aretes_geom[eid as usize];
        let mut best = g.a;
        let mut score_best = -1e9f32;
        for &cand in &[g.a, g.b] {
            for &(voisin, ar) in &self.graphe.adjacence[cand as usize] {
                if self.couts_aretes[ar as usize] <= 0.0 {
                    continue;
                }
                let p = self.graphe.noeuds[voisin as usize].pos;
                let dist_danger = geo::len(geo::sub(p, danger));
                let score = dist_danger - self.densite_arete[ar as usize] * 180.0;
                if score > score_best {
                    score_best = score;
                    best = voisin;
                }
            }
        }
        best
    }

    /// Avance la simulation d'un tick fixe ([`DT`] = 0,05 s). **Zéro allocation.**
    pub fn step(&mut self) {
        let n = self.x.len();
        if n == 0 || self.aretes_geom.is_empty() {
            self.tick += 1;
            return;
        }

        // 1. Recalcul étalé d'au plus 1 champ de flux périmé par tick (zéro allocation).
        self.cache_flux
            .rafraichir_etale(&self.graphe, &self.couts_aretes, 1);

        // 2. Reconstruction de la grille spatiale et calcul des densités par tronçon.
        self.grid.rebuild(&self.x, &self.y);
        self.compteur_arete.fill(0);
        for i in 0..n {
            let eid = self.arete[i] as usize;
            if eid < self.compteur_arete.len() {
                self.compteur_arete[eid] += 1;
            }
        }
        let mut dens_max = 0.0f32;
        for eid in 0..self.aretes_geom.len() {
            let g = &self.aretes_geom[eid];
            let ratio_larg = (self.largeur_eff[eid] / g.largeur_base.max(1.0)).clamp(0.2, 1.0);
            let cap_eff = (g.capacite_base * ratio_larg).max(12.0);
            let d = self.compteur_arete[eid] as f32 / cap_eff;
            self.densite_arete[eid] = d;
            if d > dens_max {
                dens_max = d;
            }
        }

        // 3. Passe 1 : champs de flux, steering, séparation (LOD déterministe), états.
        let tick = self.tick;
        let nb_etapes = self.etapes.len();
        let mut st = StatsManif {
            densite_max: dens_max,
            ..Default::default()
        };
        let mut prog_somme = 0.0f32;
        let mut dist_min = f32::INFINITY;
        let mut dist_max = 0.0f32;
        let slot_final = self.slots_etapes.last().copied().unwrap_or(0);

        for i in 0..n {
            let (x, y) = (self.x[i], self.y[i]);
            let mut eid = self.arete[i];
            let mut et_idx = self.etape[i] as usize;
            let mut etat = self.etat[i];

            if et_idx >= nb_etapes {
                et_idx = nb_etapes.saturating_sub(1);
                self.etape[i] = et_idx as u8;
            }

            let g = &self.aretes_geom[eid as usize];
            // Projection de l'agent sur son arête courante.
            let rx = x - g.pa[0];
            let ry = y - g.pa[1];
            let along = rx * g.dir[0] + ry * g.dir[1];
            let t = (along * g.inv_longueur).clamp(0.0, 1.0);
            let lat = rx * g.perp[0] + ry * g.perp[1];

            // Détermination de la direction désirée via le champ de flux ou la fuite.
            let (mut wx, mut wy, bloque_devant) = if etat == EtatAgent::Disperse {
                let fnid = self.fuite_noeud[i];
                if (fnid as usize) < self.graphe.noeuds.len() {
                    let tp = self.graphe.noeuds[fnid as usize].pos;
                    let dx = tp[0] - x;
                    let dy = tp[1] - y;
                    let d = (dx * dx + dy * dy).sqrt().max(0.5);
                    if d < 18.0 {
                        // A atteint une rue de fuite : ralentit et s'écarte calmement.
                        (dx / d * 0.6, dy / d * 0.6, false)
                    } else {
                        (dx / d * 2.4, dy / d * 2.4, false)
                    }
                } else {
                    (0.0, 0.0, false)
                }
            } else {
                let slot = self.slots_etapes[et_idx];
                let champ = self.cache_flux.get(slot);
                let cible_nd = self.etapes[et_idx];
                let da = champ.dist[g.a as usize];
                let db = champ.dist[g.b as usize];

                // Choix de l'extrémité de l'arête la plus proche de l'étape cible.
                let (vers_b, nd_dest) = if db <= da { (true, g.b) } else { (false, g.a) };
                let dist_dest = if vers_b { db } else { da };

                // Mesure d'étirement du cortège (distance restante jusqu'à l'arrivée finale).
                let ch_fin = self.cache_flux.get(slot_final);
                let d_fin = ch_fin.dist[nd_dest as usize];
                if d_fin.is_finite() {
                    let restant = d_fin
                        + if vers_b {
                            (1.0 - t) * g.longueur
                        } else {
                            t * g.longueur
                        };
                    if restant < dist_min {
                        dist_min = restant;
                    }
                    if restant > dist_max {
                        dist_max = restant;
                    }
                }

                if !dist_dest.is_finite() || self.couts_aretes[eid as usize] <= 0.0 {
                    (0.0, 0.0, true)
                } else {
                    // Transition vers l'arête suivante en arrivant au carrefour `nd_dest`.
                    let dist_au_noeud = if vers_b {
                        (1.0 - t) * g.longueur
                    } else {
                        t * g.longueur
                    };
                    let rayon_trans =
                        (self.graphe.noeuds[nd_dest as usize].rayon_place * 0.55).clamp(10.0, 32.0);

                    if dist_au_noeud < rayon_trans {
                        if nd_dest == cible_nd {
                            if et_idx + 1 < nb_etapes {
                                et_idx += 1;
                                self.etape[i] = et_idx as u8;
                                let next_slot = self.slots_etapes[et_idx];
                                let next_ar =
                                    self.cache_flux.get(next_slot).arete_suiv[nd_dest as usize];
                                if next_ar != u16::MAX {
                                    eid = next_ar;
                                    self.arete[i] = eid;
                                }
                            } else {
                                etat = EtatAgent::Arrive;
                            }
                        } else {
                            let next_ar = champ.arete_suiv[nd_dest as usize];
                            if next_ar != u16::MAX && self.couts_aretes[next_ar as usize] > 0.0 {
                                eid = next_ar;
                                self.arete[i] = eid;
                            }
                        }
                    }

                    if etat == EtatAgent::Arrive {
                        // Rassemblement calme sur la place d'arrivée.
                        let cp = self.graphe.noeuds[cible_nd as usize].pos;
                        let rp = self.graphe.noeuds[cible_nd as usize].rayon_place.max(22.0);
                        let dx = cp[0] - x;
                        let dy = cp[1] - y;
                        let d = (dx * dx + dy * dy).sqrt().max(0.5);
                        if d > rp * 0.85 {
                            (dx / d * 0.9, dy / d * 0.9, false)
                        } else {
                            (0.0, 0.0, false)
                        }
                    } else {
                        let sign = if vers_b { 1.0 } else { -1.0 };
                        let mut fx = g.dir[0] * sign;
                        let mut fy = g.dir[1] * sign;
                        // Maintien dans la largeur utile de la rue (rétrécie par le mobilier / goulets).
                        let demi = (self.largeur_eff[eid as usize] * 0.45).max(2.0);
                        if lat.abs() > demi * 0.72 {
                            let rappel = ((lat.abs() - demi * 0.72) / demi).min(1.6) * lat.signum();
                            fx -= g.perp[0] * rappel * 0.9;
                            fy -= g.perp[1] * rappel * 0.9;
                        }
                        let fl = (fx * fx + fy * fy).sqrt().max(1e-3);
                        let v_base = self.vitesse_indiv[i];
                        (fx / fl * v_base, fy / fl * v_base, false)
                    }
                }
            };

            // 4. Séparation spatiale + mesure de densité locale (LOD sim indépendant de la caméra).
            let sauter_lod = matches!(etat, EtatAgent::Bouchon | EtatAgent::Nasse)
                && ((i as u32 ^ tick) & 1 != 0);
            let (sx, sy, voisins_proches) = if sauter_lod {
                (self.sep_x[i], self.sep_y[i], 6u32)
            } else {
                let r = separation_et_densite(&self.grid, &self.x, &self.y, i, x, y);
                self.sep_x[i] = r.0;
                self.sep_y[i] = r.1;
                r
            };

            // 5. Effet de densité, bouchons et détection de nasse.
            let dens_ar = self.densite_arete[eid as usize];
            let malus_ar = self.couts_aretes[eid as usize];
            if etat != EtatAgent::Disperse && etat != EtatAgent::Arrive {
                if bloque_devant {
                    // Vérifie si l'arrière est aussi saturé/bloqué → nasse !
                    if dens_ar > 0.55 || voisins_proches >= 5 {
                        etat = EtatAgent::Nasse;
                    } else {
                        etat = EtatAgent::Bouchon;
                    }
                    wx = 0.0;
                    wy = 0.0;
                } else {
                    // Ralentissement progressif selon densité locale, densité de rue et obstacles.
                    let frein_voisins = 1.0 / (1.0 + voisins_proches as f32 * 0.22);
                    let frein_rue = 1.0 / (1.0 + (dens_ar - 0.35).max(0.0) * 1.4);
                    let frein_obs = if malus_ar > 1.05 {
                        (1.0 / malus_ar.sqrt()).max(0.32)
                    } else {
                        1.0
                    };
                    let facteur = (frein_voisins * frein_rue * frein_obs).clamp(0.10, 1.0);
                    wx *= facteur;
                    wy *= facteur;
                    etat = if facteur < 0.28 {
                        EtatAgent::Bouchon
                    } else if facteur < 0.62 {
                        EtatAgent::Ralenti
                    } else {
                        EtatAgent::Marche
                    };
                }
            }

            // Intégration de la vitesse (steering lissé).
            let mut vx = self.vx[i] + (wx - self.vx[i]) * 0.22 + sx * 1.45;
            let mut vy = self.vy[i] + (wy - self.vy[i]) * 0.22 + sy * 1.45;
            if etat == EtatAgent::Nasse {
                vx *= 0.35;
                vy *= 0.35;
            }
            let v2 = vx * vx + vy * vy;
            if v2 > VITESSE_MAX * VITESSE_MAX {
                let k = VITESSE_MAX / v2.sqrt();
                vx *= k;
                vy *= k;
            }
            self.vx[i] = vx;
            self.vy[i] = vy;
            self.etat[i] = etat;

            // Compteurs de stats.
            match etat {
                EtatAgent::Marche => st.en_marche += 1,
                EtatAgent::Ralenti => st.ralentis += 1,
                EtatAgent::Bouchon => st.bouchon += 1,
                EtatAgent::Nasse => st.nasse += 1,
                EtatAgent::Disperse => st.disperses += 1,
                EtatAgent::Arrive => st.arrives += 1,
            }
            let prog = if nb_etapes <= 1 || etat == EtatAgent::Arrive {
                1.0
            } else {
                ((et_idx.saturating_sub(1)) as f32 + t) / (nb_etapes - 1) as f32
            };
            prog_somme += prog.clamp(0.0, 1.0);
        }

        // 6. Passe 2 : intégration des positions + maintien souple dans le corridor de rue.
        for i in 0..n {
            self.px[i] = self.x[i];
            self.py[i] = self.y[i];
            let mut nx = self.x[i] + self.vx[i] * DT;
            let mut ny = self.y[i] + self.vy[i] * DT;
            if self.etat[i] != EtatAgent::Arrive && self.etat[i] != EtatAgent::Disperse {
                let eid = self.arete[i] as usize;
                let g = &self.aretes_geom[eid];
                let rx = nx - g.pa[0];
                let ry = ny - g.pa[1];
                let along = (rx * g.dir[0] + ry * g.dir[1]).clamp(-18.0, g.longueur + 18.0);
                let lat = rx * g.perp[0] + ry * g.perp[1];
                let max_lat = (self.largeur_eff[eid] * 0.52).max(2.5);
                if lat.abs() > max_lat {
                    let c_lat = lat.clamp(-max_lat, max_lat);
                    nx = g.pa[0] + g.dir[0] * along + g.perp[0] * c_lat;
                    ny = g.pa[1] + g.dir[1] * along + g.perp[1] * c_lat;
                }
            }
            self.x[i] = nx;
            self.y[i] = ny;
        }

        st.avancee_pct = (prog_somme / n as f32) * 100.0;
        st.etirement_m = if dist_min.is_finite() && dist_max >= dist_min {
            dist_max - dist_min
        } else {
            0.0
        };
        self.stats = st;
        self.tick += 1;
    }

    /// Empreinte FNV-1a déterministe de toute la foule (vérifiée natif = wasm).
    pub fn empreinte(&self) -> u64 {
        let mut h = Fnv64::default();
        h.u32(self.tick);
        h.f32s(&self.x);
        h.f32s(&self.y);
        h.f32s(&self.vx);
        h.f32s(&self.vy);
        for &e in &self.etat {
            h.u32(e as u32);
        }
        h.finish()
    }
}

/// Répulsion locale et comptage des voisins très proches (3×3 cases dans `HashGrid`).
#[inline]
fn separation_et_densite(
    grid: &HashGrid,
    xs: &[f32],
    ys: &[f32],
    me: usize,
    x: f32,
    y: f32,
) -> (f32, f32, u32) {
    let (cx, cy) = grid.coords(x, y);
    let (mut sx, mut sy) = (0.0f32, 0.0f32);
    let mut compte = 0u32;
    let mut proches = 0u32;
    for dy_c in -1..=1 {
        for dx_c in -1..=1 {
            for &j_u32 in grid.bucket_items(cx + dx_c, cy + dy_c) {
                let j = j_u32 as usize;
                if j == me {
                    continue;
                }
                let dx = x - xs[j];
                let dy = y - ys[j];
                let d2 = dx * dx + dy * dy;
                if d2 < RAYON_DENS2 {
                    proches += 1;
                    if d2 < RAYON_PERSO2 && d2 > 1e-6 {
                        let d = d2.sqrt();
                        let p = (RAYON_PERSO - d) / d;
                        sx += dx * p;
                        sy += dy * p;
                        compte += 1;
                        if compte >= MAX_VOISINS {
                            return (sx, sy, proches);
                        }
                    }
                }
            }
        }
    }
    (sx, sy, proches)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pave_data::carte::CarteSource;

    fn graphe_paris() -> (pave_data::carte::Carte, Graphe) {
        let c = CarteSource::depuis_ron(include_str!("../../../data/carte.ron"))
            .unwrap()
            .compiler()
            .unwrap();
        let g = Graphe::depuis_carte(&c);
        (c, g)
    }

    #[test]
    fn manif_5000_avance_deterministe_et_etirement() {
        let (c, g) = graphe_paris();
        let rep = g.noeud_du_lieu(&c, "republique").unwrap();
        let bas = g.noeud_du_lieu(&c, "bastille").unwrap();
        let nat = g.noeud_du_lieu(&c, "nation").unwrap();

        let mut m1 = Manif::new(
            g.clone(),
            &[rep, bas, nat],
            ParamsManif {
                graine: 42,
                agents: 5_000,
            },
        );
        let mut m2 = Manif::new(
            g,
            &[rep, bas, nat],
            ParamsManif {
                graine: 42,
                agents: 5_000,
            },
        );
        for _ in 0..80 {
            m1.step();
            m2.step();
        }
        assert_eq!(m1.empreinte(), m2.empreinte(), "déterminisme strict");
        assert!(m1.stats.avancee_pct > 2.0, "la foule doit progresser");
        assert!(m1.stats.etirement_m > 30.0, "le cortège doit s'étirer");
    }

    #[test]
    fn nasse_et_dispersion_fonctionnent() {
        let (c, g) = graphe_paris();
        let rep = g.noeud_du_lieu(&c, "republique").unwrap();
        let bas = g.noeud_du_lieu(&c, "bastille").unwrap();
        let mut m = Manif::new(
            g,
            &[rep, bas],
            ParamsManif {
                graine: 7,
                agents: 800,
            },
        );
        // Bloque toutes les sorties de République → provoque bouchon / nasse.
        let ar_adj: Vec<u16> = m.graphe().adjacence[rep as usize]
            .iter()
            .map(|&(_, eid)| eid)
            .collect();
        for eid in ar_adj {
            m.set_bloque_arete(eid, true);
        }
        for _ in 0..30 {
            m.step();
        }
        assert!(
            m.stats.nasse + m.stats.bouchon > 200,
            "blocage total attendu : {:?}",
            m.stats
        );
        // Dispersion d'une zone autour de République.
        let centre = m.graphe().noeuds[rep as usize].pos;
        m.disperser_zone(centre, 200.0);
        m.step();
        assert!(m.stats.disperses > 100);
    }
}
