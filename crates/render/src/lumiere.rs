//! Cycle jour/soir : soleil, couleurs d'ambiance, brume et éclairage nocturne selon l'heure.

#[derive(Clone, Copy, Debug)]
pub struct Lumiere {
    /// Direction vers le soleil (normalisée, z > 0).
    pub soleil: [f32; 3],
    pub couleur_soleil: [f32; 3],
    pub ambiant: [f32; 3],
    pub brume: [f32; 3],
    /// Facteur multiplicatif des ombres portées.
    pub ombre: [f32; 3],
    /// 0 = plein jour, 1 = nuit (fenêtres et vitrines allumées).
    pub nuit: f32,
}

fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn lisse(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Lumiere {
    /// Lumière à une heure donnée (heures décimales, ex. 18.5 = 18 h 30).
    pub fn a_heure(heure: f32) -> Lumiere {
        use core::f32::consts::PI;
        let t = ((heure - 6.0) / 14.5).clamp(0.0, 1.0);
        let elev = ((t * PI).sin() * 0.95).max(0.0);
        let az = t * PI;
        let (se, ce) = elev.max(0.32).sin_cos();
        let soleil = [az.cos() * ce, -az.sin() * ce, se];
        let nuit = lisse(19.6, 21.2, heure).max(lisse(7.0, 5.8, heure));
        let couchant = 1.0 - lisse(0.08, 0.58, elev);
        let jour_soleil = mix3([1.06, 0.99, 0.88], [1.08, 0.68, 0.40], couchant);
        let couleur_soleil = mix3(jour_soleil, [0.12, 0.16, 0.30], nuit);
        let ambiant = mix3(
            mix3([0.46, 0.54, 0.66], [0.48, 0.44, 0.56], couchant),
            [0.16, 0.20, 0.34],
            nuit,
        );
        let brume = mix3(
            mix3([0.78, 0.85, 0.92], [0.94, 0.76, 0.62], couchant),
            [0.06, 0.09, 0.18],
            nuit,
        );
        let ombre = mix3(
            mix3([0.62, 0.66, 0.78], [0.58, 0.56, 0.70], couchant),
            [1.0, 1.0, 1.0],
            nuit,
        );
        Lumiere {
            soleil,
            couleur_soleil,
            ambiant,
            brume,
            ombre,
            nuit,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_soleil_au_sud_et_haut() {
        let l = Lumiere::a_heure(13.25);
        assert!(l.soleil[1] < -0.0 && l.soleil[2] > 0.7);
        assert_eq!(l.nuit, 0.0);
    }

    #[test]
    fn le_soir_tombe() {
        let l = Lumiere::a_heure(19.0);
        assert!(l.soleil[0] < 0.0, "le soleil se couche à l'ouest");
        assert!(Lumiere::a_heure(22.0).nuit > 0.99);
    }
}
