//! Éditeur interactif de parcours et gestion du mobilier urbain (souris + tactile).
//! Module Rust pur sans dépendance web : entièrement testable en natif.

use glam::{Mat4, Vec4};
use pave_data::carte::Carte;
use pave_data::geo::{self, V2};
use pave_data::graphe::{Graphe, Parcours};
use pave_data::mobilier::{CatalogueMobilier, GenreMobilier};
use pave_render::{Camera, OptionsCalque, SommetCalque, calque};
use pave_ville::Maillage;
use pave_ville::mobilier::{self, ElementMobilier, EtatMobilier};

/// Outil actif dans le mode Carte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outil {
    Explorer,
    Parcours,
    Mobilier,
}

impl Outil {
    pub fn depuis_str(s: &str) -> Self {
        match s {
            "parcours" => Outil::Parcours,
            "mobilier" => Outil::Mobilier,
            _ => Outil::Explorer,
        }
    }
    pub fn nom(self) -> &'static str {
        match self {
            Outil::Explorer => "explorer",
            Outil::Parcours => "parcours",
            Outil::Mobilier => "mobilier",
        }
    }
}

/// État d'un geste de pointeur en cours côté éditeur.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Interaction {
    Aucune,
    /// Déplacement en cours d'une étape du parcours (souris ou 1 doigt tactile).
    GlisserEtape {
        pointeur: i32,
        etape: usize,
    },
    /// Appui court potentiel (clic / tap) tant que le doigt n'a pas bougé.
    ClicPotentiel {
        pointeur: i32,
        x0: f32,
        y0: f32,
        bouton: i32,
        bouge: bool,
    },
}

pub struct Editeur {
    pub graphe: Graphe,
    pub catalogue: CatalogueMobilier,
    pub mobilier: Vec<ElementMobilier>,
    prochain_id: u32,
    pub outil: Outil,
    pub voir_reseau: bool,
    pub voir_sensibles: bool,
    pub etapes: Vec<u16>,
    pub parcours: Parcours,
    malus_aretes: Vec<f32>,
    largeur_effective: Vec<f32>,
    obstacles_aretes: Vec<u16>,
    pub selection: Option<u32>,
    noeud_survole: Option<u16>,
    interaction: Interaction,
    pub sale_calque: bool,
    pub sale_mobilier: bool,
    pub sale_sim: bool,
    pub version_ui: u32,
}

impl Editeur {
    pub fn new(carte: &Carte, catalogue: CatalogueMobilier) -> Self {
        let graphe = Graphe::depuis_carte(carte);
        let mobilier = mobilier::generer(carte, &graphe);
        let prochain_id = mobilier.iter().map(|m| m.id).max().unwrap_or(0) + 1;
        let mut ed = Editeur {
            graphe,
            catalogue,
            mobilier,
            prochain_id,
            outil: Outil::Parcours,
            voir_reseau: false,
            voir_sensibles: true,
            etapes: Vec::new(),
            parcours: Parcours::default(),
            malus_aretes: Vec::new(),
            largeur_effective: Vec::new(),
            obstacles_aretes: Vec::new(),
            selection: None,
            noeud_survole: None,
            interaction: Interaction::Aucune,
            sale_calque: true,
            sale_mobilier: true,
            sale_sim: true,
            version_ui: 1,
        };
        ed.recalculer_effets();
        // Parcours classique parisien affiché au démarrage : République → Bastille → Nation.
        ed.charger_preset(carte, "rep_bas_nat");
        ed
    }

    pub fn charger_preset(&mut self, carte: &Carte, preset: &str) {
        let ids: &[&str] = match preset {
            "rep_bas_nat" => &["republique", "bastille", "nation"],
            "bas_concorde" => &["bastille", "chatelet", "concorde"],
            "montpar_italie" => &["montparnasse", "denfert", "italie"],
            "concorde_etoile" => &["concorde", "etoile"],
            "rive_gauche" => &["assemblee", "saint_germain", "bastille"],
            _ => &[],
        };
        self.etapes.clear();
        for id in ids {
            if let Some(n) = self.graphe.noeud_du_lieu(carte, id) {
                self.etapes.push(n);
            }
        }
        self.recalculer_parcours();
    }

