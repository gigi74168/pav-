// Appli mobile (PWA) : installation sur l'écran d'accueil (Android / iPhone / ordinateur),
// écran maintenu allumé pendant une partie, vibrations légères et gestes système neutralisés.

/** Vrai quand le jeu est lancé depuis l'icône de l'écran d'accueil (plein écran, sans navigateur). */
export function estAppli() {
  return matchMedia('(display-mode: standalone)').matches
    || matchMedia('(display-mode: fullscreen)').matches
    || navigator.standalone === true;
}

/** 'ios' | 'android' | 'autre' */
export function plateforme() {
  const ua = navigator.userAgent || '';
  if (/iPad|iPhone|iPod/.test(ua) || (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1)) return 'ios';
  if (/Android/i.test(ua)) return 'android';
  return 'autre';
}

/** Écran tactile de taille téléphone / petite tablette. */
export function estMobile() {
  return matchMedia('(pointer: coarse)').matches && Math.min(screen.width, screen.height) < 820;
}

/** Petite vibration de confirmation (Android ; ignoré ailleurs). */
export function vibrer(ms = 12) {
  try { navigator.vibrate?.(ms); } catch { /* non pris en charge */ }
}

/** Garde l'écran allumé pendant qu'une partie tourne (API Screen Wake Lock). */
export class VerrouEcran {
  constructor() {
    this.verrou = null;
    this.voulu = false;
    this.enCours = false;
  }

  async maj(voulu) {
    this.voulu = voulu;
    if (!('wakeLock' in navigator) || this.enCours) return;
    this.enCours = true;
    try {
      if (voulu && !this.verrou && document.visibilityState === 'visible') {
        this.verrou = await navigator.wakeLock.request('screen');
        this.verrou.addEventListener('release', () => { this.verrou = null; });
      } else if (!voulu && this.verrou) {
        await this.verrou.release();
        this.verrou = null;
      }
    } catch { this.verrou = null; } finally { this.enCours = false; }
  }
}

/**
 * Bouton « Installer l'appli » : invite native sur Android / Chrome / Edge,
 * mode d'emploi illustré sur iPhone / iPad (Safari n'a pas d'invite automatique).
 * ctx : { $, ouvrirEcran(id), fermerEcran(), annoncer(msg) }
 */
export function initialiserInstallation(ctx) {
  const { $ } = ctx;
  let invite = null;
  document.body.classList.toggle('appli', estAppli());
  const bouton = $('btn-titre-installer');
  bouton.hidden = estAppli();

  window.addEventListener('beforeinstallprompt', (e) => {
    e.preventDefault();
    invite = e;
    bouton.hidden = false;
    $('btn-installer-go').hidden = false;
  });
  window.addEventListener('appinstalled', () => {
    invite = null;
    bouton.hidden = true;
    ctx.annoncer('📲 Pavé est installé : retrouve-le sur ton écran d\'accueil !');
  });

  const installer = async () => {
    if (!invite) return false;
    invite.prompt();
    try { await invite.userChoice; } catch { /* annulé */ }
    invite = null;
    $('btn-installer-go').hidden = true;
    return true;
  };

  bouton.addEventListener('click', async () => {
    if (await installer()) return;
    const p = plateforme();
    $('install-ios').hidden = p !== 'ios';
    $('install-android').hidden = p !== 'android';
    $('install-pc').hidden = p !== 'autre';
    $('btn-installer-go').hidden = !invite;
    ctx.ouvrirEcran('ecran-installer');
  });
  $('btn-installer-go').addEventListener('click', async () => {
    if (await installer()) ctx.fermerEcran();
  });
  $('btn-installer-fermer').addEventListener('click', () => ctx.fermerEcran());

  // iOS Safari : empêche le zoom de la page au pincement (la carte gère ses propres gestes ;
  // le double-tap est déjà neutralisé par `touch-action` en CSS).
  document.addEventListener('gesturestart', (e) => e.preventDefault());
}
