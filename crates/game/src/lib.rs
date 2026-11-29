//! # pave-game
//!
//! Point d'entrée WebAssembly. Étape 3 : carte mini-Paris, graphe des rues (largeurs, ponts,
//! goulets, zones sensibles), mobilier urbain interactif, éditeur de parcours (souris + tactile)
//! et banc d'essai de la foule (`?mode=banc`).
//! La boucle `requestAnimationFrame` et les événements sont côté JS (colle minimale).

mod arcade_jeu;
mod controle;
mod editeur;
mod partie;
mod replay_jeu;

use controle::Controle;
use editeur::{Editeur, Outil};
use partie::{ModeJeu, PhasePartie, SuiviPartie};
use pave_data::Parties;
use pave_data::carte::Carte;
use pave_data::graphe::Graphe;
use pave_data::mobilier::CatalogueMobilier;
use pave_data::police::{CataloguePolice, Difficulte, Doctrine, GenreUnite};
use pave_data::societe::CatalogueSociete;
use pave_render::{Camera, Lumiere, Qualite, Renderer, rgba};
use pave_sim::{
    Camp, DT, DispositifPolice, EtatAgent, GenreRenseignement, Manif, ManifSauvage, MoteurArcade,
    MoteurSociete, ParamsManif, Posture, TICK_HZ, World, WorldParams,
};
use pave_ville::{Maillage, Repere, SommetSol, Ville};
use replay_jeu::{CommandeReplay, EnregistreurReplay, LecteurReplay};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

/// Carte compilée au build depuis `data/carte.ron`.
pub(crate) static CARTE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/carte.bin"));
/// Durées de partie compilées au build depuis `data/parties.ron`.
pub(crate) static PARTIES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/parties.bin"));
/// Catalogue du mobilier urbain compilé au build depuis `data/mobilier.ron`.
pub(crate) static MOBILIER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/mobilier.bin"));
/// Paramètres policiers et difficultés compilés au build depuis `data/police.ron`.
pub(crate) static POLICE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/police.bin"));
/// Données sociétales, médias, radicaux fictifs, événements et scénarios (`data/societe.ron`).
pub(crate) static SOCIETE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/societe.bin"));

/// Couleurs des groupes (syndicats, étudiants, collectifs, cortège de tête).
const COULEURS: [u32; 4] = [
    rgba(214, 69, 58, 255),
    rgba(232, 178, 35, 255),
    rgba(58, 150, 92, 255),
    rgba(52, 52, 60, 255),
];
/// Palette Okabe-Ito haute distinction pour les personnes daltoniennes (étape 11).
const COULEURS_DALTONIEN: [u32; 4] = [
    rgba(213, 94, 0, 255),   // vermillon
    rgba(240, 228, 66, 255), // jaune vif
    rgba(0, 114, 178, 255),  // bleu franc
    rgba(20, 20, 28, 255),   // noir profond
];
const COULEUR_NASSE: u32 = rgba(168, 46, 176, 255);
const COULEUR_DISPERSE: u32 = rgba(120, 174, 212, 255);
/// Au plus 5 ticks rattrapés par image (× vitesse) : évite la « spirale de la mort ».
const MAX_TICKS_PAR_IMAGE: u32 = 5;

