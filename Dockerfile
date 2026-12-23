# Build stage
FROM rust:1.99.1-slim-bookworm AS builder

WORKDIR /app

COPY . .

RUN cargo build --release --locked -p suki-backend --bins


# Runtime stage
FROM debian:bookworm-slim

RUN apt-get update && \
    apt-get upgrade -y --no-install-recommends && \
    apt-get install -y --no-install-recommends \
        ca-certificates \
        curl \
        libssl3 && \
    rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY --from=builder /app/target/release/suki-api /app/suki-api
COPY --from=builder /app/target/release/suki-migrate /app/suki-migrate

USER 65532:65532

# Safe loopback default; isolated containers/PaaS behind TLS ingress must explicitly pass
# BIND_ADDR=0.0.0.0:8080 (or 0.0.0.0:<PORT>) and ALLOW_NON_LOOPBACK_BIND=true at runtime.
ENV BIND_ADDR=127.0.0.1:8080

EXPOSE 8080

HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 \
    CMD curl --fail --silent --show-error http://127.0.0.1:8080/api/health || exit 1

# Run migrations separately before starting traffic:
#   docker run --rm --env-file migration.env <image> /app/suki-migrate
# Keep MIGRATION_DATABASE_URL out of the runtime container; supply only DML-only DATABASE_URL.
CMD ["/app/suki-api"]
