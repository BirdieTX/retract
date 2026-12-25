#!/bin/sh
# Replaces the Python back end that is inside Retract with a different version.
#
#     scripts/update-backend.sh                          the newest version
#     scripts/update-backend.sh 1.0.0.post202612241110   an exact version
#
# Only developers need this. Run "cargo test" after it, before you commit.
set -eu
cd "$(dirname "$0")/../crates/core/bundled"

folder=$(mktemp -d)
trap 'rm -rf "$folder"' EXIT

# pip compares the file with the checksum from PyPI.
python3 -m pip download --disable-pip-version-check --quiet --no-deps \
    --only-binary :all: --dest "$folder" "fuck-data-brokers${1:+==$1}"

file=$(basename "$folder"/*.whl)
version=${file#fuck_data_brokers-}
version=${version%%-*}
mv "$folder/$file" backend.whl
echo "$version" > VERSION
echo "The back end is now $version. Run: cargo test"
