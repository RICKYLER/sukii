#!/usr/bin/env bash
set -euo pipefail

: "${MYSQL_CNF:?Set MYSQL_CNF to a private MariaDB client defaults file}"
: "${DATABASE_NAME:?Set DATABASE_NAME}"
: "${AGE_RECIPIENT:?Set AGE_RECIPIENT to the age public recipient}"
[[ "$DATABASE_NAME" =~ ^[a-zA-Z0-9_]+$ ]] || {
  echo "DATABASE_NAME may contain only letters, numbers, and underscores" >&2
  exit 2
}

output_file="${1:?Pass the output .sql.gz.age path}"
command -v mariadb-dump >/dev/null 2>&1 || {
  echo "mariadb-dump is required" >&2
  exit 127
}
command -v gzip >/dev/null 2>&1 || {
  echo "gzip is required" >&2
  exit 127
}
command -v age >/dev/null 2>&1 || {
  echo "age is required; install age before creating backups" >&2
  exit 127
}

output_dir="$(dirname -- "$output_file")"
[[ -d "$output_dir" ]] || {
  echo "Backup directory does not exist: $output_dir" >&2
  exit 2
}

umask 077
scratch_file="$(mktemp "${output_file}.tmp.XXXXXX")"
cleanup() {
  rm -f -- "$scratch_file"
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

# Encrypt the compressed dump before it reaches persistent storage.
# pipefail ensures dump, compression, or encryption failures abort the backup.
mariadb-dump \
  --defaults-extra-file="$MYSQL_CNF" \
  --single-transaction \
  --routines \
  --triggers \
  --no-tablespaces \
  "$DATABASE_NAME" |
  gzip -c |
  age --encrypt --recipient "$AGE_RECIPIENT" --output "$scratch_file"

[[ -s "$scratch_file" ]] || {
  echo "Encrypted backup is empty" >&2
  exit 1
}
head -c 20 "$scratch_file" | grep -q '^age-encryption.org/' || {
  echo "Output does not have an age encrypted-file header" >&2
  exit 1
}

mv -n -- "$scratch_file" "$output_file"
[[ ! -e "$scratch_file" ]] || {
  echo "Backup destination already exists: $output_file" >&2
  exit 1
}
trap - EXIT HUP INT TERM
