//! # pave-game
//!
//! Point d'entrée WebAssembly. Étape 3 : carte mini-Paris, graphe des rues (largeurs, ponts,
//! goulets, zones sensibles), mobilier urbain interactif, éditeur de parcours (souris + tactile)
//! et banc d'essai de la foule (`?mode=banc`).
//! La boucle `requestAnimationFrame` et les événements sont côté JS (colle minimale).

mod controle;
mod editeur;

use controle::Controle;
use editeur::{Editeur, Outil};
use pave_data::carte::Carte;
use pave_data::graphe::Graphe;
use pave_data::mobilier::CatalogueMobilier;
use pave_render::{Camera, Lumiere, Renderer, rgba};
use pave_sim::{DT, EtatAgent, Manif, ParamsManif, TICK_HZ, World, WorldParams};
use pave_ville::{SommetSol, Ville};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

/// Carte compilée au build depuis `data/carte.ron`.
pub(crate) static CARTE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/carte.bin"));
/// Catalogue du mobilier urbain compilé au build depuis `data/mobilier.ron`.
pub(crate) static MOBILIER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/mobilier.bin"));

/// Couleurs des groupes (syndicats, étudiants, collectifs, cortège de tête).
const COULEURS: [u32; 4] = [
    rgba(214, 69, 58, 255),
    rgba(232, 178, 35, 255),
    rgba(58, 150, 92, 255),
    rgba(52, 52, 60, 255),
];
const COULEUR_NASSE: u32 = rgba(168, 46, 176, 255);
const COULEUR_DISPERSE: u32 = rgba(120, 174, 212, 255);
/// Au plus 5 ticks rattrapés par image (× vitesse) : évite la « spirale de la mort ».
const MAX_TICKS_PAR_IMAGE: u32 = 5;

struct Etiquette {
    nom: String,
    pos: [f32; 3],
    importance: u8,
    sensible: bool,
}

#[wasm_bindgen]
pub struct Game {
    renderer: Renderer,
    camera: Camera,
    controle: Controle,
    bornes: ([f32; 2], [f32; 2]),
    carte: Option<Carte>,
    editeur: Option<Editeur>,
    manif: Option<Manif>,
    manif_en_cours: bool,
    vitesse_sim: f32,
    banc: Option<World>,
    etiquettes: Vec<Etiquette>,
    /// x, y (pixels CSS), opacité — lu directement par le JS dans la mémoire wasm.
    ecran_etiquettes: Vec<f32>,
    heure: f32,
    heure_auto: bool,
    temps: f64,
    accu_s: f64,
    pause: bool,
    sim_ms: f64,
    rendu_ms: f64,
    generation_ms: f64,
    immeubles: u32,
    perf: Option<web_sys::Performance>,
}

fn maintenant(perf: &Option<web_sys::Performance>) -> f64 {
    perf.as_ref().map_or(0.0, |p| p.now())
}

/// Sol du banc d'essai : terrain et boulevard en boucle.
fn sol_banc(w: &World) -> Vec<SommetSol> {
    let mut v = Vec::new();
    let mut rect = |x0: f32, y0: f32, x1: f32, y1: f32, c: u32, m: u32| {
        for (x, y) in [(x0, y0), (x1, y0), (x1, y1), (x0, y0), (x1, y1), (x0, y1)] {
            v.push(SommetSol {
                x,
                y,
                couleur: c,
                materiau: m,
            });
        }
    };
    let p = w.params();
    rect(
        -3000.0,
        -3000.0,
        3400.0,
        3250.0,
        rgba(201, 194, 176, 255),
        0,
    );
    rect(0.0, 0.0, p.width, p.height, rgba(223, 215, 197, 255), 0);
    let wp = w.waypoints();
    for k in 0..wp.len() {
        let (a, b) = (wp[k], wp[(k + 1) % wp.len()]);
        rect(
            a.0.min(b.0) - 12.0,
            a.1.min(b.1) - 12.0,
            a.0.max(b.0) + 12.0,
            a.1.max(b.1) + 12.0,
            rgba(136, 137, 141, 255),
            3,
        );
    }
    v
}

