//! Aperçu vu du dessus de la ville générée (outil de mise au point) : liste de polygones
//! colorés en texte, à dessiner avec n'importe quel outil (ex. scripts/apercu_ville.py).
//! usage : cargo run --release -p pave-ville --example apercu > ville.txt
use pave_data::carte::CarteSource;
use std::time::Instant;

fn main() {
    let carte = CarteSource::depuis_ron(include_str!("../../../data/carte.ron"))
        .unwrap()
        .compiler()
        .unwrap();
    let t = Instant::now();
    let v = pave_ville::Ville::generer(&carte);
    eprintln!(
        "génération : {:.1} ms — {} immeubles, {} arbres, {} sommets de sol, {} triangles de monuments, {} tuiles",
        t.elapsed().as_secs_f64() * 1000.0,
        v.immeubles.len(),
        v.arbres.len(),
        v.sol.len(),
        v.monuments.indices.len() / 3,
        v.tuiles.len()
    );
    let (lo, hi) = (v.min, v.max);
    let rgb = |c: u32| {
        let b = c.to_le_bytes();
        format!("{} {} {}", b[0], b[1], b[2])
    };
    println!("L {} {} {} {}", lo[0], lo[1], hi[0], hi[1]);
    for t in v.sol.chunks(3) {
        println!(
            "P {} {} {} {} {} {} {}",
            rgb(t[0].couleur),
            t[0].x,
            t[0].y,
            t[1].x,
            t[1].y,
            t[2].x,
            t[2].y
        );
    }
    for b in &v.immeubles {
        let (d, n) = (b.dir, [-b.dir[1], b.dir[0]]);
        let p = |sx: f32, sy: f32| {
            let x = b.pos[0] + d[0] * sx * b.demi[0] + n[0] * sy * b.demi[1];
            let y = b.pos[1] + d[1] * sx * b.demi[0] + n[1] * sy * b.demi[1];
            format!("{x} {y}")
        };
        let g = (200.0 - b.hauteur * 4.0) as u8;
        println!(
            "P {g} {g} {} {} {} {} {}",
            g.saturating_add(14),
            p(-1.0, -1.0),
            p(1.0, -1.0),
            p(1.0, 1.0),
            p(-1.0, 1.0)
        );
    }
    for a in &v.arbres {
        let r = a.rayon;
        println!(
            "P {} {} {} {} {} {} {} {} {}",
            rgb(a.couleur),
            a.pos[0] - r,
            a.pos[1],
            a.pos[0],
            a.pos[1] + r,
            a.pos[0] + r,
            a.pos[1],
            a.pos[0],
            a.pos[1] - r
        );
    }
    for e in &v.etiquettes {
        println!("T {} {} {}", e.pos[0], e.pos[1], e.nom);
    }
}
