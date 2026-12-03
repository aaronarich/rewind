#!/bin/sh
# Build and restart Rewind on the Pi: ./deploy/deploy.sh
#
# The slow step (the release build) runs first while the old version keeps serving. The frontend build replaces
# the hashed asset files the running server still points at, so it runs last, straight before the restart.
set -eu

cd "$(dirname "$0")/.."

echo "==> Building the release binary"
cargo build --release

echo "==> Building frontend assets"
npm run build --silent

echo "==> Migrating the database"
./target/release/rewind migrate --force

echo "==> Restarting services"
systemctl --user restart rewind.service rewind-queue.service

sleep 2
for unit in rewind.service rewind-queue.service; do
    if ! systemctl --user is-active --quiet "$unit"; then
        echo "!! $unit did not come back up; see: journalctl --user-unit ${unit%.service} -n 50" >&2
        exit 1
    fi
done

echo "==> Deployed $(git rev-parse --short HEAD)$(git diff --quiet HEAD || echo ' plus uncommitted changes')"
