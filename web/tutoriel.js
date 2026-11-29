// Tutoriel interactif pas à pas : une bulle explique chaque mécanique et attend que le joueur
// fasse l'action (déplacer la caméra, modifier le parcours, lancer le cortège…) avant de continuer.
// Deux versions : « express » (l'essentiel) et « complet » (toutes les mécaniques).

const angle = (a, b) => {
  let d = Math.abs(a - b) % (Math.PI * 2);
  return d > Math.PI ? Math.PI * 2 - d : d;
};

/**
 * Étapes du tutoriel.
 * - `v` : versions concernées ('e' express, 'c' complet).
 * - `cible` : élément mis en valeur (sélecteur CSS), `voile` : assombrir le reste de l'écran.
 * - `action` : consigne à réaliser ; `fait(t)` : vrai quand c'est fait ; `clic` : sélecteur dont le clic valide.
 * - `avant(t)` : préparation de l'étape (outil, caméra…).
 */
const ETAPES = [
  {
    v: 'ec', titre: 'Bienvenue dans Pavé !',
    texte: 'Tu vas organiser une manifestation dans Paris : choisir le parcours, faire avancer le cortège jusqu\'à l\'arrivée et garder l\'opinion publique de ton côté. En face, la police (jouée par l\'IA) va essayer de tout canaliser. On fait le tour ensemble ?',
  },
  {
    v: 'ec', titre: 'Se déplacer', haut: true,
    texte: 'La carte, c\'est Paris en 3D, vue comme une maquette.',
    action: 'Clique-glisse sur la carte (ou glisse un doigt) pour te déplacer. Au clavier : Z Q S D ou les flèches.',
    avant: (t) => { t.jeu.set_outil('explorer'); t.ctx.majUi(); },
    fait: (t) => Math.hypot(t.cam()[0] - t.ref.cam[0], t.cam()[1] - t.ref.cam[1]) > 60,
  },
  {
    v: 'ec', titre: 'Zoomer', haut: true,
    texte: 'De loin tu vois toute la ville, de près chaque manifestant avec sa pancarte.',
    action: 'Zoome avec la molette de la souris (ou pince avec deux doigts), puis reviens à une vue moyenne.',
    fait: (t) => Math.abs(t.cam()[2] / t.ref.cam[2] - 1) > 0.3,
  },
  {
    v: 'c', titre: 'Tourner la vue', haut: true, cible: '#panneau',
    texte: 'Tu peux faire pivoter la maquette pour regarder derrière les immeubles. Les boutons en bas à droite font pareil (⟲ ⟳ tourner, ◢ incliner, ⌂ vue d\'ensemble).',
    action: 'Fais tourner la caméra : clic droit + glisser, deux doigts qui tournent, ou A / E au clavier.',
    fait: (t) => angle(t.cam()[3], t.ref.cam[3]) > 0.3,
  },
  {
    v: 'ec', titre: 'Le parcours du cortège', haut: true, cible: '[data-outil="parcours"]',
    texte: 'Le ruban coloré, c\'est l\'itinéraire : départ en vert, étapes en jaune, arrivée en rouge. Les chevrons qui défilent montrent le sens de la marche.',
    action: 'Outil 📍 Parcours activé : clique sur une rue près du ruban pour ajouter une étape. (Clic droit sur un jalon pour le retirer.)',
    avant: (t) => {
      t.jeu.set_outil('parcours');
      t.jeu.aller_au_lieu('republique', 700);
      t.ctx.majUi();
    },
    fait: (t) => t.jeu.parcours_nb_etapes() !== t.ref.etapes || Math.abs(t.jeu.parcours_longueur_m() - t.ref.longueur) > 1,
  },
  {
    v: 'c', titre: 'Le panneau tactique', cible: '#btn-ouvrir-tiroir', voile: true,
    texte: 'Toutes les infos détaillées sont rangées dans un tiroir, pour garder l\'écran dégagé.',
    action: 'Ouvre le panneau ⚙ Tactique.',
    fait: () => !document.getElementById('panneau-tactique').hidden,
  },
  {
    v: 'c', titre: 'Analyser ton parcours', cible: '#infos-parcours', voile: true,
    texte: 'Distance, largeur minimale (sous 12 m, ça bouchonne !), ponts et goulets, durée estimée. Les zones sensibles ⚠ (ministères, Assemblée…) font grimper la tension si le cortège s\'en approche. Tu peux aussi charger un parcours tout prêt dans la liste juste au-dessus.',
  },
  {
    v: 'ec', titre: 'Coup d\'envoi !', cible: '#btn-manif-toggle', voile: true,
    texte: 'Tout est prêt, le cortège attend au départ.',
    action: 'Clique ▶ Démarrer (ou appuie sur Espace) pour lancer la manifestation.',
    avant: (t) => {
      const tiroir = document.getElementById('panneau-tactique');
      tiroir.hidden = true;
      document.getElementById('btn-ouvrir-tiroir').classList.remove('actif');
      if (!t.jeu.manif_en_cours()) document.getElementById('btn-manif-toggle').textContent = '▶ Démarrer';
    },
    fait: (t) => t.jeu.manif_en_cours(),
    apres: (t) => {
      t.jeu.set_camera_auto(true);
      document.getElementById('cam-auto').checked = true;
    },
  },
  {
    v: 'ec', titre: 'Opinion et tension', cible: '#bandeau-societe .jauges-soc', voile: true,
    texte: 'Opinion : de −100 (pour l\'ordre) à +100 (pour les manifestants). C\'est souvent elle qui décide de la victoire. Tension : si elle grimpe trop, ça dérape — débordements, dispersion, mauvaise presse. Ton job : avancer sans faire exploser la tension.',
  },
  {
    v: 'c', titre: 'Les médias', cible: '#bandeau-une', voile: true,
    texte: 'Les journaux commentent en direct, chacun avec sa ligne éditoriale. Leurs unes font bouger l\'opinion.',
    action: 'Clique sur le bandeau pour lire un autre journal.',
    clic: '#bandeau-une',
  },
  {
    v: 'c', titre: 'Accélérer le temps', cible: '#vitesse-sim', voile: true,
    texte: 'Une manif, c\'est long ! Tu peux accélérer jusqu\'à ×8 et revenir à ×1 quand ça chauffe. Le bouton ↺ ramène tout le monde au départ.',
    action: 'Passe la vitesse en ×2 ou plus.',
    fait: (t) => t.jeu.vitesse_sim() > 1,
  },
  {
    v: 'ec', titre: 'Le métro, ta carte maîtresse', cible: '#btn-metro', voile: true,
    texte: 'La station de métro la plus proche du centre de l\'écran peut faire sortir des renforts. Elle se recharge ensuite, alors choisis bien ton moment.',
    action: 'Clique 🚇 Métro.',
    clic: '#btn-metro',
  },
  {
    v: 'c', titre: 'La fausse piste', cible: '#btn-fausse-piste', voile: true,
    texte: 'Le leurre fait croire à la police que le cortège part ailleurs : elle envoie des unités au mauvais endroit pendant un moment. Idéal pour passer un pont ou un goulet.',
    action: 'Clique 🎭 Leurre.',
    clic: '#btn-fausse-piste',
  },
  {
    v: 'c', titre: 'La police et les imprévus', haut: true,
    texte: 'Les fourgons bleus et les lignes de boucliers, c\'est la police. Selon sa doctrine (escorte, contention, dispersion, nasse), elle accompagne… ou bloque. Des événements surprises ⚡ s\'affichent en haut de l\'écran : réagis vite ! Les journalistes en gilet PRESSE filment tout.',
  },
  {
    v: 'ec', titre: 'Fin de partie', cible: '#chrono-partie', voile: true, fin: true,
    texte: 'Ici, le temps restant. À la fin (ou avec le bouton Bilan), tu verras ton score, l\'opinion finale et les unes du lendemain. Échap ouvre le menu pause à tout moment. Tu es prêt·e, bonne manif !',
  },
];

