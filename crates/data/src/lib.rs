//! # pave-data
//!
//! Schémas des fichiers de données (dossier `data/` à la racine) et leur validation.
//! Les fichiers RON sont la source de vérité : on peut ajouter des éléments sans toucher au code.
//! Au build, ils sont validés puis compilés en binaire compact (postcard) pour le wasm,
//! qui n'embarque donc pas de lecteur RON.

pub mod carte;
pub mod geo;
pub mod graphe;
pub mod mobilier;
pub mod police;
pub mod societe;

use serde::{Deserialize, Serialize};

/// Une durée de partie proposée dans le menu (fichier `data/parties.ron`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DureePartie {
    pub id: String,
    pub nom: String,
    /// Durée réelle de la partie, en minutes.
    pub minutes_reelles: u32,
    /// Heure de début de la manif dans le jeu ("HH:MM").
    pub heure_debut: String,
    /// Heure de fin de la manif dans le jeu ("HH:MM").
    pub heure_fin: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Parties {
    pub durees: Vec<DureePartie>,
    pub defaut: String,
}

#[derive(Debug)]
pub struct ErreurDonnees(pub String);

impl std::fmt::Display for ErreurDonnees {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for ErreurDonnees {}

/// Convertit "HH:MM" en minutes depuis minuit.
pub fn minutes_depuis_minuit(h: &str) -> Result<u32, ErreurDonnees> {
    let err = || ErreurDonnees(format!("heure invalide « {h} » (format attendu HH:MM)"));
    let (a, b) = h.split_once(':').ok_or_else(err)?;
    let (a, b): (u32, u32) = (a.parse().map_err(|_| err())?, b.parse().map_err(|_| err())?);
    if a > 23 || b > 59 {
        return Err(err());
    }
    Ok(a * 60 + b)
}

impl DureePartie {
    /// Nombre de ticks de simulation de la partie.
    pub fn ticks(&self, tick_hz: u32) -> u32 {
        self.minutes_reelles * 60 * tick_hz
    }
    /// Combien de minutes de jeu s'écoulent par seconde réelle.
    pub fn minutes_jeu_par_seconde(&self) -> Result<f32, ErreurDonnees> {
        let span = minutes_depuis_minuit(&self.heure_fin)? as f32
            - minutes_depuis_minuit(&self.heure_debut)? as f32;
        Ok(span / (self.minutes_reelles as f32 * 60.0))
    }
}

impl Parties {
    #[cfg(feature = "source")]
    pub fn depuis_ron(texte: &str) -> Result<Self, ErreurDonnees> {
        let p: Parties =
            ron::from_str(texte).map_err(|e| ErreurDonnees(format!("parties.ron : {e}")))?;
        p.valider()?;
        Ok(p)
    }

    pub fn depuis_binaire(b: &[u8]) -> Result<Self, ErreurDonnees> {
        postcard::from_bytes(b).map_err(|e| ErreurDonnees(format!("parties illisibles : {e}")))
    }

    pub fn en_binaire(&self) -> Vec<u8> {
        postcard::to_allocvec(self).expect("sérialisation parties")
    }

    pub fn par_id(&self, id: &str) -> &DureePartie {
        self.durees
            .iter()
            .find(|d| d.id == id)
            .or_else(|| self.durees.iter().find(|d| d.id == self.defaut))
            .unwrap_or(&self.durees[0])
    }

    pub fn valider(&self) -> Result<(), ErreurDonnees> {
        if self.durees.is_empty() {
            return Err(ErreurDonnees("parties.ron : aucune durée de partie".into()));
        }
        for d in &self.durees {
            if d.minutes_reelles == 0 {
                return Err(ErreurDonnees(format!("partie « {} » : durée nulle", d.id)));
            }
            let (a, b) = (
                minutes_depuis_minuit(&d.heure_debut)?,
                minutes_depuis_minuit(&d.heure_fin)?,
            );
            if b <= a {
                return Err(ErreurDonnees(format!(
                    "partie « {} » : la fin doit suivre le début",
                    d.id
                )));
            }
        }
        if !self.durees.iter().any(|d| d.id == self.defaut) {
            return Err(ErreurDonnees(format!(
                "parties.ron : défaut « {} » inconnu",
                self.defaut
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "source")]
    const PARTIES: &str = include_str!("../../../data/parties.ron");

    #[cfg(feature = "source")]
    #[test]
    fn les_donnees_du_jeu_sont_valides() {
        let p = Parties::depuis_ron(PARTIES).unwrap();
        let minutes: Vec<u32> = p.durees.iter().map(|d| d.minutes_reelles).collect();
        assert_eq!(minutes, vec![5, 15, 25]);
        assert_eq!(p.durees[0].ticks(20), 6000);
    }

    #[test]
    fn heure_invalide_refusee() {
        assert!(minutes_depuis_minuit("25:00").is_err());
        assert!(minutes_depuis_minuit("14h").is_err());
        assert_eq!(minutes_depuis_minuit("14:30").unwrap(), 870);
    }
}
