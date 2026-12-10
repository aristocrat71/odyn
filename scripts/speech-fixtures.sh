#!/bin/sh
# Stand-in recordings for the speech tests: the macOS voice reads the 20 commands of
# commands.txt into tests/fixtures/synthetic, which git ignores. VOICE picks another voice.
set -eu

tests=$(cd "$(dirname "$0")/../crates/odyn-speech/tests" && pwd)
out="$tests/fixtures/synthetic"
command -v say >/dev/null || { echo "This needs the macOS program 'say'." >&2; exit 1; }

mkdir -p "$out"
rm -f "$out"/[0-9][0-9].wav "$out"/[0-9][0-9].txt
n=0
while IFS= read -r line; do
  n=$((n + 1))
  name=$(printf '%02d' "$n")
  printf '%s\n' "$line" > "$out/$name.txt"
  say ${VOICE:+-v "$VOICE"} -o "$out/$name.wav" --data-format=LEI16@16000 "$line"
done < "$tests/commands.txt"
echo "Synthetic: read by the macOS voice '${VOICE:-default}', not by a person." > "$out/SYNTHETIC.txt"
echo "Made $n synthetic recordings in $out"
