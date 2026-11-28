# Pavé — résumé du projet (passation)

## Le jeu
Jeu de stratégie/simulation de manifestation dans un mini-Paris haussmannien stylisé, vue inclinée 2.5D,
100 % navigateur, interface en français, ton neutre avec humour. Modes prévus : Solo (choix du camp),
Duel même écran, Spectateur IA contre IA. 4 difficultés. Opinion publique et médias au cœur du jeu.
Cahier des charges complet : voir l'historique de la conversation d'origine et les issues #3 à #12.

## Priorités
1. Performance/portabilité (vieux PC, mobiles, Safari) 2. Tout en Rust → WebAssembly, JS = colle minimale
3. Beau (style « maquette ») 4. Facile à lancer (lien GitHub Pages ou lanceur local).

## Choix techniques faits (et mesurés)
- **Rendu WebGL2 direct via `web-sys`** (pas wgpu) : prototype identique ≈ 16 Ko brotli contre ≈ 533 Ko,
  ~4× moins de CPU par image.
- **Simulation déterministe** : 20 ticks/s fixes, PRNG PCG32 maison, `f32` limités à `+ - * / sqrt`,
  sin/cos polynomiaux maison (`pave_data::geo::sin_cos`). La CI vérifie natif = wasm au bit près
  (`scripts/golden.txt` pour la sim, `scripts/golden-ville.txt` pour la ville).
- **Données en RON** (`data/`), validées et compilées en binaire postcard au build (pas de parseur RON dans le wasm).
- Durées de partie : 5 / 15 / 25 min (`data/parties.ron`).
- Licence MIT OR Apache-2.0. Toolchain Rust 1.97.0 fixée.

## Structure (workspace Cargo)
| Crate | Rôle |
|---|---|
| `crates/sim` | Simulation pure (SoA, grille spatiale, PCG32, empreinte d'état), aucun web |
| `crates/data` | Schémas RON, validation, carte (lat/lon → mètres, échelle 0.6), géométrie déterministe, graphe planaire des rues (largeurs, capacités, ponts, goulets, zones sensibles, plus court chemin), catalogue mobilier (`data/mobilier.ron`) |
| `crates/ville` | Génération procédurale de Paris : masque d'occupation, immeubles (façades sur axes et places, îlots par quartier/Voronoï), arbres, sol, monuments low-poly, mobilier urbain 3D interactif, tuiles |
| `crates/render` | WebGL2 : caméra orbitale (glam 0.34, API `glam::camera`), UBO commun, immeubles instanciés (gabarit 9 faces, façades dans le shader), version lointaine (LOD), ombres au pochoir, arbres, monuments, mobilier dynamique, calques tactiques (zones sensibles, réseau, ruban de parcours animé), brume, cycle jour/soir |
| `crates/game` | Point d'entrée wasm : modes `carte` (éditeur de parcours souris/tactile, mobilier interactif, heure, étiquettes) et `banc` (`?mode=banc&agents=N`), contrôles souris/tactile/clavier |
| `crates/replay` | Format de replay compact (graine + version + ordres en LEB128) |
| `crates/launcher` | Binaire `pave` : serveur HTTP local (std::net), jeu embarqué, ouvre le navigateur |
| `crates/bench` | criterion + `pave-headless` (sonde de déterminisme, perf) |
| `web/` | index.html, style.css, main.js (colle), service worker, manifest PWA |
| `scripts/` | build-web.sh, taille.py (budget), determinisme.mjs, fumee.mjs (test Chromium + contrôle warnings WebGL), compare_bench.py, apercu_ville.py |

## Commandes
- `cargo test --workspace` — tests
- `./scripts/build-web.sh` — build web dans `dist/` (besoin : wasm-bindgen-cli 0.2.130, wasm-opt binaryen version_125, python3 + brotli)
- `node scripts/determinisme.mjs dist` — wasm = natif (simulation, ville, graphe + mobilier)
- `node scripts/fumee.mjs <url> carte banc:5000` — test navigateur (après `npm install`)
- `cargo run --release -p pave` — lanceur local
- `cargo run --release -p pave-ville --example apercu > v.txt && python3 scripts/apercu_ville.py v.txt v.png`

## Mesures actuelles
- Téléchargement total ≈ 134 Ko brotli (wasm ≈ 96 Ko, colle web ≈ 15 Ko) — budget 5 Mo.
- Sim : 0,83 ms/tick pour 5 000 agents (natif) ; foule sur graphe des rues par champs de flux < 2 ms/tick (budget 4 ms).
- Ville : ~56 000 immeubles, ~7 200 arbres, ~313 éléments de mobilier urbain, 11 appels de dessin en vue d'ensemble (avec 5 000 manifestants).

## CI (GitHub Actions)
`ci.yml` : fmt, clippy natif+wasm, tests, déterminisme (sim + ville + graphe/mobilier + foule sur graphe), budget de taille, test Chromium via le lanceur (`carte` et `banc:5000`, échec sur warnings WebGL),
benchmarks, déploiement Pages sur `main`. `release.yml` : lanceurs Windows/macOS/Linux + `pave-web.zip` sur `main` (`derniere`) et sur tag `v*`.

## État d'avancement
- ✅ Étape 1 : fondations.
- ✅ Étape 2 : carte + Paris procédural + caméra (corrigé et vérifié visuellement).
- ✅ Étape 3 : graphe planaire des rues, mobilier urbain interactif (`data/mobilier.ron`), éditeur de parcours souris/tactile.
- ✅ Étape 4 : simulation de foule par champs de flux en cache + recalcul étalé (`crates/sim/src/flux.rs`, `hash_grid.rs`, `manif.rs`), 5 000 agents sur le graphe des rues, bouchons, étirement, nasses, dispersion, LOD sim indépendant de la caméra, LOD de rendu adaptatif. Déterminisme natif = wasm vérifié (`scripts/golden-manif.txt`).
- ✅ Étape 5 : police + IA 4 difficultés (`data/police.ron`), 4 doctrines (Escorte, Contention, Dispersion, Nasse), postures, unités/véhicules/réserves en 3D « maquette », renseignement (drones, caméras, civils), saturation radio/réseau mobile et brouillard d'information par camp (`crates/sim/src/police.rs`).
- ⏳ Étapes 6 à 11 : tension/opinion/médias/groupes ; événements/objectifs/Métro/Fausses pistes ;
  modes de jeu + bilan ; replay + export MP4 ; optimisation/qualité adaptative ; équilibrage/finitions.
  Une issue GitHub par étape (#7 à #12).

## Règles à garder
Pas de Tour Eiffel ni monuments purement touristiques ; groupes radicaux fictifs uniquement (définis en
données) ; aucune violence graphique ; musique générée par le jeu (aucune musique sous droits) ;
pas de SharedArrayBuffer (GitHub Pages) ; zéro allocation dans la boucle de jeu ; la sim ne dépend jamais
de la caméra.
