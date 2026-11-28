// Colle minimale : vérifications, chargement du wasm, boucle d'affichage, entrées.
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

async function demarrer() {
  if (typeof WebAssembly !== 'object') {
    return echec("Ton navigateur ne gère pas WebAssembly. Mets-le à jour ou essaie Firefox, Chrome, Edge ou Safari.");
  }
  if (!webgl2Disponible()) {
    return echec("Ton navigateur ou ta carte graphique ne gère pas WebGL2, nécessaire pour Pavé. " +
      "Essaie une version récente de Firefox, Chrome, Edge ou Safari, ou active l'accélération matérielle.");
  }

  let mod;
  try {
    mod = await import('./pkg/pave_game.js');
    await mod.default({ module_or_path: new URL('./pkg/pave_game_bg.wasm', import.meta.url) });
  } catch (e) {
    return echec("Le jeu n'a pas pu être chargé (connexion coupée ?). Recharge la page. Détail : " + e);
  }

  const params = new URLSearchParams(location.search);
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
      jeu?.resize(w, h);
    }
  };
  redimensionner();
  try {
    jeu = new mod.Game(canvas, agents, graine);
  } catch (e) {
    return echec(String(e));
  }
  window.addEventListener('resize', redimensionner);
  canvas.addEventListener('webglcontextlost', (e) => {
    e.preventDefault();
    echec("La carte graphique a perdu le contexte d'affichage. Recharge la page.");
  });

  $('chargement').hidden = true;

  // Mesures affichées 2× par seconde (mettre à jour le DOM à chaque image coûte cher).
  const stats = { fps: 0, sim: 0, rendu: 0, images: 0, debut: performance.now() };
  window.__pave = { stats, jeu, mod };

  $('bouton-pause').addEventListener('click', () => {
    jeu.set_pause(!jeu.pause());
    $('bouton-pause').textContent = jeu.pause() ? 'Reprendre' : 'Pause';
  });
  $('choix-agents').addEventListener('change', (e) => {
    params.set('agents', e.target.value);
    location.search = params.toString();
  });
  window.addEventListener('keydown', (e) => {
    if (e.code === 'Space' && e.target === document.body) {
      e.preventDefault();
      $('bouton-pause').click();
    }
  });

  let avant = performance.now();
  const image = (t) => {
    const dt = t - avant;
    avant = t;
    jeu.frame(dt);
    stats.images++;
    stats.sim += jeu.sim_ms();
    stats.rendu += jeu.rendu_ms();
    const ecoule = t - stats.debut;
    if (ecoule >= 500) {
      stats.fps = (stats.images * 1000) / ecoule;
      $('m-fps').textContent = stats.fps.toFixed(0);
      $('m-agents').textContent = jeu.agents().toLocaleString('fr-FR');
      $('m-sim').textContent = (stats.sim / stats.images).toFixed(2) + ' ms';
      $('m-rendu').textContent = (stats.rendu / stats.images).toFixed(2) + ' ms';
      $('m-tick').textContent = jeu.tick();
      stats.simMoy = stats.sim / stats.images;
      stats.renduMoy = stats.rendu / stats.images;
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
