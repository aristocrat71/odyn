#!/bin/sh
# Downloads the speech model into Odyn's data folder and checks its SHA-256 checksum.
# A file that is there and right is kept. ODYN_MODELS picks another folder.
set -eu

# Moonshine v2 Medium, 8-bit, 296 MB, MIT. Converted to GGUF by handy-computer.
repo=handy-computer/moonshine-streaming-medium-gguf
revision=56302cde2ae162d1357a833d91775bcd06e91e1b
file=moonshine-streaming-medium-Q8_0.gguf
sum=f7c9564249b508f6012927ec4f9e536087da53a7047f858ca9975bea5f75299e

case "$(uname -s)" in
  Darwin) data="$HOME/Library/Application Support" ;;
  MINGW* | MSYS* | CYGWIN*) data="$APPDATA" ;;
  *) data="${XDG_DATA_HOME:-$HOME/.local/share}" ;;
esac
models="${ODYN_MODELS:-$data/com.mitul.odyn/models}"
url="https://huggingface.co/$repo/resolve/$revision"

sha256() {
  if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1
}

mkdir -p "$models"
if [ -f "$models/$file" ] && [ "$(sha256 "$models/$file")" = "$sum" ]; then
  echo "Already there, and the checksum is right: $models/$file"
else
  echo "Downloading $file (296 MB) to $models"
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