#[wasm_bindgen]
impl Game {
    /// Crée le jeu sur le canvas. `mode` : "carte" (défaut) ou "banc" (foule de test).
    #[wasm_bindgen(constructor)]
    pub fn new(
        canvas: HtmlCanvasElement,
        mode: &str,
        agents: u32,
        graine: u32,
    ) -> Result<Game, JsValue> {
        let perf = web_sys::window().and_then(|w| w.performance());
        let banc_mode = mode == "banc";
        let cap_agents = agents.max(1) as usize;
        let mut renderer = Renderer::new(&canvas, cap_agents)?;
        let t0 = maintenant(&perf);
        let (camera, bornes, carte, editeur, manif, banc, etiquettes, immeubles) = if banc_mode {
            let params = WorldParams {
                seed: graine as u64,
                agents,
                ..Default::default()
            };
            let w = World::new(params.clone());
            renderer.charger_sol(&sol_banc(&w))?;
            let bornes = ([0.0, 0.0], [params.width, params.height]);
            let mut cam = Camera::vue_d_ensemble(bornes.0, bornes.1, renderer.aspect());
            cam.inclinaison = 0.0;
            (cam, bornes, None, None, None, Some(w), Vec::new(), 0)
        } else {
            let carte =
                Carte::depuis_binaire(CARTE).map_err(|e| JsValue::from_str(&e.to_string()))?;
            let catalogue = CatalogueMobilier::depuis_binaire(MOBILIER)
                .map_err(|e| JsValue::from_str(&e.to_string()))?;
            let ville = Ville::generer(&carte);
            renderer.charger_ville(&ville)?;
            let mut ed = Editeur::new(&carte, catalogue);
            let mob = ed.construire_mobilier();
            renderer.maj_mobilier(&mob);
            let cal = ed.construire_calque();
            renderer.maj_calque(&cal);
            let mut manif = Manif::new(
                ed.graphe.clone(),
                &ed.etapes,
                ParamsManif {
                    graine: graine as u64,
                    agents,
                },
            );
            manif.maj_contraintes(ed.malus_aretes(), ed.largeur_effective());
            ed.sale_sim = false;
            let etiquettes = ville
                .etiquettes
                .iter()
                .map(|e| Etiquette {
                    nom: e.nom.clone(),
                    pos: e.pos,
                    importance: e.importance,
                    sensible: e.sensible,
                })
                .collect();
            let bornes = (ville.min, ville.max);
            let cam = Camera::vue_d_ensemble(bornes.0, bornes.1, renderer.aspect());
            (
                cam,
                bornes,
                Some(carte),
                Some(ed),
                Some(manif),
                None,
                etiquettes,
                ville.immeubles.len() as u32,
            )
        };
        let generation_ms = maintenant(&perf) - t0;
        let n_etiq = etiquettes.len();
        Ok(Game {
            renderer,
            camera,
            controle: Controle::new(),
            bornes,
            carte,
            editeur,
            manif,
            manif_en_cours: true,
            vitesse_sim: 1.0,
            banc,
            etiquettes,
            ecran_etiquettes: vec![0.0; n_etiq * 3],
            heure: 16.0,
            heure_auto: false,
            temps: 0.0,
            accu_s: 0.0,
            pause: false,
            sim_ms: 0.0,
            rendu_ms: 0.0,
            generation_ms,
            immeubles,
            perf,
        })
    }

