// Export vidéo MP4 / WebM du canvas avec piste musicale procédurale, barre de progression et Web Share.

function choisirMime() {
  if (typeof MediaRecorder === 'undefined') return null;
  const candidats = [
    'video/mp4;codecs=avc1.42E01E,mp4a.40.2',
    'video/mp4',
    'video/webm;codecs=vp9,opus',
    'video/webm;codecs=vp8,opus',
    'video/webm',
  ];
  return candidats.find((m) => MediaRecorder.isTypeSupported(m)) || '';
}

export async function exporterVideo(canvas, audio, dureeS, onProgres) {
  if (typeof MediaRecorder === 'undefined' || !canvas.captureStream) {
    throw new Error('Export vidéo non pris en charge par ce navigateur.');
  }
  const mime = choisirMime();
  const vStream = canvas.captureStream(30);
  const pistes = [...vStream.getVideoTracks()];
  const aStream = audio?.stream?.();
  if (aStream) pistes.push(...aStream.getAudioTracks());
  const flux = new MediaStream(pistes);
  const morceaux = [];
  const opts = mime ? { mimeType: mime, videoBitsPerSecond: 3_500_000 } : { videoBitsPerSecond: 3_500_000 };
  const rec = new MediaRecorder(flux, opts);
  rec.ondataavailable = (e) => { if (e.data && e.data.size > 0) morceaux.push(e.data); };

  const fin = new Promise((resolve, reject) => {
    rec.onerror = (e) => reject(e.error || new Error('Erreur pendant l\'encodage vidéo.'));
    rec.onstop = () => {
      const type = mime || 'video/webm';
      const ext = type.includes('mp4') ? 'mp4' : 'webm';
      resolve({ blob: new Blob(morceaux, { type }), ext, type });
    };
  });

  rec.start(250);
  const debut = performance.now();
  const totalMs = Math.max(3, dureeS) * 1000;
  const iv = setInterval(() => {
    const p = Math.min(1, (performance.now() - debut) / totalMs);
    onProgres?.(p);
    if (p >= 1) {
      clearInterval(iv);
      if (rec.state !== 'inactive') rec.stop();
    }
  }, 150);

  const res = await fin;
  clearInterval(iv);
  onProgres?.(1);
  return res;
}

export async function telechargerOuPartager(blob, nomFichier, type) {
  const fichier = new File([blob], nomFichier, { type });
  if (navigator.canShare && navigator.canShare({ files: [fichier] })) {
    try {
      await navigator.share({ title: 'Pavé — Replay de manifestation', files: [fichier] });
      return 'partage';
    } catch { /* annulation : on propose le téléchargement classique */ }
  }
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = nomFichier;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
  return 'telecharge';
}
