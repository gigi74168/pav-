//! Schéma des groupes, médias, groupes radicaux fictifs, événements surprise et scénarios
//! (`data/societe.ron`), validé au build et compilé en postcard.

use crate::ErreurDonnees;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModeleGroupe {
    pub id: String,
    pub nom: String,
    pub discipline: f32,
    pub risque_tension: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupeRadicalFictif {
    pub id: String,
    pub nom: String,
    pub description: String,
    pub seuil_tension: f32,
    pub intensite: f32,
    pub impact_opinion_manif: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModeleMedia {
    pub id: String,
    pub nom: String,
    /// Biais éditorial (-1 = pro-ordre, +1 = pro-manif).
    pub biais: f32,
    pub sensationnalisme: f32,
    pub une_calme: String,
    pub une_tension: String,
    pub une_nasse: String,
    pub une_sensible: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GenreEvenement {
    Averse,
    DirectTv,
    PanneMetro,
    CoupureMobile,
    AgitationRadicale,
    DeclarationOfficielle,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModeleEvenement {
    pub genre: GenreEvenement,
    pub nom: String,
    pub description: String,
    pub duree_ticks: u32,
    pub delta_tension: f32,
    pub delta_opinion: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scenario {
    pub id: String,
    pub nom: String,
    pub preset_parcours: String,
    pub objectif_manif: String,
    pub objectif_police: String,
    pub cible_avancee_pct: f32,
    pub opinion_min_manif: f32,
    pub tension_max_police: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CatalogueSociete {
    pub groupes: Vec<ModeleGroupe>,
    pub frictions: [[f32; 4]; 4],
    pub radicaux_fictifs: Vec<GroupeRadicalFictif>,
    pub medias: Vec<ModeleMedia>,
    pub evenements: Vec<ModeleEvenement>,
    pub scenarios: Vec<Scenario>,
}

impl CatalogueSociete {
    #[cfg(feature = "source")]
    pub fn depuis_ron(texte: &str) -> Result<Self, ErreurDonnees> {
        let c: CatalogueSociete =
            ron::from_str(texte).map_err(|e| ErreurDonnees(format!("societe.ron : {e}")))?;
        c.valider()?;
        Ok(c)
    }

    pub fn depuis_binaire(b: &[u8]) -> Result<Self, ErreurDonnees> {
        postcard::from_bytes(b)
            .map_err(|e| ErreurDonnees(format!("catalogue société illisible : {e}")))
    }

    pub fn en_binaire(&self) -> Vec<u8> {
        postcard::to_allocvec(self).expect("sérialisation catalogue société")
    }

    pub fn valider(&self) -> Result<(), ErreurDonnees> {
        if self.groupes.len() != 4 {
            return Err(ErreurDonnees(
                "societe.ron : exactement 4 groupes requis".into(),
            ));
        }
        if self.radicaux_fictifs.is_empty() {
            return Err(ErreurDonnees(
                "societe.ron : au moins un groupe radical fictif".into(),
            ));
        }
        if self.medias.len() < 3 {
            return Err(ErreurDonnees(
                "societe.ron : au moins 3 médias requis".into(),
            ));
        }
        if self.evenements.is_empty() || self.scenarios.is_empty() {
            return Err(ErreurDonnees(
                "societe.ron : événements et scénarios requis".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "source")]
    #[test]
    fn societe_ron_valide_et_aller_retour() {
        let cat = CatalogueSociete::depuis_ron(include_str!("../../../data/societe.ron")).unwrap();
        let bin = cat.en_binaire();
        assert_eq!(cat, CatalogueSociete::depuis_binaire(&bin).unwrap());
        assert_eq!(cat.medias.len(), 4);
        assert_eq!(cat.scenarios.len(), 3);
    }
}
