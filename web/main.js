// Colle minimale : vérifications, chargement du wasm, boucle d'affichage, entrées, étiquettes.
// Toute la logique du jeu est en Rust (pkg/pave_game_bg.wasm).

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
  // Résolution : pixels réels de l'écran, plafonnés à 2× (gros gain sur mobile, invisible à l'œil).
  const redimensionner = () => {
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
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
  const fin = (e) => jeu.pointeur_haut(e.pointerId);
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
    if (jeu.touche(e.code, bas)) e.preventDefault();
    if (bas && e.code === 'Space' && mode === 'banc') {
      e.preventDefault();
      $('bouton-pause').click();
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

  // ---- Heure
  const curseur = $('heure');
  const majHeure = () => { $('heure-texte').textContent = formatHeure(jeu.heure()); };
  curseur.addEventListener('input', () => { jeu.set_heure(parseFloat(curseur.value)); majHeure(); });
  $('heure-auto').addEventListener('change', (e) => jeu.set_heure_auto(e.target.checked));
  jeu.set_heure(parseFloat(params.get('heure') || curseur.value));
  curseur.value = String(jeu.heure());
  majHeure();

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
  window.__pave = { stats, jeu, mod, mode };

  let avant = performance.now();
  const image = (t) => {
    const dt = t - avant;
    avant = t;
    jeu.frame(dt);
    placerEtiquettes();
    stats.images++;
    stats.sim += jeu.sim_ms();
    stats.rendu += jeu.rendu_ms();
    const ecoule = t - stats.debut;
    if (ecoule >= 500) {
      stats.fps = (stats.images * 1000) / ecoule;
      stats.simMoy = stats.sim / stats.images;
      stats.renduMoy = stats.rendu / stats.images;
      $('m-fps').textContent = stats.fps.toFixed(0);
      $('m-rendu').textContent = stats.renduMoy.toFixed(2) + ' ms';
      $('m-appels').textContent = jeu.appels_dessin();
      $('m-immeubles').textContent = jeu.immeubles_dessines().toLocaleString('fr-FR') + ' / ' + jeu.immeubles().toLocaleString('fr-FR');
      $('m-agents').textContent = jeu.agents().toLocaleString('fr-FR');
      $('m-sim').textContent = stats.simMoy.toFixed(2) + ' ms';
      $('m-tick').textContent = jeu.tick();
      if ($('heure-auto').checked) { curseur.value = String(jeu.heure()); majHeure(); }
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
