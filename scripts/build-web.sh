#!/usr/bin/env bash
# Compile le jeu pour le web dans dist/ : wasm optimisé + fichiers web + service worker.
# Prérequis : cible wasm32-unknown-unknown, wasm-bindgen-cli (même version que la crate),
# wasm-opt (binaryen), python3 + brotli pour le rapport de taille.
set -euo pipefail
cd "$(dirname "$0")/.."

WASM_OPT="${WASM_OPT:-wasm-opt}"
DIST="${DIST:-dist}"

echo "▶ Compilation du wasm (release)"
cargo build -p pave-game --release --target wasm32-unknown-unknown

rm -rf "$DIST"
mkdir -p "$DIST/pkg"
wasm-bindgen --target web --no-typescript --out-dir "$DIST/pkg" \
  target/wasm32-unknown-unknown/release/pave_game.wasm

echo "▶ Optimisation wasm-opt -O3"
# Fonctionnalités wasm déjà activées par Rust et gérées par Safari 15+, Chrome, Firefox, Edge.
"$WASM_OPT" -O3 \
  --enable-bulk-memory --enable-sign-ext --enable-mutable-globals \
  --enable-nontrapping-float-to-int --enable-reference-types --enable-multivalue \
  "$DIST/pkg/pave_game_bg.wasm" -o "$DIST/pkg/pave_game_bg.wasm"

cp -r web/* "$DIST/"

# Service worker : version = hash du contenu, liste des fichiers à mettre en cache.
VERSION="$(cd "$DIST" && find . -type f ! -name sw.js | sort | xargs cat | sha256sum | cut -c1-12)"
# Les captures d'écran (fiche d'installation Android) ne sont pas mises en cache hors ligne.
FICHIERS="$(cd "$DIST" && find . -type f ! -name sw.js ! -path './captures/*' | sort | sed 's|^\./||' \
  | python3 -c 'import json,sys; print(json.dumps(["./"] + [l.strip() for l in sys.stdin if l.strip()]))')"
python3 - "$DIST/sw.js" "$VERSION" "$FICHIERS" <<'PY'
import sys
p, v, f = sys.argv[1:]
s = open(p).read().replace("'__VERSION__'", repr(v)).replace("__FICHIERS__", f)
open(p, "w").write(s)
PY

python3 scripts/taille.py "$DIST"
