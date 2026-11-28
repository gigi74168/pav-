//! Enregistrement et lecture déterministe des replays de partie (étape 9),
//! basé sur [`pave_replay::Replay`].

use pave_replay::{ErreurReplay, Ordre, Replay};

/// Commandes compactes stockées dans `Ordre.charge`.
#[derive(Debug, Clone, PartialEq)]
pub enum CommandeReplay {
    /// En-tête de partie au tick 0 : mode, durée, difficulté, scénario, options.
    Config {
        mode: String,
        duree: String,
        difficulte: String,
        scenario: String,
        metro: bool,
        fausses_pistes: bool,
    },
    Doctrine(String),
    Tolerance(u8),
    Barrage {
        noeud: u16,
        posture: u8,
    },
    Reserve {
        noeud: u16,
    },
    MetroRenfort(u8),
    MetroBasculer(u8),
    FaussePiste([f32; 2]),
    PresetParcours(String),
}

fn push_str(out: &mut Vec<u8>, s: &str) {
    let b = s.as_bytes();
    out.push(b.len().min(255) as u8);
    out.extend_from_slice(&b[..b.len().min(255)]);
}

fn take_str(s: &mut &[u8]) -> Option<String> {
    let (&len, rest) = s.split_first()?;
    let n = len as usize;
    if rest.len() < n {
        return None;
    }
    let (a, b) = rest.split_at(n);
    *s = b;
    String::from_utf8(a.to_vec()).ok()
}

impl CommandeReplay {
    pub fn encoder(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(16);
        match self {
            CommandeReplay::Config {
                mode,
                duree,
                difficulte,
                scenario,
                metro,
                fausses_pistes,
            } => {
                out.push(1);
                push_str(&mut out, mode);
                push_str(&mut out, duree);
                push_str(&mut out, difficulte);
                push_str(&mut out, scenario);
                out.push((*metro as u8) | ((*fausses_pistes as u8) << 1));
            }
            CommandeReplay::Doctrine(d) => {
                out.push(2);
                push_str(&mut out, d);
            }
            CommandeReplay::Tolerance(pct) => {
                out.push(3);
                out.push(*pct);
            }
            CommandeReplay::Barrage { noeud, posture } => {
                out.push(4);
                out.extend_from_slice(&noeud.to_le_bytes());
                out.push(*posture);
            }
            CommandeReplay::Reserve { noeud } => {
                out.push(5);
                out.extend_from_slice(&noeud.to_le_bytes());
            }
            CommandeReplay::MetroRenfort(st) => {
                out.push(6);
                out.push(*st);
            }
            CommandeReplay::MetroBasculer(st) => {
                out.push(7);
                out.push(*st);
            }
            CommandeReplay::FaussePiste(pos) => {
                out.push(8);
                out.extend_from_slice(&pos[0].to_le_bytes());
                out.extend_from_slice(&pos[1].to_le_bytes());
            }
            CommandeReplay::PresetParcours(id) => {
                out.push(9);
                push_str(&mut out, id);
            }
        }
        out
    }

    pub fn decoder(mut b: &[u8]) -> Option<Self> {
        let (&tag, rest) = b.split_first()?;
        b = rest;
        match tag {
            1 => {
                let mode = take_str(&mut b)?;
                let duree = take_str(&mut b)?;
                let difficulte = take_str(&mut b)?;
                let scenario = take_str(&mut b)?;
                let flags = *b.first()?;
                Some(CommandeReplay::Config {
                    mode,
                    duree,
                    difficulte,
                    scenario,
                    metro: (flags & 1) != 0,
                    fausses_pistes: (flags & 2) != 0,
                })
            }
            2 => Some(CommandeReplay::Doctrine(take_str(&mut b)?)),
            3 => Some(CommandeReplay::Tolerance(*b.first()?)),
            4 if b.len() >= 3 => Some(CommandeReplay::Barrage {
                noeud: u16::from_le_bytes([b[0], b[1]]),
                posture: b[2],
            }),
            5 if b.len() >= 2 => Some(CommandeReplay::Reserve {
                noeud: u16::from_le_bytes([b[0], b[1]]),
            }),
            6 => Some(CommandeReplay::MetroRenfort(*b.first()?)),
            7 => Some(CommandeReplay::MetroBasculer(*b.first()?)),
            8 if b.len() >= 8 => Some(CommandeReplay::FaussePiste([
                f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
                f32::from_le_bytes([b[4], b[5], b[6], b[7]]),
            ])),
            9 => Some(CommandeReplay::PresetParcours(take_str(&mut b)?)),
            _ => None,
        }
    }
}

