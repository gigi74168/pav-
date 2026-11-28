//! Champs de flux sur le graphe des rues, avec cache par destination et recalcul étalé.
//!
//! Pour une destination `cible` (nœud du graphe), un [`ChampFlux`] indique depuis n'importe
//! quel carrefour `u` la distance pondérée jusqu'à `cible` et l'arête suivante à emprunter.
//! Tous les tampons sont pré-alloués : zéro allocation pendant `step()`.

use pave_data::graphe::Graphe;

/// Nombre maximal de destinations simultanément en cache (largement suffisant pour les étapes + fuites).
const CAPACITE_CACHE: usize = 16;

/// Champ de flux pour une destination donnée.
pub struct ChampFlux {
    pub cible: u16,
    /// Version des coûts d'arêtes lors du dernier calcul.
    pub generation: u32,
    /// Distance pondérée de chaque nœud jusqu'à `cible` (`f32::INFINITY` si inaccessible).
    pub dist: Vec<f32>,
    /// Prochain nœud vers `cible` (`u16::MAX` si arrivé ou inaccessible).
    pub suivant: Vec<u16>,
    /// Arête reliant `u` à `suivant[u]` (`u16::MAX` si aucune).
    pub arete_suiv: Vec<u16>,
}

impl ChampFlux {
    fn vide(nb_noeuds: usize) -> Self {
        ChampFlux {
            cible: u16::MAX,
            generation: 0,
            dist: vec![f32::INFINITY; nb_noeuds],
            suivant: vec![u16::MAX; nb_noeuds],
            arete_suiv: vec![u16::MAX; nb_noeuds],
        }
    }

    /// Recalcule le champ depuis `cible` vers tous les nœuds (Dijkstra déterministe, zéro alloc).
    fn calculer(
        &mut self,
        graphe: &Graphe,
        cible: u16,
        couts_aretes: &[f32],
        generation: u32,
        visite: &mut [bool],
    ) {
        let n = graphe.noeuds.len();
        self.cible = cible;
        self.generation = generation;
        self.dist.fill(f32::INFINITY);
        self.suivant.fill(u16::MAX);
        self.arete_suiv.fill(u16::MAX);
        visite.fill(false);

        if cible as usize >= n {
            return;
        }
        self.dist[cible as usize] = 0.0;

        for _ in 0..n {
            let mut u = usize::MAX;
            let mut best = f32::INFINITY;
            for (i, &v) in visite.iter().enumerate().take(n) {
                if !v && self.dist[i] < best {
                    best = self.dist[i];
                    u = i;
                }
            }
            if u == usize::MAX {
                break;
            }
            visite[u] = true;
            for &(v, eid) in &graphe.adjacence[u] {
                if visite[v as usize] {
                    continue;
                }
                let malus = couts_aretes.get(eid as usize).copied().unwrap_or(1.0);
                if malus <= 0.0 {
                    continue;
                }
                let e = &graphe.aretes[eid as usize];
                let confort = if e.largeur >= 28.0 {
                    0.92
                } else if e.goulet {
                    1.15
                } else {
                    1.0
                };
                let nd = best + e.longueur * confort * malus;
                if nd < self.dist[v as usize] {
                    self.dist[v as usize] = nd;
                    self.suivant[v as usize] = u as u16;
                    self.arete_suiv[v as usize] = eid;
                }
            }
        }
    }
}

/// Cache de champs de flux avec recalcul étalé (au plus un champ recalculé par tick).
pub struct CacheFlux {
    champs: Vec<ChampFlux>,
    nb_actifs: usize,
    generation: u32,
    curseur_recalcul: usize,
    visite_scratch: Vec<bool>,
}

impl CacheFlux {
    pub fn new(graphe: &Graphe) -> Self {
        let n = graphe.noeuds.len();
        let mut champs = Vec::with_capacity(CAPACITE_CACHE);
        for _ in 0..CAPACITE_CACHE {
            champs.push(ChampFlux::vide(n));
        }
        CacheFlux {
            champs,
            nb_actifs: 0,
            generation: 1,
            curseur_recalcul: 0,
            visite_scratch: vec![false; n],
        }
    }

