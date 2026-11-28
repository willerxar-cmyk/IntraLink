#!/bin/sh
set -eu
cd -- "$(dirname -- "$0")"
exec ./intralink pairing-wizard
