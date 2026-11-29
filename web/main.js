// Colle minimale : vérifications, chargement du wasm, boucle d'affichage, entrées, étiquettes et UI.
// Toute la logique du jeu est en Rust (pkg/pave_game_bg.wasm).
import { AudioProcedural } from './audio.js';
import { exporterVideo, telechargerOuPartager } from './export.js';
import { Tutoriel } from './tutoriel.js';
import { Arcade } from './arcade.js';
import { estMobile, initialiserInstallation, vibrer, VerrouEcran } from './appli.js';

const $ = (id) => document.getElementById(id);

function echec(message) {
  $('chargement').hidden = true;
  $('erreur-texte').textContent = message;
  $('erreur').hidden = false;
  window.__pave = { erreur: message };
}

function webgl2Disponible() {
  try {
    return !!document.createElement('canvas').getContext('webgl2');
  } catch {
    return false;
  }
}

const formatHeure = (h) => {
  const hh = Math.floor(h);
  const mm = Math.round((h - hh) * 60);
  return `${hh} h ${String(mm).padStart(2, '0')}`;
};

const formatDist = (m) => (m >= 1000 ? (m / 1000).toFixed(2).replace('.', ',') + ' km' : Math.round(m) + ' m');

const AIDES_OUTIL = {
  parcours: 'Clique une rue pour ajouter une étape, glisse un jalon ou le ruban pour dévier le cortège (clic droit : retirer).',
  mobilier: 'Clique un élément (barrière, chantier, benne, terrasse…) pour agir dessus, ou clique une rue pour poser une barrière.',
  explorer: 'Déplace-toi librement sur la carte ; clique un mobilier urbain pour voir son effet.',
};

