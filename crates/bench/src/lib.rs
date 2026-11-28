//! Outils communs aux benchmarks et au mode headless.
use pave_sim::{World, WorldParams};

/// Crée un monde et le fait tourner `chauffe` ticks (foule déjà étalée, cas réaliste).
pub fn monde_chaud(agents: u32, seed: u64, chauffe: u32) -> World {
    let mut w = World::new(WorldParams {
        seed,
        agents,
        ..Default::default()
    });
    for _ in 0..chauffe {
        w.step();
    }
    w
}
