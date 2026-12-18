#!/usr/bin/env bash
# Capture the Rune shell walkthrough with Rune's headless capture engine.
#
# Usage: tools/capture-walkthrough.sh <out-dir> <binary>
#
# The binary is the `serein` executable from the x64 tarball. Rune's
# --scene/--snap/--video flags render offscreen, so no X server or window
# manager is needed. Each scene gets a deterministic still and a short
# video; the manifest records hashes, sizes, and the exact capture flags.
set -euo pipefail

if [ "$#" -ne 2 ]; then
  echo "usage: $0 <out-dir> <binary>" >&2
  exit 2
fi

out_dir=$1
bin=$2
scenes_file=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)/walkthrough-scenes.txt
size=${WALKTHROUGH_SIZE:-1280x800}
scale=${WALKTHROUGH_SCALE:-1}
theme=${WALKTHROUGH_THEME:-dark}
# The runner has no GPU adapter; force Rune's CPU 2D rasterizer, which the
# cpu-boot feature compiles in.
export RUNE_CPU_FIRST=${RUNE_CPU_FIRST:-only}
fps=${WALKTHROUGH_FPS:-30}
frames=${WALKTHROUGH_FRAMES:-60}

for tool in sha256sum python3; do
  command -v "$tool" >/dev/null || { echo "missing required tool: $tool" >&2; exit 1; }
done
test -x "$bin" || { echo "binary is not executable: $bin" >&2; exit 1; }
test -f "$scenes_file" || { echo "missing scene list: $scenes_file" >&2; exit 1; }

mkdir -p "$out_dir"
list_tmp=$(mktemp)
trap 'rm -f "$list_tmp"' EXIT

"$bin" --list-scenes > "$list_tmp"
mapfile -t scenes < "$scenes_file"
if [ "${#scenes[@]}" -eq 0 ]; then
  echo "scene list is empty: $scenes_file" >&2
  exit 1
fi
for scene in "${scenes[@]}"; do
  if ! grep -Fxq "$scene" "$list_tmp"; then
    echo "scene is not registered by the binary: $scene" >&2
    exit 1
  fi
done

for scene in "${scenes[@]}"; do
  png="$out_dir/$scene.png"
  mp4="$out_dir/$scene.mp4"
  log="$out_dir/$scene.log"
  echo "==> $scene"
  set +e
  "$bin" --scene "$scene" --size "$size" --scale "$scale" --theme "$theme" \
    --snap "$png" --settle >"$log" 2>&1
  still_status=$?
  "$bin" --scene "$scene" --size "$size" --scale "$scale" --theme "$theme" \
    --video "$mp4" --fps "$fps" --frames "$frames" --settle >>"$log" 2>&1
  video_status=$?
  set -e
  if [ "$still_status" -ne 0 ] || [ "$video_status" -ne 0 ]; then
    echo "capture failed for $scene (still=$still_status video=$video_status); log: $log" >&2
    tail -80 "$log" >&2 || true
    exit 1
  fi
  test -s "$png" || { echo "empty still: $png" >&2; exit 1; }
  test -s "$mp4" || { echo "empty video: $mp4" >&2; exit 1; }
done

python3 "$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)/write-walkthrough-manifest.py" \
  --out-dir "$out_dir" \
  --scenes "$scenes_file" \
  --binary "$bin" \
  --commit "${GITHUB_SHA:-local}" \
  --run-id "${GITHUB_RUN_ID:-local}" \
  --repo "${GITHUB_REPOSITORY:-local}" \
  --size "$size" \
  --scale "$scale" \
  --theme "$theme" \
  --fps "$fps" \
  --frames "$frames"

python3 "$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)/render-walkthrough.py" \
  --out-dir "$out_dir"

echo "walkthrough written to $out_dir"
