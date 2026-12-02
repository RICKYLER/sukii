#!/usr/bin/env bash
set -euo pipefail

: "${MYSQL_CNF:?Set MYSQL_CNF to a private MariaDB client defaults file}"
: "${RESTORE_DATABASE:?Set RESTORE_DATABASE to a separately created empty database ending in _restore}"
: "${AGE_IDENTITY:?Set AGE_IDENTITY to the path of the private age identity file}"
[[ "$RESTORE_DATABASE" =~ ^[a-zA-Z0-9_]+_restore$ ]] || {
  echo "Use a separate database ending in _restore" >&2
  exit 2
}

backup_file="${1:?Pass the encrypted .sql.gz.age backup path}"
command -v mariadb >/dev/null 2>&1 || {
  echo "mariadb is required" >&2
  exit 127
}
command -v gzip >/dev/null 2>&1 || {
  echo "gzip is required" >&2
  exit 127
}
command -v age >/dev/null 2>&1 || {
  echo "age is required; install age before restoring backups" >&2
  exit 127
}
[[ -r "$AGE_IDENTITY" ]] || {
  echo "AGE_IDENTITY is not readable" >&2
  exit 2
}
[[ -r "$backup_file" ]] || {
  echo "Backup file is not readable: $backup_file" >&2
  exit 2
}

count="$(mariadb --defaults-extra-file="$MYSQL_CNF" --batch --skip-column-names \
  -e "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema='$RESTORE_DATABASE'")"
[[ "$count" == 0 ]] || {
  echo "Restore target must be empty" >&2
  exit 2
}

umask 077
scratch_file="$(mktemp "${TMPDIR:-/tmp}/suki-restore.XXXXXX")"
cleanup() {
  rm -f -- "$scratch_file"
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

# Authenticate/decrypt to a private temporary file, then validate gzip before
# sending any SQL to the restore database.
age --decrypt --identity "$AGE_IDENTITY" --output "$scratch_file" "$backup_file"
gzip -t "$scratch_file"
gzip -dc "$scratch_file" |
  mariadb --defaults-extra-file="$MYSQL_CNF" "$RESTORE_DATABASE"
