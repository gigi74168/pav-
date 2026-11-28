//! # pave-replay
//!
//! Un replay = version du jeu + graine + liste des ordres datés au tick près.
//! La simulation étant déterministe, ça suffit pour rejouer toute la partie.
//! Encodage binaire compact (entiers variables « LEB128 ») : quelques Ko pour une partie,
//! assez petit pour tenir dans un lien partageable. Lecteur et export vidéo : étape 9.

/// Version du format de fichier.
pub const FORMAT: u8 = 1;
const MAGIC: &[u8; 4] = b"PAVE";

/// Un ordre donné par un camp à un tick précis. `charge` est opaque à ce niveau.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ordre {
    pub tick: u32,
    pub camp: u8,
    pub charge: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replay {
    /// Version du jeu (doit correspondre pour rejouer à l'identique).
    pub version_jeu: String,
    pub graine: u64,
    pub ordres: Vec<Ordre>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ErreurReplay {
    PasUnReplay,
    FormatInconnu(u8),
    Tronque,
    OrdresDesordonnes,
}

impl std::fmt::Display for ErreurReplay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErreurReplay::PasUnReplay => f.write_str("ce fichier n'est pas un replay de Pavé"),
            ErreurReplay::FormatInconnu(v) => write!(f, "format de replay inconnu (v{v})"),
            ErreurReplay::Tronque => f.write_str("replay incomplet ou abîmé"),
            ErreurReplay::OrdresDesordonnes => f.write_str("ordres du replay dans le désordre"),
        }
    }
}

fn put_var(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let b = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

struct Lecteur<'a>(&'a [u8]);
impl Lecteur<'_> {
    fn octet(&mut self) -> Result<u8, ErreurReplay> {
        let (&b, rest) = self.0.split_first().ok_or(ErreurReplay::Tronque)?;
        self.0 = rest;
        Ok(b)
    }
    fn var(&mut self) -> Result<u64, ErreurReplay> {
        let mut v = 0u64;
        for shift in (0..64).step_by(7) {
            let b = self.octet()?;
            v |= ((b & 0x7f) as u64) << shift;
            if b & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err(ErreurReplay::Tronque)
    }
    fn octets(&mut self, n: usize) -> Result<&[u8], ErreurReplay> {
        if self.0.len() < n {
            return Err(ErreurReplay::Tronque);
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
}

impl Replay {
    pub fn encoder(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(16 + self.ordres.len() * 6);
        out.extend_from_slice(MAGIC);
        out.push(FORMAT);
        put_var(&mut out, self.version_jeu.len() as u64);
        out.extend_from_slice(self.version_jeu.as_bytes());
        put_var(&mut out, self.graine);
        put_var(&mut out, self.ordres.len() as u64);
        let mut dernier = 0u32;
        for o in &self.ordres {
            put_var(&mut out, (o.tick - dernier) as u64); // delta : très compact
            dernier = o.tick;
            out.push(o.camp);
            put_var(&mut out, o.charge.len() as u64);
            out.extend_from_slice(&o.charge);
        }
        out
    }

    pub fn decoder(data: &[u8]) -> Result<Replay, ErreurReplay> {
        let mut r = Lecteur(data);
        if r.octets(4).map_err(|_| ErreurReplay::PasUnReplay)? != MAGIC {
            return Err(ErreurReplay::PasUnReplay);
        }
        let v = r.octet()?;
        if v != FORMAT {
            return Err(ErreurReplay::FormatInconnu(v));
        }
        let n = r.var()? as usize;
        let version_jeu =
            String::from_utf8(r.octets(n)?.to_vec()).map_err(|_| ErreurReplay::Tronque)?;
        let graine = r.var()?;
        let count = r.var()? as usize;
        let mut ordres = Vec::with_capacity(count.min(1 << 20));
        let mut tick = 0u32;
        for _ in 0..count {
            let delta = u32::try_from(r.var()?).map_err(|_| ErreurReplay::OrdresDesordonnes)?;
            tick = tick
                .checked_add(delta)
                .ok_or(ErreurReplay::OrdresDesordonnes)?;
            let camp = r.octet()?;
            let len = r.var()? as usize;
            ordres.push(Ordre {
                tick,
                camp,
                charge: r.octets(len)?.to_vec(),
            });
        }
        Ok(Replay {
            version_jeu,
            graine,
            ordres,
        })
    }

    /// Ajoute un ordre (les ordres doivent arriver dans l'ordre des ticks).
    pub fn ajouter(&mut self, o: Ordre) -> Result<(), ErreurReplay> {
        if self.ordres.last().is_some_and(|d| d.tick > o.tick) {
            return Err(ErreurReplay::OrdresDesordonnes);
        }
        self.ordres.push(o);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exemple() -> Replay {
        let mut r = Replay {
            version_jeu: "0.1.0".into(),
            graine: 0xdead_beef_1234,
            ordres: vec![],
        };
        for t in 0..500u32 {
            r.ajouter(Ordre {
                tick: t * 37,
                camp: (t % 2) as u8,
                charge: vec![1, 2, t as u8],
            })
            .unwrap();
        }
        r
    }

    #[test]
    fn aller_retour() {
        let r = exemple();
        assert_eq!(Replay::decoder(&r.encoder()).unwrap(), r);
    }

    #[test]
    fn compact() {
        // 500 ordres de 3 octets : moins de 4 Ko.
        assert!(exemple().encoder().len() < 4096);
    }

    #[test]
    fn erreurs() {
        assert_eq!(Replay::decoder(b"PNG!"), Err(ErreurReplay::PasUnReplay));
        let mut b = exemple().encoder();
        b.truncate(b.len() - 2);
        assert_eq!(Replay::decoder(&b), Err(ErreurReplay::Tronque));
        let mut r = exemple();
        assert!(
            r.ajouter(Ordre {
                tick: 0,
                camp: 0,
                charge: vec![]
            })
            .is_err()
        );
    }
}