    /// Une image : avance la simulation du temps écoulé puis dessine.
    pub fn frame(&mut self, dt_ms: f64) {
        let dt = (dt_ms / 1000.0).min(0.25);
        self.temps += dt;
        self.controle.clavier(&mut self.camera, dt as f32);
        self.camera.borner(self.bornes.0, self.bornes.1);
        if self.heure_auto {
            self.heure += dt as f32 / 20.0; // une heure de jeu toutes les 20 s
            if self.heure > 23.0 {
                self.heure = 7.0;
            }
        }
        if let Some(ed) = &mut self.editeur {
            if ed.sale_mobilier {
                let m = ed.construire_mobilier();
                self.renderer.maj_mobilier(&m);
            }
            if ed.sale_calque {
                let c = ed.construire_calque();
                self.renderer.maj_calque(&c);
            }
            if ed.sale_sim {
                if let Some(m) = &mut self.manif {
                    m.maj_contraintes(ed.malus_aretes(), ed.largeur_effective());
                    m.definir_parcours(&ed.etapes);
                }
                ed.sale_sim = false;
            }
        }
        let t0 = maintenant(&self.perf);
        let mut alpha = 1.0f32;
        let mut rayon_agent = 0.55f32;
        if let Some(w) = &mut self.banc {
            if !self.pause {
                self.accu_s += dt;
                let mut n = 0;
                while self.accu_s >= DT as f64 && n < MAX_TICKS_PAR_IMAGE {
                    w.step();
                    self.accu_s -= DT as f64;
                    n += 1;
                }
                if n == MAX_TICKS_PAR_IMAGE {
                    self.accu_s = 0.0;
                }
                if n > 0 {
                    self.sim_ms = (maintenant(&self.perf) - t0) / n as f64;
                }
                // Interpolation entre deux ticks : mouvement fluide à 60 i/s (sim à 20 ticks/s).
                alpha = (self.accu_s / DT as f64) as f32;
            }
            let c = w.crowd();
            self.renderer.set_agents(c.len(), |i| {
                let x = c.px[i] + (c.x[i] - c.px[i]) * alpha;
                let y = c.py[i] + (c.y[i] - c.py[i]) * alpha;
                (x, y, COULEURS[c.group[i] as usize & 3])
            });
        } else if let Some(m) = &mut self.manif {
            if self.manif_en_cours {
                self.accu_s += dt * self.vitesse_sim as f64;
                let max_t = (MAX_TICKS_PAR_IMAGE as f32 * self.vitesse_sim).ceil() as u32;
                let mut n = 0;
                while self.accu_s >= DT as f64 && n < max_t {
                    m.step();
                    self.accu_s -= DT as f64;
                    n += 1;
                }
                if n == max_t {
                    self.accu_s = 0.0;
                }
                if n > 0 {
                    self.sim_ms = (maintenant(&self.perf) - t0) / n as f64;
                }
                alpha = (self.accu_s / DT as f64) as f32;
            }
            // LOD de rendu (purement visuel, la simulation ne dépend jamais de la caméra).
            rayon_agent = (0.85 + self.camera.distance * 0.0012).clamp(0.85, 4.4);
            self.renderer.set_agents(m.len(), |i| {
                let x = m.px[i] + (m.x[i] - m.px[i]) * alpha;
                let y = m.py[i] + (m.y[i] - m.py[i]) * alpha;
                let col = match m.etat[i] {
                    EtatAgent::Nasse => COULEUR_NASSE,
                    EtatAgent::Disperse => COULEUR_DISPERSE,
                    _ => COULEURS[m.groupe[i] as usize & 3],
                };
                (x, y, col)
            });
        }
        let t1 = maintenant(&self.perf);
        let lum = Lumiere::a_heure(self.heure);
        self.renderer
            .draw(&self.camera, &lum, self.temps as f32, rayon_agent);
        self.projeter_etiquettes();
        self.rendu_ms = maintenant(&self.perf) - t1;
    }

    fn projeter_etiquettes(&mut self) {
        let [w, h] = self.controle.ecran;
        let vp = self.camera.vue_projection(w / h);
        let d = self.camera.distance;
        for (k, e) in self.etiquettes.iter().enumerate() {
            let p = vp * glam::Vec4::new(e.pos[0], e.pos[1], e.pos[2], 1.0);
            let o = &mut self.ecran_etiquettes[k * 3..k * 3 + 3];
            if p.w <= 0.0 {
                o[2] = 0.0;
                continue;
            }
            let (nx, ny) = (p.x / p.w, p.y / p.w);
            o[0] = (nx * 0.5 + 0.5) * w;
            o[1] = (0.5 - ny * 0.5) * h;
            let visible = nx.abs() < 1.1 && ny.abs() < 1.1;
            let seuil = if e.importance == 1 { 9_000.0 } else { 2_600.0 };
            let fondu = ((seuil - d) / (seuil * 0.25)).clamp(0.0, 1.0);
            let loin = 1.0 - ((p.w - d * 2.5) / (d * 2.0)).clamp(0.0, 1.0);
            o[2] = if visible { fondu * loin } else { 0.0 };
        }
    }

    /// À appeler quand la taille du canvas change : pixels réels et pixels CSS.
    pub fn resize(&mut self, largeur: u32, hauteur: u32, css_l: f32, css_h: f32) {
        self.renderer.resize(largeur, hauteur);
        self.controle.ecran = [css_l.max(1.0), css_h.max(1.0)];
    }

    // ------------------------------------------------------------ entrées

