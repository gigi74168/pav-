//! Grille de hachage spatiale déterministe (tri par comptage, zéro allocation par tick).
//! Fonctionne sur n'importe quelles coordonnées monde (positives ou négatives) en mémoire
//! bornée (~64 Ko pour 16 384 cases), idéale pour une ville entière de plusieurs kilomètres.

const SEAUX: usize = 16_384;
const MASQUE: usize = SEAUX - 1;

pub struct HashGrid {
    inv_cell: f32,
    start: Vec<u32>,
    cursor: Vec<u32>,
    items: Vec<u32>,
    bucket_of: Vec<u32>,
}

impl HashGrid {
    pub fn new(cell: f32, capacity: usize) -> Self {
        HashGrid {
            inv_cell: 1.0 / cell,
            start: vec![0; SEAUX + 1],
            cursor: vec![0; SEAUX],
            items: vec![0; capacity],
            bucket_of: vec![0; capacity],
        }
    }

    #[inline]
    pub fn coords(&self, x: f32, y: f32) -> (i32, i32) {
        (
            (x * self.inv_cell).floor() as i32,
            (y * self.inv_cell).floor() as i32,
        )
    }

    #[inline]
    pub fn bucket(cx: i32, cy: i32) -> usize {
        let a = (cx as u32).wrapping_mul(73_856_093);
        let b = (cy as u32).wrapping_mul(19_349_663);
        ((a ^ b) as usize) & MASQUE
    }

    /// Reconstruit la grille en temps linéaire O(N), zéro allocation.
    pub fn rebuild(&mut self, xs: &[f32], ys: &[f32]) {
        let n = xs.len();
        debug_assert!(n <= self.items.len());
        self.start.fill(0);
        for i in 0..n {
            let (cx, cy) = self.coords(xs[i], ys[i]);
            let b = Self::bucket(cx, cy);
            self.bucket_of[i] = b as u32;
            self.start[b + 1] += 1;
        }
        for b in 1..self.start.len() {
            self.start[b] += self.start[b - 1];
        }
        self.cursor.copy_from_slice(&self.start[..SEAUX]);
        for i in 0..n {
            let b = self.bucket_of[i] as usize;
            self.items[self.cursor[b] as usize] = i as u32;
            self.cursor[b] += 1;
        }
    }

    #[inline]
    pub fn bucket_items(&self, cx: i32, cy: i32) -> &[u32] {
        let b = Self::bucket(cx, cy);
        &self.items[self.start[b] as usize..self.start[b + 1] as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordonnees_negatives_et_positives() {
        let xs = [-120.5, -119.8, 0.2, 1450.3];
        let ys = [-85.2, -84.9, 0.1, 912.7];
        let mut g = HashGrid::new(4.0, 4);
        g.rebuild(&xs, &ys);
        let (cx, cy) = g.coords(-120.5, -85.2);
        assert!(g.bucket_items(cx, cy).contains(&0));
        let (cx3, cy3) = g.coords(1450.3, 912.7);
        assert!(g.bucket_items(cx3, cy3).contains(&3));
    }
}
