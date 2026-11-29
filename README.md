<p align="center">
  <img src="web/icone-192.png" width="96" alt="Icône de Pavé : un pavé parisien et un drapeau rouge">
</p>

<h1 align="center">Pavé</h1>

<p align="center">
  <b>Jeu de stratégie et de simulation de manifestation dans un Paris haussmannien en 3D.</b><br>
  Trace le parcours, mène le cortège, gagne l'opinion… ou encadre la manif côté police.<br>
  100 % navigateur · installable sur iPhone et Android · jouable hors connexion.
</p>

<p align="center">
  <a href="https://gigi74168.github.io/pav-/"><b>▶️ JOUER MAINTENANT</b></a> ·
  <a href="https://gigi74168.github.io/pav-/?arcade=1">🕹 Mode Arcade</a> ·
  <a href="https://gigi74168.github.io/pav-/?tuto=express">🎓 Tutoriel express</a> ·
  <a href="https://github.com/gigi74168/pav-/releases/tag/derniere">💾 Télécharger (Windows / macOS / Linux)</a>
</p>

<p align="center">
  <a href="https://gigi74168.github.io/pav-/"><img src="docs/images/cortege.jpg" alt="Le cortège traverse la place de la République, vue 3D du jeu" width="100%"></a>
</p>

## 📸 Aperçu

