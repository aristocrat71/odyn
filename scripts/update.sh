#!/bin/sh
# Builds Odyn, replaces the copy in /Applications and starts it again. macOS only.
set -eu

app=/Applications/Odyn.app
staged=/Applications/.Odyn-update.app
certificate='Odyn Local'
repo=$(cd "$(dirname "$0")/.." && pwd)
built=$repo/target/release/bundle/macos/odyn.app

fail() {
  echo "make update: $1" >&2
  exit 1
}

# The disk ignores case, so the running program can be in odyn.app or Odyn.app.
running() {
  pgrep -aif "^$app/Contents/MacOS/odyn\$" >/dev/null
}

[ "$(uname)" = Darwin ] || fail "this works on macOS only."

# Odyn's agents have the session id. Its terminal panel has only TERM_PROGRAM.
if [ -n "${ODYN_SESSION_ID:-}" ] || [ "${TERM_PROGRAM:-}" = odyn ]; then
  fail "WARNING: this shell runs inside Odyn. The update quits Odyn, which stops every agent and this command. Nothing was changed. Run it in Terminal instead."
fi

# Without -v, which hides a self-signed certificate that is not marked as trusted.
if security find-identity -p codesigning | grep -qF "\"$certificate\""; then
  identity=$certificate
else
  identity=-
  echo "No '$certificate' certificate, so macOS can ask for permissions again after each update. To create it: Keychain Access > Certificate Assistant > Create a Certificate, name '$certificate', type Code Signing."
fi

cd "$repo"
APPLE_SIGNING_IDENTITY=$identity bun run tauri build --bundles app
codesign --verify --deep --strict "$built" || fail "the new app has a bad signature. The installed app is unchanged."

rm -rf "$staged"
trap 'rm -rf "$staged"' EXIT
ditto "$built" "$staged"

if running; then
  echo "Quitting Odyn. This stops every agent."
  osascript -e "tell application \"$app\" to quit" ||
    echo "Odyn did not take the request to quit. Quit it by hand now."
  waited=0
  while running; do
    [ "$waited" -lt 60 ] || fail "Odyn still runs after 60 seconds. The installed app is unchanged."
    sleep 1
    waited=$((waited + 1))
  done
fi

rm -rf "$app"
mv "$staged" "$app"
open "$app"
echo "Odyn is updated and running."
