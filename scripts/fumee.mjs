// Test de fumée : ouvre le jeu dans Chromium, vérifie qu'il tourne et mesure les perfs.
// usage : node scripts/fumee.mjs <url> [agents...]
import { chromium } from 'playwright';

const url = process.argv[2] || 'http://127.0.0.1:8000/';
const tailles = process.argv.slice(3).map(Number);
const navigateur = await chromium.launch();
let ok = true;
for (const agents of tailles.length ? tailles : [5000]) {
  const page = await navigateur.newPage({ viewport: { width: 1280, height: 720 } });
  const erreurs = [];
  page.on('pageerror', (e) => erreurs.push(e.message));
  page.on('console', (m) => m.type() === 'error' && erreurs.push(m.text()));
  await page.goto(`${url}?agents=${agents}`);
  await page.waitForFunction(() => window.__pave && (window.__pave.erreur || window.__pave.stats?.simMoy !== undefined), null, { timeout: 30000 });
  await page.waitForTimeout(4000);
  const r = await page.evaluate(() => ({
    erreur: window.__pave.erreur, fps: window.__pave.stats.fps,
    sim: window.__pave.stats.simMoy, rendu: window.__pave.stats.renduMoy,
    tick: window.__pave.jeu?.tick(),
  }));
  console.log(`${agents} agents : ${r.fps?.toFixed(0)} img/s, sim ${r.sim?.toFixed(2)} ms/tick, rendu CPU ${r.rendu?.toFixed(2)} ms, tick ${r.tick}`);
  if (r.erreur || erreurs.length || !(r.tick > 0)) {
    console.error('ÉCHEC :', r.erreur || erreurs.join('\n'));
    ok = false;
  }
  if (process.env.CAPTURE) await page.screenshot({ path: process.env.CAPTURE });
  await page.close();
}
await navigateur.close();
process.exit(ok ? 0 : 1);
