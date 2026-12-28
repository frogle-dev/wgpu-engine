#!/usr/bin/env bash

# Usage: ./gltf-to-ktx.sh <input-dir> <output-dir> [max-texture-size]
set -euo pipefail

if (( $# < 2 )); then
    echo "usage: $0 <input-dir> <output-dir> [max-texture-size]" >&2
    exit 1
fi

in=$(realpath "$1")
out=$(realpath -m "$2")
size=${3:-1024}

command -v ktx >/dev/null || { echo "error: 'ktx' not found (need KTX-Software 4.3+)" >&2; exit 1; }
[[ -d $in ]] || { echo "error: $in is not a directory" >&2; exit 1; }
[[ $out/ != "$in"/* ]] || { echo "error: output must be outside the input folder" >&2; exit 1; }

tool="${XDG_CACHE_HOME:-$HOME/.cache}/gltf-transform"
bin="$tool/node_modules/.bin/gltf-transform"
[[ -x $bin ]] || npm install --prefix "$tool" @gltf-transform/cli

gt() { "$bin" "$@"; }

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

found=0
while IFS= read -r -d '' file; do
    found=1
    rel=${file#"$in"/}
    dest="$out/${rel%.*}.glb"
    mkdir -p "$(dirname "$dest")"
    echo "==> $rel"

    gt resize "$file" "$tmp/resized.glb" --width "$size" --height "$size"

    # UASTC (higher quality) for normal and material data
    gt uastc "$tmp/resized.glb" "$tmp/uastc.glb" \
        --slots "{normalTexture,occlusionTexture,metallicRoughnessTexture}" \
        --level 2 --rdo --rdo-lambda 4 --zstd 18

    # ETC1S (much smaller) for the remaining textures
    gt etc1s "$tmp/uastc.glb" "$dest" --quality 255
done < <(find "$in" -type f \( -iname '*.gltf' -o -iname '*.glb' \) -print0)

(( found )) || { echo "error: no .gltf or .glb files in $in" >&2; exit 1; }
echo "Done: $out"
