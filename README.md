# Pavé

**Jeu de stratégie et de simulation de manifestation dans un Paris stylisé**, 100 % jouable
dans le navigateur. On organise (ou on encadre) une manif sauvage, puis on regarde — et on
pilote — son déroulement en temps réel. Le jeu ne prend pas parti : il simule, avec un peu
d'humour.

> 🚧 **État : étape 5 sur 11** (mini-Paris 3D, graphe des rues, mobilier urbain interactif,
> éditeur de parcours, 5 000 manifestants par champs de flux, police, 4 difficultés, doctrines,
> drones/renseignement, saturation radio et brouillard d'information). Banc d'essai via `?mode=banc`.

## ▶️ Jouer (sans rien compiler)

- **En ligne (GitHub Pages)** : <https://gigi74168.github.io/pav-/>
- **Téléchargement prêt à lancer (Windows / macOS / Linux / Web)** : ouvre la page
  [Releases](https://github.com/gigi74168/pav-/releases/latest), télécharge l'archive de ton
  système (`pave-windows-x86_64.zip`, `pave-macos-arm64.tar.gz`, `pave-linux-x86_64.tar.gz`…),
  dézippe et lance `pave` (`pave.exe` sous Windows) : ton navigateur s'ouvre directement sur le jeu.
- **Installable** comme une appli (PWA) depuis le navigateur, jouable hors connexion ensuite.

Le jeu a besoin de **WebGL2** (Firefox, Chrome, Edge, Safari 15+). Sinon, un message clair
s'affiche.

## 📊 Budgets de performance

| Budget | Cible | Mesure actuelle (étape 4) |
|---|---|---|
| Téléchargement initial (brotli) | < 5 Mo | **≈ 134 Ko** (wasm 96 Ko) |
| Simulation, 5 000 agents | ≤ 4 ms/tick | **0,83 ms** (natif) · ~0,9 ms (wasm, Chromium) |
| Simulation, 10 000 agents | — | 1,9 ms (natif) |
| Rendu, préparation CPU par image | — | ~0,1 ms pour 5 000 agents |
| Affichage | 60 i/s (5 000 agents, GPU intégré) · 30 i/s mobile (2 000) | à mesurer sur appareils réels (étape 10) |
| Mémoire | < 300 Mo | — |

La CI vérifie à chaque changement : le budget de taille, le déterminisme et les
benchmarks (échec si un benchmark ralentit de plus de 10 %).

## 🧱 Architecture

Rust compilé en WebAssembly, rendu **WebGL2 direct** (`web-sys`), JavaScript réduit à la colle.

| Crate | Rôle |
|---|---|
| `crates/sim` | Simulation pure et déterministe (pas de web, testable, mode headless) |
| `crates/data` | Schémas et validation des fichiers de données (`data/*.ron`) |
| `crates/render` | Rendu WebGL2 instancié (un appel de dessin par type d'objet) |
| `crates/game` | Point d'entrée wasm : boucle, états, interface |
| `crates/replay` | Format de replay (graine + version + ordres) ; lecteur et export vidéo plus tard |
| `crates/launcher` | Binaire `pave` : sert le jeu embarqué en local et ouvre le navigateur |
| `crates/bench` | Benchmarks criterion + `pave-headless` (simulation en ligne de commande) |

**Pourquoi WebGL2 direct plutôt que wgpu ?** Mesure faite sur un prototype identique
(5 000 instances) : ≈ 16 Ko brotli contre ≈ 533 Ko avec wgpu, et environ 4 fois moins de
temps CPU par image. Le rendu passe par une petite abstraction, un backend WebGPU pourra
s'y ajouter si un gain est mesuré.

### Déterminisme

Même graine + mêmes ordres = même partie, au bit près, sur toutes les machines. C'est la
base des replays, du duel et du futur mode en ligne. Règles (détaillées dans
`crates/sim/src/lib.rs`) : pas de temps fixe (20 ticks/s), PRNG PCG32 avec graine, flottants
`f32` limités aux opérations exactes en IEEE (`+ - * / sqrt`), pas de fonctions
trigonométriques de la libm, pas d'itération sur des tables de hachage.

Le test `golden` et la CI comparent l'empreinte de l'état en natif et dans le wasm livré.
Si tu modifies volontairement la simulation, mets à jour `scripts/golden.txt` avec
`cargo run --release -p pave-bench --bin pave-headless -- sonde`.

## 🛠️ Compiler soi-même

Prérequis : Rust (la version est fixée par `rust-toolchain.toml`),
`wasm-bindgen-cli` 0.2.130, `wasm-opt` (binaryen), Python 3 avec `brotli`.

```bash
cargo test --workspace
```

```bash
./scripts/build-web.sh
```

```bash
cargo run --release -p pave
```

Le lanceur embarque le contenu de `dist/` au moment de sa compilation. Installé par
`cargo install --git https://github.com/gigi74168/pav- pave` sans `dist/`, il ouvre la
version en ligne.

Outils : `pave-headless perf --agents 5000` (temps par tick), `node scripts/fumee.mjs <url>`
(test dans Chromium, après `npm install`), `cargo bench -p pave-bench`.

## 🗺️ Feuille de route

1. ✅ Workspace Rust/wasm, CI, GitHub Pages, lanceur local, benchmark de base
2. Carte (données) + rendu du Paris haussmannien procédural + caméra
3. Graphe des rues + mobilier urbain + éditeur de parcours
4. Simulation de foule (champs de flux, 5 000 agents dans le budget)
5. Police + IA (4 difficultés), doctrines, postures, renseignement, communications
6. Tension, opinion publique, médias, groupes de la foule, groupes radicaux fictifs
7. Événements surprise, objectifs variés, options Métro et Fausses pistes
8. Modes Solo, Duel à deux, Spectateur, menus, bilan
9. Replay partageable + export MP4 avec musique procédurale
10. Optimisation poussée, qualité adaptative, tests sur appareils faibles
11. Équilibrage (IA contre IA en masse), audio, accessibilité, finitions

Durées de partie prévues : **5, 15 ou 25 minutes** (`data/parties.ron`).

## 📄 Licence

Code sous double licence **MIT** ou **Apache-2.0**, au choix
([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).
Les contributions sont les bienvenues par pull request, voir [CONTRIBUTING.md](CONTRIBUTING.md).
La musique sera générée par le jeu (synthèse procédurale) : aucune musique sous droits.
