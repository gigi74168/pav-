// Mode Arcade : préparation en 4 étapes (parcours, ambiance, manifs sauvages, police),
// partie de 5 minutes avec un HUD minimal, puis bilan « normalité » avec étoiles.
// Toute la simulation est en Rust (crates/sim/src/arcade.rs, crates/game/src/arcade_jeu.rs).

const PARCOURS = [
  { id: 'rep_bas_nat', nom: 'République → Bastille → Nation', info: 'Le grand classique : larges boulevards, idéal pour commencer.', vue: 'bastille', d: 1500 },
  { id: 'bas_concorde', nom: 'Bastille → Châtelet → Concorde', info: 'Plein centre, rues plus serrées et ministères pas loin.', vue: 'chatelet', d: 1500 },
  { id: 'montpar_italie', nom: 'Montparnasse → Denfert → Italie', info: 'Rive gauche, avenues larges et calmes.', vue: 'denfert', d: 1500 },
  { id: 'concorde_etoile', nom: 'Concorde → Arc de Triomphe', info: 'Les Champs-Élysées : court, prestigieux… et très surveillé.', vue: 'concorde', d: 1300 },
  { id: 'rive_gauche', nom: 'Assemblée → St-Germain → Bastille', info: 'Départ devant l\'Assemblée : zones sensibles partout.', vue: 'saint_germain', d: 1600 },
];
const AMBIANCES = [
  { id: 'calme', ico: '🕊', nom: 'Calme', info: 'Ambiance familiale, peu de risques de heurts.' },
  { id: 'animee', ico: '📣', nom: 'Animée', info: 'Slogans, fumigènes, un peu de tension : le mode normal.' },
  { id: 'tendue', ico: '🔥', nom: 'Tendue', info: 'Colère dans l\'air : plus de violence possible, manifs sauvages plus grosses.' },
];
const ETAPES = [
  { titre: 'Choisis le parcours', aide: 'Le cortège principal suivra ce trajet. Le ruban s\'affiche sur la carte.' },
  { titre: 'Quelle ambiance ?', aide: 'Plus c\'est tendu, plus il y a de risques de violence.' },
  { titre: 'Les manifs sauvages', aide: 'Touche la carte pour poser jusqu\'à 3 petits cortèges. Chacun file vers le lieu sensible le plus proche (balise rouge).' },
  { titre: 'Poste la police', aide: 'Touche la carte pour placer jusqu\'à 6 unités. 🛡 Encadrer accompagne une manif sauvage ; 🚧 Bloquer la stoppe, mais ça fait monter la tension.' },
];
const ETATS = {
  en_route: ['🟠', 'en route'], encadree: ['🟢', 'encadrée'], rassemblee: ['🟢', 'rassemblement OK'],
  bloquee: ['⚪', 'bloquée'], debordement: ['🔴', 'débordement !'],
};
const CRITERES = [
  ['🚶', 'Cortège arrivé', 30], ['🕊', 'Calme', 25], ['✊', 'Revendications entendues', 25],
  ['🟢', 'Manifs sauvages encadrées', 10], ['🤝', 'Sans heurts', 10],
];

export class Arcade {
  /** ctx : { jeu, $, canvas, annoncer(msg), majPhase(), quitter(), vibrer() } */
  constructor(ctx) {
    this.ctx = ctx;
    this.jeu = ctx.jeu;
    this.$ = ctx.$;
    this.etape = -1;
    this.parcours = PARCOURS[0].id;
    this.ambiance = 'animee';
    this.enJeu = false;
    this.bilanVu = false;
    this._construire();
    this._ecouterCarte();
  }