    pub fn pointeur_bas(&mut self, id: i32, x: f32, y: f32, bouton: i32) {
        let capture = self
            .editeur
            .as_mut()
            .is_some_and(|ed| ed.pointeur_bas(&self.camera, self.controle.ecran, id, x, y, bouton));
        if !capture {
            self.controle.bas(&self.camera, id, x, y, bouton);
        }
    }
    pub fn pointeur_bouge(&mut self, id: i32, x: f32, y: f32) {
        let capture = self
            .editeur
            .as_mut()
            .is_some_and(|ed| ed.pointeur_bouge(&self.camera, self.controle.ecran, id, x, y));
        if !capture {
            self.controle.bouge(&mut self.camera, id, x, y);
        }
    }
    pub fn pointeur_haut(&mut self, id: i32, x: f32, y: f32) {
        let capture = self
            .editeur
            .as_mut()
            .is_some_and(|ed| ed.pointeur_haut(&self.camera, self.controle.ecran, id, x, y));
        if !capture {
            self.controle.haut(&self.camera, id);
        }
    }
    pub fn molette(&mut self, dy: f32, x: f32, y: f32) {
        self.controle.molette(&mut self.camera, dy, x, y);
    }
    /// Touche enfoncée ou relâchée (`KeyboardEvent.code`). Renvoie vrai si la touche est utilisée.
    pub fn touche(&mut self, code: &str, enfoncee: bool) -> bool {
        let t = controle::touche(code);
        if enfoncee {
            self.controle.touches |= t;
        } else {
            self.controle.touches &= !t;
        }
        t != 0
    }
    /// Boutons à l'écran : tourner (radians), incliner (radians), zoomer (facteur).
    pub fn tourner(&mut self, da: f32) {
        self.camera.cap += da;
    }
    pub fn incliner(&mut self, da: f32) {
        self.camera.inclinaison += da;
    }
    pub fn zoomer(&mut self, facteur: f32) {
        self.camera.distance *= facteur;
    }
    pub fn recentrer(&mut self) {
        self.camera = Camera::vue_d_ensemble(self.bornes.0, self.bornes.1, self.renderer.aspect());
        if self.banc.is_some() {
            self.camera.inclinaison = 0.0;
        }
    }

    // ------------------------------------------------------------ éditeur & mobilier (étape 3)

