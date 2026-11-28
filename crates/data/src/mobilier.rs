//! Catalogue du mobilier urbain (source RON compilée en binaire postcard au build).
//! Les types définis dans `data/mobilier.ron` décrivent l'encombrement, la déplaçabilité
//! et l'effet tactique de chaque élément (barrières, chantiers, bennes, terrasses, vélos, kiosques).

use crate::ErreurDonnees;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GenreMobilier {
    Barriere,
    Chantier,
    Benne,
    Terrasse,
    Velos,
    Kiosque,
}

impl GenreMobilier {
    pub const TOUS: [GenreMobilier; 6] = [
        GenreMobilier::Barriere,
        GenreMobilier::Chantier,
        GenreMobilier::Benne,
        GenreMobilier::Terrasse,
        GenreMobilier::Velos,
        GenreMobilier::Kiosque,
    ];
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModeleMobilier {
    pub genre: GenreMobilier,
    pub nom: String,
    pub description: String,
    /// Demi-dimensions au sol (longueur le long de la rue, profondeur) en mètres.
    pub demi: (f32, f32),
    pub hauteur: f32,
    pub deplacable: bool,
    /// Fraction de largeur utile réduite lorsque l'élément est déployé en travers (0..1).
    pub cout_passage: f32,
    /// Contribution potentielle à la tension locale (utilisé aux étapes 5–6).
    pub risque_tension: f32,
    pub couleur_principale: (u8, u8, u8),
    pub couleur_accent: (u8, u8, u8),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CatalogueMobilier {
    pub types: Vec<ModeleMobilier>,
}

impl CatalogueMobilier {
    #[cfg(feature = "source")]
    pub fn depuis_ron(texte: &str) -> Result<Self, ErreurDonnees> {
        let c: CatalogueMobilier =
            ron::from_str(texte).map_err(|e| ErreurDonnees(format!("mobilier.ron : {e}")))?;
        c.valider()?;
        Ok(c)
    }

    pub fn depuis_binaire(b: &[u8]) -> Result<Self, ErreurDonnees> {
        postcard::from_bytes(b)
            .map_err(|e| ErreurDonnees(format!("catalogue mobilier illisible : {e}")))
    }

    pub fn en_binaire(&self) -> Vec<u8> {
        postcard::to_allocvec(self).expect("sérialisation du catalogue mobilier")
    }

    pub fn valider(&self) -> Result<(), ErreurDonnees> {
        if self.types.is_empty() {
            return Err(ErreurDonnees("mobilier.ron : aucun type défini".into()));
        }
        for m in &self.types {
            if m.nom.is_empty() {
                return Err(ErreurDonnees("mobilier.ron : nom vide".into()));
            }
            if m.demi.0 <= 0.0 || m.demi.1 <= 0.0 || m.hauteur <= 0.0 {
                return Err(ErreurDonnees(format!(
                    "mobilier.ron : dimensions invalides pour « {} »",
                    m.nom
                )));
            }
            if !(0.0..=0.95).contains(&m.cout_passage) {
                return Err(ErreurDonnees(format!(
                    "mobilier.ron : cout_passage hors [0, 0.95] pour « {} »",
                    m.nom
                )));
            }
        }
        for g in GenreMobilier::TOUS {
            if !self.types.iter().any(|m| m.genre == g) {
                return Err(ErreurDonnees(format!(
                    "mobilier.ron : type manquant ({g:?})"
                )));
            }
        }
        Ok(())
    }

    pub fn modele(&self, genre: GenreMobilier) -> &ModeleMobilier {
        self.types
            .iter()
            .find(|m| m.genre == genre)
            .expect("catalogue mobilier validé")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "source")]
    #[test]
    fn mobilier_ron_valide_et_aller_retour() {
        let cat = CatalogueMobilier::depuis_ron(include_str!("../../../data/mobilier.ron"))
            .expect("mobilier.ron valide");
        let bin = cat.en_binaire();
        let dec = CatalogueMobilier::depuis_binaire(&bin).unwrap();
        assert_eq!(cat, dec);
        assert_eq!(cat.modele(GenreMobilier::Barriere).nom, "Barrières Vauban");
    }
}
