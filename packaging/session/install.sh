#!/bin/sh
# Install the Raku session on a phone: scripts/cbuild/build.sh first, then
#   packaging/session/install.sh ari@100.113.204.1
set -e
cd "$(dirname "$0")/../.."
H="$1"
ssh "$H" 'rm -rf /tmp/raku-inst && mkdir -p /tmp/raku-inst/icons /tmp/raku-inst/wallpapers'
scp -q target/phone/release/raku packaging/session/raku-session packaging/session/raku-start packaging/session/raku.desktop "$H:/tmp/raku-inst/"
scp -q assets/icons/mobile/*.svg "$H:/tmp/raku-inst/icons/"
scp -q assets/wallpapers/*.svg "$H:/tmp/raku-inst/wallpapers/"
ssh "$H" 'cd /tmp/raku-inst && sudo install -m755 raku raku-session raku-start /usr/local/bin/ \
  && sudo install -m644 raku.desktop /usr/share/wayland-sessions/ \
  && sudo mkdir -p /usr/share/raku/icons/mobile /usr/share/raku/wallpapers \
  && sudo install -m644 icons/*.svg /usr/share/raku/icons/mobile/ \
  && sudo install -m644 wallpapers/*.svg /usr/share/raku/wallpapers/ && echo installed'
# Xavi: restart greetd after every install so the phone comes back to a fresh login
ssh "$H" 'sudo systemctl restart greetd'
