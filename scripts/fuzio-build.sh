#!/bin/bash
# SolidCraft (István's fork, branch "fuzio") built and installed on Fúzió.
#
#   bash ~/Projektek/solidcraft/scripts/fuzio-build.sh              build and install
#   bash ~/Projektek/solidcraft/scripts/fuzio-build.sh --no-install build only
#   bash ~/Projektek/solidcraft/scripts/fuzio-build.sh --install    install the last build
#
# On the Fúzió desktop it builds inside the development box (Ubuntu 24.04: the compiler and the
# libraries are installed there, the first time) and then installs the result with the Program
# Manager (Start menu entry; a later run updates it in place). Inside the box (Fejlesztő terminál)
# it only builds: target/fuzio/solidcraft-fuzio.tar.gz.
#
# The first build takes 30–60 minutes; later ones only rebuild what changed. The build is made for
# the machine it runs on (see "Fordítás" below).
set -euo pipefail

SRC="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$SRC/target/fuzio"
PKG="$OUT/solidcraft-fuzio.tar.gz"

# --no-install: only the build (in the box); --install: only the install of the last build. The
# FusionAI "Fordítás és telepítés" button runs the two, asking in between.
# A Programkezelő (Fúzió 0.0.78-tól) innen frissíti: Programok → „Frissítés a forrásból” (git pull, fordítás,
# telepítés). A régebbi Programkezelő ezt nem ismeri: akkor csak telepít, mint eddig.
VER=$(sed -n 's/^version = "\(.*\)"/\1/p' "$SRC/Cargo.toml" | head -1)
ORIGIN=()
if fusion-programs help 2>&1 | grep -q -- '--from-source'; then
    ORIGIN=(--from-source "$SRC" --build "bash scripts/fuzio-build.sh" --version "$VER")
fi

MODE="${1:-}"
if [ "$MODE" = "--install" ]; then
    [ -f "$PKG" ] || { echo "Nincs lefordított csomag: $PKG — előbb: bash scripts/fuzio-build.sh --no-install" >&2; exit 1; }
    echo "==> Telepítés a Programkezelővel"
    fusion-programs install "$PKG" --name SolidCraft "${ORIGIN[@]}"
    echo "Kész: Start menü → SolidCraft"
    exit 0
fi
if [ "$MODE" != "--in-box" ] && command -v fusion-dev >/dev/null 2>&1; then
    echo "==> Fordítás a fejlesztődobozban"
    (cd "$SRC" && fusion-dev box run bash "$SRC/scripts/fuzio-build.sh" --in-box)
    if [ "$MODE" = "--no-install" ]; then
        echo "Lefordítva: $PKG (telepítés: bash scripts/fuzio-build.sh --install)"
        exit 0
    fi
    echo "==> Telepítés a Programkezelővel"
    fusion-programs install "$PKG" --name SolidCraft "${ORIGIN[@]}"
    echo "Kész: Start menü → SolidCraft"
    exit 0
fi

as_root() { if [ "$(id -u)" = 0 ]; then "$@"; else sudo "$@"; fi; }

echo "==> Csomagok"
need=(build-essential pkg-config git curl ca-certificates libasound2-dev libxkbcommon-dev libwayland-dev libx11-dev
      libxrandr-dev libxi-dev libxcursor-dev libgl1-mesa-dev libfontconfig1-dev)
