//! Monde de simulation de l'étape 1 : une foule en boucle sur un « boulevard » rectangulaire,
//! avec quatre groupes qui se croisent. Sert de base aux benchmarks et au test de déterminisme ;
//! le vrai graphe des rues et les champs de flux arrivent aux étapes 3 et 4.

use crate::DT;
use crate::crowd::Crowd;
use crate::grid::Grid;
use crate::hash::Fnv64;
use crate::rng::Pcg32;

/// Paramètres de création du monde.
#[derive(Clone, Debug)]
pub struct WorldParams {
    pub seed: u64,
    pub agents: u32,
    pub width: f32,
    pub height: f32,
}

impl Default for WorldParams {
    fn default() -> Self {
        WorldParams {
            seed: 1,
            agents: 5_000,
            width: 400.0,
            height: 250.0,
        }
    }
}

/// Nombre de groupes de la scène de test.
pub const GROUPS: usize = 4;
const GROUP_SPEED: [f32; GROUPS] = [1.1, 1.4, 1.25, 1.6];
/// Sens de parcours de la boucle : +1 horaire, -1 anti-horaire.
const GROUP_DIR: [i8; GROUPS] = [1, -1, 1, -1];

const WAYPOINTS: [(f32, f32); 8] = [
    (40.0, 40.0),
    (200.0, 30.0),
    (360.0, 40.0),
    (370.0, 125.0),
    (360.0, 210.0),
    (200.0, 220.0),
    (40.0, 210.0),
    (30.0, 125.0),
];

/// Rayon de l'espace personnel (m).
const PERSONAL: f32 = 0.9;
const PERSONAL2: f32 = PERSONAL * PERSONAL;
/// Distance à laquelle un point de passage est considéré comme atteint (m).
const ARRIVE2: f32 = 12.0 * 12.0;
/// Nombre max de voisins pris en compte (borne le coût dans les foules très denses).
const MAX_NEIGHBORS: u32 = 10;
const STEER: f32 = 0.15;
const SEPARATION: f32 = 1.6;
const MAX_SPEED: f32 = 2.2;
const SPAWN_SPREAD: f32 = 9.0;

pub struct World {
    tick: u32,
    params: WorldParams,
    crowd: Crowd,
    grid: Grid,
    #[allow(dead_code)]
    rng: Pcg32,
}

impl World {
    pub fn new(params: WorldParams) -> Self {
        let n = params.agents as usize;
        let mut rng = Pcg32::new(params.seed, 0x7061_7665); // flux « pave »
        let mut crowd = Crowd::with_capacity(n);
        // Chaque groupe est réparti tout le long de la boucle (les groupes de sens opposés
        // se croisent partout : cas de stress pour la séparation et la grille).
        for i in 0..n {
            let g = (i * GROUPS / n.max(1)) as u8;
            let k = rng.below(WAYPOINTS.len() as u32) as usize;
            let (a, b) = (WAYPOINTS[k], WAYPOINTS[(k + 1) % WAYPOINTS.len()]);
            let t = rng.next_f32();
            let x = a.0 + (b.0 - a.0) * t + rng.range_f32(-SPAWN_SPREAD, SPAWN_SPREAD);
            let y = a.1 + (b.1 - a.1) * t + rng.range_f32(-SPAWN_SPREAD, SPAWN_SPREAD);
            // Prochain point : vers b en sens horaire, vers a en sens anti-horaire.
            let wp = if GROUP_DIR[g as usize] > 0 {
                (k + 1) % WAYPOINTS.len()
            } else {
                k
            };
            crowd.push(
                x.clamp(0.0, params.width),
                y.clamp(0.0, params.height),
                g,
                wp as u8,
            );
        }
        let grid = Grid::new(params.width, params.height, 2.0, n);
        World {
            tick: 0,
            params,
            crowd,
            grid,
            rng,
        }
    }