export class Tutoriel {
  /** ctx : { jeu, majUi(), surFin(choix) } — choix : 'continuer' | 'menu' | 'quitter'. */
  constructor(ctx) {
    this.ctx = ctx;
    this.jeu = ctx.jeu;
    this.actif = false;
    this.etapes = [];
    this.i = 0;
    this.ref = {};
    this.valide = false;
    this.timerAvance = null;
    this._construireDom();
  }

  cam() {
    return this.jeu.camera_etat();
  }

  _construireDom() {
    const bulle = document.createElement('div');
    bulle.id = 'tuto';
    bulle.className = 'tuto-bulle carte-seul';
    bulle.hidden = true;
    bulle.setAttribute('role', 'dialog');
    bulle.setAttribute('aria-live', 'polite');
    bulle.innerHTML = `
      <div class="tuto-entete">
        <span class="tuto-progres"></span>
        <button type="button" class="tuto-quitter btn-fantome" title="Quitter le tutoriel">Quitter ✕</button>
      </div>
      <h3 class="tuto-titre"></h3>
      <p class="tuto-texte"></p>
      <p class="tuto-action"></p>
      <div class="tuto-points" aria-hidden="true"></div>
      <div class="tuto-pied">
        <button type="button" class="btn-fantome tuto-prec">← Précédent</button>
        <span class="tuto-espace"></span>
        <button type="button" class="btn-sec tuto-menu" hidden>Menu principal</button>
        <button type="button" class="btn-primaire tuto-suiv">Suivant →</button>
      </div>`;
    const halo = document.createElement('div');
    halo.id = 'tuto-halo';
    halo.className = 'carte-seul';
    halo.hidden = true;
    document.body.append(halo, bulle);
    this.bulle = bulle;
    this.halo = halo;
    const q = (s) => bulle.querySelector(s);
    this.el = {
      progres: q('.tuto-progres'), titre: q('.tuto-titre'), texte: q('.tuto-texte'),
      action: q('.tuto-action'), points: q('.tuto-points'), prec: q('.tuto-prec'),
      suiv: q('.tuto-suiv'), menu: q('.tuto-menu'),
    };
    q('.tuto-quitter').addEventListener('click', () => this.arreter('quitter'));
    this.el.prec.addEventListener('click', () => this.aller(this.i - 1));
    this.el.suiv.addEventListener('click', () => {
      if (this.etapes[this.i].fin) this.arreter('continuer');
      else this.aller(this.i + 1);
    });
    this.el.menu.addEventListener('click', () => this.arreter('menu'));
    // Validation des étapes « clic sur un bouton » (écoute globale, sans toucher aux boutons).
    document.addEventListener('click', (e) => {
      const et = this.actif && this.etapes[this.i];
      if (et && et.clic && e.target instanceof Element && e.target.closest(et.clic)) this._reussi();
    }, true);
  }

