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
| `crates/data` | Schémas RON, validation, carte (lat/lon → mètres, échelle 0.6), géométrie déterministe |
| `crates/ville` | Génération procédurale de Paris : masque d'occupation, immeubles (façades sur axes et places, îlots par quartier/Voronoï), arbres, sol, monuments low-poly, tuiles |
| `crates/render` | WebGL2 : caméra orbitale (glam 0.34, API `glam::camera`), UBO commun, immeubles instanciés (gabarit 9 faces, façades dans le shader), version lointaine (LOD), ombres au pochoir, arbres, monuments, brume, cycle jour/soir |
| `crates/game` | Point d'entrée wasm : modes `carte` et `banc` (`?mode=banc&agents=N`), contrôles souris/tactile/clavier, heure, étiquettes des lieux |
| `crates/replay` | Format de replay compact (graine + version + ordres en LEB128) |
| `crates/launcher` | Binaire `pave` : serveur HTTP local (std::net), jeu embarqué, ouvre le navigateur |
| `crates/bench` | criterion + `pave-headless` (sonde de déterminisme, perf) |
| `web/` | index.html, style.css, main.js (colle), service worker, manifest PWA |
| `scripts/` | build-web.sh, taille.py (budget), determinisme.mjs, fumee.mjs (test Chromium), compare_bench.py, apercu_ville.py |

## Commandes
- `cargo test --workspace` — tests (16 suites)
- `./scripts/build-web.sh` — build web dans `dist/` (besoin : wasm-bindgen-cli 0.2.130, wasm-opt binaryen version_125, python3 + brotli)
- `node scripts/determinisme.mjs dist` — wasm = natif
- `node scripts/fumee.mjs <url> carte banc:5000` — test navigateur (après `npm install`)
- `cargo run --release -p pave` — lanceur local
- `cargo run --release -p pave-ville --example apercu > v.txt && python3 scripts/apercu_ville.py v.txt v.png`

## Mesures actuelles
- Téléchargement total ≈ 100 Ko brotli (wasm 66 Ko) — budget 5 Mo.
- Sim : 0,83 ms/tick pour 5 000 agents (natif), budget 4 ms.
- Ville : ~56 000 immeubles, ~7 200 arbres, générée en ~60 ms natif / ~100 ms wasm.

## CI (GitHub Actions)
`ci.yml` : fmt, clippy natif+wasm, tests, déterminisme, budget de taille, test Chromium via le lanceur,
benchmarks (alerte > +10 % via cache), déploiement Pages sur `main`. `release.yml` : lanceurs
Windows/macOS/Linux sur tag `v*`.
⚠️ **GitHub Pages doit être activé à la main** : Settings → Pages → Source : « GitHub Actions ».
Les actions (checkout v5, upload-artifact v4…) pourraient passer à leurs dernières versions (Node 20 déprécié).

## État d'avancement
- ✅ Étape 1 : fondations (fusionnée).
- 🟡 Étape 2 : carte + Paris procédural + caméra — code complet, testé (tests, déterminisme), MAIS
  **à vérifier visuellement** : sur la dernière capture (Chromium logiciel), le sol, la Seine, les rues,
  les jardins et les étiquettes s'affichent, mais **les immeubles semblaient invisibles** (le sol entre les
  rues apparaît blanc/crème). Pistes : bloc d'uniformes `Scene` (std140) partagé VS/FS, attributs
  d'instances re-pointés par tuile (`attributs()` dans `render/src/gl.rs`), culling/ordre des faces du
  gabarit, ou brume trop forte (`u_params`). Tester dans un vrai navigateur et dans la console.
- ⏳ Étapes 3 à 11 : graphe des rues + mobilier + éditeur de parcours ; foule par champs de flux ;
  police + IA ; tension/opinion/médias/groupes ; événements/objectifs/Métro/Fausses pistes ;
  modes de jeu + bilan ; replay + export MP4 ; optimisation/qualité adaptative ; équilibrage/finitions.
  Une issue GitHub par étape (#3 à #12).

## Règles à garder
Pas de Tour Eiffel ni monuments purement touristiques ; groupes radicaux fictifs uniquement (définis en
données) ; aucune violence graphique ; musique générée par le jeu (aucune musique sous droits) ;
pas de SharedArrayBuffer (GitHub Pages) ; zéro allocation dans la boucle de jeu ; la sim ne dépend jamais
de la caméra.
