#!/usr/bin/env bash
# Run a build step with disposable scratch space. Put deliverables elsewhere.
set -euo pipefail
umask 077
root="${XDG_CACHE_HOME:-$HOME/.cache}/coxinha/build"
mkdir -p -- "$root"
COXINHA_STAGE=$(mktemp -d -- "$root/run.XXXXXXXX")
export COXINHA_STAGE TMPDIR="$COXINHA_STAGE"
trap 'rm -rf -- "$COXINHA_STAGE"' EXIT
"$@"