    pub fn set_outil(&mut self, outil: &str) {
        if let Some(ed) = &mut self.editeur {
            ed.set_outil(Outil::depuis_str(outil));
        }
    }
    pub fn outil(&self) -> String {
        self.editeur
            .as_ref()
            .map_or("explorer", |ed| ed.outil.nom())
            .to_string()
    }
    pub fn set_voir_reseau(&mut self, v: bool) {
        if let Some(ed) = &mut self.editeur {
            ed.set_voir_reseau(v);
        }
    }
    pub fn set_voir_sensibles(&mut self, v: bool) {
        if let Some(ed) = &mut self.editeur {
            ed.set_voir_sensibles(v);
        }
    }
    pub fn charger_parcours_preset(&mut self, id: &str) {
        if let (Some(c), Some(ed)) = (&self.carte, &mut self.editeur) {
            ed.charger_preset(c, id);
        }
    }
    pub fn inverser_parcours(&mut self) {
        if let Some(ed) = &mut self.editeur {
            ed.inverser_parcours();
        }
    }
    pub fn effacer_parcours(&mut self) {
        if let Some(ed) = &mut self.editeur {
            ed.effacer_parcours();
        }
    }
    pub fn retirer_etape(&mut self, idx: u32) {
        if let Some(ed) = &mut self.editeur {
            ed.retirer_etape(idx as usize);
        }
    }
    pub fn version_ui(&self) -> u32 {
        self.editeur.as_ref().map_or(0, |ed| ed.version_ui)
    }
    pub fn parcours_nb_etapes(&self) -> u32 {
        self.editeur.as_ref().map_or(0, |ed| ed.etapes.len() as u32)
    }
    pub fn parcours_etape_nom(&self, idx: u32) -> String {
        self.editeur
            .as_ref()
            .map_or_else(String::new, |ed| ed.nom_etape(idx as usize))
    }
    pub fn parcours_longueur_m(&self) -> f32 {
        self.editeur
            .as_ref()
            .map_or(0.0, |ed| ed.parcours.longueur_m)
    }
    pub fn parcours_largeur_min_m(&self) -> f32 {
        self.editeur
            .as_ref()
            .map_or(0.0, |ed| ed.parcours.largeur_min_m)
    }
    pub fn parcours_nb_ponts(&self) -> u32 {
        self.editeur.as_ref().map_or(0, |ed| ed.parcours.nb_ponts)
    }
    pub fn parcours_nb_goulets(&self) -> u32 {
        self.editeur.as_ref().map_or(0, |ed| ed.parcours.nb_goulets)
    }
    pub fn parcours_nb_obstacles(&self) -> u32 {
        self.editeur
            .as_ref()
            .map_or(0, |ed| ed.parcours.nb_obstacles)
    }
    pub fn parcours_temps_min(&self) -> f32 {
        self.editeur
            .as_ref()
            .map_or(0.0, |ed| ed.parcours.temps_estime_min)
    }
    pub fn parcours_zones_sensibles(&self) -> String {
        self.editeur
            .as_ref()
            .map_or_else(String::new, |ed| ed.parcours.zones_sensibles.join(", "))
    }
    pub fn parcours_valide(&self) -> bool {
        self.editeur.as_ref().is_some_and(|ed| ed.parcours.valide)
    }
    pub fn mobilier_count(&self) -> u32 {
        self.editeur
            .as_ref()
            .map_or(0, |ed| ed.mobilier.len() as u32)
    }
    pub fn selection_id(&self) -> u32 {
        self.editeur
            .as_ref()
            .and_then(|ed| ed.selection)
            .unwrap_or(0)
    }
    pub fn selection_nom(&self) -> String {
        let Some(ed) = &self.editeur else {
            return String::new();
        };
        let Some(el) = ed.element_selectionne() else {
            return String::new();
        };
        ed.catalogue.modele(el.genre).nom.clone()
    }
    pub fn selection_description(&self) -> String {
        let Some(ed) = &self.editeur else {
            return String::new();
        };
        let Some(el) = ed.element_selectionne() else {
            return String::new();
        };
        ed.catalogue.modele(el.genre).description.clone()
    }
    pub fn selection_rue(&self) -> String {
        let Some(ed) = &self.editeur else {
            return String::new();
        };
        let Some(el) = ed.element_selectionne() else {
            return String::new();
        };
        ed.graphe
            .aretes
            .get(el.arete as usize)
            .map_or_else(String::new, |a| a.nom.clone())
    }
    pub fn selection_etat(&self) -> String {
        let Some(ed) = &self.editeur else {
            return String::new();
        };
        ed.element_selectionne()
            .map_or("", |el| el.etat.libelle())
            .to_string()
    }
    pub fn selection_deplacable(&self) -> bool {
        let Some(ed) = &self.editeur else {
            return false;
        };
        ed.element_selectionne()
            .is_some_and(|el| ed.catalogue.modele(el.genre).deplacable)
    }
    pub fn selection_personnalise(&self) -> bool {
        self.editeur
            .as_ref()
            .and_then(|ed| ed.element_selectionne())
            .is_some_and(|el| el.personnalise)
    }
    pub fn selection_cout_pct(&self) -> u32 {
        let Some(ed) = &self.editeur else {
            return 0;
        };
        ed.element_selectionne().map_or(0, |el| {
            (ed.catalogue.modele(el.genre).cout_passage * 100.0) as u32
        })
    }
    pub fn action_selection(&mut self, action: &str) {
        if let Some(ed) = &mut self.editeur {
            ed.action_selection(action);
        }
    }
    pub fn deselectionner(&mut self) {
        if let Some(ed) = &mut self.editeur {
            ed.deselectionner();
        }
    }

    // ------------------------------------------------------------ heure

    pub fn set_heure(&mut self, h: f32) {
        self.heure = h.clamp(0.0, 24.0);
    }
    pub fn heure(&self) -> f32 {
        self.heure
    }
    pub fn set_heure_auto(&mut self, auto: bool) {
        self.heure_auto = auto;
    }

    // ------------------------------------------------------------ étiquettes

