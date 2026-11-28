#!/bin/sh
# PRE_MIGRATE_CMD of the Docker image: the server runs this before it applies
# pending migrations to a non-empty database. A failing dump stops the start
# (migrations are not applied). Keeps the newest $BACKUP_KEEP dumps (default 10).
set -eu
DIR="${DATA_DIR:-/app/data}/backups"
KEEP="${BACKUP_KEEP:-10}"
PGD="${PG_DUMP:-pg_dump}"
: "${DATABASE_URL:?DATABASE_URL is not set}"
mkdir -p "$DIR"
OUT="$DIR/pre-migrate-$(date -u +%Y%m%d-%H%M%S).dump"
"$PGD" --format=custom --no-owner --file="$OUT.part" "$DATABASE_URL"
mv "$OUT.part" "$OUT"
# rotation: newest first, drop everything after the first $KEEP
ls -1t "$DIR"/pre-migrate-*.dump 2>/dev/null | tail -n +"$((KEEP + 1))" | while read -r f; do rm -f -- "$f"; done
echo "pre-migrate backup: $OUT ($(du -h "$OUT" | cut -f1))"
