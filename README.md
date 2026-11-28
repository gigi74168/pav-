# Pavé

**Jeu de stratégie et de simulation de manifestation dans un Paris stylisé**, 100 % jouable
dans le navigateur. On organise (ou on encadre) une manif sauvage, puis on regarde — et on
pilote — son déroulement en temps réel. Le jeu ne prend pas parti : il simule, avec un peu
d'humour.

> ✅ **État : feuille de route complète (11 étapes sur 11)** — mini-Paris 3D haussmannien,
> graphe des rues et mobilier interactif, 5 000 manifestants par champs de flux, police & IA
> (4 difficultés, 4 doctrines, drones, saturation radio, brouillard), tension & opinion publique,
> médias fictifs et groupes radicaux fictifs, événements surprise, scénarios asymétriques,
> options Métro et Fausses pistes, modes Solo / Duel même écran / Spectateur IA vs IA,
> durées 5 / 15 / 25 min, replay partageable par lien, export vidéo avec musique procédurale,
> qualité adaptative et options d'accessibilité. Banc d'essai via `?mode=banc`.

## ▶️ Jouer (sans rien compiler)

- **En ligne (GitHub Pages)** : <https://gigi74168.github.io/pav-/>
- **Téléchargement prêt à lancer (Windows / macOS / Linux / Web)** : ouvre la page
  [Releases](https://github.com/gigi74168/pav-/releases/tag/derniere), télécharge l'archive de ton
  système (`pave-windows-x86_64.zip`, `pave-macos-arm64.tar.gz`, `pave-linux-x86_64.tar.gz`…),
  dézippe et lance `pave` (`pave.exe` sous Windows) : ton navigateur s'ouvre directement sur le jeu.
- **Installable** comme une appli (PWA) depuis le navigateur, jouable hors connexion ensuite.

Le jeu a besoin de **WebGL2** (Firefox, Chrome, Edge, Safari 15+). Sinon, un message clair
s'affiche.

## 📊 Budgets de performance

| Budget | Cible | Mesure finale (étape 11) |
|---|---|---|
| Téléchargement initial (brotli) | < 5 Mo | **≈ 170 Ko** (wasm ≈ 122 Ko, colle web ≈ 25 Ko) |
| Simulation, 5 000 agents | ≤ 4 ms/tick | **0,83 ms** (natif) · ~3,5 ms (wasm complet) |
| Simulation, 10 000 agents | — | 1,9 ms (natif) |
| Rendu, préparation CPU par image | — | ~0,1 ms pour 5 000 agents, qualité adaptative Auto/Bas/Moyen/Élevé |
| Déterminisme natif = wasm | 100 % identique | **6 sondes** vérifiées au bit près en CI |
| Mémoire | < 300 Mo | Zéro allocation dans la boucle de jeu |

La CI vérifie à chaque changement : formatage, clippy (natif + wasm), tests unitaires,
déterminisme bit-à-bit, budget de taille, test navigateur Chromium, déploiement GitHub Pages
et publication automatique des exécutables Windows/macOS/Linux.

## 🧱 Architecture

Rust compilé en WebAssembly, rendu **WebGL2 direct** (`web-sys`), JavaScript réduit à la colle.

| Crate | Rôle |
|---|---|
| `crates/sim` | Simulation pure et déterministe (foule par champs de flux, police/IA, société/médias/événements) |
| `crates/data` | Schémas RON et validation (`data/*.ron`), compilés en binaire postcard au build |
| `crates/ville` | Génération procédurale de Paris haussmannien, monuments, arbres, tuiles et mobilier urbain |
| `crates/render` | Rendu WebGL2 instancié, ombres au pochoir, LOD, calques tactiques et qualité adaptative |
| `crates/game` | Point d'entrée wasm : boucle, éditeur de parcours, modes Solo/Duel/Spectateur, bilan, replay |
| `crates/replay` | Format de replay compact (LEB128 + base64url) pour partage par lien (`?replay=...`) |
| `crates/launcher` | Binaire `pave` : sert le jeu embarqué en local et ouvre le navigateur |
| `crates/bench` | Benchmarks criterion + `pave-headless` (sondes, perf et campagne d'équilibrage IA vs IA) |

**Pourquoi WebGL2 direct plutôt que wgpu ?** Mesure faite sur un prototype identique
(5 000 instances) : ≈ 16 Ko brotli contre ≈ 533 Ko avec wgpu, et environ 4 fois moins de
temps CPU par image.

### Déterminisme

Même graine + mêmes ordres = même partie, au bit près, sur toutes les machines. Règles
(détaillées dans `crates/sim/src/lib.rs`) : pas de temps fixe (20 ticks/s), PRNG PCG32 avec
graine, flottants `f32` limités aux opérations exactes en IEEE (`+ - * / sqrt`), trigonométrie
polynomiale maison (`pave_data::geo::sin_cos`), zéro itération sur des tables de hachage.

La CI compare 6 empreintes (natif = wasm) : simulation de base, ville, graphe + mobilier,
foule sur graphe, police + IA, et moteur société + médias + événements.

## 🛠️ Compiler soi-même

Prérequis : Rust (version fixée par `rust-toolchain.toml`), `wasm-bindgen-cli` 0.2.130,
`wasm-opt` (binaryen), Python 3 avec `brotli`.

```bash
cargo test --workspace
./scripts/build-web.sh
cargo run --release -p pave
```

Outils en ligne de commande :
- `cargo run --release -p pave-bench --bin pave-headless -- perf --agents 5000` (temps/tick)
- `cargo run --release -p pave-bench --bin pave-headless -- equilibrage --parties 40 --ticks 2400` (campagne IA vs IA)
- `node scripts/determinisme.mjs dist` (vérification bit-à-bit natif = wasm)
- `node scripts/fumee.mjs <url> carte banc:5000` (test navigateur Chromium)

## 🗺️ Feuille de route (terminée)

1. ✅ Workspace Rust/wasm, CI, GitHub Pages, lanceur local, benchmark de base
2. ✅ Carte (données) + rendu du Paris haussmannien procédural + caméra
3. ✅ Graphe des rues + mobilier urbain interactif + éditeur de parcours
4. ✅ Simulation de foule par champs de flux (5 000 agents dans le budget)
5. ✅ Police + IA (4 difficultés), doctrines, postures, renseignement, communications, brouillard
6. ✅ Tension par zone, opinion publique, médias fictifs, groupes, groupes radicaux fictifs
7. ✅ Événements surprise, scénarios asymétriques, options Métro et Fausses pistes
8. ✅ Modes Solo, Duel à deux (même écran), Spectateur IA/IA, menus, durées 5/15/25 min, bilan
9. ✅ Replay partageable par lien, musique procédurale Web Audio API, export vidéo + Web Share
10. ✅ Qualité adaptative (Auto / Bas / Moyen / Élevé), résolution dynamique, détection Wasm SIMD
11. ✅ Campagne d'équilibrage headless IA vs IA, palette daltonien (Okabe-Ito), contraste élevé, texte redimensionnable

## 📄 Licence

Code sous double licence **MIT** ou **Apache-2.0**, au choix
([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).
Les contributions sont les bienvenues par pull request, voir [CONTRIBUTING.md](CONTRIBUTING.md).
Toute la musique est générée en direct par synthèse procédurale (Web Audio API) : aucune musique sous droits.
