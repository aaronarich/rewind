#!/usr/bin/env bash
set -euo pipefail

DB_PATH="${1:-/opt/rewind/database/database.sqlite}"
BACKUP_DIR="${2:-/opt/rewind/storage/backups}"
KEEP_DAYS="${KEEP_DAYS:-14}"

mkdir -p "$BACKUP_DIR"

STAMP="$(date -u +%Y-%m-%d_%H%M%S)"
TARGET="${BACKUP_DIR}/rewind-${STAMP}.sqlite"

# Online backup safe with SQLite WAL mode
sqlite3 "$DB_PATH" ".backup '${TARGET}'"
gzip -f "$TARGET"

find "$BACKUP_DIR" -name 'rewind-*.sqlite.gz' -type f -mtime "+${KEEP_DAYS}" -delete

echo "Backed up ${DB_PATH} -> ${TARGET}.gz"
