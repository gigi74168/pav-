// Musique d'action et effets sonores 100 % procéduraux (Web Audio API, aucune musique sous droits).
// Le tempo et l'harmonie s'adaptent dynamiquement à la tension et à l'opinion de la manifestation.

export class AudioProcedural {
  constructor() {
    this.ctx = null;
    this.master = null;
    this.destStream = null;
    this.actif = false;
    this.tension = 15;
    this.pas = 0;
    this.timer = null;
    this.bruitBuf = null;
    this.volume = 0.7;
  }

  /** Volume général (0 à 1). */
  setVolume(v) {
    this.volume = Math.max(0, Math.min(1, v));
    if (this.master) this.master.gain.value = 0.32 * this.volume;
  }

  /** Active ou coupe la musique explicitement. */
  activer(on) {
    if (!!on !== this.actif) this.basculer();
    return this.actif;
  }

  _init() {
    if (this.ctx) return;
    const AC = window.AudioContext || window.webkitAudioContext;
    if (!AC) return;
    this.ctx = new AC();
    this.master = this.ctx.createGain();
    this.master.gain.value = 0.32 * this.volume;
    this.master.connect(this.ctx.destination);
    if (this.ctx.createMediaStreamDestination) {
      this.destStream = this.ctx.createMediaStreamDestination();
      this.master.connect(this.destStream);
    }
    const len = this.ctx.sampleRate * 0.12;
    this.bruitBuf = this.ctx.createBuffer(1, len, this.ctx.sampleRate);
    const d = this.bruitBuf.getChannelData(0);
    for (let i = 0; i < len; i++) d[i] = Math.random() * 2 - 1;
  }

  setTension(t) {
    this.tension = Math.max(0, Math.min(100, t || 0));
  }

  stream() {
    this._init();
    return this.destStream ? this.destStream.stream : null;
  }

  basculer() {
    this._init();
    if (!this.ctx) return false;
    this.actif = !this.actif;
    if (this.actif) {
      if (this.ctx.state === 'suspended') this.ctx.resume();
      this._boucle();
    } else if (this.timer) {
      clearTimeout(this.timer);
      this.timer = null;
    }
    return this.actif;
  }

  _boucle() {
    if (!this.actif || !this.ctx) return;
    const t = this.ctx.currentTime + 0.02;
    const intense = this.tension / 100;
    const bpm = 96 + intense * 38;
    const stepS = 60 / bpm / 2; // croches
    const p = this.pas++ % 16;

    // Grosse caisse (temps forts + contretemps quand la tension monte)
    if (p % 4 === 0 || (intense > 0.45 && p === 14)) this._kick(t, 0.45 + intense * 0.25);
    // Caisse claire / percussion de rue
    if (p === 4 || p === 12 || (intense > 0.65 && p === 10)) this._snare(t, 0.18 + intense * 0.2);
    // Basse pulsée (Ré mineur / Fa majeur selon la tension)
    const basseNotes = intense > 0.5
      ? [73.42, 73.42, 87.31, 82.41, 73.42, 65.41, 69.3, 73.42]
      : [73.42, 87.31, 98.0, 87.31, 65.41, 73.42, 82.41, 73.42];
    if (p % 2 === 0) {
      this._note(t, basseNotes[(p >> 1) % 8], stepS * 1.4, 'sawtooth', 0.14, 380 + intense * 500);
    }
    // Motif mélodique cuivré / accordéon stylisé
    const motif = [293.66, 0, 349.23, 329.63, 293.66, 0, 440.0, 392.0, 349.23, 0, 329.63, 293.66, 261.63, 0, 293.66, 0];
    const f = motif[p];
    if (f > 0 && (p % 4 === 0 || intense > 0.25)) {
      this._note(t, f * (intense > 0.7 ? 1.0 : 1.0), stepS * 1.2, 'triangle', 0.08 + intense * 0.07, 1400 + intense * 1200);
    }
    this.timer = setTimeout(() => this._boucle(), Math.round(stepS * 1000));
  }

  _kick(t, vol) {
    const o = this.ctx.createOscillator();
    const g = this.ctx.createGain();
    o.type = 'sine';
    o.frequency.setValueAtTime(135, t);
    o.frequency.exponentialRampToValueAtTime(42, t + 0.11);
    g.gain.setValueAtTime(vol, t);
    g.gain.exponentialRampToValueAtTime(0.001, t + 0.14);
    o.connect(g).connect(this.master);
    o.start(t);
    o.stop(t + 0.15);
  }

  _snare(t, vol) {
    if (!this.bruitBuf) return;
    const src = this.ctx.createBufferSource();
    src.buffer = this.bruitBuf;
    const f = this.ctx.createBiquadFilter();
    f.type = 'bandpass';
    f.frequency.value = 1800;
    const g = this.ctx.createGain();
    g.gain.setValueAtTime(vol, t);
    g.gain.exponentialRampToValueAtTime(0.001, t + 0.09);
    src.connect(f).connect(g).connect(this.master);
    src.start(t);
    src.stop(t + 0.1);
  }

  _note(t, freq, dur, type, vol, cutoff) {
    const o = this.ctx.createOscillator();
    const f = this.ctx.createBiquadFilter();
    const g = this.ctx.createGain();
    o.type = type;
    o.frequency.setValueAtTime(freq, t);
    f.type = 'lowpass';
    f.frequency.setValueAtTime(cutoff, t);
    g.gain.setValueAtTime(0.001, t);
    g.gain.linearRampToValueAtTime(vol, t + 0.015);
    g.gain.exponentialRampToValueAtTime(0.001, t + dur);
    o.connect(f).connect(g).connect(this.master);
    o.start(t);
    o.stop(t + dur + 0.02);
  }

  bip(alerte = false) {
    if (!this.actif || !this.ctx) return;
    const t = this.ctx.currentTime + 0.01;
    this._note(t, alerte ? 660 : 520, 0.09, 'sine', 0.08, 2200);
  }
}
