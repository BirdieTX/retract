#!/bin/sh
# Installs the pinned Python back end into backend/ for development.
# It does not change the Python packages of your system.
set -eu
cd "$(dirname "$0")/.."

rm -rf backend
python3 -m pip install --disable-pip-version-check --no-deps --require-hashes \
    --target backend -r scripts/backend-requirements.txt
