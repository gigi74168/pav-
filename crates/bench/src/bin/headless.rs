//! `pave-headless` : simulation sans rendu, en ligne de commande.
//!
//! ```text
//! pave-headless sonde --graine 12345 --agents 1000 --ticks 200          # empreinte (déterminisme)
//! pave-headless perf  --agents 5000 --ticks 1000                        # temps moyen par tick
//! pave-headless equilibrage --parties 40 --agents 1200 --ticks 400      # campagne IA contre IA
//! ```

use pave_data::carte::CarteSource;
use pave_data::graphe::Graphe;
use pave_data::police::{CataloguePolice, Difficulte, Doctrine};
use pave_data::societe::CatalogueSociete;
use pave_sim::{DispositifPolice, Manif, MoteurSociete, ParamsManif};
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

fn campagne_equilibrage(parties: u32, agents: u32, ticks: u32) {
    let carte = CarteSource::depuis_ron(include_str!("../../../../data/carte.ron"))
        .expect("carte.ron")
        .compiler()
        .expect("compilation carte");
    let cat_pol = CataloguePolice::depuis_ron(include_str!("../../../../data/police.ron"))
        .expect("police.ron");
    let cat_soc = CatalogueSociete::depuis_ron(include_str!("../../../../data/societe.ron"))
        .expect("societe.ron");
    let graphe = Graphe::depuis_carte(&carte);
    let rep = graphe.noeud_du_lieu(&carte, "republique").unwrap();
    let bas = graphe.noeud_du_lieu(&carte, "bastille").unwrap();
    let nat = graphe.noeud_du_lieu(&carte, "nation").unwrap();

    let diffs = [
        Difficulte::Facile,
        Difficulte::Normal,
        Difficulte::Difficile,
        Difficulte::UltraDifficile,
    ];
    let docs = [
        Doctrine::Escorte,
        Doctrine::Contention,
        Doctrine::Dispersion,
        Doctrine::Nasse,
    ];

    println!(
        "Campagne IA vs IA : {parties} parties × {ticks} ticks ({agents} agents)\n\
         {:<10} {:>6} {:>9} {:>9} {:>9} {:>9} {:>8}",
        "Difficulté", "Matchs", "Av.Manif%", "Av.Pol%", "Opinion", "Tension", "Avancée%"
    );

    let t0 = Instant::now();
    let par_diff = (parties / diffs.len() as u32).max(1);
    for (di, &diff) in diffs.iter().enumerate() {
        let mut av_manif = 0u32;
        let mut av_pol = 0u32;
        let mut sum_op = 0.0f32;
        let mut sum_tens = 0.0f32;
        let mut sum_av = 0.0f32;
        for k in 0..par_diff {
            let graine = (di as u64 * 1000 + k as u64 + 1) * 17;
            let doc = docs[k as usize % docs.len()];
            let mut m = Manif::new(
                graphe.clone(),
                &[rep, bas, nat],
                ParamsManif { graine, agents },
            );
            let mut p = DispositifPolice::new(&graphe, cat_pol.clone(), diff, doc, graine);
            let mut s = MoteurSociete::new(&carte, &graphe, cat_soc.clone(), graine);
            for _ in 0..ticks {
                p.step(&mut m, true, true);
                m.step();
                s.step(&mut m, &mut p);
            }
            if s.stats.score_manif > s.stats.score_police + 2.0 {
                av_manif += 1;
            } else if s.stats.score_police > s.stats.score_manif + 2.0 {
                av_pol += 1;
            }
            sum_op += s.stats.opinion;
            sum_tens += s.stats.tension_globale;
            sum_av += m.stats.avancee_pct;
        }
        let n = par_diff as f32;
        println!(
            "{:<10} {:>6} {:>8.1}% {:>8.1}% {:>+9.1} {:>9.1} {:>7.1}%",
            diff.id(),
            par_diff,
            av_manif as f32 / n * 100.0,
            av_pol as f32 / n * 100.0,
            sum_op / n,
            sum_tens / n,
            sum_av / n
        );
    }
    println!("Terminé en {:.2} s.", t0.elapsed().as_secs_f64());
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
        Some("equilibrage") => {
            let parties = arg(&args, "--parties", 32) as u32;
            let ag = arg(&args, "--agents", 1000) as u32;
            let tk = arg(&args, "--ticks", 400) as u32;
            campagne_equilibrage(parties, ag, tk);
        }
        _ => {
            eprintln!(
                "usage : pave-headless <sonde|perf|equilibrage> [--graine N] [--agents N] [--ticks N] [--parties N]"
            );
            std::process::exit(2);
        }
    }
}
