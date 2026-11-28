//! Schéma des données policières et des 4 niveaux de difficulté (`data/police.ron`).
//! Validé au build et compilé en binaire postcard pour le wasm.

use crate::ErreurDonnees;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Difficulte {
    Facile,
    Normal,
    Difficile,
    UltraDifficile,
}

impl Difficulte {
    pub const TOUTES: [Difficulte; 4] = [
        Difficulte::Facile,
        Difficulte::Normal,
        Difficulte::Difficile,
        Difficulte::UltraDifficile,
    ];

    pub fn depuis_str(s: &str) -> Self {
        match s {
            "facile" => Difficulte::Facile,
            "difficile" => Difficulte::Difficile,
            "ultra" => Difficulte::UltraDifficile,
            _ => Difficulte::Normal,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Difficulte::Facile => "facile",
            Difficulte::Normal => "normal",
            Difficulte::Difficile => "difficile",
            Difficulte::UltraDifficile => "ultra",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Doctrine {
    Escorte,
    Contention,
    Dispersion,
    Nasse,
}

impl Doctrine {
    pub const TOUTES: [Doctrine; 4] = [
        Doctrine::Escorte,
        Doctrine::Contention,
        Doctrine::Dispersion,
        Doctrine::Nasse,
    ];

    pub fn depuis_str(s: &str) -> Self {
        match s {
            "escorte" => Doctrine::Escorte,
            "dispersion" => Doctrine::Dispersion,
            "nasse" => Doctrine::Nasse,
            _ => Doctrine::Contention,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Doctrine::Escorte => "escorte",
            Doctrine::Contention => "contention",
            Doctrine::Dispersion => "dispersion",
            Doctrine::Nasse => "nasse",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GenreUnite {
    Crs,
    Mobile,
    Brav,
    Vehicule,
}

impl GenreUnite {
    pub const TOUS: [GenreUnite; 4] = [
        GenreUnite::Crs,
        GenreUnite::Mobile,
        GenreUnite::Brav,
        GenreUnite::Vehicule,
    ];
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfilDifficulte {
    pub niveau: Difficulte,
    pub nom: String,
    pub delai_reaction_ticks: u32,
    pub nb_unites_actives: u8,
    pub nb_reserves: u8,
    pub anticipation_m: f32,
    pub efficacite_barrage: f32,
    pub agilite_ia_manif: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfilDoctrine {
    pub genre: Doctrine,
    pub nom: String,
    pub description: String,
    pub facteur_barrage: f32,
    pub facteur_poussee: f32,
    pub facteur_tension: f32,
    pub vitesse_deploiement: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfilUnite {
    pub genre: GenreUnite,
    pub nom: String,
    pub vitesse_ms: f32,
    pub solidite: f32,
    pub rayon_vision: f32,
    pub rayon_action: f32,
    pub peut_barrer: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CataloguePolice {
    pub difficultes: Vec<ProfilDifficulte>,
    pub doctrines: Vec<ProfilDoctrine>,
    pub unites: Vec<ProfilUnite>,
}

impl CataloguePolice {
    #[cfg(feature = "source")]
    pub fn depuis_ron(texte: &str) -> Result<Self, ErreurDonnees> {
        let c: CataloguePolice =
            ron::from_str(texte).map_err(|e| ErreurDonnees(format!("police.ron : {e}")))?;
        c.valider()?;
        Ok(c)
    }

    pub fn depuis_binaire(b: &[u8]) -> Result<Self, ErreurDonnees> {
        postcard::from_bytes(b)
            .map_err(|e| ErreurDonnees(format!("catalogue police illisible : {e}")))
    }

    pub fn en_binaire(&self) -> Vec<u8> {
        postcard::to_allocvec(self).expect("sérialisation du catalogue police")
    }

    pub fn valider(&self) -> Result<(), ErreurDonnees> {
        for n in Difficulte::TOUTES {
            if !self.difficultes.iter().any(|d| d.niveau == n) {
                return Err(ErreurDonnees(format!(
                    "police.ron : difficulté {n:?} manquante"
                )));
            }
        }
        for d in Doctrine::TOUTES {
            if !self.doctrines.iter().any(|x| x.genre == d) {
                return Err(ErreurDonnees(format!(
                    "police.ron : doctrine {d:?} manquante"
                )));
            }
        }
        for u in GenreUnite::TOUS {
            if !self.unites.iter().any(|x| x.genre == u) {
                return Err(ErreurDonnees(format!("police.ron : unité {u:?} manquante")));
            }
        }
        for p in &self.difficultes {
            if p.nb_unites_actives == 0 || p.delai_reaction_ticks == 0 {
                return Err(ErreurDonnees(format!(
                    "police.ron : paramètres invalides pour « {} »",
                    p.nom
                )));
            }
        }
        for u in &self.unites {
            if u.vitesse_ms <= 0.0 || u.rayon_vision <= 0.0 {
                return Err(ErreurDonnees(format!(
                    "police.ron : unité « {} » invalide",
                    u.nom
                )));
            }
        }
        Ok(())
    }

    pub fn difficulte(&self, n: Difficulte) -> &ProfilDifficulte {
        self.difficultes
            .iter()
            .find(|d| d.niveau == n)
            .expect("catalogue police validé")
    }

    pub fn doctrine(&self, d: Doctrine) -> &ProfilDoctrine {
        self.doctrines
            .iter()
            .find(|x| x.genre == d)
            .expect("catalogue police validé")
    }

    pub fn unite(&self, g: GenreUnite) -> &ProfilUnite {
        self.unites
            .iter()
            .find(|x| x.genre == g)
            .expect("catalogue police validé")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "source")]
    #[test]
    fn police_ron_valide_et_aller_retour() {
        let cat = CataloguePolice::depuis_ron(include_str!("../../../data/police.ron")).unwrap();
        let bin = cat.en_binaire();
        let dec = CataloguePolice::depuis_binaire(&bin).unwrap();
        assert_eq!(cat, dec);
        assert_eq!(
            cat.difficulte(Difficulte::UltraDifficile).nb_unites_actives,
            12
        );
    }
}