| | |
|---|---|
| ![Écran titre sur Paris en 3D](docs/images/titre.jpg) | ![Préparation d'une partie : mode, scénario, durée, difficulté](docs/images/preparation.jpg) |
| **Écran titre** — Paris en 3D tourne derrière le menu | **Préparation** — mode, scénario, durée et difficulté |
| ![La foule vue de près, pancartes et drapeaux](docs/images/foule.jpg) | ![Tutoriel interactif pas à pas](docs/images/tutoriel.jpg) |
| **La foule de près** — 5 000 manifestants animés, pancartes, drapeaux | **Tutoriel guidé** — express (2 min) ou complet (5 min) |
| ![Vue d'ensemble du Paris haussmannien](docs/images/vue.jpg) | ![Pavé sur téléphone : écran titre et partie en cours](docs/images/telephone.jpg) |
| **Vue d'ensemble** — 70 000 immeubles générés, monuments, Seine | **Sur téléphone** — appli plein écran, commandes tactiles |

## 🕹 Nouveau : le mode Arcade

Le jeu complet a beaucoup d'options ; le **mode Arcade** se joue en 4 choix et 5 minutes, et tu
tiens **les deux camps** :

1. **Le parcours** du cortège (5 trajets tout prêts).
2. **L'ambiance** : 🕊 Calme, 📣 Animée ou 🔥 Tendue (plus ou moins de risques de violence).
3. **Les manifs sauvages** : touche la carte pour poser jusqu'à 3 petits cortèges ; chacun file vers
   le lieu sensible le plus proche.
4. **La police** : touche la carte pour poster jusqu'à 6 unités (🛡 encadrer ou 🚧 bloquer).

Pendant la partie, touche la carte et l'unité la plus proche s'y rend. Le but : que la manif se
passe **le plus normalement possible** — cortège qui avance, calme, revendications entendues,
manifs sauvages encadrées. Score de **normalité** sur 100 et jusqu'à ★★★.
Lien direct : <https://gigi74168.github.io/pav-/?arcade=1>

| | |
|---|---|
| ![Préparation arcade : poser les manifs sauvages](docs/images/arcade-preparation.jpg) | ![Bilan arcade avec étoiles](docs/images/arcade-bilan.jpg) |

<p align="center"><img src="docs/images/arcade-telephone.jpg" alt="Le mode Arcade sur téléphone : parcours, police, partie" width="90%"></p>

## 🎮 Le jeu en bref

Pavé simule une manifestation dans un mini-Paris stylisé, sans prendre parti, avec un peu d'humour :

- **Solo Manifestants** : trace l'itinéraire, évite les goulets, sors des renforts du métro,
  lance des fausses pistes, et garde l'opinion publique de ton côté.
- **Solo Forces de l'ordre** : encadre le cortège, place barrages et réserves, choisis ta doctrine
  sans faire exploser la tension.
- **Duel à deux sur le même écran** (préparation secrète de chaque camp) et **Spectateur** IA contre IA.
- **Opinion, tension et médias fictifs** qui commentent en direct, événements surprises, 3 scénarios,
  parties de 5, 15 ou 25 minutes, 4 niveaux d'IA.
- **Replay partageable par lien**, export vidéo avec musique procédurale, accessibilité (daltonien,
  contraste élevé, taille du texte).

## 📱 Installer l'appli sur téléphone

Pavé est une **web app (PWA)** : pas de store, moins de 1 Mo, icône sur l'écran d'accueil, plein écran
et jouable hors connexion après la première ouverture.

- **iPhone / iPad** : ouvre <https://gigi74168.github.io/pav-/> dans **Safari** → bouton **Partager** ⬆︎ →
  **« Sur l'écran d'accueil »** → **Ajouter**.
- **Android** : ouvre le lien dans **Chrome** → menu **⋮** → **« Installer l'application »**
  (ou le bouton **📲 Installer l'appli** dans le menu du jeu).
- **Ordinateur** (Chrome / Edge) : icône **Installer** ⊕ dans la barre d'adresse.

Sur téléphone, le jeu met la partie en pause quand tu changes d'appli, garde l'écran allumé
pendant une partie, vibre légèrement sur les actions (Android) et s'adapte aux encoches
et au mode paysage.

## ▶️ Jouer (sans rien compiler)

- **En ligne (GitHub Pages)** : <https://gigi74168.github.io/pav-/>
- **Téléchargement prêt à lancer (Windows / macOS / Linux / Web)** : ouvre la page
  [Releases](https://github.com/gigi74168/pav-/releases/tag/derniere), télécharge l'archive de ton
  système (`pave-windows-x86_64.zip`, `pave-macos-arm64.tar.gz`, `pave-linux-x86_64.tar.gz`…),
  dézippe et lance `pave` (`pave.exe` sous Windows) : ton navigateur s'ouvre directement sur le jeu.

Le jeu a besoin de **WebGL2** (Firefox, Chrome, Edge, Safari 15+). Sinon, un message clair
s'affiche.

## 📊 Budgets de performance

| Budget | Cible | Mesure actuelle |
|---|---|---|
| Téléchargement initial (brotli) | < 5 Mo | **≈ 0,3 Mo** (wasm ≈ 150 Ko, colle web ≈ 50 Ko sur 64 Ko, icônes) |
| Simulation, 5 000 agents | ≤ 4 ms/tick | **0,83 ms** (natif) · ~3,5 ms (wasm complet) |
| Simulation, 10 000 agents | — | 1,9 ms (natif) |
| Rendu, préparation CPU par image | — | ~0,1 ms pour 5 000 agents, qualité adaptative Auto/Bas/Moyen/Élevé |
| Déterminisme natif = wasm | 100 % identique | **7 sondes** vérifiées au bit près en CI |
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

La CI compare 7 empreintes (natif = wasm) : simulation de base, ville, graphe + mobilier,
foule sur graphe, police + IA, moteur société + médias + événements, et mode Arcade.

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

Depuis : refonte visuelle (éclairage linéaire + tonemapping, foule animée détaillée, monuments),
nouveaux menus (réglages au premier lancement, préparation, briefing, pause), tutoriel interactif
et appli mobile installable (PWA iPhone / Android), puis le mode Arcade.

## 📄 Licence

Code sous double licence **MIT** ou **Apache-2.0**, au choix
([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).
Les contributions sont les bienvenues par pull request, voir [CONTRIBUTING.md](CONTRIBUTING.md).
Toute la musique est générée en direct par synthèse procédurale (Web Audio API) : aucune musique sous droits.
