# Raku phone build: alpine 3.24 = postmarketOS v26.06 (musl, aarch64), same libs as the phone.
# container build -t rakubuild scripts/cbuild
FROM alpine:3.24
RUN apk add --no-cache cargo rust build-base pkgconf gtk4.0-dev gtk4-layer-shell-dev
