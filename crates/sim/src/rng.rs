//! Générateur pseudo-aléatoire PCG32 (PCG-XSH-RR 64/32, O'Neill 2014).
//! Petit, rapide, sans dépendance, identique sur toutes les plateformes.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pcg32 {
    state: u64,
    inc: u64,
}

const MULT: u64 = 6364136223846793005;

impl Pcg32 {
    /// Crée un générateur à partir d'une graine et d'un numéro de flux.
    /// Deux flux différents avec la même graine donnent des suites indépendantes.
    pub fn new(seed: u64, stream: u64) -> Self {
        let mut r = Pcg32 {
            state: 0,
            inc: (stream << 1) | 1,
        };
        r.next_u32();
        r.state = r.state.wrapping_add(seed);
        r.next_u32();
        r
    }

    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.state = old.wrapping_mul(MULT).wrapping_add(self.inc);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        let rot = (old >> 59) as u32;
        xorshifted.rotate_right(rot)
    }

    /// Flottant uniforme dans `[0, 1)`, exact (24 bits de mantisse).
    #[inline]
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 * (1.0 / 16_777_216.0)
    }

    /// Flottant uniforme dans `[a, b)`.
    #[inline]
    pub fn range_f32(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next_f32()
    }

    /// Entier uniforme dans `[0, n)` (méthode de Lemire, sans biais).
    pub fn below(&mut self, n: u32) -> u32 {
        assert!(n > 0);
        let mut m = self.next_u32() as u64 * n as u64;
        let mut low = m as u32;
        if low < n {
            let t = n.wrapping_neg() % n;
            while low < t {
                m = self.next_u32() as u64 * n as u64;
                low = m as u32;
            }
        }
        (m >> 32) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vecteurs de référence de l'implémentation C officielle (pcg32-demo, graine 42, flux 54).
    #[test]
    fn vecteurs_de_reference() {
        let mut r = Pcg32::new(42, 54);
        let attendu = [
            0xa15c02b7, 0x7b47f409, 0xba1d3330, 0x83d2f293, 0xbfa4784b, 0xcbed606e,
        ];
        for a in attendu {
            assert_eq!(r.next_u32(), a);
        }
    }

    #[test]
    fn bornes() {
        let mut r = Pcg32::new(1, 1);
        for _ in 0..10_000 {
            let f = r.next_f32();
            assert!((0.0..1.0).contains(&f));
            assert!(r.below(7) < 7);
        }
    }
}
