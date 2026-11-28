// Test de fumée : ouvre le jeu dans Chromium, vérifie qu'il tourne et mesure les perfs.
// usage : node scripts/fumee.mjs <url> [carte] [banc:2000 banc:5000 ...]
// Variable CAPTURE=dossier : enregistre une capture par cas.
import { chromium } from 'playwright';

const url = process.argv[2] || 'http://127.0.0.1:8000/';
const cas = process.argv.slice(3);
const navigateur = await chromium.launch({ args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
let ok = true;
for (const c of cas.length ? cas : ['carte', 'banc:5000']) {
  const [mode, agents] = c.split(':');
  const page = await navigateur.newPage({ viewport: { width: 1280, height: 720 } });
  const erreurs = [];
  page.on('pageerror', (e) => erreurs.push(e.message));
  page.on('console', (m) => {
    if (m.type() === 'error' || (m.type() === 'warning' && /webgl|gl_/i.test(m.text()))) {
      erreurs.push(m.text());
    }
  });
  const q = mode === 'banc' ? `?mode=banc&agents=${agents || 5000}` : (agents ? `?${agents}` : '');
  await page.goto(url + q);
  await page.waitForFunction(() => window.__pave && (window.__pave.erreur || window.__pave.stats?.renduMoy !== undefined), null, { timeout: 60000 });
  await page.waitForTimeout(3000);
  const r = await page.evaluate(() => ({
    erreur: window.__pave.erreur, fps: window.__pave.stats.fps,
    sim: window.__pave.stats.simMoy, rendu: window.__pave.stats.renduMoy,
    tick: window.__pave.jeu?.tick(), gen: window.__pave.jeu?.generation_ms(),
    imm: window.__pave.jeu?.immeubles_dessines(), appels: window.__pave.jeu?.appels_dessin(),
  }));
  if (mode === 'banc') {
    console.log(`banc ${agents} agents : ${r.fps?.toFixed(0)} img/s, sim ${r.sim?.toFixed(2)} ms/tick, rendu CPU ${r.rendu?.toFixed(2)} ms, tick ${r.tick}`);
  } else {
    console.log(`carte ${q} : ${r.fps?.toFixed(0)} img/s, génération ${r.gen?.toFixed(0)} ms, rendu CPU ${r.rendu?.toFixed(2)} ms, ${r.imm} immeubles dessinés, ${r.appels} appels`);
  }
  const echoue = r.erreur || erreurs.length || (mode === 'banc' && !(r.tick > 0));
  if (echoue) {
    console.error('ÉCHEC :', r.erreur || erreurs.join('\n'));
    ok = false;
  }
  if (process.env.CAPTURE) await page.screenshot({ path: `${process.env.CAPTURE}/${c.replace(/[^a-z0-9]+/gi, '_')}.png` });
  await page.close();
}
await navigateur.close();
process.exit(ok ? 0 : 1);
