#!/bin/sh
# Keeps Odyn's last recording as spoken command N: keep-recording.sh N ["what you said"].
# With no N it lists the 20 commands. The files go to tests/fixtures/commands, which git ignores.
# Odyn saves a recording only while its config.json has "keep_recording": true.
set -eu

tests=$(cd "$(dirname "$0")/../crates/odyn-speech/tests" && pwd)
out="$tests/fixtures/commands"
case "$(uname -s)" in
  Darwin) cache="$HOME/Library/Caches" ;;
  *) cache="${XDG_CACHE_HOME:-$HOME/.cache}" ;;
esac
last="${ODYN_LAST_RECORDING:-$cache/com.mitul.odyn/recordings/last.wav}"

if [ $# -eq 0 ]; then
  n=0
  while IFS= read -r line; do
    n=$((n + 1))
    name=$(printf '%02d' "$n")
    mark=" "
    [ -f "$out/$name.wav" ] && mark="x"
    [ -f "$out/$name.txt" ] && line=$(cat "$out/$name.txt")
    echo "[$mark] $name  $line"
  done < "$tests/commands.txt"
  exit 0
fi

case "${1#0}" in *[!0-9]* | "") echo "Give the number of the command, 1 to 20." >&2; exit 1 ;; esac
name=$(printf '%02d' "${1#0}")
said="${2:-$(sed -n "${1#0}p" "$tests/commands.txt")}"
[ -n "$said" ] || { echo "commands.txt has no line $1. Give the text as well." >&2; exit 1; }
[ -f "$last" ] || {
  echo "No recording at $last. Odyn saves one only while config.json in its data folder" >&2
  echo "has \"keep_recording\": true. Set that, then hold Space in Odyn and speak." >&2
  exit 1
}

mkdir -p "$out"
cp "$last" "$out/$name.wav"
printf '%s\n' "$said" > "$out/$name.txt"
echo "Kept as $out/$name.wav: $said"