    pub fn set_outil(&mut self, outil: Outil) {
        if self.outil != outil {
            self.outil = outil;
            self.interaction = Interaction::Aucune;
            self.noeud_survole = None;
            self.sale_calque = true;
            self.version_ui += 1;
        }
    }

    pub fn set_voir_reseau(&mut self, v: bool) {
        if self.voir_reseau != v {
            self.voir_reseau = v;
            self.sale_calque = true;
            self.version_ui += 1;
        }
    }

    pub fn set_voir_sensibles(&mut self, v: bool) {
        if self.voir_sensibles != v {
            self.voir_sensibles = v;
            self.sale_calque = true;
            self.version_ui += 1;
        }
    }

    pub fn inverser_parcours(&mut self) {
        self.etapes.reverse();
        self.recalculer_parcours();
    }

    pub fn effacer_parcours(&mut self) {
        self.etapes.clear();
        self.recalculer_parcours();
    }

    pub fn retirer_etape(&mut self, idx: usize) {
        if idx < self.etapes.len() {
            self.etapes.remove(idx);
            self.nettoyer_etapes();
            self.recalculer_parcours();
        }
    }

    fn nettoyer_etapes(&mut self) {
        self.etapes.dedup();
    }

    pub fn malus_aretes(&self) -> &[f32] {
        &self.malus_aretes
    }

    pub fn largeur_effective(&self) -> &[f32] {
        &self.largeur_effective
    }

    fn recalculer_effets(&mut self) {
        let (m, l, o) = mobilier::effets_sur_graphe(&self.graphe, &self.mobilier, &self.catalogue);
        self.malus_aretes = m;
        self.largeur_effective = l;
        self.obstacles_aretes = o;
        self.sale_sim = true;
    }

    fn recalculer_parcours(&mut self) {
        self.parcours = self.graphe.analyser_parcours(
            &self.etapes,
            &self.malus_aretes,
            &self.largeur_effective,
            &self.obstacles_aretes,
        );
        self.sale_calque = true;
        self.sale_sim = true;
        self.version_ui += 1;
    }

    pub fn construire_calque(&mut self) -> Vec<SommetCalque> {
        self.sale_calque = false;
        let etape_active = match self.interaction {
            Interaction::GlisserEtape { etape, .. } => Some(etape),
            _ => None,
        };
        calque::construire(
            &self.graphe,
            &self.parcours,
            &self.obstacles_aretes,
            OptionsCalque {
                voir_reseau: self.voir_reseau,
                voir_sensibles: self.voir_sensibles,
                etape_active,
                noeud_survole: self.noeud_survole,
            },
        )
    }

    pub fn construire_mobilier(&mut self) -> Maillage {
        self.sale_mobilier = false;
        mobilier::construire_maillage(&self.mobilier, &self.catalogue, self.selection)
    }

    // -------------------------------------------------------- interactions pointeur

    fn projeter(vp: &Mat4, ecran: [f32; 2], p: V2, z: f32) -> Option<[f32; 2]> {
        let q = *vp * Vec4::new(p[0], p[1], z, 1.0);
        if q.w <= 0.0 {
            return None;
        }
        let (nx, ny) = (q.x / q.w, q.y / q.w);
        Some([(nx * 0.5 + 0.5) * ecran[0], (0.5 - ny * 0.5) * ecran[1]])
    }

    pub(crate) fn sol_sous(cam: &Camera, ecran: [f32; 2], x: f32, y: f32) -> Option<V2> {
        let vp = cam.vue_projection(ecran[0] / ecran[1]);
        let (nx, ny) = (x / ecran[0] * 2.0 - 1.0, 1.0 - y / ecran[1] * 2.0);
        cam.sol_sous(&vp.inverse(), nx, ny)
    }

    /// Cherche une étape du parcours sous le pointeur (en pixels CSS).
    fn trouver_etape_ecran(&self, cam: &Camera, ecran: [f32; 2], x: f32, y: f32) -> Option<usize> {
        let vp = cam.vue_projection(ecran[0] / ecran[1]);
        let mut best: Option<(usize, f32)> = None;
        for (i, &nid) in self.etapes.iter().enumerate() {
            let p = self.graphe.noeuds[nid as usize].pos;
            if let Some(s) = Self::projeter(&vp, ecran, p, 0.8) {
                let d = ((s[0] - x).powi(2) + (s[1] - y).powi(2)).sqrt();
                if d <= 26.0 && best.is_none_or(|(_, bd)| d < bd) {
                    best = Some((i, d));
                }
            }
        }
        best.map(|(i, _)| i)
    }

