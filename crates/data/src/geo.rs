//! Petite géométrie 2D partagée (build et jeu). Uniquement `+ - * / sqrt` : résultats
//! identiques sur toutes les plateformes, donc utilisable par la simulation.

pub type V2 = [f32; 2];

#[inline]
pub fn sub(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}
#[inline]
pub fn add(a: V2, b: V2) -> V2 {
    [a[0] + b[0], a[1] + b[1]]
}
#[inline]
pub fn mul(a: V2, k: f32) -> V2 {
    [a[0] * k, a[1] * k]
}
#[inline]
pub fn dot(a: V2, b: V2) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
#[inline]
pub fn cross(a: V2, b: V2) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}
#[inline]
pub fn len(a: V2) -> f32 {
    dot(a, a).sqrt()
}
#[inline]
pub fn norm(a: V2) -> V2 {
    let l = len(a);
    if l > 1e-9 {
        mul(a, 1.0 / l)
    } else {
        [1.0, 0.0]
    }
}
/// Perpendiculaire à gauche.
#[inline]
pub fn perp(a: V2) -> V2 {
    [-a[1], a[0]]
}

/// Distance d'un point à un segment, et paramètre `t` du point le plus proche.
pub fn dist_segment(p: V2, a: V2, b: V2) -> (f32, f32) {
    let ab = sub(b, a);
    let l2 = dot(ab, ab);
    let t = if l2 > 0.0 {
        (dot(sub(p, a), ab) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (len(sub(p, add(a, mul(ab, t)))), t)
}

/// Distance d'un point à une polyligne.
pub fn dist_polyligne(p: V2, pts: &[V2]) -> f32 {
    pts.windows(2)
        .map(|s| dist_segment(p, s[0], s[1]).0)
        .fold(f32::MAX, f32::min)
}

/// Intersection entre deux segments `[a, b]` et `[c, d]`.
/// Renvoie `(t_ab, u_cd, point)` avec `t_ab, u_cd` dans `[0, 1]` si les segments se croisent.
pub fn inter_segments(a: V2, b: V2, c: V2, d: V2) -> Option<(f32, f32, V2)> {
    let ab = sub(b, a);
    let cd = sub(d, c);
    let denom = cross(ab, cd);
    if denom.abs() < 1e-5 {
        return None;
    }
    let ac = sub(c, a);
    let t = cross(ac, cd) / denom;
    let u = cross(ac, ab) / denom;
    let eps = 1e-4;
    if (-eps..=1.0 + eps).contains(&t) && (-eps..=1.0 + eps).contains(&u) {
        let t = t.clamp(0.0, 1.0);
        let u = u.clamp(0.0, 1.0);
        Some((t, u, add(a, mul(ab, t))))
    } else {
        None
    }
}

/// Décale une polyligne de `d` mètres vers sa gauche (d < 0 : vers la droite), jonctions en onglet.
pub fn decaler(pts: &[V2], d: f32) -> Vec<V2> {
    let n = pts.len();
    (0..n)
        .map(|i| {
            let n0 = if i > 0 {
                perp(norm(sub(pts[i], pts[i - 1])))
            } else {
                perp(norm(sub(pts[1], pts[0])))
            };
            let n1 = if i + 1 < n {
                perp(norm(sub(pts[i + 1], pts[i])))
            } else {
                n0
            };
            let m = norm(add(n0, n1));
            let k = dot(m, n0).max(0.5); // limite d'onglet
            add(pts[i], mul(m, d / k))
        })
        .collect()
}

/// Polygone convexe ? (sommets dans un sens ou dans l'autre)
pub fn est_convexe(pts: &[V2]) -> bool {
    let n = pts.len();
    if n < 3 {
        return false;
    }
    let mut signe = 0.0f32;
    for i in 0..n {
        let c = cross(
            sub(pts[(i + 1) % n], pts[i]),
            sub(pts[(i + 2) % n], pts[(i + 1) % n]),
        );
        if c.abs() < 1e-6 {
            continue;
        }
        if signe == 0.0 {
            signe = c.signum();
        } else if c.signum() != signe {
            return false;
        }
    }
    true
}

/// Point dans un polygone convexe ?
pub fn dans_convexe(p: V2, pts: &[V2]) -> bool {
    let n = pts.len();
    let mut signe = 0.0f32;
    for i in 0..n {
        let c = cross(sub(pts[(i + 1) % n], pts[i]), sub(p, pts[i]));
        if c == 0.0 {
            continue;
        }
        if signe == 0.0 {
            signe = c.signum();
        } else if c.signum() != signe {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_et_decalage() {
        let pts = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]];
        assert_eq!(dist_polyligne([5.0, 3.0], &pts), 3.0);
        let g = decaler(&pts, 2.0);
        assert!((g[0][1] - 2.0).abs() < 1e-5);
        assert!((g[1][0] - 8.0).abs() < 1e-5 && (g[1][1] - 2.0).abs() < 1e-5);
    }

    #[test]
    fn convexite() {
        let carre = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        assert!(est_convexe(&carre));
        assert!(dans_convexe([0.5, 0.5], &carre));
        assert!(!dans_convexe([1.5, 0.5], &carre));
        assert!(!est_convexe(&[
            [0.0, 0.0],
            [2.0, 0.0],
            [1.0, 0.2],
            [1.0, 2.0]
        ]));
    }
}

/// Sinus et cosinus déterministes (polynômes, uniquement `+ - * /`), précision ~1e-6.
/// À utiliser partout où le résultat doit être identique sur toutes les plateformes.
pub fn sin_cos(x: f32) -> (f32, f32) {
    use core::f32::consts::{FRAC_PI_2, PI, TAU};
    // Réduction dans [-π, π].
    let mut a = x - TAU * ((x + PI) / TAU).floor();
    // Réduction dans [-π/2, π/2] : sin(π - a) = sin(a), cos(π - a) = -cos(a).
    let mut signe_cos = 1.0;
    if a > FRAC_PI_2 {
        a = PI - a;
        signe_cos = -1.0;
    } else if a < -FRAC_PI_2 {
        a = -PI - a;
        signe_cos = -1.0;
    }
    let a2 = a * a;
    let s = a
        * (1.0
            + a2 * (-1.0 / 6.0
                + a2 * (1.0 / 120.0 + a2 * (-1.0 / 5040.0 + a2 * (1.0 / 362_880.0)))));
    let c = 1.0
        + a2 * (-0.5
            + a2 * (1.0 / 24.0
                + a2 * (-1.0 / 720.0 + a2 * (1.0 / 40_320.0 + a2 * (-1.0 / 3_628_800.0)))));
    (s, c * signe_cos)
}

#[cfg(test)]
mod tests_trigo {
    #[test]
    fn sin_cos_precis() {
        for i in -400..400 {
            let x = i as f32 * 0.05;
            let (s, c) = super::sin_cos(x);
            assert!((s - x.sin()).abs() < 2e-5, "sin({x})");
            assert!((c - x.cos()).abs() < 2e-5, "cos({x})");
        }
    }
}
