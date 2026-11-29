// Service worker : le jeu reste jouable hors ligne après le premier chargement.
// VERSION et FICHIERS sont remplis par scripts/build-web.sh à chaque build.
const VERSION = '__VERSION__';
const FICHIERS = __FICHIERS__;
const CACHE = 'pave-' + VERSION;

self.addEventListener('install', (e) => {
  e.waitUntil(caches.open(CACHE).then((c) => c.addAll(FICHIERS)).then(() => self.skipWaiting()));
});

self.addEventListener('activate', (e) => {
  e.waitUntil(
    caches.keys()
      .then((cles) => Promise.all(cles.filter((k) => k.startsWith('pave-') && k !== CACHE).map((k) => caches.delete(k))))
      .then(() => self.clients.claim())
  );
});

// Cache d'abord (rapide, hors ligne), réseau en secours.
self.addEventListener('fetch', (e) => {
  if (e.request.method !== 'GET') return;
  const url = new URL(e.request.url);
  // Polices Google : servies depuis le cache puis rafraîchies (le jeu reste joli hors connexion).
  if (url.hostname === 'fonts.googleapis.com' || url.hostname === 'fonts.gstatic.com') {
    e.respondWith(caches.open('polices-pave').then(async (c) => {
      const r = await c.match(e.request);
      const reseau = fetch(e.request).then((rep) => { if (rep.ok || rep.type === 'opaque') c.put(e.request, rep.clone()); return rep; }).catch(() => r);
      return r || reseau;
    }));
    return;
  }
  if (url.origin !== location.origin) return;
  e.respondWith(
    caches.match(e.request, { ignoreSearch: true }).then((r) => r || fetch(e.request))
  );
});
