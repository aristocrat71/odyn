#!/bin/sh
# Downloads a speech model (moonshine, parakeet or all; moonshine when none is named) into
# Odyn's data folder, and checks its SHA-256. ODYN_MODELS picks another folder.
set -eu

case "$(uname -s)" in
  Darwin) data="$HOME/Library/Application Support" ;;
  MINGW* | MSYS* | CYGWIN*) data="$APPDATA" ;;
  *) data="${XDG_DATA_HOME:-$HOME/.local/share}" ;;
esac
models="${ODYN_MODELS:-$data/com.mitul.odyn/models}"

sha256() {
  if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1
}

# fetch <repository> <revision> <file> <size> <checksum>
fetch() {
  url="https://huggingface.co/$1/resolve/$2"
  file=$3
  sum=$5
  mkdir -p "$models"
  if [ -f "$models/$file" ] && [ "$(sha256 "$models/$file")" = "$sum" ]; then
    echo "Already there, and the checksum is right: $models/$file"
  else
    echo "Downloading $file ($4) to $models"
    curl -fL --proto '=https' -o "$models/$file.part" "$url/$file"
    got=$(sha256 "$models/$file.part")
    if [ "$got" != "$sum" ]; then
      rm -f "$models/$file.part"
      echo "The checksum is wrong, so the file was removed. Got $got, expected $sum." >&2
      exit 1
    fi
    mv "$models/$file.part" "$models/$file"
    echo "The checksum is right: $models/$file"
  fi
  # The licence and the notice of the model stay next to it.
  for text in LICENSE NOTICE; do
    kept="$models/${file%.gguf}.$text"
    [ -f "$kept" ] || curl -fsSL --proto '=https' -o "$kept" "$url/$text"
  done
}

# Moonshine v2 Medium, 8-bit, MIT. Converted to GGUF by handy-computer.
moonshine() {
  fetch handy-computer/moonshine-streaming-medium-gguf \
    56302cde2ae162d1357a833d91775bcd06e91e1b moonshine-streaming-medium-Q8_0.gguf "296 MB" \
    f7c9564249b508f6012927ec4f9e536087da53a7047f858ca9975bea5f75299e
}

# Parakeet TDT 0.6B v2 by NVIDIA, English only, 8-bit, CC-BY-4.0: see NOTICE. Converted by
# handy-computer. v3 guesses among 25 languages and cannot be held to English.
parakeet() {
  fetch handy-computer/parakeet-tdt-0.6b-v2-gguf \
    58239cf6d0ecb0af921e7936c1e5e0a8dba91dbb parakeet-tdt-0.6b-v2-Q8_0.gguf "730 MB" \
    f0d0e99cebb6d3b83f1f7069b82b5d3c2e39a54545b0da039cb4bafd9c4e5caa
}

case "${1:-moonshine}" in
  moonshine) moonshine ;;
  parakeet) parakeet ;;
  all) moonshine; parakeet ;;
  *) echo "Unknown model '$1'. Give moonshine, parakeet or all." >&2; exit 2 ;;
esac
