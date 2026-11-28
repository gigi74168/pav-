//! `pave-headless` : simulation sans rendu, en ligne de commande.
//!
//! ```text
//! pave-headless sonde --graine 12345 --agents 1000 --ticks 200   # empreinte (déterminisme)
//! pave-headless perf  --agents 5000 --ticks 1000                 # temps moyen par tick
//! ```
//! Les parties IA contre IA en masse (équilibrage) arriveront à l'étape 5.

use std::time::Instant;

fn arg(args: &[String], nom: &str, defaut: u64) -> u64 {
    args.windows(2)
        .find(|w| w[0] == nom)
        .map(|w| {
            w[1].parse()
                .unwrap_or_else(|_| panic!("valeur invalide pour {nom}"))
        })
        .unwrap_or(defaut)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let graine = arg(&args, "--graine", 12345);
    let agents = arg(&args, "--agents", 5000) as u32;
    let ticks = arg(&args, "--ticks", 1000) as u32;
    match args.get(1).map(String::as_str) {
        Some("sonde") => {
            let w = pave_bench::monde_chaud(agents, graine, ticks);
            println!("{:016x}", w.state_hash());
        }
        Some("perf") => {
            let mut w = pave_bench::monde_chaud(agents, graine, 100);
            let t = Instant::now();
            for _ in 0..ticks {
                w.step();
            }
            let ms = t.elapsed().as_secs_f64() * 1000.0 / ticks as f64;
            println!(
                "{agents} agents : {ms:.3} ms/tick ({:.1} % du budget de 4 ms)",
                ms / 4.0 * 100.0
            );
        }
        _ => {
            eprintln!("usage : pave-headless <sonde|perf> [--graine N] [--agents N] [--ticks N]");
            std::process::exit(2);
        }
    }
}
