#!/usr/bin/env bash
set -euo pipefail

# Read-only recurring security review summary (access, payment controls, and audit integrity).
# Outputs aggregated counts and action names only; never prints PII, references, or secrets.

usage() {
  cat <<'EOF'
Usage:
  MYSQL_CNF=/path/to/readonly.cnf DATABASE_NAME=suki security-review-check.sh [--strict]

Environment variables:
  MYSQL_CNF       Readable MariaDB client defaults file for a read-only/audit account
  DATABASE_NAME   Target database schema name (letters, numbers, underscores only)

Options:
  --strict        Exit non-zero if unsealed/missing order_integrity rows or zero active admins exist
  -h, --help      Show this help
EOF
}

strict=false
while [ "$#" -gt 0 ]; do
  case "$1" in
    --strict)
      strict=true
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown argument: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

: "${MYSQL_CNF:?Set MYSQL_CNF to a readable MariaDB client defaults file}"
: "${DATABASE_NAME:?Set DATABASE_NAME}"

[[ "$DATABASE_NAME" =~ ^[a-zA-Z0-9_]+$ ]] || {
  echo "DATABASE_NAME may contain only letters, numbers, and underscores" >&2
  exit 2
}

[[ -r "$MYSQL_CNF" ]] || {
  echo "MYSQL_CNF is not readable: $MYSQL_CNF" >&2
  exit 2
}

command -v mariadb >/dev/null 2>&1 || {
  echo "mariadb is required" >&2
  exit 127
}

run_query() {
  mariadb --defaults-extra-file="$MYSQL_CNF" --batch --skip-column-names "$DATABASE_NAME" -e "$1"
}

active_admins="$(run_query "SELECT COUNT(*) FROM users WHERE role='admin' AND status='active'")"
pending_vendors="$(run_query "SELECT COUNT(*) FROM users WHERE role='vendor' AND status='pending_approval'")"
pending_couriers="$(run_query "SELECT COUNT(*) FROM users WHERE role='courier' AND status='pending_approval'")"
active_vendors="$(run_query "SELECT COUNT(*) FROM users WHERE role='vendor' AND status='active'")"
active_couriers="$(run_query "SELECT COUNT(*) FROM users WHERE role='courier' AND status='active'")"
expired_sessions="$(run_query "SELECT COUNT(*) FROM user_sessions WHERE expires_at < UNIX_TIMESTAMP()")"

stale_verifications="$(run_query "SELECT COUNT(*) FROM payments WHERE status='under_verification' AND created_at < UNIX_TIMESTAMP() - 86400")"
stale_refunds="$(run_query "SELECT COUNT(*) FROM refunds WHERE status='pending' AND created_at < UNIX_TIMESTAMP() - 86400")"
unsettled_delivered="$(run_query "SELECT COUNT(*) FROM orders o LEFT JOIN vendor_settlements vs ON vs.order_id=o.id WHERE o.vendor_id IS NOT NULL AND o.status='delivered' AND vs.order_id IS NULL")"

unsealed_integrity="$(run_query "SELECT COUNT(*) FROM order_integrity WHERE tag IS NULL")"
orders_without_integrity="$(run_query "SELECT COUNT(*) FROM orders o LEFT JOIN order_integrity oi ON oi.order_id=o.id WHERE oi.id IS NULL")"
audit_actions_30d="$(run_query "SELECT CONCAT(action, '=', COUNT(*)) FROM audit_logs WHERE created_at >= UNIX_TIMESTAMP() - 2592000 GROUP BY action ORDER BY COUNT(*) DESC, action ASC LIMIT 20" | paste -sd ',' -)"

cat <<EOF
=== Suki Recurring Security Review Summary ===
[Access]
  active_admins=${active_admins}
  active_vendors=${active_vendors} pending_vendors=${pending_vendors}
  active_couriers=${active_couriers} pending_couriers=${pending_couriers}
  expired_user_sessions=${expired_sessions}
[Payments & Settlements]
  payments_under_verification_gt_24h=${stale_verifications}
  pending_refunds_gt_24h=${stale_refunds}
  delivered_vendor_orders_unsettled=${unsettled_delivered}
[Audit & Integrity]
  unsealed_order_integrity_rows=${unsealed_integrity}
  orders_without_integrity_rows=${orders_without_integrity}
  audit_actions_30d=${audit_actions_30d:-none}
EOF

if [ "$strict" = true ]; then
  failed=0
  if [ "$active_admins" -eq 0 ]; then
    echo "FAIL: active_admins is 0" >&2
    failed=1
  fi
  if [ "$unsealed_integrity" -ne 0 ]; then
    echo "FAIL: detected ${unsealed_integrity} unsealed order_integrity row(s)" >&2
    failed=1
  fi
  if [ "$orders_without_integrity" -ne 0 ]; then
    echo "FAIL: detected ${orders_without_integrity} order(s) without order_integrity rows" >&2
    failed=1
  fi
  if [ "$failed" -ne 0 ]; then
    exit 1
  fi
fi