pub struct EnregistreurReplay {
    pub replay: Replay,
}

impl EnregistreurReplay {
    pub fn new(graine: u64) -> Self {
        EnregistreurReplay {
            replay: Replay {
                version_jeu: env!("CARGO_PKG_VERSION").to_string(),
                graine,
                ordres: Vec::with_capacity(64),
            },
        }
    }

    pub fn reinitialiser(&mut self, graine: u64) {
        self.replay.graine = graine;
        self.replay.ordres.clear();
    }

    pub fn noter(&mut self, tick: u32, camp: u8, cmd: CommandeReplay) {
        let tick_s = self.replay.ordres.last().map_or(tick, |d| tick.max(d.tick));
        let _ = self.replay.ajouter(Ordre {
            tick: tick_s,
            camp,
            charge: cmd.encoder(),
        });
    }

    pub fn exporter_base64url(&self) -> String {
        self.replay.encoder_base64url()
    }
}

pub struct LecteurReplay {
    pub replay: Replay,
    pub curseur: usize,
}

impl LecteurReplay {
    pub fn depuis_base64url(code: &str) -> Result<Self, ErreurReplay> {
        let replay = Replay::decoder_base64url(code)?;
        Ok(LecteurReplay { replay, curseur: 0 })
    }

    /// Extrait la commande de configuration initiale si présente au tick 0.
    pub fn extraire_config(&mut self) -> Option<CommandeReplay> {
        let o = self.replay.ordres.get(self.curseur)?;
        if o.tick == 0
            && let Some(c @ CommandeReplay::Config { .. }) = CommandeReplay::decoder(&o.charge)
        {
            self.curseur += 1;
            return Some(c);
        }
        None
    }

    /// Renvoie la prochaine commande due au tick `tick` (sans allocation pour le curseur).
    pub fn suivante_a(&mut self, tick: u32) -> Option<CommandeReplay> {
        let o = self.replay.ordres.get(self.curseur)?;
        if o.tick <= tick {
            let cmd = CommandeReplay::decoder(&o.charge);
            self.curseur += 1;
            return cmd;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_base64url_aller_retour() {
        let mut enr = EnregistreurReplay::new(777);
        enr.noter(
            0,
            0,
            CommandeReplay::Config {
                mode: "solo_manif".into(),
                duree: "rapide".into(),
                difficulte: "normal".into(),
                scenario: "classique".into(),
                metro: true,
                fausses_pistes: true,
            },
        );
        enr.noter(120, 1, CommandeReplay::Doctrine("nasse".into()));
        enr.noter(240, 0, CommandeReplay::FaussePiste([123.5, -42.25]));
        let code = enr.exporter_base64url();
        assert!(
            code.len() < 120,
            "replay compact pour URL : {} car.",
            code.len()
        );
        let mut lect = LecteurReplay::depuis_base64url(&code).unwrap();
        assert_eq!(lect.replay.graine, 777);
        assert!(matches!(
            lect.extraire_config(),
            Some(CommandeReplay::Config { .. })
        ));
        assert_eq!(lect.suivante_a(100), None);
        assert_eq!(
            lect.suivante_a(120),
            Some(CommandeReplay::Doctrine("nasse".into()))
        );
        assert_eq!(
            lect.suivante_a(240),
            Some(CommandeReplay::FaussePiste([123.5, -42.25]))
        );
    }
}
