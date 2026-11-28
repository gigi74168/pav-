//! `pave` : lanceur local. Sert le jeu embarqué sur 127.0.0.1 (port libre choisi par le
//! système) et ouvre le navigateur par défaut. Aucune dépendance réseau lourde : un petit
//! serveur HTTP/1.1 en `std::net`, qui ne répond qu'en local et uniquement aux fichiers du jeu.

mod serveur;

use std::net::TcpListener;

const EN_LIGNE: &str = "https://gigi74168.github.io/pav-/";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args
        .iter()
        .any(|a| a == "--aide" || a == "--help" || a == "-h")
    {
        println!(
            "Pavé {} — lanceur local\n\n\
             usage : pave [--port N] [--sans-navigateur]\n\n\
             --port N            port d'écoute (par défaut : un port libre)\n\
             --sans-navigateur   ne pas ouvrir le navigateur automatiquement",
            env!("CARGO_PKG_VERSION")
        );
        return;
    }
    let port: u16 = args
        .windows(2)
        .find(|w| w[0] == "--port")
        .and_then(|w| w[1].parse().ok())
        .unwrap_or(0);
    let ouvrir = !args.iter().any(|a| a == "--sans-navigateur");

    if serveur::FICHIERS.is_empty() {
        println!("Ce lanceur a été compilé sans le jeu : ouverture de la version en ligne.");
        println!("(Pour la version hors ligne, prends le binaire des « Releases » GitHub.)");
        println!("{EN_LIGNE}");
        if ouvrir && open::that(EN_LIGNE).is_err() {
            println!("Impossible d'ouvrir le navigateur, copie le lien ci-dessus.");
        }
        return;
    }

    let ecoute = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("Impossible d'écouter sur le port {port} : {e}");
            std::process::exit(1);
        }
    };
    let adresse = format!("http://127.0.0.1:{}/", ecoute.local_addr().unwrap().port());
    println!("Pavé {} est prêt : {adresse}", env!("CARGO_PKG_VERSION"));
    println!("Laisse cette fenêtre ouverte pendant que tu joues (Ctrl+C pour quitter).");
    if ouvrir && open::that(&adresse).is_err() {
        println!("Impossible d'ouvrir le navigateur, copie le lien ci-dessus.");
    }
    serveur::servir(ecoute);
}