    /// Signale que les coûts/obstacles d'arêtes ont changé : les champs en cache seront
    /// recalculés de façon étalée (1 par tick) sans pic CPU ni allocation.
    pub fn invalider(&mut self) {
        self.generation = self.generation.wrapping_add(1).max(1);
    }

    /// Prépare immédiatement un ensemble de destinations (hors boucle, ex. au changement de parcours).
    pub fn preparer(&mut self, graphe: &Graphe, cibles: &[u16], couts_aretes: &[f32]) {
        for &c in cibles {
            self.obtenir_ou_creer(graphe, c, couts_aretes);
        }
    }

    /// Assure qu'une destination existe dans le cache et renvoie son indice.
    pub fn obtenir_ou_creer(&mut self, graphe: &Graphe, cible: u16, couts_aretes: &[f32]) -> usize {
        for i in 0..self.nb_actifs {
            if self.champs[i].cible == cible {
                if self.champs[i].generation != self.generation {
                    self.champs[i].calculer(
                        graphe,
                        cible,
                        couts_aretes,
                        self.generation,
                        &mut self.visite_scratch,
                    );
                }
                return i;
            }
        }
        let slot = if self.nb_actifs < CAPACITE_CACHE {
            let s = self.nb_actifs;
            self.nb_actifs += 1;
            s
        } else {
            let s = self.curseur_recalcul % CAPACITE_CACHE;
            self.curseur_recalcul = self.curseur_recalcul.wrapping_add(1);
            s
        };
        self.champs[slot].calculer(
            graphe,
            cible,
            couts_aretes,
            self.generation,
            &mut self.visite_scratch,
        );
        slot
    }

    /// Recalcul étalé : met à jour au plus `budget` champs périmés sur ce tick (zéro allocation).
    pub fn rafraichir_etale(&mut self, graphe: &Graphe, couts_aretes: &[f32], budget: usize) {
        if self.nb_actifs == 0 || budget == 0 {
            return;
        }
        let mut faits = 0;
        for _ in 0..self.nb_actifs {
            let idx = self.curseur_recalcul % self.nb_actifs;
            self.curseur_recalcul = (self.curseur_recalcul + 1) % self.nb_actifs;
            if self.champs[idx].generation != self.generation {
                let cible = self.champs[idx].cible;
                self.champs[idx].calculer(
                    graphe,
                    cible,
                    couts_aretes,
                    self.generation,
                    &mut self.visite_scratch,
                );
                faits += 1;
                if faits >= budget {
                    break;
                }
            }
        }
    }

    #[inline]
    pub fn par_cible(&self, cible: u16) -> Option<&ChampFlux> {
        self.champs[..self.nb_actifs]
            .iter()
            .find(|c| c.cible == cible)
    }

    #[inline]
    pub fn get(&self, idx: usize) -> &ChampFlux {
        &self.champs[idx]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pave_data::carte::CarteSource;

    #[test]
    fn champ_flux_route_et_recalcul_etale() {
        let carte = CarteSource::depuis_ron(include_str!("../../../data/carte.ron"))
            .unwrap()
            .compiler()
            .unwrap();
        let g = Graphe::depuis_carte(&carte);
        let rep = g.noeud_du_lieu(&carte, "republique").unwrap();
        let nat = g.noeud_du_lieu(&carte, "nation").unwrap();
        let couts = vec![1.0; g.aretes.len()];
        let mut cache = CacheFlux::new(&g);
        let idx = cache.obtenir_ou_creer(&g, nat, &couts);
        let champ = cache.get(idx);
        assert!(champ.dist[rep as usize].is_finite());
        assert_ne!(champ.suivant[rep as usize], u16::MAX);

        // Invalidation puis recalcul étalé (1 champ par tick).
        cache.invalider();
        assert_ne!(cache.get(idx).generation, cache.generation);
        cache.rafraichir_etale(&g, &couts, 1);
        assert_eq!(cache.get(idx).generation, cache.generation);
    }
}
