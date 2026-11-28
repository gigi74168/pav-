//! # pave-game
//!
//! Point d'entrée WebAssembly. Étape 1 : page de test qui fait tourner la simulation
//! de foule et l'affiche, avec les mesures de performance.
//! La boucle `requestAnimationFrame` est côté JS (colle minimale) et appelle [`Game::frame`].

use pave_render::{Camera, Renderer, rgba};
use pave_sim::{DT, TICK_HZ, World, WorldParams};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

/// Couleurs des groupes de la scène de test (syndicats, étudiants, collectifs, cortège de tête).
const COULEURS: [u32; 4] = [
    rgba(214, 69, 58, 255),
    rgba(232, 178, 35, 255),
    rgba(58, 150, 92, 255),
    rgba(52, 52, 60, 255),
];
/// Au plus 5 ticks rattrapés par image : évite la « spirale de la mort » sur appareil lent.
const MAX_TICKS_PAR_IMAGE: u32 = 5;

#[wasm_bindgen]
pub struct Game {
    world: World,
    renderer: Renderer,
    camera: Camera,
    accu_s: f64,
    pause: bool,
    sim_ms: f64,
    rendu_ms: f64,
    perf: Option<web_sys::Performance>,
}

fn maintenant(perf: &Option<web_sys::Performance>) -> f64 {
    perf.as_ref().map_or(0.0, |p| p.now())
}

#[wasm_bindgen]
impl Game {
    /// Crée une partie de test avec `agents` manifestants et la graine `graine`.
    #[wasm_bindgen(constructor)]
    pub fn new(canvas: HtmlCanvasElement, agents: u32, graine: u32) -> Result<Game, JsValue> {
        let params = WorldParams {
            seed: graine as u64,
            agents,
            ..Default::default()
        };
        let world = World::new(params.clone());
        let mut renderer = Renderer::new(&canvas, agents as usize)?;
        let camera = Camera::fit(params.width, params.height, renderer.aspect());
        decor(&mut renderer, &world);
        Ok(Game {
            world,
            renderer,
            camera,
            accu_s: 0.0,
            pause: false,
            sim_ms: 0.0,
            rendu_ms: 0.0,
            perf: web_sys::window().and_then(|w| w.performance()),
        })
    }

    /// Une image : avance la simulation du temps écoulé puis dessine.
    pub fn frame(&mut self, dt_ms: f64) {
        let t0 = maintenant(&self.perf);
        if !self.pause {
            self.accu_s += (dt_ms / 1000.0).min(0.25);
            let mut n = 0;
            while self.accu_s >= DT as f64 && n < MAX_TICKS_PAR_IMAGE {
                self.world.step();
                self.accu_s -= DT as f64;
                n += 1;
            }
            if n == MAX_TICKS_PAR_IMAGE {
                self.accu_s = 0.0;
            }
            if n > 0 {
                self.sim_ms = (maintenant(&self.perf) - t0) / n as f64;
            }
        }
        let t1 = maintenant(&self.perf);
        // Interpolation entre le tick précédent et le tick courant : mouvement fluide à 60 fps
        // alors que la simulation tourne à 20 ticks/s.
        let a = if self.pause {
            1.0
        } else {
            (self.accu_s / DT as f64) as f32
        };
        let c = self.world.crowd();
        self.renderer.set_agents(c.len(), |i| {
            let x = c.px[i] + (c.x[i] - c.px[i]) * a;
            let y = c.py[i] + (c.y[i] - c.py[i]) * a;
            (x, y, COULEURS[c.group[i] as usize & 3])
        });
        let vue = self.camera.uniform(self.renderer.aspect());
        self.renderer.draw(vue, 0.55);
        self.rendu_ms = maintenant(&self.perf) - t1;
    }

    /// À appeler quand la taille du canvas change (en pixels réels).
    pub fn resize(&mut self, largeur: u32, hauteur: u32) {
        self.renderer.resize(largeur, hauteur);
        let p = self.world.params();
        self.camera = Camera::fit(p.width, p.height, self.renderer.aspect());
    }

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
    pub fn tick(&self) -> u32 {
        self.world.tick()
    }
    pub fn agents(&self) -> u32 {
        self.world.crowd().len() as u32
    }
    /// Empreinte de l'état (hexadécimal), pour vérifier le déterminisme.
    pub fn empreinte(&self) -> String {
        format!("{:016x}", self.world.state_hash())
    }
}

/// Dessine le décor de la page de test : boulevard en boucle et points de passage.
fn decor(r: &mut Renderer, w: &World) {
    let p = w.params();
    r.clear_rects();
    r.push_rect(0.0, 0.0, p.width, p.height, rgba(226, 219, 201, 255));
    let wp = w.waypoints();
    let bitume = rgba(196, 190, 178, 255);
    for k in 0..wp.len() {
        let (a, b) = (wp[k], wp[(k + 1) % wp.len()]);
        let (x0, x1) = (a.0.min(b.0) - 12.0, a.0.max(b.0) + 12.0);
        let (y0, y1) = (a.1.min(b.1) - 12.0, a.1.max(b.1) + 12.0);
        r.push_rect(x0, y0, x1 - x0, y1 - y0, bitume);
    }
    for &(x, y) in wp {
        r.push_rect(x - 2.0, y - 2.0, 4.0, 4.0, rgba(120, 110, 95, 255));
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