missing=()
for p in "${need[@]}"; do dpkg -s "$p" >/dev/null 2>&1 || missing+=("$p"); done
if [ ${#missing[@]} -gt 0 ]; then
    as_root apt-get update
    as_root apt-get install -y --no-install-recommends "${missing[@]}"
fi

echo "==> Rust"
if ! command -v cargo >/dev/null 2>&1; then
    [ -x "$HOME/.cargo/bin/cargo" ] || curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
    # shellcheck disable=SC1091
    . "$HOME/.cargo/env"
fi
rustup update stable >/dev/null 2>&1 || true

echo "==> Forrás frissítése"
git -C "$SRC" pull --ff-only || echo "  (nem sikerült frissíteni — a meglévő forrásból fordít)"

echo "==> Fordítás (az első 30–60 perc)"
cd "$SRC"
# Optimised for this machine: code for its own CPU (on the ZBook Haswell: AVX2, FMA), the mimalloc
# allocator and the `fuzio` profile (Cargo.toml). SOLIDCRAFT_CPU=x86-64-v2 builds a binary that
# also runs on older machines.
CPU="${SOLIDCRAFT_CPU:-native}"
echo "  CPU: $CPU ($(grep -m1 'model name' /proc/cpuinfo 2>/dev/null | cut -d: -f2- | sed 's/^ *//'))"
JOBS="$(nproc 2>/dev/null || echo 4)"
# Memory: the SolidCore kernel alone takes about 6 GB in rustc (measured), and engine and ui-egui
# (400 000 lines each) take several GB too. On the ZBook (15 GB, no swap) 8 jobs ended with the
# OOM killer stopping rustc and 4 jobs froze the machine (2026-12-02); 2 jobs ran through. So keep
# 6 GB for SolidCore and give every other job 3 GB: 13 GB free → 2 jobs, 32 GB → 8.
MEM_GB="$(awk '/^MemAvailable:/ {m=$2} /^SwapFree:/ {w=$2} END {print int((m+w)/1048576)}' /proc/meminfo 2>/dev/null || echo 8)"
MAXJ=$(( (MEM_GB - 6) / 3 ))
[ "$MAXJ" -lt 1 ] && MAXJ=1
[ "$JOBS" -gt "$MAXJ" ] && JOBS="$MAXJ"
[ "$MEM_GB" -lt 7 ] && echo "  figyelem: csak ~${MEM_GB} GB szabad memória; a SolidCore fordításához ~6 GB kell"
echo "  párhuzamos feladatok: $JOBS (szabad memória ~${MEM_GB} GB)"
# A solidcraft-cli is kell: az AI-panel (Asszisztens) ügynöke ezen át éri el a nyitott tervet (MCP), és az
# alkalmazás mellett keresi.
RUSTFLAGS="-C target-cpu=$CPU ${RUSTFLAGS:-}" nice cargo build --profile fuzio -j "$JOBS" -p solidcraft -p solidcraft-cli \
    --features solidcraft/mimalloc,solidcraft-cli/mimalloc

echo "==> Csomag"
rm -rf "$OUT/pkg"
mkdir -p "$OUT/pkg/solidcraft"
cp target/fuzio/solidcraft "$OUT/pkg/solidcraft/solidcraft"
strip "$OUT/pkg/solidcraft/solidcraft" || true
cp target/fuzio/solidcraft-cli "$OUT/pkg/solidcraft/solidcraft-cli"
strip "$OUT/pkg/solidcraft/solidcraft-cli" || true
# Az alkalmazásazonosító a főágban változhat (ai.storyteller → io.tangencylabs), ezért név szerint nem kötjük.
ICON=""
for size in 256x256 512x512 128x128; do
    for f in assets/icons/app/linux/exports/hicolor/$size/apps/*solidcraft*.png; do
        [ -f "$f" ] && { ICON="$f"; break 2; }
    done
done
[ -n "$ICON" ] || { echo "Nincs alkalmazásikon az assets/icons/app/linux/exports/hicolor alatt" >&2; exit 1; }
cp "$ICON" "$OUT/pkg/solidcraft/solidcraft.png"
cat > "$OUT/pkg/solidcraft/solidcraft.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=SolidCraft
Comment=Parametric 3D CAD (István's build)
Exec=solidcraft %f
Icon=solidcraft.png
Categories=Graphics;Engineering;
MimeType=application/x-solidcraft;model/step;model/stl;
EOF
tar -C "$OUT/pkg" -czf "$PKG" solidcraft
echo "Csomag: $PKG"