  _construire() {
    const $ = this.$;
    const grille = (liste, cls, rendu) => liste.map(rendu).join('');
    $('arcade-parcours').innerHTML = grille(PARCOURS, '', (p) =>
      `<button type="button" class="carte-arcade" data-parcours="${p.id}"><strong>${p.nom}</strong><small>${p.info}</small></button>`);
    $('arcade-ambiances').innerHTML = grille(AMBIANCES, '', (a) =>
      `<button type="button" class="carte-arcade ambiance-${a.id}" data-ambiance="${a.id}"><span class="ico">${a.ico}</span><strong>${a.nom}</strong><small>${a.info}</small></button>`);
    document.querySelectorAll('[data-parcours]').forEach((b) => b.addEventListener('click', () => this.choisirParcours(b.dataset.parcours)));
    document.querySelectorAll('[data-ambiance]').forEach((b) => b.addEventListener('click', () => this.choisirAmbiance(b.dataset.ambiance)));
    $('arcade-suivant').addEventListener('click', () => this.suivant());
    $('arcade-retour').addEventListener('click', () => this.precedent());
    $('arcade-sauv-hasard').addEventListener('click', () => { this.jeu.arcade_auto_sauvages(); this._majListes(); });
    $('arcade-sauv-annuler').addEventListener('click', () => { this.jeu.arcade_retirer_dernier('sauvage'); this._majListes(); });
    $('arcade-sauv-aucune').addEventListener('click', () => { this.jeu.arcade_vider('sauvage'); this._majListes(); });
    $('arcade-pol-auto').addEventListener('click', () => { this.jeu.arcade_auto_police(); this._majListes(); });
    $('arcade-pol-annuler').addEventListener('click', () => { this.jeu.arcade_retirer_dernier('police'); this._majListes(); });
    document.querySelectorAll('[data-posture]').forEach((b) => b.addEventListener('click', () => this.posture(b.dataset.posture)));
    document.querySelectorAll('[data-vitesse]').forEach((b) => b.addEventListener('click', () => {
      document.querySelectorAll('[data-vitesse]').forEach((x) => x.classList.toggle('actif', x === b));
      this.jeu.set_vitesse_sim(parseFloat(b.dataset.vitesse));
    }));
    $('arcade-pause').addEventListener('click', () => this.ctx.ouvrirPause());
    $('arcade-rejouer').addEventListener('click', () => this.ouvrir(true));
    $('arcade-menu').addEventListener('click', () => this.ctx.quitter());
  }

  /** Un tap (pas un glisser) sur la carte selon l'étape : sauvage, police ou ordre en jeu. */
  _ecouterCarte() {
    const c = this.ctx.canvas;
    let debut = null;
    c.addEventListener('pointerdown', (e) => {
      if (e.button !== 0 && e.pointerType === 'mouse') return;
      debut = { x: e.clientX, y: e.clientY, id: e.pointerId };
    });
    c.addEventListener('pointerup', (e) => {
      if (!debut || debut.id !== e.pointerId) return;
      // Un « tap » = le doigt (ou la souris) n'a presque pas bougé : sinon c'est un glisser de caméra.
      const tap = Math.hypot(e.clientX - debut.x, e.clientY - debut.y) < 12;
      debut = null;
      if (!tap || document.body.classList.contains('menu-ouvert')) return;
      const quoi = this.enJeu ? 'jeu' : (this.etape === 2 ? 'sauvage' : (this.etape === 3 ? 'police' : null));
      if (!quoi) return;
      const r = c.getBoundingClientRect();
      const msg = this.jeu.arcade_tap(quoi, e.clientX - r.left, e.clientY - r.top);
      if (msg) { this.ctx.annoncer(msg); this.ctx.vibrer(); }
      this._majListes();
    });
  }

  /** Ouvre l'assistant (depuis le menu titre, ou « Rejouer » en gardant les choix). */
  ouvrir(garderChoix = false) {
    if (!garderChoix) { this.parcours = PARCOURS[0].id; this.ambiance = 'animee'; }
    this.enJeu = false;
    this.bilanVu = false;
    this.jeu.set_vitesse_sim(1);
    document.querySelectorAll('[data-vitesse]').forEach((x) => x.classList.toggle('actif', x.dataset.vitesse === '1'));
    this.$('bilan-arcade').hidden = true;
    this.$('hud-arcade').hidden = true;
    document.body.classList.add('arcade');
    document.body.classList.remove('arcade-jeu');
    this.jeu.arcade_commencer(this.parcours, this.ambiance);
    this.$('assistant-arcade').hidden = false;
    this.allerEtape(0);
  }

