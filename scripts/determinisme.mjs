// Vérifie que le wasm livré (dist/) produit exactement la même empreinte que le natif.
// usage : node scripts/determinisme.mjs [dist]
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { resolve } from 'node:path';

const dist = resolve(process.argv[2] || 'dist');
const mod = await import(pathToFileURL(resolve(dist, 'pkg/pave_game.js')));
await mod.default({ module_or_path: readFileSync(resolve(dist, 'pkg/pave_game_bg.wasm')) });

const attendu = readFileSync(new URL('./golden.txt', import.meta.url), 'utf8').trim();
const obtenu = mod.sonde_determinisme(12345, 1000, 200);
console.log(`empreinte wasm : ${obtenu}  (référence native : ${attendu})`);
if (obtenu !== attendu) {
  console.error('ÉCHEC : la simulation wasm diverge du natif !');
  process.exit(1);
}
console.log('OK : simulation wasm et natif identiques au bit près.');

const villeAttendue = readFileSync(new URL('./golden-ville.txt', import.meta.url), 'utf8').trim();
const ville = mod.empreinte_ville();
console.log(`empreinte ville wasm : ${ville}  (référence native : ${villeAttendue})`);
if (ville !== villeAttendue) {
  console.error('ÉCHEC : la ville générée dans le wasm diffère du natif !');
  process.exit(1);
}
console.log('OK : ville wasm et natif identiques au bit près.');

const grapheAttendu = readFileSync(new URL('./golden-graphe.txt', import.meta.url), 'utf8').trim();
const graphe = mod.empreinte_graphe_mobilier();
console.log(`empreinte graphe/mobilier wasm : ${graphe}  (référence native : ${grapheAttendu})`);
if (graphe !== grapheAttendu) {
  console.error('ÉCHEC : le graphe ou le mobilier wasm diffère du natif !');
  process.exit(1);
}
console.log('OK : graphe et mobilier wasm et natif identiques au bit près.');

const manifAttendue = readFileSync(new URL('./golden-manif.txt', import.meta.url), 'utf8').trim();
const manif = mod.sonde_manif(12345, 2000, 100);
console.log(`empreinte manif wasm : ${manif}  (référence native : ${manifAttendue})`);
if (manif !== manifAttendue) {
  console.error('ÉCHEC : la foule sur graphe wasm diffère du natif !');
  process.exit(1);
}
console.log('OK : foule sur graphe wasm et natif identiques au bit près.');

const policeAttendue = readFileSync(new URL('./golden-police.txt', import.meta.url), 'utf8').trim();
const police = mod.sonde_police(12345, 1500, 80);
console.log(`empreinte police/IA wasm : ${police}  (référence native : ${policeAttendue})`);
if (police !== policeAttendue) {
  console.error('ÉCHEC : la simulation police/IA wasm diffère du natif !');
  process.exit(1);
}
console.log('OK : police et IA wasm et natif identiques au bit près.');

const societeAttendue = readFileSync(new URL('./golden-societe.txt', import.meta.url), 'utf8').trim();
const societe = mod.sonde_societe(12345, 1200, 140);
console.log(`empreinte société wasm : ${societe}  (référence native : ${societeAttendue})`);
if (societe !== societeAttendue) {
  console.error('ÉCHEC : le moteur société/médias/événements wasm diffère du natif !');
  process.exit(1);
}
console.log('OK : société, médias et événements wasm et natif identiques au bit près.');

const arcadeAttendue = readFileSync(new URL('./golden-arcade.txt', import.meta.url), 'utf8').trim();
const arcade = mod.sonde_arcade(12345, 1200, 300);
console.log(`empreinte arcade wasm : ${arcade}  (référence native : ${arcadeAttendue})`);
if (arcade !== arcadeAttendue) {
  console.error('ÉCHEC : le mode Arcade wasm diffère du natif !');
  process.exit(1);
}
console.log('OK : mode Arcade wasm et natif identiques au bit près.');