/// Range le cap de marche dans l'octet alpha de la couleur (0 : immobile, 1..=254 : angle),
/// pour orienter et animer les figurines. Purement visuel : la simulation n'en dépend pas.
fn avec_cap(col: u32, dx: f32, dy: f32) -> u32 {
    let cap = if dx * dx + dy * dy < 1.0e-4 {
        0
    } else {
        let t = dy.atan2(dx) / core::f32::consts::TAU;
        let t = if t < 0.0 { t + 1.0 } else { t };
        1 + ((t * 254.0) as u32).min(253)
    };
    (col & 0x00ff_ffff) | (cap << 24)
}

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
    police: Option<DispositifPolice>,
    societe: Option<MoteurSociete>,
    partie: SuiviPartie,
    enregistreur: EnregistreurReplay,
    lecteur_replay: Option<LecteurReplay>,
    graine: u64,
    camp: Camp,
    unite_sel: Option<u32>,
    posture_ordre: Posture,
    maillage_unites: Maillage,
    arcade: Option<MoteurArcade>,
    arcade_posture: Posture,
    manif_en_cours: bool,
    vitesse_sim: f32,
    daltonien: bool,
    orbite_menu: bool,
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
        // Place réservée pour les manifs sauvages du mode Arcade.
        let cap_agents = agents.max(1) as usize + pave_sim::arcade::MAX_SAUVAGES * 600;
        let mut renderer = Renderer::new(&canvas, cap_agents)?;
        let t0 = maintenant(&perf);
        let (camera, bornes, carte, editeur, manif, police, societe, banc, etiquettes, immeubles) =
            if banc_mode {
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
                (
                    cam,
                    bornes,
                    None,
                    None,
                    None,
                    None,
                    None,
                    Some(w),
                    Vec::new(),
                    0,
                )
            } else {
                let carte =
                    Carte::depuis_binaire(CARTE).map_err(|e| JsValue::from_str(&e.to_string()))?;
                let catalogue = CatalogueMobilier::depuis_binaire(MOBILIER)
                    .map_err(|e| JsValue::from_str(&e.to_string()))?;
                let cat_police = CataloguePolice::depuis_binaire(POLICE)
                    .map_err(|e| JsValue::from_str(&e.to_string()))?;
                let cat_societe = CatalogueSociete::depuis_binaire(SOCIETE)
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
                let mut police = DispositifPolice::new(
                    &ed.graphe,
                    cat_police,
                    Difficulte::Normal,
                    Doctrine::Contention,
                    graine as u64,
                );
                police.maj_contraintes_base(ed.malus_aretes(), ed.largeur_effective());
                let societe = MoteurSociete::new(&carte, &ed.graphe, cat_societe, graine as u64);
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
                    Some(police),
                    Some(societe),
                    None,
                    etiquettes,
                    ville.immeubles.len() as u32,
                )
            };
        let generation_ms = maintenant(&perf) - t0;
        let n_etiq = etiquettes.len();
        let parties =
            Parties::depuis_binaire(PARTIES).map_err(|e| JsValue::from_str(&e.to_string()))?;
        Ok(Game {
            renderer,
            camera,
            controle: Controle::new(),
            bornes,
            carte,
            editeur,
            manif,
            police,
            societe,
            partie: SuiviPartie::new(parties),
            enregistreur: EnregistreurReplay::new(graine as u64),
            lecteur_replay: None,
            graine: graine as u64,
            camp: Camp::Spectateur,
            unite_sel: None,
            posture_ordre: Posture::Barrage,
            maillage_unites: Maillage::default(),
            arcade: None,
            arcade_posture: Posture::Escorte,
            manif_en_cours: true,
            vitesse_sim: 1.0,
            daltonien: false,
            orbite_menu: false,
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
        if self.orbite_menu {
            self.camera.cap += dt as f32 * 0.08;
        }
        self.controle.clavier(&mut self.camera, dt as f32);
        self.camera.borner(self.bornes.0, self.bornes.1);
        if self.heure_auto && !self.partie.horloge_liee {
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
                if let Some(p) = &mut self.police {
                    p.maj_contraintes_base(ed.malus_aretes(), ed.largeur_effective());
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
                let col = COULEURS[c.group[i] as usize & 3];
                (x, y, avec_cap(col, c.x[i] - c.px[i], c.y[i] - c.py[i]))
            });
        } else if let Some(m) = &mut self.manif {
            let (ia_police, ia_manif) = match self.partie.mode {
                ModeJeu::SoloManif => (true, false),
                ModeJeu::SoloPolice => (false, true),
                ModeJeu::Duel | ModeJeu::Arcade => (false, false),
                ModeJeu::Spectateur => (self.camp != Camp::Police, self.camp != Camp::Manifestants),
            };
            if self.manif_en_cours && self.partie.phase == PhasePartie::EnCours {
                self.accu_s += dt * self.vitesse_sim as f64;
                let max_t = (MAX_TICKS_PAR_IMAGE as f32 * self.vitesse_sim).ceil() as u32;
                let mut n = 0;
                while self.accu_s >= DT as f64 && n < max_t {
                    // Lecture déterministe des commandes enregistrées si mode Replay actif.
                    if let Some(lect) = &mut self.lecteur_replay {
                        let t_cur = m.tick();
                        while let Some(cmd) = lect.suivante_a(t_cur) {
                            match cmd {
                                CommandeReplay::Doctrine(d) => {
                                    if let Some(p) = &mut self.police {
                                        p.set_doctrine(Doctrine::depuis_str(&d));
                                    }
                                }
                                CommandeReplay::Tolerance(pct) => {
                                    if let Some(s) = &mut self.societe {
                                        s.set_tolerance_radicaux(pct as f32 / 100.0);
                                    }
                                }
                                CommandeReplay::Barrage { noeud, posture } => {
                                    if let Some(p) = &mut self.police {
                                        let post = match posture {
                                            1 => Posture::Barrage,
                                            2 => Posture::Escorte,
                                            3 => Posture::Refoulement,
                                            4 => Posture::Repli,
                                            _ => Posture::Observation,
                                        };
                                        if let Some(u) = p.unites.iter().find(|u| !u.en_reserve) {
                                            let uid = u.id;
                                            p.ordonner_unite(uid, noeud, post);
                                        }
                                    }
                                }
                                CommandeReplay::Reserve { noeud } => {
                                    if let Some(p) = &mut self.police {
                                        let _ = p.engager_reserve(noeud);
                                    }
                                }
                                CommandeReplay::MetroRenfort(idx) => {
                                    if let Some(s) = &mut self.societe {
                                        let _ = s.action_metro_renfort(idx as usize, m);
                                    }
                                }
                                CommandeReplay::MetroBasculer(idx) => {
                                    if let Some(s) = &mut self.societe {
                                        let _ = s.action_metro_basculer(idx as usize);
                                    }
                                }
                                CommandeReplay::FaussePiste(pos) => {
                                    if let (Some(s), Some(p)) =
                                        (&mut self.societe, &mut self.police)
                                    {
                                        let _ = s.declencher_fausse_piste(pos, p);
                                    }
                                }
                                CommandeReplay::PresetParcours(id) => {
                                    if let (Some(c), Some(ed)) = (&self.carte, &mut self.editeur) {
                                        ed.charger_preset(c, &id);
                                        m.definir_parcours(&ed.etapes);
                                    }
                                }
                                CommandeReplay::Config { .. } => {}
                            }
                        }
                    }
                    if let Some(p) = &mut self.police {
                        p.step(m, ia_police, ia_manif);
                    }
                    m.step();
                    if let (Some(s), Some(p)) = (&mut self.societe, &mut self.police) {
                        s.step(m, p);
                        if let (Some(a), Some(ed)) = (&mut self.arcade, &self.editeur) {
                            a.step(m, p, s, &ed.graphe);
                        }
                    }
                    self.accu_s -= DT as f64;
                    n += 1;
                    if self.partie.verifier_fin(m.tick(), m.len(), &m.stats) {
                        self.manif_en_cours = false;
                        break;
                    }
                }
                if n == max_t {
                    self.accu_s = 0.0;
                }
                if n > 0 {
                    self.sim_ms = (maintenant(&self.perf) - t0) / n as f64;
                }
                alpha = (self.accu_s / DT as f64) as f32;
                if self.partie.horloge_liee {
                    self.heure = self.partie.heure_a_tick(m.tick());
                }
            }
            // Caméra auto en mode Spectateur : suit la tête de cortège ou le point chaud.
            if self.partie.camera_auto && self.partie.phase == PhasePartie::EnCours && !m.is_empty()
            {
                let mut cible = [m.x[0], m.y[0]];
                if let Some(s) = &self.societe
                    && s.stats.tension_max > 40.0
                    && let Some(z) = s
                        .zones
                        .iter()
                        .max_by(|a, b| a.tension.total_cmp(&b.tension))
                {
                    cible = z.centre;
                } else {
                    let pas = (m.len() / 64).max(1);
                    let (mut sx, mut sy, mut c) = (0.0f32, 0.0f32, 0u32);
                    let mut i = 0;
                    while i < m.len() {
                        if m.etat[i] != EtatAgent::Disperse {
                            sx += m.x[i];
                            sy += m.y[i];
                            c += 1;
                        }
                        i += pas;
                    }
                    if c > 0 {
                        cible = [sx / c as f32, sy / c as f32];
                    }
                }
                let liss = (dt as f32 * 1.4).min(0.15);
                self.camera.cible[0] += (cible[0] - self.camera.cible[0]) * liss;
                self.camera.cible[1] += (cible[1] - self.camera.cible[1]) * liss;
                self.camera.borner(self.bornes.0, self.bornes.1);
            }
            // Maillage 3D des unités policières, véhicules, drones, journalistes et leurre.
            if let Some(p) = &self.police {
                construire_maillage_police(
                    p,
                    self.societe.as_ref(),
                    self.camp,
                    self.unite_sel,
                    self.temps as f32,
                    &mut self.maillage_unites,
                );
                if let (Some(a), Some(ed)) = (&self.arcade, &self.editeur) {
                    arcade_jeu::marqueurs_arcade(
                        a,
                        &ed.graphe,
                        self.temps as f32,
                        &mut self.maillage_unites,
                    );
                }
                self.renderer.maj_unites(&self.maillage_unites);
            }
            // LOD de rendu (purement visuel, la simulation ne dépend jamais de la caméra).
            rayon_agent = (0.85 + self.camera.distance * 0.0012).clamp(0.85, 4.4);
            let camp = self.camp;
            let pol_ref = self.police.as_ref();
            let masquer_duel_police = self.partie.phase == PhasePartie::PrepPolice;
            let pal = if self.daltonien {
                &COULEURS_DALTONIEN
            } else {
                &COULEURS
            };
            let n_principal = m.len();
            let sauvages: &[ManifSauvage] = self.arcade.as_ref().map_or(&[], |a| &a.sauvages);
            let n_sauvages: usize = sauvages.iter().map(|sv| sv.manif.len()).sum();
            self.renderer.set_agents(n_principal + n_sauvages, |i| {
                if i >= n_principal {
                    return arcade_jeu::agent_sauvage(sauvages, i - n_principal, alpha);
                }
                let x = m.px[i] + (m.x[i] - m.px[i]) * alpha;
                let y = m.py[i] + (m.y[i] - m.py[i]) * alpha;
                // Brouillard d'information côté Police (ou préparation secrète Duel).
                if masquer_duel_police
                    || (camp == Camp::Police
                        && pol_ref.is_some_and(|p| !p.agent_visible(camp, [x, y])))
                {
                    return (1.0e7, 1.0e7, 0);
                }
                let col = match m.etat[i] {
                    EtatAgent::Nasse => COULEUR_NASSE,
                    EtatAgent::Disperse => COULEUR_DISPERSE,
                    _ => pal[m.groupe[i] as usize & 3],
                };
                (x, y, avec_cap(col, m.x[i] - m.px[i], m.y[i] - m.py[i]))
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
            self.partie.camera_auto = false;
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
            if let Some(p) = &mut self.police {
                p.deployer_initial(&ed.graphe);
                p.maj_contraintes_base(ed.malus_aretes(), ed.largeur_effective());
                p.set_leurre_front(None);
            }
            if let Some(s) = &mut self.societe {
                s.reinitialiser(self.graine);
            }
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

    // ------------------------------------------------------------ police, IA & renseignement (étape 5)

    pub fn set_camp(&mut self, camp: &str) {
        self.camp = Camp::depuis_str(camp);
        self.unite_sel = None;
    }
    pub fn camp(&self) -> String {
        self.camp.id().to_string()
    }
    pub fn set_difficulte(&mut self, diff: &str) {
        if let (Some(ed), Some(p)) = (&self.editeur, &mut self.police) {
            p.set_difficulte(&ed.graphe, Difficulte::depuis_str(diff));
        }
    }
    pub fn difficulte(&self) -> String {
        self.police
            .as_ref()
            .map_or("normal", |p| p.difficulte.id())
            .to_string()
    }
    pub fn set_doctrine(&mut self, doc: &str) {
        if let Some(p) = &mut self.police {
            p.set_doctrine(Doctrine::depuis_str(doc));
            if self.lecteur_replay.is_none() {
                let t = self.tick();
                self.enregistreur
                    .noter(t, 1, CommandeReplay::Doctrine(doc.to_string()));
            }
        }
    }
    pub fn doctrine(&self) -> String {
        self.police
            .as_ref()
            .map_or("contention", |p| p.doctrine.id())
            .to_string()
    }
    pub fn set_posture_ordre(&mut self, posture: &str) {
        self.posture_ordre = Posture::depuis_str(posture);
    }
    pub fn engager_reserve_cible(&mut self) -> bool {
        let mut ok = false;
        let mut nid_rec = 0u16;
        if let (Some(ed), Some(p)) = (&self.editeur, &mut self.police)
            && let Some(nid) = ed.graphe.noeud_le_plus_proche(self.camera.cible, 600.0)
        {
            ok = p.engager_reserve(nid).is_some();
            nid_rec = nid;
        }
        if ok && self.lecteur_replay.is_none() {
            let t = self.tick();
            self.enregistreur
                .noter(t, 1, CommandeReplay::Reserve { noeud: nid_rec });
        }
        ok
    }
    pub fn deployer_barrage_cible(&mut self) -> bool {
        let mut ok = false;
        let mut nid_rec = 0u16;
        if let (Some(ed), Some(p)) = (&self.editeur, &mut self.police)
            && let Some(nid) = ed.graphe.noeud_le_plus_proche(self.camera.cible, 600.0)
        {
            // Envoie l'unité active la plus proche vers la cible avec la posture choisie.
            let cpos = ed.graphe.noeuds[nid as usize].pos;
            let best = p
                .unites
                .iter()
                .filter(|u| !u.en_reserve)
                .min_by(|a, b| {
                    let da = pave_data::geo::len(pave_data::geo::sub(a.pos, cpos));
                    let db = pave_data::geo::len(pave_data::geo::sub(b.pos, cpos));
                    da.total_cmp(&db)
                })
                .map(|u| u.id);
            if let Some(id) = best {
                self.unite_sel = Some(id);
                ok = p.ordonner_unite(id, nid, self.posture_ordre);
                nid_rec = nid;
            }
        }
        if ok && self.lecteur_replay.is_none() {
            let t = self.tick();
            self.enregistreur.noter(
                t,
                1,
                CommandeReplay::Barrage {
                    noeud: nid_rec,
                    posture: self.posture_ordre as u8,
                },
            );
        }
        ok
    }
    pub fn police_unites_actives(&self) -> u32 {
        self.police.as_ref().map_or(0, |p| p.stats.unites_actives)
    }
    pub fn police_reserves(&self) -> u32 {
        self.police.as_ref().map_or(0, |p| p.stats.reserves_dispo)
    }
    pub fn police_barrages(&self) -> u32 {
        self.police.as_ref().map_or(0, |p| p.stats.barrages_actifs)
    }
    pub fn police_saturation_radio_pct(&self) -> u32 {
        self.police
            .as_ref()
            .map_or(0, |p| (p.stats.saturation_radio * 100.0) as u32)
    }
    pub fn police_saturation_mobile_pct(&self) -> u32 {
        self.police
            .as_ref()
            .map_or(0, |p| (p.stats.saturation_mobile * 100.0) as u32)
    }
    pub fn police_couverture_pct(&self) -> u32 {
        self.police
            .as_ref()
            .map_or(0, |p| p.stats.couverture_renseignement_pct as u32)
    }
    pub fn police_unites_reperees(&self) -> u32 {
        self.police.as_ref().map_or(0, |p| p.stats.unites_reperees)
    }

    // ------------------------------------------------------------ société, médias, événements & options (étapes 6-7)

    pub fn societe_tension(&self) -> f32 {
        self.societe
            .as_ref()
            .map_or(0.0, |s| s.stats.tension_globale)
    }
    pub fn societe_opinion(&self) -> f32 {
        self.societe.as_ref().map_or(0.0, |s| s.stats.opinion)
    }
    pub fn societe_indecis(&self) -> f32 {
        self.societe.as_ref().map_or(0.0, |s| s.stats.indecis)
    }
    pub fn societe_radicaux(&self) -> f32 {
        self.societe
            .as_ref()
            .map_or(0.0, |s| s.stats.activite_radicale)
    }
    pub fn societe_score_manif(&self) -> f32 {
        self.societe.as_ref().map_or(50.0, |s| s.stats.score_manif)
    }
    pub fn societe_score_police(&self) -> f32 {
        self.societe.as_ref().map_or(50.0, |s| s.stats.score_police)
    }
    pub fn societe_objectif_manif_ok(&self) -> bool {
        self.societe
            .as_ref()
            .is_some_and(|s| s.stats.objectif_manif_atteint)
    }
    pub fn societe_objectif_police_ok(&self) -> bool {
        self.societe
            .as_ref()
            .is_some_and(|s| s.stats.objectif_police_atteint)
    }
    pub fn set_tolerance_radicaux(&mut self, tol: f32) {
        if let Some(s) = &mut self.societe {
            s.set_tolerance_radicaux(tol);
        }
    }
    pub fn tolerance_radicaux(&self) -> f32 {
        self.societe.as_ref().map_or(0.5, |s| s.tolerance_radicaux)
    }
    pub fn nb_medias(&self) -> u32 {
        self.societe
            .as_ref()
            .map_or(0, |s| s.catalogue.medias.len() as u32)
    }
    pub fn media_nom(&self, idx: u32) -> String {
        self.societe
            .as_ref()
            .and_then(|s| s.une_media(idx as usize))
            .map_or_else(String::new, |(nom, _)| nom.to_string())
    }
    pub fn media_une(&self, idx: u32) -> String {
        self.societe
            .as_ref()
            .and_then(|s| s.une_media(idx as usize))
            .map_or_else(String::new, |(_, une)| une.to_string())
    }
    pub fn evenement_nom(&self) -> String {
        self.societe
            .as_ref()
            .and_then(|s| {
                s.evenement_actif
                    .map(|e| s.catalogue.evenements[e.idx].nom.clone())
            })
            .unwrap_or_default()
    }
    pub fn evenement_description(&self) -> String {
        self.societe
            .as_ref()
            .and_then(|s| {
                s.evenement_actif
                    .map(|e| s.catalogue.evenements[e.idx].description.clone())
            })
            .unwrap_or_default()
    }
    pub fn evenement_secondes(&self) -> u32 {
        self.societe
            .as_ref()
            .and_then(|s| s.evenement_actif.map(|e| e.ticks_restants / TICK_HZ))
            .unwrap_or(0)
    }
    pub fn set_scenario(&mut self, id: &str) {
        let preset = if let Some(s) = &mut self.societe {
            if s.set_scenario_par_id(id) {
                Some(s.scenario().preset_parcours.clone())
            } else {
                None
            }
        } else {
            None
        };
        if let Some(p) = preset {
            self.charger_parcours_preset(&p);
            self.manif_reinitialiser();
        }
    }
    pub fn scenario_id(&self) -> String {
        self.societe
            .as_ref()
            .map_or_else(String::new, |s| s.scenario().id.clone())
    }
    pub fn scenario_nom(&self) -> String {
        self.societe
            .as_ref()
            .map_or_else(String::new, |s| s.scenario().nom.clone())
    }
    pub fn scenario_objectif_manif(&self) -> String {
        self.societe
            .as_ref()
            .map_or_else(String::new, |s| s.scenario().objectif_manif.clone())
    }
    pub fn scenario_objectif_police(&self) -> String {
        self.societe
            .as_ref()
            .map_or_else(String::new, |s| s.scenario().objectif_police.clone())
    }
    pub fn set_option_metro(&mut self, actif: bool) {
        if let Some(s) = &mut self.societe {
            s.option_metro = actif;
        }
    }
    pub fn set_option_fausses_pistes(&mut self, actif: bool) {
        if let Some(s) = &mut self.societe {
            s.option_fausses_pistes = actif;
        }
    }
    pub fn metro_renfort_cible(&mut self) -> u32 {
        let cible = self.camera.cible;
        if let (Some(s), Some(m)) = (&mut self.societe, &mut self.manif) {
            let best = s
                .stations
                .iter()
                .enumerate()
                .filter(|(_, st)| st.ouverte && st.cooldown_ticks == 0)
                .min_by(|(_, a), (_, b)| {
                    let da = pave_data::geo::len(pave_data::geo::sub(a.pos, cible));
                    let db = pave_data::geo::len(pave_data::geo::sub(b.pos, cible));
                    da.total_cmp(&db)
                })
                .map(|(i, _)| i);
            if let Some(idx) = best {
                return s.action_metro_renfort(idx, m);
            }
        }
        0
    }
    pub fn metro_basculer_cible(&mut self) -> String {
        let cible = self.camera.cible;
        if let Some(s) = &mut self.societe {
            let best = s
                .stations
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    let da = pave_data::geo::len(pave_data::geo::sub(a.pos, cible));
                    let db = pave_data::geo::len(pave_data::geo::sub(b.pos, cible));
                    da.total_cmp(&db)
                })
                .map(|(i, _)| i);
            if let Some(idx) = best
                && s.action_metro_basculer(idx)
            {
                let st = &s.stations[idx];
                return format!(
                    "{} : {}",
                    st.nom,
                    if st.ouverte { "ouverte" } else { "fermée" }
                );
            }
        }
        String::new()
    }
    pub fn declencher_fausse_piste_cible(&mut self) -> bool {
        let cible = self.camera.cible;
        let ok = if let (Some(s), Some(p)) = (&mut self.societe, &mut self.police) {
            s.declencher_fausse_piste(cible, p)
        } else {
            false
        };
        if ok && self.lecteur_replay.is_none() {
            let t = self.tick();
            self.enregistreur
                .noter(t, 0, CommandeReplay::FaussePiste(cible));
        }
        ok
    }
    pub fn fausse_piste_active(&self) -> bool {
        self.societe.as_ref().is_some_and(|s| s.leurre_ticks > 0)
    }
    pub fn fausse_piste_cooldown_s(&self) -> u32 {
        self.societe
            .as_ref()
            .map_or(0, |s| s.leurre_cooldown / TICK_HZ)
    }

    // ------------------------------------------------------------ modes de jeu, durées & bilan (étape 8)

    pub fn lancer_partie(
        &mut self,
        mode: &str,
        duree_id: &str,
        difficulte: &str,
        scenario_id: &str,
        graine: u32,
    ) {
        self.lecteur_replay = None;
        self.arcade = None;
        self.graine = graine.max(1) as u64;
        let m = ModeJeu::depuis_str(mode);
        self.partie.demarrer(m, duree_id);
        self.camp = m.camp_initial();
        self.unite_sel = None;
        self.heure = self.partie.heure_debut;
        self.set_difficulte(difficulte);
        if scenario_id == "aleatoire" {
            if let Some(s) = &mut self.societe {
                let n = s.catalogue.scenarios.len().max(1);
                s.scenario_idx = (self.graine as usize) % n;
                let preset = s.scenario().preset_parcours.clone();
                self.charger_parcours_preset(&preset);
            }
        } else {
            self.set_scenario(scenario_id);
        }
        self.manif_reinitialiser();
        self.enregistreur.reinitialiser(self.graine);
        let (metro, fp, scen_reel) =
            self.societe
                .as_ref()
                .map_or((true, true, scenario_id.to_string()), |s| {
                    (
                        s.option_metro,
                        s.option_fausses_pistes,
                        s.scenario().id.clone(),
                    )
                });
        self.enregistreur.noter(
            0,
            0,
            CommandeReplay::Config {
                mode: mode.to_string(),
                duree: duree_id.to_string(),
                difficulte: difficulte.to_string(),
                scenario: scen_reel,
                metro,
                fausses_pistes: fp,
            },
        );
        self.manif_en_cours = self.partie.phase == PhasePartie::EnCours;
    }
    pub fn mode_jeu(&self) -> String {
        self.partie.mode.id().to_string()
    }
    pub fn phase_partie(&self) -> String {
        self.partie.phase.id().to_string()
    }
    pub fn avancer_duel(&mut self) -> String {
        let camp = self.partie.avancer_duel();
        self.camp = camp;
        self.manif_en_cours = self.partie.phase == PhasePartie::EnCours;
        if let Some(ed) = &mut self.editeur {
            // En préparation Police, on masque le ruban de parcours secret des Manifestants.
            if self.partie.phase == PhasePartie::PrepPolice {
                ed.set_outil(Outil::Explorer);
            }
            ed.sale_calque = true;
        }
        self.partie.phase.id().to_string()
    }
    pub fn temps_restant_s(&self) -> u32 {
        self.partie.temps_restant_s(self.tick())
    }
    pub fn progression_temps_pct(&self) -> f32 {
        self.partie.progression_pct(self.tick())
    }
    pub fn partie_terminee(&self) -> bool {
        self.partie.phase == PhasePartie::Terminee
    }
    pub fn terminer_partie(&mut self) {
        self.partie.terminer_manuellement();
        self.manif_en_cours = false;
    }
    pub fn reprendre_libre(&mut self) {
        self.partie.phase = PhasePartie::EnCours;
        self.partie.horloge_liee = false;
        self.manif_en_cours = true;
    }
    pub fn bilan_verdict(&self) -> String {
        self.societe
            .as_ref()
            .map_or("Partie terminée", |s| self.partie.verdict(&s.stats))
            .to_string()
    }
    pub fn bilan_motif(&self) -> String {
        self.partie.motif_fin.to_string()
    }
    pub fn set_camera_auto(&mut self, actif: bool) {
        self.partie.camera_auto = actif;
    }
    pub fn camera_auto(&self) -> bool {
        self.partie.camera_auto
    }

    // ------------------------------------------------------------ replay partageable (étape 9)

    /// Exporte la partie courante en chaîne base64url compacte pour partage par lien.
    pub fn exporter_replay(&self) -> String {
        self.enregistreur.exporter_base64url()
    }
    /// Charge et lance un replay déterministe en caméra libre depuis une chaîne base64url.
    pub fn charger_replay(&mut self, code: &str) -> Result<(), JsValue> {
        let mut lect =
            LecteurReplay::depuis_base64url(code).map_err(|e| JsValue::from_str(&e.to_string()))?;
        let graine = lect.replay.graine as u32;
        if let Some(CommandeReplay::Config {
            mode,
            duree,
            difficulte,
            scenario,
            metro,
            fausses_pistes,
        }) = lect.extraire_config()
        {
            self.set_option_metro(metro);
            self.set_option_fausses_pistes(fausses_pistes);
            self.lancer_partie(&mode, &duree, &difficulte, &scenario, graine);
        } else {
            self.lancer_partie("spectateur", "normale", "normal", "classique", graine);
        }
        self.camp = Camp::Spectateur;
        self.partie.phase = PhasePartie::EnCours;
        self.manif_en_cours = true;
        self.lecteur_replay = Some(lect);
        Ok(())
    }
    pub fn en_replay(&self) -> bool {
        self.lecteur_replay.is_some()
    }
    pub fn replay_nb_ordres(&self) -> u32 {
        self.lecteur_replay
            .as_ref()
            .map_or(self.enregistreur.replay.ordres.len() as u32, |l| {
                l.replay.ordres.len() as u32
            })
    }
    pub fn quitter_replay(&mut self) {
        self.lecteur_replay = None;
    }

    // ------------------------------------------------------------ qualité adaptative & accessibilité (étapes 10-11)

    pub fn set_qualite(&mut self, q: &str) {
        self.renderer.set_qualite(Qualite::depuis_str(q));
    }
    pub fn qualite(&self) -> String {
        self.renderer.qualite().id().to_string()
    }
    /// État de la caméra pour le tutoriel : [cible x, cible y, distance, cap].
    pub fn camera_etat(&self) -> Vec<f32> {
        vec![
            self.camera.cible[0],
            self.camera.cible[1],
            self.camera.distance,
            self.camera.cap,
        ]
    }
    pub fn set_ombres(&mut self, actif: bool) {
        self.renderer.set_ombres(actif);
    }
    pub fn set_daltonien(&mut self, actif: bool) {
        self.daltonien = actif;
    }
    pub fn set_orbite_menu(&mut self, actif: bool) {
        self.orbite_menu = actif;
        if actif {
            self.camera.inclinaison = 0.88;
            self.camera.distance = 820.0;
        }
    }
    pub fn aller_au_lieu(&mut self, id: &str, distance: f32) {
        if let Some(c) = &self.carte
            && let Some(l) = c.lieu(id)
        {
            self.partie.camera_auto = false;
            self.camera.cible = l.pos;
            self.camera.distance = distance.clamp(90.0, 4500.0);
            self.camera.inclinaison = 0.92;
        }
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

/// Construit une figurine 3D de policier en tenue de maintien de l'ordre (gilet tactique, casque à visière, bouclier).
fn figurine_policier(out: &mut Maillage, r: &Repere, x: f32, y: f32, bouclier_col: Option<u32>) {
    let marine = rgba(22, 38, 76, 255);
    let gilet = rgba(16, 22, 34, 255);
    let casque = rgba(28, 52, 108, 255);
    let visiere = rgba(138, 186, 224, 255);
    let peau = rgba(224, 186, 152, 255);
    let bande_jaune = rgba(244, 206, 54, 255);
    // Jambes
    out.boite(r, [x, y - 0.16, 0.0], [0.16, 0.12], 0.92, marine);
    out.boite(r, [x, y + 0.16, 0.0], [0.16, 0.12], 0.92, marine);
    // Torse + gilet pare-balles tactique + bande réfléchissante
    out.boite(r, [x, y, 0.92], [0.24, 0.34], 0.82, gilet);
    out.boite(r, [x + 0.25, y, 1.32], [0.04, 0.26], 0.14, bande_jaune);
    // Visage + casque intégral + visière
    out.boite(r, [x, y, 1.74], [0.18, 0.18], 0.34, peau);
    out.boite(r, [x - 0.02, y, 1.94], [0.24, 0.24], 0.30, casque);
    out.boite(r, [x + 0.21, y, 1.82], [0.06, 0.22], 0.24, visiere);
    // Bouclier de maintien de l'ordre devant l'agent
    if let Some(col_b) = bouclier_col {
        out.boite(r, [x + 0.52, y, 0.38], [0.08, 0.44], 1.48, gilet);
        out.boite(r, [x + 0.58, y, 0.52], [0.05, 0.38], 1.18, col_b);
        out.boite(r, [x + 0.59, y, 1.36], [0.06, 0.32], 0.26, visiere);
    }
}

/// Construit une figurine 3D de journaliste ou caméraman (gilet pare-balles PRESSE bleu, casque, micro ou caméra épaule).
fn figurine_presse(out: &mut Maillage, r: &Repere, x: f32, y: f32, cameraman: bool) {
    let pantalon = rgba(46, 52, 64, 255);
    let gilet_presse = rgba(28, 108, 212, 255);
    let patch_presse = rgba(248, 214, 48, 255);
    let casque_presse = rgba(36, 128, 232, 255);
    let peau = rgba(230, 190, 156, 255);
    let noir = rgba(26, 28, 34, 255);
    let voyant = rgba(238, 48, 42, 255);
    // Jambes
    out.boite(r, [x, y - 0.15, 0.0], [0.15, 0.11], 0.90, pantalon);
    out.boite(r, [x, y + 0.15, 0.0], [0.15, 0.11], 0.90, pantalon);
    // Torse + gilet pare-balles bleu PRESSE + écusson jaune PRESSE devant & dos
    out.boite(r, [x, y, 0.90], [0.24, 0.34], 0.80, gilet_presse);
    out.boite(r, [x + 0.25, y, 1.24], [0.04, 0.24], 0.22, patch_presse);
    out.boite(r, [x - 0.25, y, 1.24], [0.04, 0.24], 0.22, patch_presse);
    // Visage + casque bleu PRESSE
    out.boite(r, [x, y, 1.70], [0.18, 0.18], 0.34, peau);
    out.boite(r, [x - 0.02, y, 1.92], [0.24, 0.24], 0.28, casque_presse);
    out.boite(r, [x + 0.22, y, 1.98], [0.04, 0.18], 0.10, patch_presse);
    if cameraman {
        // Grande caméra broadcast TV sur l'épaule droite + objectif + voyant rouge REC
        out.boite(r, [x + 0.25, y + 0.34, 1.62], [0.58, 0.18], 0.34, noir);
        out.boite(
            r,
            [x + 0.88, y + 0.34, 1.68],
            [0.22, 0.14],
            0.22,
            rgba(84, 96, 112, 255),
        );
        out.boite(r, [x + 0.30, y + 0.34, 1.96], [0.10, 0.10], 0.12, voyant);
    } else {
        // Reporter avec micro à bonnette jaune tendu devant lui
        out.boite(r, [x + 0.42, y - 0.18, 1.40], [0.22, 0.06], 0.08, noir);
        out.boite(
            r,
            [x + 0.62, y - 0.18, 1.44],
            [0.10, 0.10],
            0.16,
            patch_presse,
        );
    }
}

/// Construit un fourgon CRS / Police 3D détaillé (roues, pare-brise, bande blanche, gyrophare).
fn fourgon_police(out: &mut Maillage, r: &Repere, cx: f32, cy: f32, long: f32, gyro: u32) {
    let marine = rgba(24, 46, 92, 255);
    let blanc = rgba(242, 246, 250, 255);
    let vitre = rgba(86, 122, 152, 255);
    let pneu = rgba(24, 26, 30, 255);
    let phare = rgba(252, 240, 178, 255);
    // Roues
    for sx in [-long * 0.62, long * 0.62] {
        for sy in [-1.32f32, 1.32] {
            out.boite(r, [cx + sx, cy + sy, 0.0], [0.55, 0.24], 0.85, pneu);
        }
    }
    // Carrosserie + bande blanche + pare-brise + phares + rampe gyrophare
    out.boite(r, [cx, cy, 0.42], [long, 1.38], 2.25, marine);
    out.boite(r, [cx, cy, 1.32], [long + 0.05, 1.42], 0.36, blanc);
    out.boite(r, [cx + long - 0.02, cy, 1.58], [0.10, 1.18], 0.82, vitre);
    out.boite(r, [cx + long, cy - 0.85, 0.72], [0.08, 0.26], 0.26, phare);
    out.boite(r, [cx + long, cy + 0.85, 0.72], [0.08, 0.26], 0.26, phare);
    out.boite(r, [cx + long * 0.35, cy, 2.67], [0.42, 0.88], 0.38, gyro);
}

/// Construit le maillage 3D « maquette » des unités de police, véhicules, drones, journalistes et leurre (zéro alloc après le 1er appel).
fn construire_maillage_police(
    p: &DispositifPolice,
    soc: Option<&MoteurSociete>,
    camp: Camp,
    selection: Option<u32>,
    temps: f32,
    out: &mut Maillage,
) {
    out.sommets.clear();
    out.indices.clear();
    let marine = rgba(26, 48, 92, 255);
    let blanc = rgba(242, 245, 248, 255);
    let gyro = if (temps * 5.0) as u32 & 1 == 0 {
        rgba(46, 152, 255, 255)
    } else {
        rgba(220, 238, 255, 255)
    };
    let bouclier_barrage = rgba(232, 92, 42, 255);
    let bouclier_escorte = rgba(64, 176, 224, 255);
    let drone_corps = rgba(42, 48, 58, 255);
    let capteur = rgba(42, 212, 228, 255);
    let sel_or = rgba(246, 206, 56, 255);
    let presse_jaune = rgba(242, 198, 38, 255);
    let leurre_violet = rgba(218, 68, 232, 255);
    let metro_ferme = rgba(206, 48, 42, 255);

    for (idx, u) in p.unites.iter().enumerate() {
        if u.en_reserve || !p.unite_visible(camp, idx) {
            continue;
        }
        let r = Repere {
            origine: u.pos,
            dir: u.dir,
            z: 0.0,
        };
        if selection == Some(u.id) {
            out.boite(&r, [0.0, 0.0, 0.08], [8.0, 5.2], 0.35, sel_or);
        }
        let col_b = match u.posture {
            Posture::Barrage | Posture::Refoulement => bouclier_barrage,
            _ => bouclier_escorte,
        };
        match u.genre {
            GenreUnite::Vehicule => {
                // Deux fourgons lourds + 4 agents d'appui sur les flancs.
                for sy in [-2.3f32, 2.3] {
                    fourgon_police(out, &r, -0.5, sy, 4.1, gyro);
                }
                for sy in [-3.4f32, -1.1, 1.1, 3.4] {
                    figurine_policier(out, &r, 4.6, sy, Some(col_b));
                }
            }
            GenreUnite::Brav => {
                // 3 motos BRAV rapides avec motards casqués.
                for k in -1..=1 {
                    let y = k as f32 * 2.2;
                    out.boite(&r, [0.0, y, 0.25], [1.45, 0.42], 0.85, marine);
                    out.boite(&r, [0.95, y, 0.95], [0.22, 0.28], 0.30, gyro);
                    figurine_policier(out, &r, -0.15, y, None);
                }
            }
            GenreUnite::Crs | GenreUnite::Mobile => {
                // Fourgon CRS + escouade de 5 policiers 3D en ligne avec boucliers & casques !
                fourgon_police(out, &r, -2.6, 0.0, 3.4, gyro);
                for k in -2..=2 {
                    figurine_policier(out, &r, 2.8, k as f32 * 1.45, Some(col_b));
                }
            }
        }
    }

    // Drones et caméras visibles côté Police et Spectateur.
    if camp != Camp::Manifestants {
        for mr in &p.renseignement {
            match mr.genre {
                GenreRenseignement::Drone => {
                    let r = Repere {
                        origine: mr.pos,
                        dir: [1.0, 0.0],
                        z: 28.0,
                    };
                    out.boite(&r, [0.0, 0.0, 0.0], [1.4, 1.4], 0.65, drone_corps);
                    out.boite(&r, [0.0, 0.0, 0.25], [3.8, 0.28], 0.2, drone_corps);
                    out.boite(&r, [0.0, 0.0, 0.25], [0.28, 3.8], 0.2, drone_corps);
                    out.cylindre(&r, [0.0, 0.0, -0.5], 0.65, 0.55, 6, capteur);
                }
                GenreRenseignement::Camera => {
                    let r = Repere {
                        origine: mr.pos,
                        dir: [1.0, 0.0],
                        z: 0.0,
                    };
                    out.cylindre(&r, [0.0, 0.0, 0.0], 0.28, 7.5, 6, drone_corps);
                    out.boite(&r, [0.0, 0.0, 7.5], [0.7, 0.7], 0.7, capteur);
                }
                GenreRenseignement::Civil => {}
            }
        }
    }

    // Équipes presse 3D : van satellite + reporter en gilet pare-balles PRESSE + caméraman casqué avec caméra épaule !
    if let Some(s) = soc {
        for j in &s.journalistes {
            let r = Repere {
                origine: j.pos,
                dir: j.dir,
                z: 0.0,
            };
            // Van TV satellite
            out.boite(&r, [-1.8, 0.0, 0.35], [2.4, 1.25], 1.95, blanc);
            out.boite(&r, [-1.8, 0.0, 1.20], [2.45, 1.28], 0.36, presse_jaune);
            out.cylindre(&r, [-1.4, 0.0, 2.30], 0.18, 2.2, 6, drone_corps);
            out.cone_tronque(&r, [-1.4, 0.0, 4.30], 0.15, 1.15, 0.55, 8, blanc); // parabole
            // Reporter + Caméraman 3D devant le van
            figurine_presse(out, &r, 1.9, -0.95, false);
            figurine_presse(out, &r, 1.7, 0.95, true);
        }
        for st in &s.stations {
            if !st.ouverte {
                let r = Repere {
                    origine: st.pos,
                    dir: [1.0, 0.0],
                    z: 0.0,
                };
                out.cylindre(&r, [0.0, 0.0, 0.2], 4.5, 1.4, 6, metro_ferme);
            }
        }
        if let Some(lp) = s.leurre_pos
            && camp != Camp::Police
        {
            let r = Repere {
                origine: lp,
                dir: [1.0, 0.0],
                z: 0.0,
            };
            out.cylindre(&r, [0.0, 0.0, 0.5], 6.0, 2.0, 8, leurre_violet);
            out.cylindre(&r, [0.0, 0.0, 2.5], 1.1, 14.0, 6, leurre_violet);
        }
    }
}

/// Sonde de déterminisme de la foule + police + IA (étape 5) : vérifié natif = wasm.
#[wasm_bindgen]
pub fn sonde_police(graine: u32, agents: u32, ticks: u32) -> String {
    let carte = Carte::depuis_binaire(CARTE).expect("carte compilée");
    let cat = CataloguePolice::depuis_binaire(POLICE).expect("police compilée");
    let g = Graphe::depuis_carte(&carte);
    let rep = g.noeud_du_lieu(&carte, "republique").unwrap();
    let bas = g.noeud_du_lieu(&carte, "bastille").unwrap();
    let mut m = Manif::new(
        g.clone(),
        &[rep, bas],
        ParamsManif {
            graine: graine as u64,
            agents,
        },
    );
    let mut p = DispositifPolice::new(
        &g,
        cat,
        Difficulte::Normal,
        Doctrine::Contention,
        graine as u64,
    );
    for _ in 0..ticks {
        p.step(&mut m, true, true);
        m.step();
    }
    let h = m.empreinte() ^ p.empreinte().rotate_left(13);
    format!("{h:016x}")
}

/// Sonde de déterminisme complet société + médias + événements + Métro + Fausses pistes (étapes 6-7).
#[wasm_bindgen]
pub fn sonde_societe(graine: u32, agents: u32, ticks: u32) -> String {
    let carte = Carte::depuis_binaire(CARTE).expect("carte compilée");
    let cat_p = CataloguePolice::depuis_binaire(POLICE).expect("police compilée");
    let cat_s = CatalogueSociete::depuis_binaire(SOCIETE).expect("société compilée");
    let g = Graphe::depuis_carte(&carte);
    let rep = g.noeud_du_lieu(&carte, "republique").unwrap();
    let bas = g.noeud_du_lieu(&carte, "bastille").unwrap();
    let mut m = Manif::new(
        g.clone(),
        &[rep, bas],
        ParamsManif {
            graine: graine as u64,
            agents,
        },
    );
    let mut p = DispositifPolice::new(
        &g,
        cat_p,
        Difficulte::Normal,
        Doctrine::Contention,
        graine as u64,
    );
    let mut s = MoteurSociete::new(&carte, &g, cat_s, graine as u64);
    for t in 0..ticks {
        if t == 60 {
            let _ = s.action_metro_renfort(1, &mut m);
        }
        if t == 90 {
            let _ = s.declencher_fausse_piste([300.0, 150.0], &mut p);
        }
        p.step(&mut m, true, true);
        m.step();
        s.step(&mut m, &mut p);
    }
    let h = m.empreinte() ^ p.empreinte().rotate_left(13) ^ s.empreinte().rotate_left(29);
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
        let soc = CatalogueSociete::depuis_binaire(SOCIETE).unwrap();
        assert_eq!(soc.medias.len(), 4);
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

    /// Empreinte de référence foule + police + IA : identique en natif et dans le wasm.
    #[test]
    fn police_golden() {
        assert_eq!(
            sonde_police(12345, 1500, 80),
            include_str!("../../../scripts/golden-police.txt").trim()
        );
    }

    /// Empreinte de référence complète (foule + police + société + événements + options).
    #[test]
    fn societe_golden() {
        assert_eq!(
            sonde_societe(12345, 1200, 140),
            include_str!("../../../scripts/golden-societe.txt").trim()
        );
    }
}
