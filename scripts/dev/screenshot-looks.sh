#!/bin/zsh
# Captures the running debug app's window in each palette (docs/ux.md → Palette checks), whatever macOS is set
# to: screenshot-looks.sh <out-dir> writes <out-dir>/default.png, light.png and dark.png, then reloads the page
# so the window follows the Appearance setting again.
set -e
DIR=${1:?usage: screenshot-looks.sh <out-dir>}
HERE=${0:A:h}
mkdir -p "$DIR"
# Each look: its name, the content's scheme and the chrome's (lib/theme.ts).
for look in "default light dark" "light light light" "dark dark dark"; do
  read name scheme chrome <<< "$look"
  "$HERE/js.sh" "Object.assign(document.documentElement.dataset, { scheme: '$scheme', chrome: '$chrome' })"
  sleep 0.5
  "$HERE/screenshot.sh" "$DIR/$name.png"
done
"$HERE/js.sh" "location.reload()"
