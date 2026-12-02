#!/usr/bin/env bash
set -euo pipefail

umask 077

DB_PATH="${1:-/opt/rewind/database/database.sqlite}"
BACKUP_DIR="${2:-/opt/rewind/storage/backups}"
KEEP_DAYS="${KEEP_DAYS:-14}"

if [[ ! -f "$DB_PATH" ]]; then
    echo "Error: SQLite database not found at ${DB_PATH}" >&2
    exit 1
fi

mkdir -p "$BACKUP_DIR"

STAMP="$(date -u +%Y-%m-%d_%H%M%S)"
TMP_TARGET="$(mktemp "${BACKUP_DIR}/.rewind-${STAMP}.XXXXXX.sqlite")"
FINAL_TARGET="${BACKUP_DIR}/rewind-${STAMP}.sqlite.gz"

cleanup() {
    rm -f "$TMP_TARGET" "${TMP_TARGET}.gz"
}
trap cleanup EXIT

# Escape any single quotes in TMP_TARGET for sqlite3's dot-command
ESCAPED_TARGET="${TMP_TARGET//\'/\'\'}"

sqlite3 -readonly "$DB_PATH" ".timeout 10000" ".backup '${ESCAPED_TARGET}'"

INTEGRITY="$(sqlite3 "$TMP_TARGET" "PRAGMA integrity_check;")"
if [[ "$INTEGRITY" != "ok" ]]; then
    echo "Error: backup failed integrity check: ${INTEGRITY}" >&2
    exit 1
fi

HAS_USERS="$(sqlite3 "$TMP_TARGET" "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='users';")"
if [[ "$HAS_USERS" != "1" ]]; then
    echo "Error: backup does not contain expected 'users' table" >&2
    exit 1
fi

gzip -f "$TMP_TARGET"
mv "${TMP_TARGET}.gz" "$FINAL_TARGET"
chmod 600 "$FINAL_TARGET"

find "$BACKUP_DIR" -name 'rewind-*.sqlite.gz' -type f -mtime "+${KEEP_DAYS}" -delete

echo "Backed up ${DB_PATH} -> ${FINAL_TARGET}"
