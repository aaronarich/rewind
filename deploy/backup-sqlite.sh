#!/usr/bin/env bash
set -euo pipefail

umask 077

DB_PATH="${1:-/opt/rewind/database/database.sqlite}"
BACKUP_DIR="${2:-/opt/rewind/storage/backups}"
KEEP_DAYS="${KEEP_DAYS:-14}"
# Optional off-machine copy, e.g. "r2:rewind-backups" (an rclone remote and bucket).
RCLONE_REMOTE="${RCLONE_REMOTE:-}"
REMOTE_KEEP_DAYS="${REMOTE_KEEP_DAYS:-$KEEP_DAYS}"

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

if [[ -n "$RCLONE_REMOTE" ]]; then
    # --s3-no-check-bucket: a token scoped to one bucket may not create or list buckets.
    # Copying the whole directory also catches up on a night whose upload failed.
    # --max-age keeps it from re-uploading what the delete below has pruned.
    # --s3-no-head: R2 answers 501 to the versioned HEAD rclone sends after an upload,
    # so the check below compares sizes and checksums instead.
    rclone copy "$BACKUP_DIR" "$RCLONE_REMOTE" --include 'rewind-*.sqlite.gz' \
        --max-age "${REMOTE_KEEP_DAYS}d" --s3-no-check-bucket --s3-no-head
    rclone check "$BACKUP_DIR" "$RCLONE_REMOTE" --include 'rewind-*.sqlite.gz' \
        --max-age "${REMOTE_KEEP_DAYS}d" --one-way --s3-no-check-bucket --quiet
    # Pruned here, not by a bucket lifecycle rule, so old backups go only after a new one lands.
    rclone delete "$RCLONE_REMOTE" --include 'rewind-*.sqlite.gz' \
        --min-age "${REMOTE_KEEP_DAYS}d" --s3-no-check-bucket

    echo "Uploaded backups to ${RCLONE_REMOTE}"
fi