    pub fn nb_etiquettes(&self) -> u32 {
        self.etiquettes.len() as u32
    }
    pub fn etiquette_nom(&self, i: u32) -> String {
        self.etiquettes
            .get(i as usize)
            .map(|e| e.nom.clone())
            .unwrap_or_default()
    }
    pub fn etiquette_importance(&self, i: u32) -> u8 {
        self.etiquettes.get(i as usize).map_or(3, |e| e.importance)
    }
    pub fn etiquette_sensible(&self, i: u32) -> bool {
        self.etiquettes.get(i as usize).is_some_and(|e| e.sensible)
    }
    /// Pointeur vers les positions à l'écran (x, y, opacité) × nb_etiquettes, dans la mémoire wasm.
    pub fn etiquettes_ptr(&self) -> *const f32 {
        self.ecran_etiquettes.as_ptr()
    }

    // ------------------------------------------------------------ foule sur carte (étape 4)

    pub fn manif_en_cours(&self) -> bool {
        self.manif_en_cours
    }
    pub fn set_manif_en_cours(&mut self, v: bool) {
        self.manif_en_cours = v;
    }
    pub fn set_vitesse_sim(&mut self, v: f32) {
        self.vitesse_sim = v.clamp(0.5, 8.0);
    }
    pub fn vitesse_sim(&self) -> f32 {
        self.vitesse_sim
    }
    pub fn manif_reinitialiser(&mut self) {
        if let (Some(ed), Some(m)) = (&self.editeur, &mut self.manif) {
            m.definir_parcours(&ed.etapes);
            m.maj_contraintes(ed.malus_aretes(), ed.largeur_effective());
            m.reinitialiser_positions();
        }
    }
    pub fn manif_disperser_cible(&mut self) {
        if let Some(m) = &mut self.manif {
            m.disperser_zone(self.camera.cible, 160.0);
        }
    }
    pub fn manif_en_marche(&self) -> u32 {
        self.manif.as_ref().map_or(0, |m| m.stats.en_marche)
    }
    pub fn manif_ralentis(&self) -> u32 {
        self.manif
            .as_ref()
            .map_or(0, |m| m.stats.ralentis + m.stats.bouchon)
    }
    pub fn manif_bouchon(&self) -> u32 {
        self.manif.as_ref().map_or(0, |m| m.stats.bouchon)
    }
    pub fn manif_nasse(&self) -> u32 {
        self.manif.as_ref().map_or(0, |m| m.stats.nasse)
    }
    pub fn manif_disperses(&self) -> u32 {
        self.manif.as_ref().map_or(0, |m| m.stats.disperses)
    }
    pub fn manif_arrives(&self) -> u32 {
        self.manif.as_ref().map_or(0, |m| m.stats.arrives)
    }
    pub fn manif_etirement_m(&self) -> f32 {
        self.manif.as_ref().map_or(0.0, |m| m.stats.etirement_m)
    }
    pub fn manif_avancee_pct(&self) -> f32 {
        self.manif.as_ref().map_or(0.0, |m| m.stats.avancee_pct)
    }

    // ------------------------------------------------------------ mesures

    pub fn set_pause(&mut self, pause: bool) {
        self.pause = pause;
    }
    pub fn pause(&self) -> bool {
        self.pause
    }
    /// Temps CPU moyen d'un tick de simulation (ms).
    pub fn sim_ms(&self) -> f64 {
        self.sim_ms
    }
    /// Temps CPU de préparation et d'envoi de l'image au GPU (ms).
    pub fn rendu_ms(&self) -> f64 {
        self.rendu_ms
    }
    /// Temps de génération de la ville au chargement (ms).
    pub fn generation_ms(&self) -> f64 {
        self.generation_ms
    }
    pub fn tick(&self) -> u32 {
        self.banc
            .as_ref()
            .map_or_else(|| self.manif.as_ref().map_or(0, |m| m.tick()), |w| w.tick())
    }
    pub fn agents(&self) -> u32 {
        self.banc.as_ref().map_or_else(
            || self.manif.as_ref().map_or(0, |m| m.len() as u32),
            |w| w.crowd().len() as u32,
        )
    }
    pub fn immeubles(&self) -> u32 {
        self.immeubles
    }
    pub fn immeubles_dessines(&self) -> u32 {
        self.renderer.stats.immeubles_proches + self.renderer.stats.immeubles_lointains
    }
    pub fn appels_dessin(&self) -> u32 {
        self.renderer.stats.appels
    }
    /// Empreinte de l'état de la simulation (hexadécimal), pour vérifier le déterminisme.
    pub fn empreinte(&self) -> String {
        let h = self.banc.as_ref().map_or_else(
            || self.manif.as_ref().map_or(0, |m| m.empreinte()),
            |w| w.state_hash(),
        );
        format!("{h:016x}")
    }
}

