//! Gestion des modes de jeu (Solo, Duel même écran, Spectateur IA/IA),
//! des durées de partie (`data/parties.ron`) et du bilan de fin de partie (étape 8).

use pave_data::{Parties, minutes_depuis_minuit};
use pave_sim::{Camp, StatsManif, StatsSociete, TICK_HZ};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModeJeu {
    SoloManif,
    SoloPolice,
    Duel,
    Spectateur,
    /// Mode Arcade : préparation en 4 étapes, le joueur tient les deux camps.
    Arcade,
}

impl ModeJeu {
    pub fn depuis_str(s: &str) -> Self {
        match s {
            "solo_manif" | "manifestants" => ModeJeu::SoloManif,
            "solo_police" | "police" => ModeJeu::SoloPolice,
            "duel" => ModeJeu::Duel,
            "arcade" => ModeJeu::Arcade,
            _ => ModeJeu::Spectateur,
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            ModeJeu::SoloManif => "solo_manif",
            ModeJeu::SoloPolice => "solo_police",
            ModeJeu::Duel => "duel",
            ModeJeu::Spectateur => "spectateur",
            ModeJeu::Arcade => "arcade",
        }
    }
    pub fn camp_initial(self) -> Camp {
        match self {
            ModeJeu::SoloManif | ModeJeu::Duel => Camp::Manifestants,
            ModeJeu::SoloPolice => Camp::Police,
            ModeJeu::Spectateur | ModeJeu::Arcade => Camp::Spectateur,
        }
    }
}

/// Phase d'une partie (y compris les phases secrètes du mode Duel sur même écran).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhasePartie {
    /// Phase secrète 1 du Duel : les Manifestants préparent leur parcours.
    PrepManif,
    /// Transition neutre : passer l'écran à la Police.
    PassationPolice,
    /// Phase secrète 2 du Duel : la Police prépare son dispositif (sans voir le parcours).
    PrepPolice,
    /// Préparation du mode Arcade (parcours, ambiance, manifs sauvages, police).
    PrepArcade,
    /// Partie active.
    EnCours,
    /// Partie terminée : bilan affiché.
    Terminee,
}

impl PhasePartie {
    pub fn id(self) -> &'static str {
        match self {
            PhasePartie::PrepManif => "prep_manif",
            PhasePartie::PassationPolice => "passation_police",
            PhasePartie::PrepPolice => "prep_police",
            PhasePartie::PrepArcade => "prep_arcade",
            PhasePartie::EnCours => "en_cours",
            PhasePartie::Terminee => "terminee",
        }
    }
}

pub struct SuiviPartie {
    pub parties: Parties,
    pub mode: ModeJeu,
    pub phase: PhasePartie,
    pub duree_id: String,
    pub duree_ticks: u32,
    pub heure_debut: f32,
    pub heure_fin: f32,
    pub camera_auto: bool,
    pub horloge_liee: bool,
    pub motif_fin: &'static str,
}

impl SuiviPartie {
    pub fn new(parties: Parties) -> Self {
        let def = parties.defaut.clone();
        let mut s = SuiviPartie {
            parties,
            mode: ModeJeu::Spectateur,
            phase: PhasePartie::EnCours,
            duree_id: def.clone(),
            duree_ticks: 15 * 60 * TICK_HZ,
            heure_debut: 13.0,
            heure_fin: 19.0,
            camera_auto: false,
            horloge_liee: false,
            motif_fin: "",
        };
        s.appliquer_duree(&def);
        s
    }

    pub fn appliquer_duree(&mut self, id: &str) {
        let d = self.parties.par_id(id);
        self.duree_id = d.id.clone();
        self.duree_ticks = d.ticks(TICK_HZ);
        self.heure_debut = minutes_depuis_minuit(&d.heure_debut).unwrap_or(13 * 60) as f32 / 60.0;
        self.heure_fin = minutes_depuis_minuit(&d.heure_fin).unwrap_or(19 * 60) as f32 / 60.0;
    }

    pub fn demarrer(&mut self, mode: ModeJeu, duree_id: &str) {
        self.mode = mode;
        self.appliquer_duree(duree_id);
        self.horloge_liee = true;
        self.motif_fin = "";
        self.camera_auto = mode == ModeJeu::Spectateur;
        self.phase = match mode {
            ModeJeu::Duel => PhasePartie::PrepManif,
            ModeJeu::Arcade => PhasePartie::PrepArcade,
            _ => PhasePartie::EnCours,
        };
    }

