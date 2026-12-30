#!/usr/bin/env bash
# פותח את קובץ ההתקנה, מפעיל את התוכנה ומצלם את המסך.
set -euo pipefail
mkdir -p shots mnt; hdiutil attach -quiet -nobrowse -mountpoint mnt dist/*.dmg
ditto mnt/Sadrana.app /Applications/Sadrana.app; hdiutil detach -quiet mnt
X=/Applications/Sadrana.app/Contents/MacOS
file $X/Sadrana $X/engine/llama-server; otool -L $X/Sadrana $X/engine/llama-server | grep -v /System | grep -v /usr/lib || true
$X/engine/llama-server --version
$X/Sadrana --selftest
mkdir -p ~/Documents; echo 'electricity bill' > ~/Documents/note.txt
open /Applications/Sadrana.app; sleep 12
pgrep -x Sadrana
screencapture -x shots/main.png || true
$X/Sadrana --quick; sleep 4; screencapture -x shots/quick.png || true
$X/Sadrana --quit; sleep 3
if pgrep -x Sadrana; then echo 'לא נסגרה'; exit 1; fi
cat "$HOME/Library/Application Support/Sadrana/sadrana.log" 2>/dev/null || true