/// Version du jeu (affichée dans l'interface, inscrite dans les replays).
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Fréquence de simulation, pour l'interface.
#[wasm_bindgen]
pub fn ticks_par_seconde() -> u32 {
    TICK_HZ
}

/// Fait tourner une simulation sans rendu et renvoie son empreinte : la CI compare ce
/// résultat (calculé dans le wasm livré) avec celui du binaire natif.
#[wasm_bindgen]
pub fn sonde_determinisme(graine: u32, agents: u32, ticks: u32) -> String {
    let mut w = World::new(WorldParams {
        seed: graine as u64,
        agents,
        ..Default::default()
    });
    for _ in 0..ticks {
        w.step();
    }
    format!("{:016x}", w.state_hash())
}

/// Sonde de déterminisme de la foule sur graphe (étape 4) : vérifié natif = wasm.
#[wasm_bindgen]
pub fn sonde_manif(graine: u32, agents: u32, ticks: u32) -> String {
    let carte = Carte::depuis_binaire(CARTE).expect("carte compilée");
    let g = Graphe::depuis_carte(&carte);
    let rep = g.noeud_du_lieu(&carte, "republique").unwrap();
    let bas = g.noeud_du_lieu(&carte, "bastille").unwrap();
    let nat = g.noeud_du_lieu(&carte, "nation").unwrap();
    let mut m = Manif::new(
        g,
        &[rep, bas, nat],
        ParamsManif {
            graine: graine as u64,
            agents,
        },
    );
    for _ in 0..ticks {
        m.step();
    }
    format!("{:016x}", m.empreinte())
}

/// Empreinte de la ville générée (wasm = natif ? la ville est déterministe aussi).
#[wasm_bindgen]
pub fn empreinte_ville() -> String {
    let carte = Carte::depuis_binaire(CARTE).expect("carte compilée");
    format!("{:016x}", empreinte_de(&Ville::generer(&carte)))
}

/// Empreinte du graphe des rues et du mobilier généré (vérifié natif = wasm).
#[wasm_bindgen]
pub fn empreinte_graphe_mobilier() -> String {
    let carte = Carte::depuis_binaire(CARTE).expect("carte compilée");
    let graphe = Graphe::depuis_carte(&carte);
    let mob = pave_ville::mobilier::generer(&carte, &graphe);
    let h = graphe.empreinte() ^ pave_ville::mobilier::empreinte(&mob).rotate_left(17);
    format!("{h:016x}")
}

/// Empreinte FNV-1a des immeubles et arbres d'une ville.
pub fn empreinte_de(v: &Ville) -> u64 {
    let mut h = pave_sim::hash::Fnv64::default();
    for b in &v.immeubles {
        h.f32s(&[
            b.pos[0], b.pos[1], b.demi[0], b.demi[1], b.dir[0], b.dir[1], b.hauteur,
        ]);
        h.u32(b.style);
    }
    for a in &v.arbres {
        h.f32s(&[a.pos[0], a.pos[1], a.rayon]);
    }
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_carte_embarquee_se_decode() {
        let c = Carte::depuis_binaire(CARTE).unwrap();
        assert!(c.lieu("republique").is_some());
        let cat = CatalogueMobilier::depuis_binaire(MOBILIER).unwrap();
        assert_eq!(cat.types.len(), 6);
    }

    /// Empreinte de référence de la ville : identique en natif et dans le wasm (vérifié en CI).
    #[test]
    fn ville_golden() {
        let v = Ville::generer(&Carte::depuis_binaire(CARTE).unwrap());
        assert_eq!(
            format!("{:016x}", empreinte_de(&v)),
            include_str!("../../../scripts/golden-ville.txt").trim()
        );
    }

    /// Empreinte de référence du graphe et du mobilier : identique en natif et dans le wasm.
    #[test]
    fn graphe_mobilier_deterministe() {
        assert_eq!(
            empreinte_graphe_mobilier(),
            include_str!("../../../scripts/golden-graphe.txt").trim()
        );
    }

    /// Empreinte de référence de la foule par champs de flux : identique en natif et dans le wasm.
    #[test]
    fn manif_golden() {
        assert_eq!(
            sonde_manif(12345, 2000, 100),
            include_str!("../../../scripts/golden-manif.txt").trim()
        );
    }
}