  quitter() {
    this.enJeu = false;
    this.etape = -1;
    document.body.classList.remove('arcade', 'arcade-jeu', 'arcade-carte');
    this.$('assistant-arcade').hidden = true;
    this.$('hud-arcade').hidden = true;
    this.$('bilan-arcade').hidden = true;
  }

  get actif() { return document.body.classList.contains('arcade'); }

  choisirParcours(id) {
    this.parcours = id;
    this.jeu.arcade_commencer(this.parcours, this.ambiance);
    const p = PARCOURS.find((x) => x.id === id);
    if (p) this.jeu.aller_au_lieu(p.vue, p.d);
    this._majChoix();
  }

  choisirAmbiance(id) {
    this.ambiance = id;
    this.jeu.arcade_set_ambiance(id);
    this._majChoix();
  }

  posture(p) {
    this.jeu.arcade_set_posture(p);
    document.querySelectorAll('[data-posture]').forEach((b) => b.classList.toggle('actif', b.dataset.posture === p));
  }

  allerEtape(i) {
    this.etape = i;
    const $ = this.$;
    $('arcade-titre').textContent = ETAPES[i].titre;
    $('arcade-aide').textContent = ETAPES[i].aide;
    $('arcade-num').textContent = `Étape ${i + 1} / 4`;
    document.querySelectorAll('.page-arcade').forEach((p) => { p.hidden = Number(p.dataset.etape) !== i; });
    document.querySelectorAll('.progres-arcade i').forEach((p, k) => {
      p.className = k < i ? 'fait' : (k === i ? 'courant' : '');
    });
    $('arcade-retour').textContent = i === 0 ? '← Menu' : '← Retour';
    $('arcade-suivant').textContent = i === 3 ? 'C\'est parti ! ▶' : 'Suivant →';
    $('arcade-suivant').classList.toggle('go', i === 3);
    document.body.classList.toggle('arcade-carte', i >= 2);
    if (i === 0) {
      const p = PARCOURS.find((x) => x.id === this.parcours);
      if (p) this.jeu.aller_au_lieu(p.vue, p.d);
    }
    if (i === 2 || i === 3) {
      const p = PARCOURS.find((x) => x.id === this.parcours);
      if (p) this.jeu.aller_au_lieu(p.vue, p.d + 300);
    }
    if (i === 3) this.posture('encadrer');
    this._majChoix();
    this._majListes();
  }

  suivant() {
    if (this.etape < 3) return this.allerEtape(this.etape + 1);
    this.lancer();
  }

  precedent() {
    if (this.etape > 0) return this.allerEtape(this.etape - 1);
    this.ctx.quitter();
  }

  lancer() {
    this.$('assistant-arcade').hidden = true;
    this.$('hud-arcade').hidden = false;
    document.body.classList.remove('arcade-carte');
    document.body.classList.add('arcade-jeu');
    this.etape = -1;
    this.enJeu = true;
    this.posture('encadrer');
    this.jeu.arcade_lancer();
    this.ctx.majPhase?.();
    this.ctx.vibrer();
    this.maj();
  }

  _majChoix() {
    document.querySelectorAll('[data-parcours]').forEach((b) => b.classList.toggle('actif', b.dataset.parcours === this.parcours));
    document.querySelectorAll('[data-ambiance]').forEach((b) => b.classList.toggle('actif', b.dataset.ambiance === this.ambiance));
  }

