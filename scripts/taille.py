#!/usr/bin/env python3
"""Rapport de taille du build web (brut et brotli) + vérification des budgets.

Échoue (code 1) si un budget est dépassé. Écrit aussi dist/taille.json.
"""
import json
import os
import sys

import brotli

# Budgets en octets compressés brotli (voir README).
BUDGET_TOTAL = 5 * 1024 * 1024
BUDGET_WASM = 1536 * 1024
BUDGET_COLLE = 64 * 1024  # html + css + js (menus, tutoriel, arcade, PWA)

dist = sys.argv[1] if len(sys.argv) > 1 else "dist"
lignes, total, wasm, colle = [], 0, 0, 0
for racine, _, fichiers in os.walk(dist):
    for f in sorted(fichiers):
        p = os.path.join(racine, f)
        if f == "taille.json":
            continue
        brut = open(p, "rb").read()
        br = len(brotli.compress(brut, quality=11))
        rel = os.path.relpath(p, dist)
        lignes.append((rel, len(brut), br))
        total += br
        if rel.endswith(".wasm"):
            wasm += br
        elif rel.endswith((".html", ".css", ".js")):
            colle += br

print(f"{'fichier':36} {'brut':>10} {'brotli':>10}")
for rel, b, c in sorted(lignes):
    print(f"{rel:36} {b/1024:9.1f}K {c/1024:9.1f}K")
print(f"{'TOTAL':36} {'':>10} {total/1024:9.1f}K")

json.dump({"total_brotli": total, "wasm_brotli": wasm, "colle_brotli": colle,
           "fichiers": [{"chemin": r, "brut": b, "brotli": c} for r, b, c in lignes]},
          open(os.path.join(dist, "taille.json"), "w"), indent=1)

ok = True
for nom, val, budget in [("total", total, BUDGET_TOTAL), ("wasm", wasm, BUDGET_WASM), ("colle web", colle, BUDGET_COLLE)]:
    etat = "OK" if val <= budget else "DÉPASSÉ"
    print(f"budget {nom:10}: {val/1024:8.1f}K / {budget/1024:.0f}K  {etat}")
    ok &= val <= budget
sys.exit(0 if ok else 1)
