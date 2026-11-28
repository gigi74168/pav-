#!/usr/bin/env python3
"""Compare deux sorties `cargo bench -- --output-format bencher`.

usage : compare_bench.py reference.txt actuel.txt [seuil=1.10]
Échoue si un benchmark est plus lent que la référence de plus de 10 %.
Sans fichier de référence (premier passage), affiche les mesures et réussit.
"""
import os
import re
import sys

LIGNE = re.compile(r"^test (\S+)\s+\.\.\. bench:\s+([\d,]+) ns/iter")


def lire(chemin):
    if not os.path.exists(chemin):
        return {}
    res = {}
    for l in open(chemin, encoding="utf-8"):
        m = LIGNE.match(l.strip())
        if m:
            res[m.group(1)] = int(m.group(2).replace(",", ""))
    return res


ref, act = lire(sys.argv[1]), lire(sys.argv[2])
seuil = float(sys.argv[3]) if len(sys.argv) > 3 else 1.10
if not act:
    sys.exit("aucun résultat de benchmark trouvé")
ok = True
for nom, ns in sorted(act.items()):
    if nom in ref:
        r = ns / ref[nom]
        etat = "RÉGRESSION" if r > seuil else "ok"
        ok &= r <= seuil
        print(f"{nom:24} {ns/1e3:10.1f} µs  (réf. {ref[nom]/1e3:10.1f} µs, {(r-1)*100:+6.1f} %)  {etat}")
    else:
        print(f"{nom:24} {ns/1e3:10.1f} µs  (pas de référence)")
sys.exit(0 if ok else 1)