    pub fn tick(&self) -> u32 {
        self.tick
    }
    pub fn params(&self) -> &WorldParams {
        &self.params
    }
    pub fn crowd(&self) -> &Crowd {
        &self.crowd
    }
    pub fn waypoints(&self) -> &'static [(f32, f32)] {
        &WAYPOINTS
    }

    /// Avance la simulation d'un tick ([`crate::DT`] secondes). Aucune allocation.
    pub fn step(&mut self) {
        let c = &mut self.crowd;
        let n = c.len();
        self.grid.rebuild(&c.x, &c.y);
        let grid = &self.grid;

        // Passe 1 : nouvelles vitesses (lit les positions, n'écrit que les vitesses).
        for i in 0..n {
            let (x, y) = (c.x[i], c.y[i]);
            let g = c.group[i] as usize;
            let mut wp = c.waypoint[i];
            let (tx, ty) = WAYPOINTS[wp as usize];
            let (dx, dy) = (tx - x, ty - y);
            let d2 = dx * dx + dy * dy;
            if d2 < ARRIVE2 {
                wp = next_waypoint(wp, g as u8);
                c.waypoint[i] = wp;
            }
            let d = d2.sqrt().max(1e-3);
            let speed = GROUP_SPEED[g];
            let (wx, wy) = (dx / d * speed, dy / d * speed);

            // Séparation avec les voisins proches (cases 3×3 autour de l'agent).
            let (sx, sy) = separation(grid, &c.x, &c.y, i, x, y);

            let mut vx = c.vx[i] + (wx - c.vx[i]) * STEER + sx * SEPARATION;
            let mut vy = c.vy[i] + (wy - c.vy[i]) * STEER + sy * SEPARATION;
            let v2 = vx * vx + vy * vy;
            if v2 > MAX_SPEED * MAX_SPEED {
                let k = MAX_SPEED / v2.sqrt();
                vx *= k;
                vy *= k;
            }
            c.vx[i] = vx;
            c.vy[i] = vy;
        }

        // Passe 2 : intégration des positions.
        let (w, h) = (self.params.width, self.params.height);
        for i in 0..n {
            c.px[i] = c.x[i];
            c.py[i] = c.y[i];
            c.x[i] = (c.x[i] + c.vx[i] * DT).clamp(0.0, w);
            c.y[i] = (c.y[i] + c.vy[i] * DT).clamp(0.0, h);
        }
        self.tick += 1;
    }

    /// Empreinte de l'état complet : identique au bit près sur toutes les plateformes.
    pub fn state_hash(&self) -> u64 {
        let c = &self.crowd;
        let mut h = Fnv64::default();
        h.u32(self.tick);
        h.f32s(&c.x);
        h.f32s(&c.y);
        h.f32s(&c.vx);
        h.f32s(&c.vy);
        for &w in &c.waypoint {
            h.u32(w as u32);
        }
        h.finish()
    }
}

#[inline]
fn next_waypoint(wp: u8, g: u8) -> u8 {
    let len = WAYPOINTS.len() as i32;
    ((wp as i32 + GROUP_DIR[g as usize] as i32).rem_euclid(len)) as u8
}

#[inline]
fn separation(grid: &Grid, xs: &[f32], ys: &[f32], i: usize, x: f32, y: f32) -> (f32, f32) {
    let (cx, cy) = grid.cell_coords(x, y);
    let (mut sx, mut sy) = (0.0f32, 0.0f32);
    let mut count = 0;
    let y0 = cy.saturating_sub(1);
    let y1 = (cy + 1).min(grid.rows - 1);
    let x0 = cx.saturating_sub(1);
    let x1 = (cx + 1).min(grid.cols - 1);
    for gy in y0..=y1 {
        for gx in x0..=x1 {
            for &j in grid.cell_items(gx, gy) {
                let j = j as usize;
                if j == i {
                    continue;
                }
                let (ddx, ddy) = (x - xs[j], y - ys[j]);
                let dd2 = ddx * ddx + ddy * ddy;
                if dd2 < PERSONAL2 && dd2 > 1e-8 {
                    let dd = dd2.sqrt();
                    let f = (PERSONAL - dd) / dd;
                    sx += ddx * f;
                    sy += ddy * f;
                    count += 1;
                    if count >= MAX_NEIGHBORS {
                        return (sx, sy);
                    }
                }
            }
        }
    }
    (sx, sy)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(seed: u64, agents: u32, ticks: u32) -> World {
        let mut w = World::new(WorldParams {
            seed,
            agents,
            ..Default::default()
        });
        for _ in 0..ticks {
            w.step();
        }
        w
    }

    #[test]
    fn meme_graine_meme_partie() {
        assert_eq!(
            run(7, 2000, 300).state_hash(),
            run(7, 2000, 300).state_hash()
        );
    }

    #[test]
    fn graine_differente_partie_differente() {
        assert_ne!(run(7, 500, 50).state_hash(), run(8, 500, 50).state_hash());
    }

    /// Empreinte de référence. Elle doit être identique en natif et en wasm (vérifié en CI).
    /// Si tu modifies volontairement la simulation, mets à jour cette valeur ET
    /// `scripts/golden.txt` (voir README, section « Déterminisme »).
    #[test]
    fn golden() {
        let h = run(12345, 1000, 200).state_hash();
        assert_eq!(
            format!("{h:016x}"),
            include_str!("../../../scripts/golden.txt").trim()
        );
    }

    #[test]
    fn aucune_allocation_pendant_step() {
        let mut w = World::new(WorldParams {
            agents: 3000,
            ..Default::default()
        });
        let caps = |w: &World| {
            (
                w.crowd.x.capacity(),
                w.crowd.vx.capacity(),
                w.crowd.px.capacity(),
            )
        };
        let avant = caps(&w);
        for _ in 0..100 {
            w.step();
        }
        assert_eq!(avant, caps(&w));
    }

    #[test]
    fn les_agents_restent_dans_le_monde() {
        let w = run(3, 2000, 400);
        let c = w.crowd();
        for i in 0..c.len() {
            assert!((0.0..=400.0).contains(&c.x[i]) && (0.0..=250.0).contains(&c.y[i]));
            assert!(c.x[i].is_finite() && c.vx[i].is_finite());
        }
    }

    #[test]
    fn la_foule_avance() {
        let w0 = World::new(WorldParams {
            agents: 1000,
            ..Default::default()
        });
        let w1 = run(1, 1000, 200);
        let moved = (0..1000)
            .filter(|&i| (w0.crowd().x[i] - w1.crowd().x[i]).abs() > 5.0)
            .count();
        assert!(moved > 500, "seulement {moved} agents ont bougé");
    }
}
