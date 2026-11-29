use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

include!(concat!(env!("OUT_DIR"), "/fichiers.rs"));

pub fn type_mime(chemin: &str) -> &'static str {
    match chemin.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "wasm" => "application/wasm",
        "json" => "application/json",
        "webmanifest" => "application/manifest+json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "ron" | "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// Trouve un fichier embarqué à partir du chemin de la requête.
pub fn trouver<'a>(
    fichiers: &'a [(&'a str, &'a [u8])],
    cible: &str,
) -> Option<(&'a str, &'a [u8])> {
    let chemin = cible
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim_start_matches('/');
    let chemin = if chemin.is_empty() || chemin.ends_with('/') {
        format!("{chemin}index.html")
    } else {
        chemin.to_string()
    };
    fichiers
        .iter()
        .find(|(n, _)| *n == chemin)
        .map(|&(n, d)| (n, d))
}

pub fn repondre(flux: &mut TcpStream, fichiers: &[(&str, &[u8])]) -> std::io::Result<()> {
    flux.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut lecteur = BufReader::new(flux.try_clone()?);
    let mut ligne = String::new();
    lecteur.read_line(&mut ligne)?;
    // On ignore les en-têtes (lus jusqu'à la ligne vide).
    let mut h = String::new();
    while lecteur.read_line(&mut h)? > 2 {
        h.clear();
    }
    let mut parts = ligne.split_whitespace();
    let (methode, cible) = (parts.next().unwrap_or(""), parts.next().unwrap_or("/"));
    if methode != "GET" && methode != "HEAD" {
        return flux.write_all(
            b"HTTP/1.1 405 Method Not Allowed\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
    }
    match trouver(fichiers, cible) {
        Some((nom, corps)) => {
            let entete = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-cache\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
                type_mime(nom),
                corps.len()
            );
            flux.write_all(entete.as_bytes())?;
            if methode == "GET" {
                flux.write_all(corps)?;
            }
            Ok(())
        }
        None => {
            let corps = "Fichier introuvable";
            let r = format!(
                "HTTP/1.1 404 Not Found\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corps}",
                corps.len()
            );
            flux.write_all(r.as_bytes())
        }
    }
}

pub fn servir(ecoute: TcpListener) {
    for flux in ecoute.incoming().flatten() {
        std::thread::spawn(move || {
            let mut flux = flux;
            let _ = repondre(&mut flux, FICHIERS);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    const TEST: &[(&str, &[u8])] = &[("index.html", b"<h1>Pave</h1>"), ("pkg/jeu.wasm", b"\0asm")];

    #[test]
    fn chemins() {
        assert_eq!(trouver(TEST, "/").unwrap().0, "index.html");
        assert_eq!(trouver(TEST, "/?agents=5000").unwrap().0, "index.html");
        assert_eq!(trouver(TEST, "/pkg/jeu.wasm").unwrap().0, "pkg/jeu.wasm");
        assert!(trouver(TEST, "/../../etc/passwd").is_none());
        assert_eq!(type_mime("pkg/jeu.wasm"), "application/wasm");
    }

    fn requete(port: u16, req: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.write_all(req.as_bytes()).unwrap();
        let mut r = String::new();
        s.read_to_string(&mut r).unwrap();
        r
    }

    #[test]
    fn serveur_http_de_bout_en_bout() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for f in l.incoming().take(3).flatten() {
                let mut f = f;
                repondre(&mut f, TEST).unwrap();
            }
        });
        let r = requete(port, "GET / HTTP/1.1\r\nHost: x\r\n\r\n");
        assert!(r.starts_with("HTTP/1.1 200") && r.ends_with("<h1>Pave</h1>"));
        let r = requete(port, "GET /pkg/jeu.wasm HTTP/1.1\r\n\r\n");
        assert!(r.contains("Content-Type: application/wasm"));
        let r = requete(port, "GET /rien HTTP/1.1\r\n\r\n");
        assert!(r.starts_with("HTTP/1.1 404"));
    }
}
