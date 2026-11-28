//! Agents de foule stockés en « structure de tableaux » (SoA) : un tableau contigu par champ,
//! pour que les boucles chaudes restent dans le cache et soient vectorisables.

pub struct Crowd {
    pub x: Vec<f32>,
    pub y: Vec<f32>,
    /// Positions au tick précédent (pour l'interpolation à l'affichage).
    pub px: Vec<f32>,
    pub py: Vec<f32>,
    pub vx: Vec<f32>,
    pub vy: Vec<f32>,
    /// Groupe de l'agent (index dans la table des groupes).
    pub group: Vec<u8>,
    /// Prochain point de passage de l'agent.
    pub waypoint: Vec<u8>,
}

impl Crowd {
    pub fn with_capacity(n: usize) -> Self {
        Crowd {
            x: Vec::with_capacity(n),
            y: Vec::with_capacity(n),
            px: Vec::with_capacity(n),
            py: Vec::with_capacity(n),
            vx: Vec::with_capacity(n),
            vy: Vec::with_capacity(n),
            group: Vec::with_capacity(n),
            waypoint: Vec::with_capacity(n),
        }
    }

    pub fn push(&mut self, x: f32, y: f32, group: u8, waypoint: u8) {
        self.x.push(x);
        self.y.push(y);
        self.px.push(x);
        self.py.push(y);
        self.vx.push(0.0);
        self.vy.push(0.0);
        self.group.push(group);
        self.waypoint.push(waypoint);
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.x.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.x.is_empty()
    }
}