  /** Lance le tutoriel ('express' ou 'complet'). */
  demarrer(version) {
    const v = version === 'complet' ? 'c' : 'e';
    this.etapes = ETAPES.filter((e) => e.v.includes(v));
    this.version = version;
    this.actif = true;
    document.body.classList.add('tuto-actif');
    this.bulle.hidden = false;
    this.el.points.textContent = '';
    for (let k = 0; k < this.etapes.length; k++) this.el.points.appendChild(document.createElement('i'));
    this.aller(0);
    this._boucle();
    this.sonde = setInterval(() => this._verifier(), 200);
  }

  arreter(choix) {
    if (!this.actif) return;
    this.actif = false;
    clearInterval(this.sonde);
    clearTimeout(this.timerAvance);
    this.bulle.hidden = true;
    this.halo.hidden = true;
    document.body.classList.remove('tuto-actif');
    this.ctx.surFin?.(choix);
  }

  aller(i) {
    if (i < 0 || i >= this.etapes.length) return;
    clearTimeout(this.timerAvance);
    this.i = i;
    const et = this.etapes[i];
    this.valide = !et.action;
    et.avant?.(this);
    this.ref = { cam: this.cam(), etapes: this.jeu.parcours_nb_etapes(), longueur: this.jeu.parcours_longueur_m() };
    const n = this.etapes.length;
    this.el.progres.textContent = `${this.version === 'complet' ? 'Tutoriel complet' : 'Tutoriel express'} · étape ${i + 1} / ${n}`;
    this.el.titre.textContent = et.titre;
    this.el.texte.textContent = et.texte;
    this.el.action.hidden = !et.action;
    this.el.action.className = 'tuto-action';
    this.el.action.textContent = et.action ? `👉 À toi : ${et.action}` : '';
    this.el.prec.hidden = i === 0;
    this.el.menu.hidden = !et.fin;
    this.el.suiv.textContent = et.fin ? 'Continuer à jouer ▶' : (et.action ? 'Passer →' : 'Suivant →');
    this.el.suiv.className = et.action ? 'btn-sec tuto-suiv' : 'btn-primaire tuto-suiv';
    [...this.el.points.children].forEach((p, k) => {
      p.className = k < i ? 'fait' : (k === i ? 'courant' : '');
    });
    this.bulle.classList.remove('entree');
    void this.bulle.offsetWidth;
    this.bulle.classList.add('entree');
    this._placer();
  }

