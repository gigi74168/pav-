//! Valide les données du jeu (dossier `data/`) et les compile en binaire compact.
//! Une erreur dans un fichier RON arrête le build avec un message clair en français.

use pave_data::carte::CarteSource;
use std::path::PathBuf;

fn main() {
    let racine = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../data");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());

    let chemin = racine.join("carte.ron");
    println!("cargo:rerun-if-changed={}", chemin.display());
    let texte = std::fs::read_to_string(&chemin).expect("lecture de data/carte.ron");
    let carte = match CarteSource::depuis_ron(&texte).and_then(|c| c.compiler()) {
        Ok(c) => c,
        Err(e) => panic!("\n\nErreur dans les données du jeu : {e}\n\n"),
    };
    std::fs::write(out.join("carte.bin"), carte.en_binaire()).unwrap();

    let chemin = racine.join("parties.ron");
    println!("cargo:rerun-if-changed={}", chemin.display());
    let texte = std::fs::read_to_string(&chemin).expect("lecture de data/parties.ron");
    let parties = match pave_data::Parties::depuis_ron(&texte) {
        Ok(p) => p,
        Err(e) => panic!("\n\nErreur dans les données du jeu : {e}\n\n"),
    };
    std::fs::write(out.join("parties.bin"), parties.en_binaire()).unwrap();

    let chemin = racine.join("mobilier.ron");
    println!("cargo:rerun-if-changed={}", chemin.display());
    let texte = std::fs::read_to_string(&chemin).expect("lecture de data/mobilier.ron");
    let mobilier = match pave_data::mobilier::CatalogueMobilier::depuis_ron(&texte) {
        Ok(m) => m,
        Err(e) => panic!("\n\nErreur dans les données du jeu : {e}\n\n"),
    };
    std::fs::write(out.join("mobilier.bin"), mobilier.en_binaire()).unwrap();

    let chemin = racine.join("police.ron");
    println!("cargo:rerun-if-changed={}", chemin.display());
    let texte = std::fs::read_to_string(&chemin).expect("lecture de data/police.ron");
    let police = match pave_data::police::CataloguePolice::depuis_ron(&texte) {
        Ok(p) => p,
        Err(e) => panic!("\n\nErreur dans les données du jeu : {e}\n\n"),
    };
    std::fs::write(out.join("police.bin"), police.en_binaire()).unwrap();

    let chemin = racine.join("societe.ron");
    println!("cargo:rerun-if-changed={}", chemin.display());
    let texte = std::fs::read_to_string(&chemin).expect("lecture de data/societe.ron");
    let societe = match pave_data::societe::CatalogueSociete::depuis_ron(&texte) {
        Ok(s) => s,
        Err(e) => panic!("\n\nErreur dans les données du jeu : {e}\n\n"),
    };
    std::fs::write(out.join("societe.bin"), societe.en_binaire()).unwrap();
}
