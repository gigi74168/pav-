//! Carte du mini-Paris : format source (RON, lat/lon) et format compilé (mètres de jeu).
//!
//! Repère compilé : x vers l'est, y vers le nord, en mètres de jeu ; origine = point de
//! projection. Les angles sont précalculés en (cos, sin) au build : le jeu n'appelle jamais
//! de fonction trigonométrique sur ces données (résultats identiques partout).

use crate::ErreurDonnees;
use crate::geo::{self, V2};
use serde::{Deserialize, Serialize};

/// Forme d'une place (en mètres de jeu ; angle en degrés dans le source).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Forme {
    Cercle(f32),
    Rect {
        largeur: f32,
        hauteur: f32,
        angle: f32,
    },
}

/// Monuments et bâtiments officiels générés en low-poly par le jeu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Monument {
    ColonneJuillet,
    Marianne,
    ArcTriomphe,
    PalaisBourbon,
    HotelDeVille,
    Elysee,
    Beauvau,
    Matignon,
    Senat,
    Gare,
    Obelisque,
    ColonnesNation,
    LionDenfert,
    TourMontparnasse,
    FontaineChatelet,
}

// ---------------------------------------------------------------- format compilé

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PoseMonument {
    pub genre: Monument,
    pub pos: V2,
    /// Orientation (cos, sin).
    pub dir: V2,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub pos: V2,
    pub forme: FormeCompilee,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum FormeCompilee {
    Cercle {
        rayon: f32,
    },
    /// Rectangle centré, demi-dimensions et orientation (cos, sin).
    Rect {
        demi: V2,
        dir: V2,
    },
}

impl FormeCompilee {
    /// Le point `p` (relatif au centre) est-il dans la forme (agrandie de `marge`) ?
    pub fn contient(&self, p: V2, marge: f32) -> bool {
        match *self {
            FormeCompilee::Cercle { rayon } => geo::dot(p, p) <= (rayon + marge) * (rayon + marge),
            FormeCompilee::Rect { demi, dir } => {
                let lx = geo::dot(p, dir);
                let ly = geo::dot(p, geo::perp(dir));
                lx.abs() <= demi[0] + marge && ly.abs() <= demi[1] + marge
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Lieu {
    pub id: String,
    pub nom: String,
    pub pos: V2,
    /// 1 = grand lieu (toujours étiqueté), 2 = secondaire, 3 = simple carrefour.
    pub importance: u8,
    /// Zone sensible (pouvoir) : s'en approcher fait monter la tension.
    pub sensible: bool,
    pub place: Option<Place>,
    pub monument: Option<PoseMonument>,
    /// Orientation de la trame des rues du quartier (cos, sin), déduite des axes.
    pub trame: V2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GenreAxe {
    Rue,
    Quai,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Axe {
    pub nom: String,
    pub points: Vec<V2>,
    pub largeur: f32,
    pub arbres: bool,
    pub genre: GenreAxe,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Seine {
    pub points: Vec<V2>,
    pub largeur: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Parc {
    pub nom: String,
    pub points: Vec<V2>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Carte {
    pub min: V2,
    pub max: V2,
    pub lieux: Vec<Lieu>,
    pub axes: Vec<Axe>,
    pub seine: Seine,
    pub parcs: Vec<Parc>,
}

impl Carte {
    /// Décode la carte compilée (format binaire postcard).
    pub fn depuis_binaire(b: &[u8]) -> Result<Carte, ErreurDonnees> {
        postcard::from_bytes(b)
            .map_err(|e| ErreurDonnees(format!("carte compilée illisible : {e}")))
    }

    pub fn en_binaire(&self) -> Vec<u8> {
        postcard::to_allocvec(self).expect("sérialisation de la carte")
    }

    pub fn lieu(&self, id: &str) -> Option<&Lieu> {
        self.lieux.iter().find(|l| l.id == id)
    }
}

// ---------------------------------------------------------------- format source (RON)

#[cfg(feature = "source")]
pub use source::*;

#[cfg(feature = "source")]
mod source {
    use super::*;

    #[derive(Debug, Deserialize)]
    pub struct CarteSource {
        pub projection: Projection,
        pub lieux: Vec<LieuSource>,
        pub axes: Vec<AxeSource>,
        pub seine: SeineSource,
        pub parcs: Vec<ParcSource>,
    }

    #[derive(Debug, Deserialize, Clone, Copy)]
    pub struct Projection {
        pub lat: f64,
        pub lon: f64,
        pub echelle: f64,
    }

    impl Projection {
        /// lat/lon → mètres de jeu (équirectangulaire locale, largement assez précise sur 10 km).
        pub fn projeter(&self, lat: f64, lon: f64) -> V2 {
            let k_lon = 111_320.0 * self.lat.to_radians().cos();
            let k_lat = 110_574.0;
            [
                ((lon - self.lon) * k_lon * self.echelle) as f32,
                ((lat - self.lat) * k_lat * self.echelle) as f32,
            ]
        }
    }

    fn importance_defaut() -> u8 {
        3
    }

    #[derive(Debug, Deserialize)]
    pub struct LieuSource {
        pub id: String,
        pub nom: String,
        pub lat: f64,
        pub lon: f64,
        #[serde(default = "importance_defaut")]
        pub importance: u8,
        #[serde(default)]
        pub sensible: bool,
        #[serde(default)]
        pub place: Option<Forme>,
        #[serde(default)]
        pub monument: Option<MonumentSource>,
    }

    #[derive(Debug, Deserialize)]
    pub struct MonumentSource {
        pub genre: Monument,
        #[serde(default)]
        pub dx: f32,
        #[serde(default)]
        pub dy: f32,
        /// Degrés, sens trigonométrique depuis l'est.
        #[serde(default)]
        pub angle: f32,
    }

    #[derive(Debug, Deserialize)]
    pub enum PointSource {
        Lieu(String),
        Pt(f64, f64),
    }

    #[derive(Debug, Deserialize)]
    pub struct AxeSource {
        pub nom: String,
        pub points: Vec<PointSource>,
        pub largeur: f32,
        #[serde(default)]
        pub arbres: bool,
    }

    #[derive(Debug, Deserialize)]
    pub struct SeineSource {
        pub points: Vec<(f64, f64)>,
        pub largeur: f32,
        pub quai: f32,
    }

    #[derive(Debug, Deserialize)]
    pub struct ParcSource {
        pub nom: String,
        pub points: Vec<(f64, f64)>,
    }

    fn dir_deg(deg: f32) -> V2 {
        let r = (deg as f64).to_radians();
        [r.cos() as f32, r.sin() as f32]
    }

    fn verifier_latlon(quoi: &str, lat: f64, lon: f64) -> Result<(), ErreurDonnees> {
        if !(48.78..=48.92).contains(&lat) || !(2.20..=2.48).contains(&lon) {
            return Err(ErreurDonnees(format!(
                "{quoi} : coordonnées ({lat}, {lon}) hors de Paris (lat 48.78–48.92, lon 2.20–2.48)"
            )));
        }
        Ok(())
    }

    /// Marge autour des éléments pour les limites de la carte (m).
    const MARGE: f32 = 450.0;

    impl CarteSource {
        pub fn depuis_ron(texte: &str) -> Result<Self, ErreurDonnees> {
            ron::from_str(texte).map_err(|e| ErreurDonnees(format!("carte.ron : {e}")))
        }

        /// Valide et compile la carte (projection, quais, trames des quartiers, limites).
        pub fn compiler(&self) -> Result<Carte, ErreurDonnees> {
            let pj = self.projection;
            if !(0.1..=2.0).contains(&pj.echelle) {
                return Err(ErreurDonnees(
                    "carte.ron : échelle de projection hors de 0.1–2".into(),
                ));
            }
            let err = |m: String| Err(ErreurDonnees(format!("carte.ron : {m}")));

            // Lieux
            let mut lieux = Vec::with_capacity(self.lieux.len());
            for l in &self.lieux {
                verifier_latlon(&format!("lieu « {} »", l.id), l.lat, l.lon)?;
                if l.id.is_empty() || l.nom.is_empty() {
                    return err("un lieu n'a pas d'identifiant ou de nom".into());
                }
                if lieux.iter().any(|x: &Lieu| x.id == l.id) {
                    return err(format!("identifiant de lieu « {} » en double", l.id));
                }
                if !(1..=3).contains(&l.importance) {
                    return err(format!(
                        "lieu « {} » : importance doit valoir 1, 2 ou 3",
                        l.id
                    ));
                }
                let pos = pj.projeter(l.lat, l.lon);
                let place = match l.place {
                    None => None,
                    Some(Forme::Cercle(r)) if r > 0.0 => Some(Place {
                        pos,
                        forme: FormeCompilee::Cercle { rayon: r },
                    }),
                    Some(Forme::Rect {
                        largeur,
                        hauteur,
                        angle,
                    }) if largeur > 0.0 && hauteur > 0.0 => Some(Place {
                        pos,
                        forme: FormeCompilee::Rect {
                            demi: [largeur / 2.0, hauteur / 2.0],
                            dir: dir_deg(angle),
                        },
                    }),
                    Some(_) => {
                        return err(format!("lieu « {} » : dimensions de place invalides", l.id));
                    }
                };
                let monument = l.monument.as_ref().map(|m| PoseMonument {
                    genre: m.genre,
                    pos: geo::add(pos, [m.dx, m.dy]),
                    dir: dir_deg(m.angle),
                });
                lieux.push(Lieu {
                    id: l.id.clone(),
                    nom: l.nom.clone(),
                    pos,
                    importance: l.importance,
                    sensible: l.sensible,
                    place,
                    monument,
                    trame: [1.0, 0.0],
                });
            }

            // Axes
            let mut axes = Vec::with_capacity(self.axes.len() + 2);
            for a in &self.axes {
                if a.points.len() < 2 {
                    return err(format!("axe « {} » : il faut au moins 2 points", a.nom));
                }
                if !(4.0..=120.0).contains(&a.largeur) {
                    return err(format!(
                        "axe « {} » : largeur {} m hors de 4–120 m",
                        a.nom, a.largeur
                    ));
                }
                let mut pts = Vec::with_capacity(a.points.len());
                for p in &a.points {
                    pts.push(match p {
                        PointSource::Lieu(id) => match lieux.iter().find(|l| &l.id == id) {
                            Some(l) => l.pos,
                            None => {
                                return err(format!("axe « {} » : lieu « {id} » inconnu", a.nom));
                            }
                        },
                        PointSource::Pt(lat, lon) => {
                            verifier_latlon(&format!("axe « {} »", a.nom), *lat, *lon)?;
                            pj.projeter(*lat, *lon)
                        }
                    });
                }
                axes.push(Axe {
                    nom: a.nom.clone(),
                    points: pts,
                    largeur: a.largeur,
                    arbres: a.arbres,
                    genre: GenreAxe::Rue,
                });
            }

            // Seine et quais générés de part et d'autre.
            if self.seine.points.len() < 2 || self.seine.largeur <= 0.0 {
                return err("la Seine doit avoir au moins 2 points et une largeur".into());
            }
            for &(lat, lon) in &self.seine.points {
                verifier_latlon("Seine", lat, lon)?;
            }
            let seine_pts: Vec<V2> = self
                .seine
                .points
                .iter()
                .map(|&(a, b)| pj.projeter(a, b))
                .collect();
            let d = self.seine.largeur / 2.0 + self.seine.quai / 2.0;
            for (nom, cote) in [("Quai (rive gauche)", d), ("Quai (rive droite)", -d)] {
                let pts = geo::decaler(&seine_pts, cote);
                axes.push(Axe {
                    nom: nom.into(),
                    points: pts,
                    largeur: self.seine.quai,
                    arbres: true,
                    genre: GenreAxe::Quai,
                });
            }
            // La rive « droite » est au nord : on corrige le nom si la Seine est décrite d'ouest en est.
            let n = axes.len();
            let moy_y =
                |a: &Axe| a.points.iter().map(|p| p[1]).sum::<f32>() / a.points.len() as f32;
            if moy_y(&axes[n - 2]) > moy_y(&axes[n - 1]) {
                axes[n - 2].nom = "Quai (rive droite)".into();
                axes[n - 1].nom = "Quai (rive gauche)".into();
            }

            // Parcs
            let mut parcs = Vec::with_capacity(self.parcs.len());
            for p in &self.parcs {
                for &(lat, lon) in &p.points {
                    verifier_latlon(&format!("parc « {} »", p.nom), lat, lon)?;
                }
                let pts: Vec<V2> = p.points.iter().map(|&(a, b)| pj.projeter(a, b)).collect();
                if !geo::est_convexe(&pts) {
                    return err(format!(
                        "parc « {} » : le polygone doit être convexe",
                        p.nom
                    ));
                }
                parcs.push(Parc {
                    nom: p.nom.clone(),
                    points: pts,
                });
            }

            // Trame de chaque quartier : direction du plus long segment d'axe qui touche le lieu.
            for l in lieux.iter_mut() {
                let mut best = (0.0f32, [1.0f32, 0.0]);
                for a in axes.iter().filter(|a| a.genre == GenreAxe::Rue) {
                    for s in a.points.windows(2) {
                        let (dist, _) = geo::dist_segment(l.pos, s[0], s[1]);
                        let v = geo::sub(s[1], s[0]);
                        let lg = geo::len(v);
                        if dist < 1.0 && lg > best.0 {
                            best = (lg, geo::norm(v));
                        }
                    }
                }
                l.trame = best.1;
            }

            // Limites
            let mut min = [f32::MAX; 2];
            let mut max = [f32::MIN; 2];
            let mut etendre = |p: V2| {
                for k in 0..2 {
                    min[k] = min[k].min(p[k]);
                    max[k] = max[k].max(p[k]);
                }
            };
            lieux.iter().for_each(|l| etendre(l.pos));
            axes.iter()
                .filter(|a| a.genre == GenreAxe::Rue)
                .for_each(|a| a.points.iter().for_each(|&p| etendre(p)));
            let min = [min[0] - MARGE, min[1] - MARGE];
            let max = [max[0] + MARGE, max[1] + MARGE];

            Ok(Carte {
                min,
                max,
                lieux,
                axes,
                seine: Seine {
                    points: seine_pts,
                    largeur: self.seine.largeur,
                },
                parcs,
            })
        }
    }
}

#[cfg(all(test, feature = "source"))]
mod tests {
    use super::*;

    const CARTE: &str = include_str!("../../../data/carte.ron");

    fn carte() -> Carte {
        CarteSource::depuis_ron(CARTE).unwrap().compiler().unwrap()
    }

    #[test]
    fn la_carte_du_jeu_compile() {
        let c = carte();
        for id in [
            "republique",
            "bastille",
            "nation",
            "hotel_de_ville",
            "chatelet",
            "concorde",
            "elysee",
            "beauvau",
            "matignon",
            "assemblee",
            "senat",
            "etoile",
            "italie",
            "denfert",
            "montparnasse",
            "gare_est",
            "gare_nord",
        ] {
            assert!(c.lieu(id).is_some(), "lieu manquant : {id}");
        }
        for id in ["elysee", "beauvau", "matignon", "assemblee"] {
            assert!(
                c.lieu(id).unwrap().sensible,
                "{id} doit être une zone sensible"
            );
        }
        assert!(c.axes.iter().any(|a| a.genre == GenreAxe::Quai));
    }

    #[test]
    fn positions_relatives_coherentes_avec_paris() {
        let c = carte();
        let p = |id| c.lieu(id).unwrap().pos;
        // Ouest → est : Étoile, Concorde, Châtelet, Bastille, Nation.
        assert!(p("etoile")[0] < p("concorde")[0]);
        assert!(p("concorde")[0] < p("chatelet")[0]);
        assert!(p("chatelet")[0] < p("bastille")[0]);
        assert!(p("bastille")[0] < p("nation")[0]);
        // Nord → sud : Gare du Nord, République, Hôtel de Ville, Sénat, Denfert.
        assert!(p("gare_nord")[1] > p("republique")[1]);
        assert!(p("republique")[1] > p("hotel_de_ville")[1]);
        assert!(p("hotel_de_ville")[1] > p("senat")[1]);
        assert!(p("senat")[1] > p("denfert")[1]);
        // L'Assemblée est sur la rive gauche, la Concorde sur la rive droite.
        let seine = &c.seine.points;
        let y_seine_a = |x: f32| {
            let s = seine
                .windows(2)
                .find(|s| (s[0][0] - x) * (s[1][0] - x) <= 0.0)
                .unwrap();
            s[0][1] + (s[1][1] - s[0][1]) * (x - s[0][0]) / (s[1][0] - s[0][0])
        };
        assert!(p("assemblee")[1] < y_seine_a(p("assemblee")[0]));
        assert!(p("concorde")[1] > y_seine_a(p("concorde")[0]));
    }

    #[test]
    fn aller_retour_binaire() {
        let c = carte();
        let b = c.en_binaire();
        assert!(
            b.len() < 64 * 1024,
            "carte compilée trop grosse : {} octets",
            b.len()
        );
        assert_eq!(Carte::depuis_binaire(&b).unwrap(), c);
    }

    #[test]
    fn erreurs_claires() {
        let e = CarteSource::depuis_ron(&CARTE.replace(
            "Lieu(\"odeon\"), Lieu(\"senat\")",
            "Lieu(\"odeon\"), Lieu(\"atlantide\")",
        ))
        .unwrap()
        .compiler()
        .unwrap_err();
        assert!(e.0.contains("atlantide"), "{}", e.0);
    }
}
