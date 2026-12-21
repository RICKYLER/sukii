#!/usr/bin/env bash
set -euo pipefail

# Verify that suki-api is reachable only through its intended HTTPS ingress (or loopback locally)
# and cannot be reached directly over plain HTTP or an exposed API port.

usage() {
  cat <<'EOF'
Usage:
  check-ingress-exposure.sh --local [--local-url URL] [--local-port PORT]
  check-ingress-exposure.sh --https-url https://api.example.com [--direct-port 8080] [--local]

Options:
  --https-url URL     Public HTTPS ingress base URL (without trailing slash)
  --direct-port PORT  Direct backend port that must NOT respond externally (default: 8080; empty to skip)
  --local             Verify local loopback health and that listening socket is loopback-only
  --local-url URL     Local health URL for --local (default: http://127.0.0.1:8080/api/health)
  --local-port PORT   Local TCP port to inspect with ss in --local mode (default: 8080)
  -h, --help          Show this help
EOF
}

https_url=""
direct_port="8080"
check_local=false
local_url="http://127.0.0.1:8080/api/health"
local_port="8080"

while [ "$#" -gt 0 ]; do
  case "$1" in
    --https-url)
      https_url="${2:?--https-url requires a value}"
      shift 2
      ;;
    --direct-port)
      direct_port="${2:-}"
      shift 2
      ;;
    --local)
      check_local=true
      shift
      ;;
    --local-url)
      local_url="${2:?--local-url requires a value}"
      shift 2
      ;;
    --local-port)
      local_port="${2:?--local-port requires a value}"
      shift 2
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

if [ "$check_local" = false ] && [ -z "$https_url" ]; then
  echo "Provide --https-url and/or --local" >&2
  usage >&2
  exit 2
fi

command -v curl >/dev/null 2>&1 || {
  echo "curl is required" >&2
  exit 127
}

if [ -n "$direct_port" ] && ! [[ "$direct_port" =~ ^[0-9]+$ && "$direct_port" -ge 1 && "$direct_port" -le 65535 ]]; then
  echo "Invalid --direct-port: $direct_port" >&2
  exit 2
fi

if ! [[ "$local_port" =~ ^[0-9]+$ && "$local_port" -ge 1 && "$local_port" -le 65535 ]]; then
  echo "Invalid --local-port: $local_port" >&2
  exit 2
fi

if [ "$check_local" = true ]; then
  echo "Checking local loopback health at $local_url..."
  curl --fail --silent --show-error --max-time 5 "$local_url" >/dev/null

  echo "Checking local listening sockets on port $local_port..."
  if command -v ss >/dev/null 2>&1; then
    listeners="$(ss -H -ltn "sport = :$local_port" | awk '{print $4}')"
  elif command -v lsof >/dev/null 2>&1; then
    listeners="$(lsof -nP -iTCP:"$local_port" -sTCP:LISTEN -Fn | sed -n 's/^n//p')"
  else
    echo "ERROR: 'ss' or 'lsof' is required to verify local listening socket interfaces in --local mode." >&2
    exit 127
  fi

  if [ -z "$listeners" ]; then
    echo "No listening TCP socket found on port $local_port" >&2
    exit 1
  fi
  while IFS= read -r addr; do
    [ -z "$addr" ] && continue
    case "$addr" in
      127.0.0.1:"$local_port"|"[::1]:$local_port"|"::1:$local_port") ;;
      *)
        echo "ERROR: Port $local_port is bound to non-loopback address '$addr'" >&2
        exit 1
        ;;
    esac
  done <<< "$listeners"
  echo "Local port $local_port is bound strictly to loopback."
fi

if [ -n "$https_url" ]; then
  case "$https_url" in
    https://*) ;;
    *)
      echo "--https-url must begin with https://" >&2
      exit 2
      ;;
  esac
  if [[ "$https_url" == *\?* || "$https_url" == *\#* ]]; then
    echo "--https-url must not contain query or fragment" >&2
    exit 2
  fi

  clean_url="${https_url%/}"
  authority="${clean_url#https://}"
  authority="${authority%%/*}"
  if [[ "$authority" == \[*\]* ]]; then
    host="${authority%%]*}]"
    rest="${authority#"$host"}"
    url_port="${rest#:}"
  else
    host="${authority%%:*}"
    url_port="${authority#"$host"}"
    url_port="${url_port#:}"
  fi
  url_port="${url_port:-443}"

  echo "Checking HTTPS ingress health at ${clean_url}/api/health..."
  curl --fail --silent --show-error --max-time 10 "${clean_url}/api/health" >/dev/null

  echo "Checking plain HTTP does not serve API directly at http://${host}/api/health..."
  http_code="$(curl --silent --show-error --max-time 8 -o /dev/null -w '%{http_code}' "http://${host}/api/health" || echo "000")"
  if [[ "$http_code" =~ ^2 ]]; then
    echo "ERROR: Plain HTTP returned HTTP $http_code directly; TLS ingress is bypassed." >&2
    exit 1
  fi
  echo "Plain HTTP check passed (status: $http_code)."

  if [ -n "$direct_port" ] && [ "$direct_port" != "$url_port" ]; then
    for scheme in http https; do
      probe_url="${scheme}://${host}:${direct_port}/api/health"
      echo "Checking direct API port is not exposed at $probe_url..."
      tmp_body="$(mktemp)"
      trap 'rm -f -- "${tmp_body:-}"' EXIT
      code="$(curl --silent --insecure --max-time 5 -o "$tmp_body" -w '%{http_code}' "$probe_url" || echo "000")"
      body="$(cat "$tmp_body" 2>/dev/null || true)"
      rm -f -- "$tmp_body"
      if [[ "$code" =~ ^2 ]] || [[ "$body" == *'"status"'* ]]; then
        echo "ERROR: Direct API listener responded at $probe_url (status: $code); ingress can be bypassed." >&2
        exit 1
      fi
      echo "Direct probe $probe_url rejected/unreachable as expected (status: $code)."
    done
  fi
fi

echo "Ingress exposure checks passed."