    /// Cherche un tronçon du parcours sous le pointeur pour insérer une étape en glissant.
    fn trouver_troncon_ecran(
        &self,
        cam: &Camera,
        ecran: [f32; 2],
        x: f32,
        y: f32,
    ) -> Option<usize> {
        let vp = cam.vue_projection(ecran[0] / ecran[1]);
        let mut best: Option<(usize, f32)> = None;
        for (k, &eid) in self.parcours.aretes.iter().enumerate() {
            let e = &self.graphe.aretes[eid as usize];
            let (Some(a), Some(b)) = (
                Self::projeter(&vp, ecran, self.graphe.noeuds[e.a as usize].pos, 0.6),
                Self::projeter(&vp, ecran, self.graphe.noeuds[e.b as usize].pos, 0.6),
            ) else {
                continue;
            };
            let (d, _) = geo::dist_segment([x, y], a, b);
            if d <= 15.0 && best.is_none_or(|(_, bd)| d < bd) {
                let troncon = self.parcours.troncon_par_arete[k] as usize;
                best = Some((troncon, d));
            }
        }
        best.map(|(t, _)| t)
    }

    /// Cherche un élément de mobilier sous le pointeur (en pixels CSS).
    fn trouver_mobilier_ecran(&self, cam: &Camera, ecran: [f32; 2], x: f32, y: f32) -> Option<u32> {
        let vp = cam.vue_projection(ecran[0] / ecran[1]);
        let mut best: Option<(u32, f32)> = None;
        for el in &self.mobilier {
            let (pos, _) = el.pose_actuelle();
            if let Some(s) = Self::projeter(&vp, ecran, pos, 1.0) {
                let d = ((s[0] - x).powi(2) + (s[1] - y).powi(2)).sqrt();
                if d <= 24.0 && best.is_none_or(|(_, bd)| d < bd) {
                    best = Some((el.id, d));
                }
            }
        }
        best.map(|(id, _)| id)
    }

    /// Traite un appui pointeur. Renvoie `true` si l'éditeur capture ce geste (la caméra ne bouge pas).
    pub fn pointeur_bas(
        &mut self,
        cam: &Camera,
        ecran: [f32; 2],
        id: i32,
        x: f32,
        y: f32,
        bouton: i32,
    ) -> bool {
        // Clic droit sur une étape en mode Parcours : la retire immédiatement.
        if self.outil == Outil::Parcours
            && bouton == 2
            && let Some(idx) = self.trouver_etape_ecran(cam, ecran, x, y)
        {
            self.retirer_etape(idx);
            return true;
        }
        if bouton != 0 {
            return false;
        }
        // En mode Parcours, saisir un jalon ou le ruban du parcours capture le glisser.
        if self.outil == Outil::Parcours {
            if let Some(idx) = self.trouver_etape_ecran(cam, ecran, x, y) {
                self.interaction = Interaction::GlisserEtape {
                    pointeur: id,
                    etape: idx,
                };
                self.noeud_survole = Some(self.etapes[idx]);
                self.sale_calque = true;
                return true;
            }
            if let Some(troncon) = self.trouver_troncon_ecran(cam, ecran, x, y)
                && let Some(sol) = Self::sol_sous(cam, ecran, x, y)
                && let Some(nid) = self.graphe.noeud_le_plus_proche(sol, 260.0)
            {
                let ins = (troncon + 1).min(self.etapes.len());
                self.etapes.insert(ins, nid);
                self.interaction = Interaction::GlisserEtape {
                    pointeur: id,
                    etape: ins,
                };
                self.noeud_survole = Some(nid);
                self.recalculer_parcours();
                return true;
            }
        }
        // Sinon on laisse la caméra gérer un éventuel panoramique, tout en guettant un clic court.
        self.interaction = Interaction::ClicPotentiel {
            pointeur: id,
            x0: x,
            y0: y,
            bouton,
            bouge: false,
        };
        false
    }

