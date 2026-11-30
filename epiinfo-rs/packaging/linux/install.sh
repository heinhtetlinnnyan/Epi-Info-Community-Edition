#!/bin/sh
# Install Epi Info (Rust) for this user: programs in ~/.local/bin, menu
# entries in ~/.local/share/applications. No administrator rights needed.
set -e
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$HOME/.local/bin" "$HOME/.local/share/applications"
for p in epi-enter epi-analysis epi-dashboard epi-statcalc epi; do
  install -m 755 "$here/$p" "$HOME/.local/bin/$p"
done
for d in "$here"/*.desktop; do
  install -m 644 "$d" "$HOME/.local/share/applications/"
done
echo "Installed. Find Epi Info in your applications menu, or run epi-enter."
case ":$PATH:" in *":$HOME/.local/bin:"*) ;; *) echo "Note: add ~/.local/bin to your PATH to run them from a terminal." ;; esac