async function demarrer() {
  if (typeof WebAssembly !== 'object') {
    return echec("Ton navigateur ne gère pas WebAssembly. Mets-le à jour ou essaie Firefox, Chrome, Edge ou Safari.");
  }
  if (!webgl2Disponible()) {
    return echec("Ton navigateur ou ta carte graphique ne gère pas WebGL2, nécessaire pour Pavé. " +
      "Essaie une version récente de Firefox, Chrome, Edge ou Safari, ou active l'accélération matérielle.");
  }

  let mod, wasm;
  try {
    mod = await import('./pkg/pave_game.js');
    wasm = await mod.default({ module_or_path: new URL('./pkg/pave_game_bg.wasm', import.meta.url) });
  } catch (e) {
    return echec("Le jeu n'a pas pu être chargé (connexion coupée ?). Recharge la page. Détail : " + e);
  }

  const params = new URLSearchParams(location.search);
  const mode = params.get('mode') === 'banc' ? 'banc' : 'carte';
  document.body.classList.toggle('banc', mode === 'banc');
  $(mode === 'banc' ? 'lien-banc' : 'lien-carte').classList.add('actif');
  const agents = Math.min(50000, Math.max(100, parseInt(params.get('agents') || '5000', 10) || 5000));
  const graine = (parseInt(params.get('graine') || '1', 10) || 1) >>> 0;
  $('choix-agents').value = String(agents);
  $('version').textContent = 'v' + mod.version();

  const canvas = $('scene');
  let jeu;
  let echelleDpr = 1.0;
  // Résolution : pixels réels de l'écran, plafonnés à 2× et modulables par la qualité adaptative.
  const redimensionner = () => {
    const dpr = Math.max(0.65, Math.min(window.devicePixelRatio || 1, 2) * echelleDpr);
    const w = Math.max(1, Math.round(canvas.clientWidth * dpr));
    const h = Math.max(1, Math.round(canvas.clientHeight * dpr));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
    jeu?.resize(w, h, canvas.clientWidth, canvas.clientHeight);
  };
  redimensionner();
  // Laisse le navigateur afficher « Construction de Paris… » avant le calcul.
  await new Promise((r) => requestAnimationFrame(() => setTimeout(r, 0)));
  try {
    jeu = new mod.Game(canvas, mode, agents, graine);
  } catch (e) {
    return echec(String(e));
  }
  redimensionner();
  window.addEventListener('resize', redimensionner);
  canvas.addEventListener('webglcontextlost', (e) => {
    e.preventDefault();
    echec("La carte graphique a perdu le contexte d'affichage. Recharge la page.");
  });

  // ---- Entrées (souris, tactile, stylet) : tout est transmis au Rust.
  const pos = (e) => {
    const r = canvas.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  };
  canvas.addEventListener('pointerdown', (e) => {
    canvas.setPointerCapture(e.pointerId);
    canvas.focus();
    const [x, y] = pos(e);
    jeu.pointeur_bas(e.pointerId, x, y, e.button);
  });
  canvas.addEventListener('pointermove', (e) => {
    const [x, y] = pos(e);
    jeu.pointeur_bouge(e.pointerId, x, y);
  });
  const fin = (e) => {
    const [x, y] = pos(e);
    jeu.pointeur_haut(e.pointerId, x, y);
  };
  canvas.addEventListener('pointerup', fin);
  canvas.addEventListener('pointercancel', fin);
  canvas.addEventListener('contextmenu', (e) => e.preventDefault());
  canvas.addEventListener('wheel', (e) => {
    e.preventDefault();
    const [x, y] = pos(e);
    const k = e.deltaMode === 1 ? 33 : e.deltaMode === 2 ? 400 : 1;
    jeu.molette(e.deltaY * k, x, y);
  }, { passive: false });
  const clavier = (bas) => (e) => {
    if (e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement) return;
    if (bas && e.code === 'Escape') {
      e.preventDefault();
      if (!$('panneau-tactique').hidden) {
        $('panneau-tactique').hidden = true;
        $('btn-ouvrir-tiroir').classList.remove('actif');
      } else {
        window.__paveMenus?.echap();
      }
      return;
    }
    if (document.body.classList.contains('menu-ouvert')) return;
    if (jeu.touche(e.code, bas)) e.preventDefault();
    if (bas && e.code === 'Space') {
      if (mode === 'banc') {
        e.preventDefault();
        $('bouton-pause').click();
      } else if (mode === 'carte' && $('ecran-bilan').hidden && !document.body.classList.contains('arcade')) {
        e.preventDefault();
        $('btn-manif-toggle').click();
      }
    }
  };
  window.addEventListener('keydown', clavier(true));
  window.addEventListener('keyup', clavier(false));
  window.addEventListener('blur', () => ['KeyW','KeyS','KeyA','KeyD','KeyQ','KeyE','KeyR','KeyF','ArrowUp','ArrowDown','ArrowLeft','ArrowRight','Equal','Minus','NumpadAdd','NumpadSubtract'].forEach((c) => jeu.touche(c, false)));

  const actions = {
    'tourner-g': () => jeu.tourner(-0.35), 'tourner-d': () => jeu.tourner(0.35),
    'incliner': () => jeu.incliner(0.15), 'redresser': () => jeu.incliner(-2),
    'zoom-av': () => jeu.zoomer(0.7), 'zoom-ar': () => jeu.zoomer(1.4), 'recentrer': () => jeu.recentrer(),
  };
  document.querySelectorAll('[data-action]').forEach((b) => b.addEventListener('click', () => actions[b.dataset.action]()));

  // ---- Outils, calques, éditeur de parcours et mobilier urbain (étape 3)
  let versionUi = -1;
  const majUiTactique = () => {
    if (mode !== 'carte') return;
    const v = jeu.version_ui();
    if (v === versionUi) return;
    versionUi = v;

    const outil = jeu.outil();
    document.querySelectorAll('[data-outil]').forEach((b) => b.classList.toggle('actif', b.dataset.outil === outil));
    $('aide-outil').textContent = AIDES_OUTIL[outil] || '';

    const nb = jeu.parcours_nb_etapes();
    const liste = $('liste-etapes');
    liste.textContent = '';
    for (let i = 0; i < nb; i++) {
      const li = document.createElement('li');
      const pt = document.createElement('span');
      pt.className = 'point';
      pt.style.background = i === 0 ? '#2ea85c' : (i === nb - 1 ? '#d6342e' : '#f2bc2e');
      const nom = document.createElement('span');
      nom.className = 'nom';
      nom.textContent = jeu.parcours_etape_nom(i);
      const del = document.createElement('button');
      del.type = 'button';
      del.className = 'mini';
      del.textContent = '×';
      del.title = 'Retirer cette étape';
      del.addEventListener('click', () => jeu.retirer_etape(i));
      li.append(pt, nom, del);
      liste.appendChild(li);
    }
    if (nb >= 2 && jeu.parcours_longueur_m() > 0) {
      $('p-dist').textContent = formatDist(jeu.parcours_longueur_m());
      const lm = jeu.parcours_largeur_min_m();
      $('p-larg').textContent = Math.round(lm) + ' m';
      $('p-larg').style.color = lm <= 12 ? '#b8322a' : '';
      $('p-pg').textContent = `${jeu.parcours_nb_ponts()} / ${jeu.parcours_nb_goulets()}`;
      $('p-temps').textContent = '~' + Math.round(jeu.parcours_temps_min()) + ' min';
    } else {
      $('p-dist').textContent = nb === 1 ? 'Choisis l\'arrivée' : '–';
      $('p-larg').textContent = '–';
      $('p-larg').style.color = '';
      $('p-pg').textContent = '–';
      $('p-temps').textContent = '–';
    }
    const obs = jeu.parcours_nb_obstacles();
    $('p-obstacles').hidden = obs === 0;
    if (obs > 0) $('p-obstacles').textContent = `🚧 ${obs} obstacle${obs > 1 ? 's' : ''} mobilier sur le tracé`;
    const sens = jeu.parcours_zones_sensibles();
    $('p-sensibles').hidden = !sens;
    if (sens) $('p-sensibles').textContent = `⚠ Zone sensible : ${sens}`;

    const sid = jeu.selection_id();
    $('fiche-mobilier').hidden = sid === 0;
    if (sid > 0) {
      $('mob-nom').textContent = jeu.selection_nom();
      $('mob-rue').textContent = jeu.selection_rue();
      $('mob-etat').textContent = jeu.selection_etat();
      $('mob-cout').textContent = `−${jeu.selection_cout_pct()} % chaussée si obstacle`;
      $('mob-desc').textContent = jeu.selection_description();
      const dep = jeu.selection_deplacable();
      $('mob-actions').hidden = !dep && !jeu.selection_personnalise();
      document.querySelectorAll('[data-mob]').forEach((b) => {
        if (b.dataset.mob !== 'supprimer') b.hidden = !dep;
      });
      $('mob-suppr').hidden = !jeu.selection_personnalise();
    }
    $('m-mobilier').textContent = jeu.mobilier_count();
  };

  document.querySelectorAll('[data-outil]').forEach((b) => b.addEventListener('click', () => {
    jeu.set_outil(b.dataset.outil);
    majUiTactique();
  }));
  $('calque-reseau').addEventListener('change', (e) => {
    jeu.set_voir_reseau(e.target.checked);
    $('legende-reseau').hidden = !e.target.checked;
  });
  $('calque-sensibles').addEventListener('change', (e) => jeu.set_voir_sensibles(e.target.checked));
  $('preset-parcours').addEventListener('change', (e) => {
    jeu.charger_parcours_preset(e.target.value);
    jeu.manif_reinitialiser();
    majUiTactique();
  });
  $('btn-inverser').addEventListener('click', () => { jeu.inverser_parcours(); majUiTactique(); });
  $('btn-effacer').addEventListener('click', () => { jeu.effacer_parcours(); majUiTactique(); });
  $('btn-manif-toggle').addEventListener('click', () => {
    jeu.set_manif_en_cours(!jeu.manif_en_cours());
    $('btn-manif-toggle').textContent = jeu.manif_en_cours() ? '⏸ Pause' : '▶ Reprendre';
  });
  $('vitesse-sim').addEventListener('change', (e) => jeu.set_vitesse_sim(parseFloat(e.target.value)));
  $('btn-manif-reset').addEventListener('click', () => jeu.manif_reinitialiser());
  $('choix-camp').addEventListener('change', (e) => {
    jeu.set_camp(e.target.value);
    $('actions-police').hidden = e.target.value !== 'police';
    majObjectifs();
  });
  $('choix-difficulte').addEventListener('change', (e) => jeu.set_difficulte(e.target.value));
  $('choix-doctrine').addEventListener('change', (e) => jeu.set_doctrine(e.target.value));
  $('btn-ordre-police').addEventListener('click', () => jeu.deployer_barrage_cible());
  $('btn-reserve').addEventListener('click', () => jeu.engager_reserve_cible());
  let timerRetour = null;
  const afficherRetour = (msg) => {
    const el = $('retour-action');
    el.textContent = msg;
    if (timerRetour) clearTimeout(timerRetour);
    if (msg) {
      timerRetour = setTimeout(() => { el.textContent = ''; }, 3600);
    }
  };
  $('btn-ouvrir-tiroir').addEventListener('click', () => {
    const ouvert = !$('panneau-tactique').hidden;
    $('panneau-tactique').hidden = ouvert;
    $('btn-ouvrir-tiroir').classList.toggle('actif', !ouvert);
  });
  $('btn-fermer-tiroir').addEventListener('click', () => {
    $('panneau-tactique').hidden = true;
    $('btn-ouvrir-tiroir').classList.remove('actif');
  });
  document.querySelectorAll('[data-lieu]').forEach((b) => b.addEventListener('click', () => {
    jeu.aller_au_lieu(b.dataset.lieu, 420);
  }));
  let mediaIdx = 0;
  let mediaTick = 0;
  const majObjectifs = () => {
    if (mode !== 'carte') return;
    $('choix-scenario').value = jeu.scenario_id();
    const camp = jeu.camp();
    $('texte-objectifs').textContent = camp === 'police'
      ? `Objectif Police : ${jeu.scenario_objectif_police()}`
      : `Objectif : ${jeu.scenario_objectif_manif()}`;
    $('btn-metro').textContent = camp === 'police' ? '🚇 Station' : '🚇 Métro';
  };
  $('choix-scenario').addEventListener('change', (e) => {
    jeu.set_scenario(e.target.value);
    majObjectifs();
    majUiTactique();
  });
  $('tolerance-rad').addEventListener('input', (e) => {
    const v = parseFloat(e.target.value);
    jeu.set_tolerance_radicaux(v);
    $('tol-val').textContent = Math.round(v * 100) + ' %';
  });
  $('opt-metro').addEventListener('change', (e) => {
    jeu.set_option_metro(e.target.checked);
    $('btn-metro').disabled = !e.target.checked;
  });
  $('opt-fausse-piste').addEventListener('change', (e) => {
    jeu.set_option_fausses_pistes(e.target.checked);
    $('btn-fausse-piste').disabled = !e.target.checked;
  });
  $('btn-metro').addEventListener('click', () => {
    if (jeu.camp() === 'police') {
      const msg = jeu.metro_basculer_cible();
      afficherRetour(msg || 'Aucune station proche.');
    } else {
      const n = jeu.metro_renfort_cible();
      afficherRetour(n > 0 ? `+${n} manifestants sortent du métro !` : 'Station fermée ou en recharge.');
    }
  });
  $('btn-fausse-piste').addEventListener('click', () => {
    const ok = jeu.declencher_fausse_piste_cible();
    afficherRetour(ok
      ? '🎭 Fausse piste active : la police détourne ses unités !'
      : `Fausse piste indisponible (${jeu.fausse_piste_cooldown_s()} s).`);
  });
  $('bandeau-une').addEventListener('click', () => {
    const nMed = jeu.nb_medias();
    if (nMed > 0) {
      mediaIdx = (mediaIdx + 1) % nMed;
      $('une-journal').textContent = jeu.media_nom(mediaIdx);
      $('une-texte').textContent = jeu.media_une(mediaIdx);
    }
  });
  $('mob-fermer').addEventListener('click', () => { jeu.deselectionner(); majUiTactique(); });
  document.querySelectorAll('[data-mob]').forEach((b) => b.addEventListener('click', () => {
    jeu.action_selection(b.dataset.mob);
    majUiTactique();
  }));
  if (params.get('reseau') === '1') {
    $('calque-reseau').checked = true;
    $('legende-reseau').hidden = false;
    jeu.set_voir_reseau(true);
  }
  majObjectifs();
  majUiTactique();

  // ---- Modes de jeu, Menu d'accueil, Duel même écran & Bilan (étape 8)
  const formatChrono = (s) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
  let bilanAffiche = false;
  const afficherBilan = () => {
    bilanAffiche = true;
    $('bilan-verdict').textContent = jeu.bilan_verdict();
    $('bilan-motif').textContent = jeu.bilan_motif();
    $('b-score-m').textContent = `${Math.round(jeu.societe_score_manif())} / 100`;
    $('b-score-p').textContent = `${Math.round(jeu.societe_score_police())} / 100`;
    const op = Math.round(jeu.societe_opinion());
    $('b-opinion').textContent = (op > 0 ? '+' : '') + op;
    $('b-tension').textContent = `${Math.round(jeu.societe_tension())} / 100`;
    $('b-avancee').textContent = `${Math.round(jeu.manif_avancee_pct())} %`;
    $('b-foule').textContent = `${jeu.manif_arrives()} / ${jeu.manif_disperses()}`;
    $('b-obj-m').textContent = `${jeu.societe_objectif_manif_ok() ? '✅' : '❌'} Manifestants : ${jeu.scenario_objectif_manif()}`;
    $('b-obj-p').textContent = `${jeu.societe_objectif_police_ok() ? '✅' : '❌'} Police : ${jeu.scenario_objectif_police()}`;
    const unes = $('bilan-unes');
    unes.textContent = '';
    for (let i = 0; i < jeu.nb_medias(); i++) {
      const card = document.createElement('div');
      card.className = 'carte-une';
      const st = document.createElement('strong');
      st.textContent = jeu.media_nom(i);
      const tx = document.createElement('span');
      tx.textContent = `« ${jeu.media_une(i)} »`;
      card.append(st, tx);
      unes.appendChild(card);
    }
    $('ecran-bilan').hidden = false;
  };
  const majPhaseDuel = () => {
    const ph = jeu.phase_partie();
    const duel = jeu.mode_jeu() === 'duel';
    $('voile-duel').hidden = ph !== 'passation_police';
    $('bandeau-duel').hidden = !(ph === 'prep_manif' || ph === 'prep_police');
    $('barre-duel').hidden = !(duel && ph === 'en_cours');
    if (ph === 'prep_manif') {
      $('duel-titre').textContent = '✊ Préparation secrète — Manifestants';
      $('duel-consigne').textContent = 'Tracez votre itinéraire puis passez l\'écran à la Police.';
      $('btn-duel-suivant').textContent = 'Valider le parcours →';
    } else if (ph === 'prep_police') {
      $('duel-titre').textContent = '🛡 Préparation secrète — Forces de l\'ordre';
      $('duel-consigne').textContent = 'Choisissez votre doctrine et placez vos premiers barrages.';
      $('btn-duel-suivant').textContent = 'Lancer le Duel !';
    }
  };
  // ---- Écrans de menu : titre → (réglages) → préparation → briefing → partie ; pause en jeu.
  const ECRANS = ['ecran-titre', 'ecran-reglages', 'ecran-preparation', 'ecran-briefing', 'ecran-aide', 'ecran-tuto-choix', 'ecran-installer', 'menu-pause'];
  let pileEcrans = [];
  let enPartie = false;
  let pauseAvantMenu = false;
  const majCorpsMenu = () => {
    const ouvert = pileEcrans.length > 0;
    document.body.classList.toggle('menu-ouvert', ouvert);
    document.body.classList.toggle('titre-ouvert', pileEcrans[0] === 'ecran-titre');
    jeu.set_orbite_menu(pileEcrans[0] === 'ecran-titre' || pileEcrans[0] === 'ecran-preparation');
  };
  const afficherEcran = (id, empiler = false) => {
    if (!empiler) pileEcrans = [];
    pileEcrans = pileEcrans.filter((x) => x !== id);
    pileEcrans.push(id);
    ECRANS.forEach((e) => { $(e).hidden = !pileEcrans.includes(e) || (pileEcrans[pileEcrans.length - 1] !== e && e !== 'ecran-titre'); });
    if (id !== 'ecran-titre' && pileEcrans[0] === 'ecran-titre') $('ecran-titre').classList.add('recule');
    else $('ecran-titre').classList.remove('recule');
    majCorpsMenu();
  };
  const fermerEcran = () => {
    pileEcrans.pop();
    const haut = pileEcrans[pileEcrans.length - 1];
    if (haut) afficherEcran(haut, true);
    else {
      ECRANS.forEach((e) => { $(e).hidden = true; });
      $('ecran-titre').classList.remove('recule');
      majCorpsMenu();
    }
  };
  const toutFermer = () => {
    pileEcrans = [];
    ECRANS.forEach((e) => { $(e).hidden = true; });
    $('ecran-titre').classList.remove('recule');
    majCorpsMenu();
  };
  const ouvrirTitre = () => {
    tuto?.arreter('silence');
    arcade?.quitter();
    if (jeu.manif_en_cours()) jeu.set_manif_en_cours(false);
    enPartie = false;
    $('ecran-bilan').hidden = true;
    jeu.aller_au_lieu('republique', 900);
    afficherEcran('ecran-titre');
  };
  const ouvrirPause = () => {
    pauseAvantMenu = !jeu.manif_en_cours();
    if (jeu.manif_en_cours()) jeu.set_manif_en_cours(false);
    afficherEcran('menu-pause');
  };
  const reprendre = () => {
    toutFermer();
    if (enPartie && !pauseAvantMenu && !jeu.partie_terminee()) jeu.set_manif_en_cours(true);
    $('btn-manif-toggle').textContent = jeu.manif_en_cours() ? '⏸ Pause' : '▶ Reprendre';
  };
  window.__paveMenus = {
    echap: () => {
      if (!$('ecran-bilan').hidden) return;
      const haut = pileEcrans[pileEcrans.length - 1];
      if (!haut) return ouvrirPause();
      if (haut === 'menu-pause') return reprendre();
      if (haut === 'ecran-titre' || haut === 'ecran-briefing') return;
      if (haut === 'ecran-reglages') return validerReglages();
      fermerEcran();
    },
  };
  // Menu titre
  $('btn-titre-jouer').addEventListener('click', () => afficherEcran('ecran-preparation', true));
  $('btn-titre-reglages').addEventListener('click', () => ouvrirReglages(false));
  const ouvrirChoixTuto = (premier) => {
    $('tuto-choix-surtitre').textContent = premier ? 'Première fois ?' : 'Tutoriel';
    afficherEcran('ecran-tuto-choix', true);
  };
  $('btn-titre-tuto').addEventListener('click', () => ouvrirChoixTuto(false));
  $('btn-tuto-plus-tard').addEventListener('click', fermerEcran);
  document.querySelectorAll('.carte-tuto').forEach((c) => c.addEventListener('click', () => demarrerTuto(c.dataset.tuto)));
  $('btn-titre-aide').addEventListener('click', () => afficherEcran('ecran-aide', true));
  $('btn-titre-explorer').addEventListener('click', () => {
    enPartie = false;
    toutFermer();
    jeu.aller_au_lieu('republique', 520);
  });
  $('btn-aide-ok').addEventListener('click', fermerEcran);
  $('btn-prep-retour').addEventListener('click', fermerEcran);
  // Pause
  $('btn-pause-reprendre').addEventListener('click', reprendre);
  $('btn-pause-reglages').addEventListener('click', () => ouvrirReglages(false));
  $('btn-pause-aide').addEventListener('click', () => afficherEcran('ecran-aide', true));
  $('btn-pause-recommencer').addEventListener('click', () => {
    if (arcade.actif) { toutFermer(); arcade.ouvrir(true); } else lancerDepuisMenu();
  });
  $('btn-pause-quitter').addEventListener('click', ouvrirTitre);
  $('btn-menu').addEventListener('click', () => (pileEcrans.length ? null : ouvrirPause()));

  // Préparation : cartes de mode, de scénario et pilules
  const selectionUnique = (sel, attr, cible) => {
    document.querySelectorAll(sel).forEach((carte) => carte.addEventListener('click', () => {
      document.querySelectorAll(sel).forEach((c) => c.classList.remove('actif'));
      carte.classList.add('actif');
      $(cible).value = carte.dataset[attr];
    }));
  };
  selectionUnique('.carte-mode', 'mode', 'menu-mode');
  selectionUnique('.carte-scenario', 'scenario', 'menu-scenario');
  document.querySelectorAll('.pilules').forEach((groupe) => {
    const cible = $(groupe.dataset.cible);
    groupe.querySelectorAll('button').forEach((b) => b.addEventListener('click', () => {
      groupe.querySelectorAll('button').forEach((x) => x.classList.remove('actif'));
      b.classList.add('actif');
      if (cible) cible.value = b.dataset.val;
    }));
  });

  const NOMS_MODES = {
    solo_manif: '✊ Solo — Manifestants', solo_police: '🛡 Solo — Forces de l\'ordre',
    duel: '⚔ Duel à deux', spectateur: '👁 Spectateur',
  };
  const ASTUCES = {
    manifestants: [
      'Les grands boulevards absorbent la foule : évite les rues de moins de 12 m.',
      '🚇 Métro : clique près d\'une station pour faire sortir des renforts.',
      '🎭 Un leurre détourne la police quelques minutes — garde-le pour un goulet.',
    ],
    police: [
      'Barrage ici : place la caméra sur un carrefour puis clique « 🛡 Barrage ».',
      'Une doctrine trop dure fait grimper la tension… et retourne l\'opinion.',
      'Ferme une station de métro pour couper les renforts du cortège.',
    ],
    spectateur: [
      'Active 🎥 Suivi pour une caméra cinéma automatique.',
      'Accélère jusqu\'à ×8 avec le sélecteur de vitesse.',
      'Clique le bandeau presse pour lire les autres journaux.',
    ],
  };
  const DUREES = { rapide: '5 min', normale: '15 min', longue: '25 min' };
  const DIFFS = { facile: 'Facile', normal: 'Normal', difficile: 'Difficile', ultra: 'Ultra' };

  const preparerPartie = (mMode, mDuree, mDiff, mScen, mGraine, mMetro, mLeurre) => {
    $('opt-metro').checked = mMetro;
    $('opt-fausse-piste').checked = mLeurre;
    $('btn-metro').disabled = !mMetro;
    $('btn-fausse-piste').disabled = !mLeurre;
    jeu.set_option_metro(mMetro);
    jeu.set_option_fausses_pistes(mLeurre);
    jeu.lancer_partie(mMode, mDuree, mDiff, mScen, mGraine);
    $('choix-camp').value = jeu.camp();
    $('actions-police').hidden = jeu.camp() !== 'police';
    $('choix-difficulte').value = mDiff;
    $('cam-auto').checked = jeu.camera_auto();
    $('ecran-bilan').hidden = true;
    bilanAffiche = false;
    enPartie = true;
    majObjectifs();
    majUiTactique();
    majPhaseDuel();
  };
  const lancerDepuisMenu = () => {
    tuto?.arreter('silence');
    arcade?.quitter();
    const mMode = $('menu-mode').value;
    const mDuree = $('menu-duree').value;
    const mDiff = $('menu-diff').value;
    const mScen = $('menu-scenario').value;
    const mGraine = (parseInt($('menu-graine').value || '1', 10) || 1) >>> 0;
    preparerPartie(mMode, mDuree, mDiff, mScen, mGraine, $('menu-metro').checked, $('menu-leurre').checked);
    // Briefing : la partie attend le coup d'envoi.
    const enCours = jeu.manif_en_cours();
    if (enCours) jeu.set_manif_en_cours(false);
    const camp = jeu.camp();
    $('brief-mode').textContent = NOMS_MODES[mMode] || 'Briefing';
    $('brief-titre').textContent = jeu.scenario_nom();
    $('brief-objectif').textContent = camp === 'police'
      ? jeu.scenario_objectif_police()
      : (camp === 'manifestants' ? jeu.scenario_objectif_manif()
        : `Manifestants : ${jeu.scenario_objectif_manif()} — Police : ${jeu.scenario_objectif_police()}`);
    const etapes = [];
    for (let i = 0; i < jeu.parcours_nb_etapes(); i++) etapes.push(jeu.parcours_etape_nom(i));
    $('brief-parcours').textContent = etapes.length
      ? `${etapes.join(' → ')} (${formatDist(jeu.parcours_longueur_m())})`
      : 'À tracer toi-même avec l\'outil 📍 Parcours.';
    const ast = $('brief-astuces');
    ast.textContent = '';
    for (const t of ASTUCES[mMode === 'duel' ? 'manifestants' : (camp === 'police' ? 'police' : (camp === 'manifestants' ? 'manifestants' : 'spectateur'))]) {
      const li = document.createElement('li');
      li.textContent = t;
      ast.appendChild(li);
    }
    $('brief-regles').textContent = `${DUREES[mDuree] || ''} · IA ${DIFFS[mDiff] || ''}`;
    $('btn-brief-go').dataset.reprise = enCours ? '1' : '0';
    afficherEcran('ecran-briefing');
  };
  $('btn-brief-go').addEventListener('click', () => {
    toutFermer();
    if ($('btn-brief-go').dataset.reprise === '1') jeu.set_manif_en_cours(true);
    $('btn-manif-toggle').textContent = jeu.manif_en_cours() ? '⏸ Pause' : '▶ Reprendre';
    if (reglages.musique) audio.activer(true);
  });
  $('btn-lancer-partie').addEventListener('click', lancerDepuisMenu);

  // ---- Tutoriel interactif (express ou complet) : vraie partie guidée, facile et longue.
  const tuto = new Tutoriel({
    jeu,
    majUi: () => majUiTactique(),
    surFin: (choix) => {
      if (choix === 'menu') ouvrirTitre();
      else if (choix !== 'silence') afficherRetour('Tutoriel terminé — la partie continue, à toi de jouer !');
    },
  });
  // ---- Mode Arcade : 4 choix simples puis 5 minutes de jeu (les deux camps).
  const arcade = new Arcade({
    jeu, $, canvas,
    annoncer: (m) => afficherRetour(m),
    ouvrirPause: () => ouvrirPause(),
    quitter: () => ouvrirTitre(),
    vibrer: (ms) => vibrer(ms),
    majPhase: () => { enPartie = true; },
  });
  const ouvrirArcade = () => {
    tuto.arreter('silence');
    enPartie = false;
    $('ecran-bilan').hidden = true;
    toutFermer();
    arcade.ouvrir();
    if (reglages.musique) audio.activer(true);
  };
  $('btn-titre-arcade').addEventListener('click', ouvrirArcade);

  function demarrerTuto(version) {
    arcade.quitter();
    tuto.arreter('silence');
    preparerPartie('solo_manif', 'longue', 'facile', 'classique', 1, true, true);
    if (jeu.manif_en_cours()) jeu.set_manif_en_cours(false);
    $('btn-manif-toggle').textContent = '▶ Démarrer';
    jeu.set_vitesse_sim(1);
    $('vitesse-sim').value = '1';
    jeu.aller_au_lieu('republique', 520);
    toutFermer();
    if (reglages.musique) audio.activer(true);
    tuto.demarrer(version);
  }
  $('btn-bilan').addEventListener('click', () => { jeu.terminer_partie(); afficherBilan(); });
  $('btn-bilan-rejouer').addEventListener('click', lancerDepuisMenu);
  $('btn-bilan-menu').addEventListener('click', () => { $('ecran-bilan').hidden = true; ouvrirTitre(); });
  $('btn-bilan-libre').addEventListener('click', () => { $('ecran-bilan').hidden = true; bilanAffiche = false; jeu.reprendre_libre(); });
  $('btn-duel-suivant').addEventListener('click', () => { jeu.avancer_duel(); majPhaseDuel(); majObjectifs(); });
  $('btn-duel-pret').addEventListener('click', () => { jeu.avancer_duel(); majPhaseDuel(); majObjectifs(); });
  $('duel-manif-parcours').addEventListener('click', () => { jeu.set_outil('parcours'); majUiTactique(); });
  $('duel-manif-metro').addEventListener('click', () => {
    const n = jeu.metro_renfort_cible();
    afficherRetour(n > 0 ? `+${n} renforts métro (J1)` : 'Station fermée ou en recharge.');
  });
  $('duel-manif-leurre').addEventListener('click', () => {
    const ok = jeu.declencher_fausse_piste_cible();
    afficherRetour(ok ? '🎭 Fausse piste posée (J1)' : 'Recharge fausse piste.');
  });
  $('duel-pol-barrage').addEventListener('click', () => { jeu.deployer_barrage_cible(); });
  $('duel-pol-reserve').addEventListener('click', () => { jeu.engager_reserve_cible(); });
  $('duel-pol-metro').addEventListener('click', () => {
    afficherRetour(jeu.metro_basculer_cible() || 'Aucune station proche.');
  });
  $('cam-auto').addEventListener('change', (e) => jeu.set_camera_auto(e.target.checked));

  // ---- Replay partageable, musique procédurale et export vidéo (étape 9)
  const audio = new AudioProcedural();
  $('btn-audio').addEventListener('click', () => {
    const on = audio.basculer();
    $('btn-audio').textContent = on ? '🔊' : '🔇';
  });
  const partagerReplay = async () => {
    const code = jeu.exporter_replay();
    const url = `${location.origin}${location.pathname}?replay=${code}`;
    if (navigator.share) {
      try {
        await navigator.share({ title: 'Pavé — Replay de manifestation', text: 'Revois ma manifestation sur Pavé !', url });
        afficherRetour('🔗 Lien de replay partagé !');
        return;
      } catch { /* annulation : repli presse-papiers */ }
    }
    try {
      await navigator.clipboard.writeText(url);
      afficherRetour(`🔗 Lien copié (${code.length} car.) !`);
    } catch {
      prompt('Copie ce lien de replay :', url);
    }
  };
  const lancerLectureReplay = (code) => {
    try {
      jeu.charger_replay(code);
      $('ecran-bilan').hidden = true;
      toutFermer();
      $('bandeau-replay').hidden = false;
      $('replay-info').textContent = `Caméra libre · ${jeu.replay_nb_ordres()} ordre(s) enregistré(s)`;
      bilanAffiche = false;
      majObjectifs();
      majUiTactique();
    } catch (e) {
      afficherRetour('Replay invalide : ' + e);
    }
  };
  let exportEnCours = false;
  const lancerExportVideo = async () => {
    if (exportEnCours) return;
    exportEnCours = true;
    $('ecran-bilan').hidden = true;
    if (!jeu.manif_en_cours()) jeu.reprendre_libre();
    $('bandeau-export').hidden = false;
    $('export-texte').textContent = '🎬 Enregistrement vidéo…';
    $('export-barre').value = 0;
    try {
      const { blob, ext, type } = await exporterVideo(canvas, audio, 10, (p) => {
        $('export-barre').value = Math.round(p * 100);
      });
      const modeSortie = await telechargerOuPartager(blob, `pave-manif.${ext}`, type);
      afficherRetour(modeSortie === 'partage'
        ? `🎬 Vidéo .${ext} partagée !`
        : `🎬 Vidéo .${ext} téléchargée (${(blob.size / 1024).toFixed(0)} Ko) !`);
    } catch (e) {
      afficherRetour(String(e));
    } finally {
      $('bandeau-export').hidden = true;
      exportEnCours = false;
    }
  };
  $('btn-partager').addEventListener('click', partagerReplay);
  $('btn-bilan-partager').addEventListener('click', partagerReplay);
  $('btn-video').addEventListener('click', lancerExportVideo);
  $('btn-bilan-video').addEventListener('click', lancerExportVideo);
  $('btn-bilan-replay').addEventListener('click', () => lancerLectureReplay(jeu.exporter_replay()));
  $('btn-replay-quitter').addEventListener('click', () => {
    jeu.quitter_replay();
    $('bandeau-replay').hidden = true;
  });
  // ---- Réglages persistants (graphismes, son, interface) + qualité adaptative
  const simdDispo = (() => {
    try {
      return WebAssembly.validate(new Uint8Array([0,97,115,109,1,0,0,0,1,5,1,96,0,1,123,3,2,1,0,10,10,1,8,0,65,0,253,15,253,98,11]));
    } catch { return false; }
  })();
  $('m-simd').textContent = simdDispo ? 'disponible' : 'repli scalaire';
  const DEFAUT = {
    qualite: 'auto', resolution: 100, ombres: true, heure: 15, musique: false, volume: 70,
    texte: 15, etiquettes: true, fps: false, daltonien: false, contraste: false,
  };
  const lireStockage = (k) => { try { return localStorage.getItem(k); } catch { return null; } };
  const ecrireStockage = (k, v) => { try { localStorage.setItem(k, v); } catch { /* navigation privée */ } };
  const brut = lireStockage('pave_reglages');
  const premierLancement = brut === null;
  let reglages = { ...DEFAUT };
  try {
    if (brut) reglages = { ...DEFAUT, ...JSON.parse(brut) };
    else {
      // Reprise des anciens réglages séparés (versions précédentes).
      reglages.qualite = lireStockage('pave_qualite') || 'auto';
      reglages.daltonien = lireStockage('pave_daltonien') === '1';
      reglages.contraste = lireStockage('pave_contraste') === '1';
      reglages.texte = parseInt(lireStockage('pave_texte') || '15', 10) || 15;
    }
  } catch { reglages = { ...DEFAUT }; }
  const sauverReglages = () => ecrireStockage('pave_reglages', JSON.stringify(reglages));

  const NIVEAUX_Q = ['bas', 'moyen', 'eleve'];
  // Sur téléphone, la qualité automatique démarre en « moyen » puis monte si l'appareil suit.
  let idxQ = estMobile() ? 1 : 2;
  let fenetresBasses = 0;
  let fenetresHautes = 0;
  let echelleQualite = 1.0;
  const appliquerQualite = (q) => {
    jeu.set_qualite(q);
    echelleQualite = q === 'bas' ? 0.75 : (q === 'moyen' ? 0.9 : 1.0);
    echelleDpr = echelleQualite * reglages.resolution / 100;
    redimensionner();
  };
  const appliquerReglages = () => {
    const r = reglages;
    if (r.qualite !== 'auto') idxQ = Math.max(0, NIVEAUX_Q.indexOf(r.qualite));
    appliquerQualite(r.qualite === 'auto' ? NIVEAUX_Q[idxQ] : r.qualite);
    jeu.set_ombres(r.ombres);
    audio.setVolume(r.volume / 100);
    document.documentElement.style.setProperty('--taille-texte', `${r.texte}px`);
    document.body.classList.toggle('sans-etiquettes', !r.etiquettes);
    $('compteur-fps').hidden = !r.fps;
    document.body.classList.toggle('daltonien', r.daltonien);
    jeu.set_daltonien(r.daltonien);
    document.body.classList.toggle('contraste-eleve', r.contraste);
    // Contrôles
    $('choix-qualite').value = r.qualite;
    $('reglage-resolution').value = String(r.resolution);
    $('resolution-val').textContent = `${r.resolution} %`;
    $('reglage-ombres').checked = r.ombres;
    $('reglage-heure').value = String(r.heure);
    $('reglage-musique').checked = r.musique;
    $('reglage-volume').value = String(r.volume);
    $('volume-val').textContent = `${r.volume} %`;
    $('taille-texte').value = String(r.texte);
    $('taille-texte-val').textContent = `${r.texte} px`;
    $('reglage-etiquettes').checked = r.etiquettes;
    $('reglage-fps').checked = r.fps;
    $('opt-daltonien').checked = r.daltonien;
    $('opt-contraste').checked = r.contraste;
    $('btn-audio').textContent = audio.actif ? '🔊' : '🔇';
  };
  const lier = (id, cle, conv, evt = 'change') => $(id).addEventListener(evt, (e) => {
    reglages[cle] = conv(e.target);
    if (cle === 'musique') audio.activer(reglages.musique);
    appliquerReglages();
    sauverReglages();
  });
  lier('choix-qualite', 'qualite', (t) => t.value);
  lier('reglage-resolution', 'resolution', (t) => parseInt(t.value, 10), 'input');
  lier('reglage-ombres', 'ombres', (t) => t.checked);
  lier('reglage-heure', 'heure', (t) => parseFloat(t.value));
  lier('reglage-musique', 'musique', (t) => t.checked);
  lier('reglage-volume', 'volume', (t) => parseInt(t.value, 10), 'input');
  lier('taille-texte', 'texte', (t) => parseInt(t.value, 10), 'input');
  lier('reglage-etiquettes', 'etiquettes', (t) => t.checked);
  lier('reglage-fps', 'fps', (t) => t.checked);
  lier('opt-daltonien', 'daltonien', (t) => t.checked);
  lier('opt-contraste', 'contraste', (t) => t.checked);
  $('btn-audio').addEventListener('click', () => {
    reglages.musique = audio.actif;
    sauverReglages();
    appliquerReglages();
  });
  document.querySelectorAll('.onglet').forEach((o) => o.addEventListener('click', () => {
    document.querySelectorAll('.onglet').forEach((x) => x.classList.toggle('actif', x === o));
    document.querySelectorAll('.page-onglet').forEach((pg) => { pg.hidden = pg.dataset.page !== o.dataset.onglet; });
  }));
  let reglagesPremier = false;
  function ouvrirReglages(premier) {
    reglagesPremier = premier;
    $('reglages-bienvenue').hidden = !premier;
    $('reglages-surtitre').textContent = premier ? 'Premier lancement' : 'Réglages';
    $('btn-reglages-ok').textContent = premier ? 'Valider et continuer →' : 'Valider';
    afficherEcran('ecran-reglages', !premier);
  }
  function validerReglages() {
    sauverReglages();
    if (reglagesPremier) {
      reglagesPremier = false;
      afficherEcran('ecran-titre');
      ouvrirChoixTuto(true);
    } else {
      fermerEcran();
    }
  }
  $('btn-reglages-ok').addEventListener('click', validerReglages);
  $('btn-reglages-defaut').addEventListener('click', () => {
    reglages = { ...DEFAUT };
    audio.activer(false);
    appliquerReglages();
    sauverReglages();
  });
  appliquerReglages();
  $('titre-version').textContent = 'v' + mod.version();

  // ---- Heure
  const curseur = $('heure');
  const majHeure = () => {
    const txt = formatHeure(jeu.heure());
    $('heure-texte').textContent = txt;
    $('heure-badge').textContent = txt;
  };
  curseur.addEventListener('input', () => { jeu.set_heure(parseFloat(curseur.value)); majHeure(); });
  $('heure-auto').addEventListener('change', (e) => jeu.set_heure_auto(e.target.checked));
  jeu.set_heure(parseFloat(params.get('heure') || curseur.value));
  curseur.value = String(jeu.heure());
  majHeure();

  // ---- Appli mobile : installation, pause automatique, écran allumé, vibrations.
  initialiserInstallation({
    $,
    ouvrirEcran: (id) => afficherEcran(id, true),
    fermerEcran,
    annoncer: (m) => afficherRetour(m),
  });
  const verrou = new VerrouEcran();
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'hidden') {
      // On quitte l'appli (appel, autre appli…) : la partie se met en pause toute seule.
      if (enPartie && pileEcrans.length === 0 && $('ecran-bilan').hidden && jeu.manif_en_cours()) ouvrirPause();
      audio.ctx?.suspend?.();
    } else {
      if (audio.actif) audio.ctx?.resume?.();
    }
  });
  ['btn-metro', 'btn-fausse-piste', 'btn-ordre-police', 'btn-reserve', 'btn-manif-toggle', 'btn-brief-go',
    'btn-lancer-partie', 'duel-manif-metro', 'duel-manif-leurre', 'duel-pol-barrage', 'duel-pol-reserve']
    .forEach((id) => $(id)?.addEventListener('click', () => vibrer(14)));

  // ---- Premier écran : réglages au tout premier lancement, sinon menu titre.
  const replayUrl = params.get('replay');
  if (mode === 'carte' && replayUrl) {
    lancerLectureReplay(replayUrl);
  } else if (mode === 'carte' && params.get('menu') !== '0') {
    if (!params.get('heure')) jeu.set_heure(reglages.heure);
    curseur.value = String(jeu.heure());
    majHeure();
    jeu.aller_au_lieu('republique', 900);
    const tutoUrl = params.get('tuto');
    if (params.get('arcade') === '1') {
      sauverReglages();
      ouvrirArcade();
    } else if (tutoUrl === 'express' || tutoUrl === 'complet') {
      sauverReglages();
      demarrerTuto(tutoUrl);
    } else if (premierLancement) ouvrirReglages(true);
    else {
      afficherEcran('ecran-titre');
      if (params.get('jouer') === '1') afficherEcran('ecran-preparation', true);
    }
  }

  // ---- Banc d'essai
  $('bouton-pause').addEventListener('click', () => {
    jeu.set_pause(!jeu.pause());
    $('bouton-pause').textContent = jeu.pause() ? 'Reprendre' : 'Pause';
  });
  $('choix-agents').addEventListener('change', (e) => {
    params.set('agents', e.target.value);
    location.search = params.toString();
  });

  // ---- Étiquettes des lieux (positions calculées par le Rust, lues dans sa mémoire)
  const n = jeu.nb_etiquettes();
  const etiquettes = [];
  for (let i = 0; i < n; i++) {
    const el = document.createElement('div');
    el.className = 'etiquette' + (jeu.etiquette_importance(i) === 1 ? ' majeure' : '') + (jeu.etiquette_sensible(i) ? ' sensible' : '');
    el.textContent = jeu.etiquette_nom(i);
    $('etiquettes').appendChild(el);
    etiquettes.push({ el, x: -1, y: -1, a: -1, w: 0 });
  }
  const placerEtiquettes = () => {
    if (!n) return;
    const v = new Float32Array(wasm.memory.buffer, jeu.etiquettes_ptr(), n * 3);
    for (let i = 0; i < n; i++) {
      const e = etiquettes[i];
      const x = Math.round(v[i * 3]), y = Math.round(v[i * 3 + 1]), a = Math.round(v[i * 3 + 2] * 20) / 20;
      if (a !== e.a) { e.el.style.opacity = a; e.el.style.visibility = a > 0 ? 'visible' : 'hidden'; e.a = a; }
      if (a > 0 && (x !== e.x || y !== e.y)) {
        if (!e.w) e.w = e.el.offsetWidth;
        e.el.style.transform = `translate(${x - e.w / 2}px, ${y - 14}px)`;
        e.x = x; e.y = y;
      }
    }
  };

  $('chargement').hidden = true;
  $('m-generation').textContent = jeu.generation_ms().toFixed(0) + ' ms';

  // Mesures affichées 2× par seconde (mettre à jour le DOM à chaque image coûte cher).
  const stats = { fps: 0, sim: 0, rendu: 0, images: 0, debut: performance.now() };
  window.__pave = { stats, jeu, mod, mode, arcade };

  let avant = performance.now();
  const image = (t) => {
    const dt = t - avant;
    avant = t;
    jeu.frame(dt);
    placerEtiquettes();
    majUiTactique();
    stats.images++;
    stats.sim += jeu.sim_ms();
    stats.rendu += jeu.rendu_ms();
    const ecoule = t - stats.debut;
    if (ecoule >= 500) {
      stats.fps = (stats.images * 1000) / ecoule;
      stats.simMoy = stats.sim / stats.images;
      stats.renduMoy = stats.rendu / stats.images;
      if (reglages.qualite === 'auto') {
        if (stats.fps < 24 && idxQ > 0) {
          fenetresBasses++;
          fenetresHautes = 0;
          if (fenetresBasses >= 4) {
            idxQ--;
            fenetresBasses = 0;
            appliquerQualite(NIVEAUX_Q[idxQ]);
          }
        } else if (stats.fps > 52 && idxQ < 2) {
          fenetresHautes++;
          fenetresBasses = 0;
          if (fenetresHautes >= 8) {
            idxQ++;
            fenetresHautes = 0;
            appliquerQualite(NIVEAUX_Q[idxQ]);
          }
        } else {
          fenetresBasses = 0;
          fenetresHautes = 0;
        }
      }
      $('m-fps').textContent = stats.fps.toFixed(0);
      if (reglages.fps) $('compteur-fps').textContent = `${stats.fps.toFixed(0)} i/s`;
      $('m-qualite').textContent = `${jeu.qualite()} (${Math.round(echelleDpr * 100)} %)`;
      $('m-rendu').textContent = stats.renduMoy.toFixed(2) + ' ms';
      $('m-appels').textContent = jeu.appels_dessin();
      $('m-immeubles').textContent = jeu.immeubles_dessines().toLocaleString('fr-FR') + ' / ' + jeu.immeubles().toLocaleString('fr-FR');
      $('m-agents').textContent = jeu.agents().toLocaleString('fr-FR');
      $('m-sim').textContent = stats.simMoy.toFixed(2) + ' ms';
      $('m-tick').textContent = jeu.tick();
      if (mode === 'carte') {
        verrou.maj(enPartie && jeu.manif_en_cours() && document.visibilityState === 'visible');
        $('chrono-partie').textContent = formatChrono(jeu.temps_restant_s());
        $('cam-auto').checked = jeu.camera_auto();
        if (jeu.arcade_actif()) arcade.maj();
        else if (jeu.partie_terminee() && !bilanAffiche) afficherBilan();
        $('c-marche').textContent = jeu.manif_en_marche().toLocaleString('fr-FR');
        $('c-ralenti').textContent = (jeu.manif_ralentis() + jeu.manif_nasse()).toLocaleString('fr-FR');
        $('c-etire').textContent = formatDist(jeu.manif_etirement_m());
        $('c-avance').textContent = Math.round(jeu.manif_avancee_pct()) + ' %';
        $('pol-unites').textContent = `${jeu.police_unites_actives()} / ${jeu.police_reserves()}`;
        $('pol-rens').textContent = jeu.camp() === 'manifestants'
          ? `${jeu.police_unites_reperees()} rep.`
          : `${jeu.police_couverture_pct()} %`;
        $('pol-radio').textContent = jeu.police_saturation_radio_pct() + ' %';
        $('pol-mobile').textContent = jeu.police_saturation_mobile_pct() + ' %';
        const op = Math.round(jeu.societe_opinion());
        $('soc-opinion').textContent = (op > 0 ? '+' : '') + op;
        $('curseur-opinion').style.left = `${((op + 100) * 0.5).toFixed(1)}%`;
        $('soc-indecis').textContent = Math.round(jeu.societe_indecis());
        const tens = Math.round(jeu.societe_tension());
        $('soc-tension').textContent = tens;
        $('rempl-tension').style.width = `${tens}%`;
        audio.setTension(tens);
        const nMed = jeu.nb_medias();
        if (nMed > 0) {
          if (++mediaTick % 12 === 0) mediaIdx = (mediaIdx + 1) % nMed;
          $('une-journal').textContent = jeu.media_nom(mediaIdx);
          $('une-texte').textContent = jeu.media_une(mediaIdx);
        }
        const evNom = jeu.evenement_nom();
        $('alerte-evenement').hidden = !evNom;
        if (evNom) {
          $('ev-nom').textContent = `⚡ ${evNom} —`;
          $('ev-desc').textContent = jeu.evenement_description();
          $('ev-chrono').textContent = `(${jeu.evenement_secondes()} s)`;
        }
      }
      if ($('heure-auto').checked || mode === 'carte') { curseur.value = String(jeu.heure()); majHeure(); }
      stats.images = 0; stats.sim = 0; stats.rendu = 0; stats.debut = t;
    }
    requestAnimationFrame(image);
  };
  requestAnimationFrame(image);
}

if ('serviceWorker' in navigator && location.protocol === 'https:') {
  navigator.serviceWorker.register('./sw.js').catch(() => { /* hors ligne indisponible, pas grave */ });
}

demarrer();