    /// Traite un mouvement pointeur. Renvoie `true` si l'éditeur capture ce mouvement.
    pub fn pointeur_bouge(
        &mut self,
        cam: &Camera,
        ecran: [f32; 2],
        id: i32,
        x: f32,
        y: f32,
    ) -> bool {
        match self.interaction {
            Interaction::GlisserEtape { pointeur, etape } if pointeur == id => {
                if let Some(sol) = Self::sol_sous(cam, ecran, x, y)
                    && let Some(nid) = self.graphe.noeud_le_plus_proche(sol, 320.0)
                {
                    self.noeud_survole = Some(nid);
                    if self.etapes.get(etape) != Some(&nid) {
                        self.etapes[etape] = nid;
                        self.recalculer_parcours();
                    }
                }
                true
            }
            Interaction::ClicPotentiel {
                pointeur,
                x0,
                y0,
                bouton,
                bouge,
            } if pointeur == id => {
                if !bouge && ((x - x0).powi(2) + (y - y0).powi(2)).sqrt() > 8.0 {
                    self.interaction = Interaction::ClicPotentiel {
                        pointeur,
                        x0,
                        y0,
                        bouton,
                        bouge: true,
                    };
                }
                false
            }
            _ => false,
        }
    }

    /// Traite un relâchement pointeur. Renvoie `true` si le geste était capturé par l'éditeur.
    pub fn pointeur_haut(
        &mut self,
        cam: &Camera,
        ecran: [f32; 2],
        id: i32,
        x: f32,
        y: f32,
    ) -> bool {
        match self.interaction {
            Interaction::GlisserEtape { pointeur, .. } if pointeur == id => {
                self.interaction = Interaction::Aucune;
                self.noeud_survole = None;
                self.nettoyer_etapes();
                self.recalculer_parcours();
                true
            }
            Interaction::ClicPotentiel {
                pointeur,
                bouton,
                bouge,
                ..
            } if pointeur == id => {
                self.interaction = Interaction::Aucune;
                if !bouge && bouton == 0 {
                    self.traiter_clic_court(cam, ecran, x, y);
                }
                false
            }
            _ => false,
        }
    }

    fn traiter_clic_court(&mut self, cam: &Camera, ecran: [f32; 2], x: f32, y: f32) {
        match self.outil {
            Outil::Explorer => {
                let trouve = self.trouver_mobilier_ecran(cam, ecran, x, y);
                if trouve != self.selection {
                    self.selection = trouve;
                    self.sale_mobilier = true;
                    self.version_ui += 1;
                }
            }
            Outil::Parcours => {
                // Clic sur un élément de mobilier proche → le sélectionne ; sinon ajoute une étape au parcours.
                if let Some(mid) = self.trouver_mobilier_ecran(cam, ecran, x, y)
                    && self.trouver_etape_ecran(cam, ecran, x, y).is_none()
                    && cam.distance < 900.0
                {
                    self.selection = Some(mid);
                    self.sale_mobilier = true;
                    self.version_ui += 1;
                    return;
                }
                if let Some(sol) = Self::sol_sous(cam, ecran, x, y)
                    && let Some(nid) = self.graphe.noeud_le_plus_proche(sol, 260.0)
                    && self.etapes.last() != Some(&nid)
                {
                    self.etapes.push(nid);
                    self.recalculer_parcours();
                }
            }
            Outil::Mobilier => {
                if let Some(mid) = self.trouver_mobilier_ecran(cam, ecran, x, y) {
                    self.selection = Some(mid);
                    self.sale_mobilier = true;
                    self.version_ui += 1;
                } else if let Some(sol) = Self::sol_sous(cam, ecran, x, y)
                    && let Some((arete_id, _, pt)) = self.graphe.arete_la_plus_proche(sol, 75.0)
                {
                    // Pose une barrière Vauban temporaire déployée sur cette rue.
                    let e = &self.graphe.aretes[arete_id as usize];
                    let pa = self.graphe.noeuds[e.a as usize].pos;
                    let pb = self.graphe.noeuds[e.b as usize].pos;
                    let dir = geo::norm(geo::sub(pb, pa));
                    let decalage_bord = (e.largeur * 0.5 - 2.4).max(3.0);
                    let id = self.prochain_id;
                    self.prochain_id += 1;
                    self.mobilier.push(ElementMobilier {
                        id,
                        genre: GenreMobilier::Barriere,
                        pos: geo::add(pt, geo::mul(geo::perp(dir), decalage_bord * 0.72)),
                        dir,
                        cote: 1.0,
                        decalage_bord,
                        arete: arete_id,
                        etat: EtatMobilier::Deploye,
                        personnalise: true,
                    });
                    self.selection = Some(id);
                    self.recalculer_effets();
                    self.recalculer_parcours();
                    self.sale_mobilier = true;
                }
            }
        }
    }

