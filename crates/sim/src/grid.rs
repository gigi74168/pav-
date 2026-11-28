//! Grille spatiale uniforme reconstruite à chaque tick par tri par comptage.
//! Mémoire contiguë, zéro allocation après la création, ordre déterministe.

pub struct Grid {
    pub cell: f32,
    inv_cell: f32,
    pub cols: u32,
    pub rows: u32,
    /// `start[c]..start[c+1]` = indices dans `items` des agents de la case `c`.
    start: Vec<u32>,
    cursor: Vec<u32>,
    items: Vec<u32>,
    cell_of: Vec<u32>,
}

impl Grid {
    pub fn new(width: f32, height: f32, cell: f32, capacity: usize) -> Self {
        let cols = ((width / cell) as u32).max(1) + 1;
        let rows = ((height / cell) as u32).max(1) + 1;
        let n = (cols * rows) as usize;
        Grid {
            cell,
            inv_cell: 1.0 / cell,
            cols,
            rows,
            start: vec![0; n + 1],
            cursor: vec![0; n],
            items: vec![0; capacity],
            cell_of: vec![0; capacity],
        }
    }

    #[inline]
    pub fn cell_coords(&self, x: f32, y: f32) -> (u32, u32) {
        let cx = ((x * self.inv_cell) as i32).clamp(0, self.cols as i32 - 1) as u32;
        let cy = ((y * self.inv_cell) as i32).clamp(0, self.rows as i32 - 1) as u32;
        (cx, cy)
    }

    /// Reconstruit la grille à partir des positions (même longueur pour `xs` et `ys`).
    pub fn rebuild(&mut self, xs: &[f32], ys: &[f32]) {
        let n = xs.len();
        debug_assert!(n <= self.items.len());
        self.start.fill(0);
        for i in 0..n {
            let (cx, cy) = self.cell_coords(xs[i], ys[i]);
            let c = cy * self.cols + cx;
            self.cell_of[i] = c;
            self.start[c as usize + 1] += 1;
        }
        for c in 1..self.start.len() {
            self.start[c] += self.start[c - 1];
        }
        let cells = self.cursor.len();
        self.cursor.copy_from_slice(&self.start[..cells]);
        for i in 0..n {
            let c = self.cell_of[i] as usize;
            self.items[self.cursor[c] as usize] = i as u32;
            self.cursor[c] += 1;
        }
    }

    /// Agents contenus dans la case `(cx, cy)`.
    #[inline]
    pub fn cell_items(&self, cx: u32, cy: u32) -> &[u32] {
        let c = (cy * self.cols + cx) as usize;
        &self.items[self.start[c] as usize..self.start[c + 1] as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_agent_est_dans_sa_case() {
        let xs = [0.5, 3.1, 3.2, 9.9];
        let ys = [0.5, 0.2, 0.3, 9.9];
        let mut g = Grid::new(10.0, 10.0, 2.0, 4);
        g.rebuild(&xs, &ys);
        assert_eq!(g.cell_items(0, 0), &[0]);
        assert_eq!(g.cell_items(1, 0), &[1, 2]);
        let (cx, cy) = g.cell_coords(9.9, 9.9);
        assert_eq!(g.cell_items(cx, cy), &[3]);
    }
}
