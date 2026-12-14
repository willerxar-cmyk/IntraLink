#!/bin/sh
set -eu
cd -- "$(dirname -- "$0")"
if [ "$#" -gt 0 ]; then
  exec ./intralink "$@"
fi
exec ./intralink pairing-wizard