  _reussi() {
    if (this.valide) return;
    this.valide = true;
    const et = this.etapes[this.i];
    et.apres?.(this);
    this.el.action.className = 'tuto-action reussi';
    this.el.action.textContent = '✅ Bien joué !';
    this.el.suiv.className = 'btn-primaire tuto-suiv';
    this.el.suiv.textContent = 'Suivant →';
    const i = this.i;
    this.timerAvance = setTimeout(() => { if (this.actif && this.i === i) this.aller(i + 1); }, 1300);
  }

  _verifier() {
    const et = this.etapes[this.i];
    if (!this.valide && et.fait) {
      try { if (et.fait(this)) this._reussi(); } catch { /* jeu pas prêt */ }
    }
  }

  _boucle() {
    if (!this.actif) return;
    this._placer();
    requestAnimationFrame(() => this._boucle());
  }

  /** Place la bulle près de l'élément ciblé (ou en haut / en bas de l'écran) et le halo autour. */
  _placer() {
    const et = this.etapes[this.i];
    if (!et) return;
    const W = window.innerWidth, H = window.innerHeight;
    const b = this.bulle;
    const bw = b.offsetWidth, bh = b.offsetHeight;
    let cible = et.cible ? document.querySelector(et.cible) : null;
    let r = cible ? cible.getBoundingClientRect() : null;
    if (r && (r.width === 0 || r.height === 0)) r = null;
    if (r) {
      const m = 6;
      this.halo.hidden = false;
      this.halo.classList.toggle('voile', !!et.voile);
      const s = this.halo.style;
      s.left = `${r.left - m}px`; s.top = `${r.top - m}px`;
      s.width = `${r.width + 2 * m}px`; s.height = `${r.height + 2 * m}px`;
      const x = et.haut ? Math.max(12, (W - bw) / 2) : Math.min(Math.max(12, r.left + r.width / 2 - bw / 2), W - bw - 12);
      let y = r.top > H / 2 ? r.top - bh - 18 : r.bottom + 18;
      if (et.haut) y = (document.getElementById('hud-haut')?.getBoundingClientRect().bottom || 0) + 14;
      y = Math.min(Math.max(12, y), H - bh - 12);
      b.style.left = `${x}px`;
      b.style.top = `${y}px`;
    } else {
      this.halo.hidden = true;
      b.style.left = `${Math.max(12, (W - bw) / 2)}px`;
      const hud = document.getElementById('hud-haut')?.getBoundingClientRect().bottom || 0;
      b.style.top = et.haut ? `${hud + 14}px` : `${Math.max(12, (H - bh) / 2)}px`;
    }
  }
}
