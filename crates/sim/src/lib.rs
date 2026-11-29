//! # pave-sim
//!
//! Simulation pure et **déterministe** de Pavé : aucune dépendance au rendu ni au web.
//!
//! ## Règles de déterminisme (à respecter dans tout ce crate)
//! - Pas de temps fixe : [`TICK_HZ`] ticks par seconde, quel que soit l'affichage.
//! - Tout le hasard vient de [`rng::Pcg32`], initialisé par la graine de la partie.
//! - Les flottants sont des `f32` IEEE stricts : seules `+ - * /` et `sqrt` sont permises
//!   (elles donnent le même résultat au bit près en natif x86/ARM et en WebAssembly).
//!   Interdits : `sin`, `cos`, `exp`, `powf`… de la libm (implémentation variable selon la
//!   plateforme), `mul_add`, SIMD « relaxed », itération sur `HashMap`/`HashSet`, tri instable.
//! - Le niveau de détail de la simulation ne dépend **jamais** de la caméra.
//! - Aucune allocation dans [`World::step`] : tout est pré-alloué à la création.
//!
//! Un test (`golden`) et la CI comparent l'empreinte de l'état entre natif et wasm.

pub mod arcade;
pub mod crowd;
pub mod flux;
pub mod grid;
pub mod hash;
pub mod hash_grid;
pub mod manif;
pub mod police;
pub mod rng;
pub mod societe;
pub mod world;

pub use arcade::{Ambiance, EtatSauvage, ManifSauvage, MoteurArcade, StatsArcade};
pub use manif::{EtatAgent, Manif, ParamsManif, StatsManif};
pub use police::{Camp, DispositifPolice, GenreRenseignement, Posture, StatsPolice, UnitePolice};
pub use societe::{
    EvenementActif, Journaliste, MoteurSociete, StationMetro, StatsSociete, TypeUne,
};
pub use world::{World, WorldParams};

/// Fréquence de la simulation (ticks par seconde).
pub const TICK_HZ: u32 = 20;
/// Durée d'un tick, en secondes.
pub const DT: f32 = 1.0 / TICK_HZ as f32;