  _majListes() {
    const j = this.jeu;
    const $ = this.$;
    $('arcade-nb-sauv').textContent = `${j.arcade_nb_sauvages()} / ${j.arcade_max_sauvages()}`;
    $('arcade-nb-pol').textContent = `${j.arcade_nb_police()} / ${j.arcade_max_police()}`;
    const ul = $('arcade-liste-sauv');
    ul.textContent = '';
    for (let i = 0; i < j.arcade_nb_sauvages(); i++) {
      const li = document.createElement('li');
      li.textContent = `🟠 Sauvage ${i + 1} → ${j.arcade_sauvage_cible(i)}`;
      ul.appendChild(li);
    }
    if (!j.arcade_nb_sauvages()) {
      const li = document.createElement('li');
      li.className = 'vide';
      li.textContent = 'Aucune pour l\'instant (c\'est permis !)';
      ul.appendChild(li);
    }
  }

  /** Mise à jour du HUD (2× par seconde) et du bilan en fin de partie. */
  maj() {
    if (!this.enJeu) return;
    const j = this.jeu;
    const $ = this.$;
    const n = Math.round(j.arcade_normalite());
    $('arcade-score').textContent = n;
    $('arcade-jauge').style.width = `${n}%`;
    $('arcade-jauge').style.background = n >= 70 ? 'var(--vert)' : (n >= 50 ? 'var(--or)' : 'var(--accent)');
    $('arcade-etoiles-hud').textContent = '★'.repeat(j.arcade_etoiles()) + '☆'.repeat(3 - j.arcade_etoiles());
    const s = Math.max(0, j.temps_restant_s());
    $('arcade-chrono').textContent = `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
    $('arcade-p-rev').textContent = Math.round(j.arcade_points(2));
    $('arcade-p-calme').textContent = Math.round(j.arcade_points(1));
    $('arcade-p-avance').textContent = Math.round(j.arcade_points(0));
    const sv = $('arcade-sauv-hud');
    sv.textContent = '';
    for (let i = 0; i < j.arcade_nb_sauvages(); i++) {
      const [ico, txt] = ETATS[j.arcade_sauvage_etat(i)] || ['•', ''];
      const sp = document.createElement('span');
      sp.textContent = `${ico} ${txt}`;
      sp.title = `Manif sauvage vers ${j.arcade_sauvage_cible(i)}`;
      sv.appendChild(sp);
    }
    if (j.partie_terminee() && !this.bilanVu) this.bilan();
  }

  bilan() {
    this.bilanVu = true;
    this.enJeu = false;
    const j = this.jeu;
    const $ = this.$;
    const n = Math.round(j.arcade_normalite());
    const e = j.arcade_etoiles();
    $('hud-arcade').hidden = true;
    document.body.classList.remove('arcade-jeu');
    $('bilan-arcade-score').textContent = n;
    $('bilan-arcade-etoiles').innerHTML = [0, 1, 2].map((k) => `<i class="${k < e ? 'pleine' : ''}" style="animation-delay:${0.25 + k * 0.25}s">★</i>`).join('');
    $('bilan-arcade-titre').textContent = e === 3 ? 'Manif parfaite !' : (e === 2 ? 'Belle journée !' : (e === 1 ? 'Pas mal, peut mieux faire' : 'Journée ratée…'));
    $('bilan-arcade-une').textContent = `« ${j.arcade_une()} »`;
    const ul = $('bilan-arcade-details');
    ul.textContent = '';
    CRITERES.forEach(([ico, nom, max], k) => {
      const v = j.arcade_points(k);
      const li = document.createElement('li');
      li.innerHTML = `<span>${ico} ${nom}</span><i><b style="width:${Math.round((v / max) * 100)}%"></b></i><em class="mono">${Math.round(v)}/${max}</em>`;
      ul.appendChild(li);
    });
    const deb = j.arcade_debordements();
    $('bilan-arcade-note').textContent = deb > 0
      ? `⚠ ${deb} débordement${deb > 1 ? 's' : ''} devant un lieu sensible : poste la police sur le trajet des manifs sauvages !`
      : (j.arcade_nb_sauvages() > 0 ? '👍 Aucune manif sauvage n\'a débordé.' : '');
    $('bilan-arcade').hidden = false;
    this.ctx.vibrer(30);
  }
}
