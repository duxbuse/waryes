#!/usr/bin/env bash
# The default render updates the embedded orchestra. Preserve the original
# synth sketches as an optional reference, outside the game.
set -euo pipefail
if [[ ${1:-} != --synth ]]; then
    exec python3 tools/score/render.py "$@"
fi
shift
if (( $# > 1 )) || { (( $# )) && [[ $1 != [1-5] ]]; }; then
    echo "Usage: bash tools/score/render.sh --synth [1-5]" >&2
    exit 2
fi
work=.scratch/game-feel/soundtrack
mkdir -p "$work"
c++ -std=c++17 -O3 tools/score/score.cpp -o "$work/score"
render() {
    local n=$1 title=$2 raw="$work/$1.f32" filename
    filename=$(printf '%02d-%s' "$n" "$title" | tr ' A-Z' '-a-z')
    "$work/score" "$n" > "$raw"
    local input=(-nostdin -f f32le -ar 48000 -ac 2 -i "$raw")
    local gain
    gain=$(ffmpeg -hide_banner "${input[@]}" -af ebur128 -f null - 2>&1 |
        awk '/Integrated loudness:/{summary=1} summary && $1=="I:" {print -17-$2}')
    ffmpeg -y -loglevel error "${input[@]}" -af "volume=${gain}dB" \
        -metadata artist="Stellar Siege" -metadata album="No Sun Tomorrow" \
        -metadata track="$n" -metadata title="$title" \
        -c:a libvorbis -q:a 5 "$work/$filename.ogg"
    echo "Rendered $title ($gain dB)"
}
titles=('Cold Abbey' 'Iron Procession' 'Scorched Earth' 'Blackwater Vigil' 'No Sun Tomorrow')
if (( $# )); then
    render "$1" "${titles[$1-1]}"
else
    jobs=()
    for i in 1 2 3 4 5; do
        render "$i" "${titles[i-1]}" &
        jobs+=("$!")
    done
    result=0
    for pid in "${jobs[@]}"; do wait "$pid" || result=1; done
    exit "$result"
fi