    /// Avance la phase secrète du Duel et renvoie le camp à afficher.
    pub fn avancer_duel(&mut self) -> Camp {
        self.phase = match self.phase {
            PhasePartie::PrepManif => PhasePartie::PassationPolice,
            PhasePartie::PassationPolice => PhasePartie::PrepPolice,
            PhasePartie::PrepPolice => PhasePartie::EnCours,
            autre => autre,
        };
        match self.phase {
            PhasePartie::PrepManif => Camp::Manifestants,
            PhasePartie::PrepPolice => Camp::Police,
            _ => Camp::Spectateur,
        }
    }

    /// Heure du jeu synchronisée avec le chronomètre de la partie.
    pub fn heure_a_tick(&self, tick: u32) -> f32 {
        let frac = (tick as f32 / self.duree_ticks.max(1) as f32).clamp(0.0, 1.0);
        self.heure_debut + (self.heure_fin - self.heure_debut) * frac
    }

    pub fn temps_restant_s(&self, tick: u32) -> u32 {
        self.duree_ticks.saturating_sub(tick) / TICK_HZ
    }

    pub fn progression_pct(&self, tick: u32) -> f32 {
        (tick as f32 / self.duree_ticks.max(1) as f32 * 100.0).clamp(0.0, 100.0)
    }

    /// Vérifie si la partie arrive à son terme (temps écoulé, cortège arrivé ou dispersé).
    pub fn verifier_fin(&mut self, tick: u32, agents: usize, m: &StatsManif) -> bool {
        if self.phase != PhasePartie::EnCours || !self.horloge_liee {
            return false;
        }
        let n = agents.max(1) as f32;
        if tick >= self.duree_ticks {
            self.phase = PhasePartie::Terminee;
            self.motif_fin = "Fin de l'horaire déclaré de la manifestation.";
            return true;
        }
        if tick > 400 && (m.arrives as f32 / n) >= 0.85 {
            self.phase = PhasePartie::Terminee;
            self.motif_fin = "L'essentiel du cortège a atteint le point d'arrivée.";
            return true;
        }
        if tick > 400 && (m.disperses as f32 / n) >= 0.85 {
            self.phase = PhasePartie::Terminee;
            self.motif_fin = "Le cortège a été dispersé sur l'ensemble du secteur.";
            return true;
        }
        false
    }

    pub fn terminer_manuellement(&mut self) {
        self.phase = PhasePartie::Terminee;
        self.motif_fin = "Bilan demandé en cours de manifestation.";
    }

    pub fn verdict(&self, s: &StatsSociete) -> &'static str {
        if s.objectif_manif_atteint && !s.objectif_police_atteint {
            "Victoire des Manifestants"
        } else if s.objectif_police_atteint && !s.objectif_manif_atteint {
            "Victoire des Forces de l'ordre"
        } else if (s.score_manif - s.score_police).abs() < 4.0 {
            "Match nul sous haute tension"
        } else if s.score_manif > s.score_police {
            "Avantage Manifestants"
        } else {
            "Avantage Forces de l'ordre"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phases_duel_et_durees() {
        let p = Parties::depuis_binaire(crate::PARTIES).unwrap();
        let mut s = SuiviPartie::new(p);
        s.demarrer(ModeJeu::Duel, "rapide");
        assert_eq!(s.duree_ticks, 5 * 60 * TICK_HZ);
        assert_eq!(s.phase, PhasePartie::PrepManif);
        assert_eq!(s.avancer_duel(), Camp::Spectateur);
        assert_eq!(s.phase, PhasePartie::PassationPolice);
        assert_eq!(s.avancer_duel(), Camp::Police);
        assert_eq!(s.phase, PhasePartie::PrepPolice);
        assert_eq!(s.avancer_duel(), Camp::Spectateur);
        assert_eq!(s.phase, PhasePartie::EnCours);
        assert!((s.heure_a_tick(0) - 14.0).abs() < 0.01);
        assert!((s.heure_a_tick(s.duree_ticks) - 18.0).abs() < 0.01);
    }
}