    /// Applique une action sur l'élément de mobilier sélectionné.
    pub fn action_selection(&mut self, action: &str) {
        let Some(id) = self.selection else { return };
        let Some(pos_idx) = self.mobilier.iter().position(|e| e.id == id) else {
            return;
        };
        let deplacable = self
            .catalogue
            .modele(self.mobilier[pos_idx].genre)
            .deplacable;
        match action {
            "deployer" if deplacable => self.mobilier[pos_idx].etat = EtatMobilier::Deploye,
            "degager" if deplacable => self.mobilier[pos_idx].etat = EtatMobilier::Degage,
            "remettre" if deplacable => self.mobilier[pos_idx].etat = EtatMobilier::Intact,
            "supprimer" if self.mobilier[pos_idx].personnalise => {
                self.mobilier.remove(pos_idx);
                self.selection = None;
            }
            _ => return,
        }
        self.recalculer_effets();
        self.recalculer_parcours();
        self.sale_mobilier = true;
    }

    pub fn deselectionner(&mut self) {
        if self.selection.take().is_some() {
            self.sale_mobilier = true;
            self.version_ui += 1;
        }
    }

    pub fn nom_etape(&self, idx: usize) -> String {
        let Some(&nid) = self.etapes.get(idx) else {
            return String::new();
        };
        let nd = &self.graphe.noeuds[nid as usize];
        if let Some(nom) = &nd.nom {
            return nom.clone();
        }
        // Nomme le carrefour d'après la rue principale qui y passe.
        if let Some(&(_, eid)) = self.graphe.adjacence[nid as usize].first() {
            return format!("Carrefour {}", self.graphe.aretes[eid as usize].nom);
        }
        format!("Point {}", nid + 1)
    }

    pub fn element_selectionne(&self) -> Option<&ElementMobilier> {
        let id = self.selection?;
        self.mobilier.iter().find(|e| e.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editeur_test() -> (Carte, Editeur) {
        let c = Carte::depuis_binaire(crate::CARTE).unwrap();
        let cat = CatalogueMobilier::depuis_binaire(crate::MOBILIER).unwrap();
        let ed = Editeur::new(&c, cat);
        (c, ed)
    }

    #[test]
    fn parcours_preset_et_edition() {
        let (c, mut ed) = editeur_test();
        assert_eq!(ed.etapes.len(), 3);
        assert!(ed.parcours.valide);
        assert_eq!(ed.nom_etape(0), "Place de la République");
        assert_eq!(ed.nom_etape(2), "Place de la Nation");

        ed.inverser_parcours();
        assert_eq!(ed.nom_etape(0), "Place de la Nation");

        ed.retirer_etape(1);
        assert_eq!(ed.etapes.len(), 2);
        assert!(ed.parcours.valide);

        ed.charger_preset(&c, "bas_concorde");
        assert_eq!(ed.nom_etape(0), "Place de la Bastille");
        assert_eq!(ed.nom_etape(2), "Place de la Concorde");
    }

    #[test]
    fn deployer_barriere_met_a_jour_obstacles_et_parcours() {
        let (_, mut ed) = editeur_test();
        // Trouve une barrière sur une arête du parcours ou de la carte et la déploie.
        let id = ed
            .mobilier
            .iter()
            .find(|e| e.genre == GenreMobilier::Barriere)
            .unwrap()
            .id;
        ed.selection = Some(id);
        let ar = ed.element_selectionne().unwrap().arete as usize;
        let obs_avant = ed.obstacles_aretes[ar];
        ed.action_selection("deployer");
        assert_eq!(ed.obstacles_aretes[ar], obs_avant + 1);
        assert_eq!(
            ed.element_selectionne().unwrap().etat,
            EtatMobilier::Deploye
        );
        ed.action_selection("remettre");
        assert_eq!(ed.obstacles_aretes[ar], obs_avant);
    }
}
