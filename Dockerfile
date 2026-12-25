# syntax=docker/dockerfile:1

# ==============================================================================
# Stage 1: Dependencies (cache Cargo dependencies separately from source code)
# ==============================================================================
FROM rust:1.100-slim-bookworm AS deps

WORKDIR /app

# Copy manifest files first to maximize layer caching
COPY Cargo.toml Cargo.lock ./

# Create dummy targets so Cargo can compile and cache all dependencies
RUN mkdir -p src \
    && echo "pub fn dummy() {}" > src/lib.rs \
    && echo "fn main() {}" > src/main.rs \
    && cargo build --release --locked \
    && rm -rf src

# ==============================================================================
# Stage 2: Builder (compile the application binary)
# ==============================================================================
FROM deps AS builder

# Copy actual source code and SQLx migrations (embedded at compile time)
COPY src ./src
COPY migrations ./migrations

# Touch entrypoints so Cargo detects changes over the dummy build, then build
RUN touch src/lib.rs src/main.rs \
    && cargo build --release --locked \
    && strip /app/target/release/rust-to-do-be

# ==============================================================================
# Stage 3: Runtime (minimal, non-root production image)
# ==============================================================================
FROM debian:bookworm-slim AS runtime

ARG APP_PORT=3000

# Install only runtime essentials:
# - ca-certificates: TLS verification for PostgreSQL (sqlx tls-rustls / Neon)
# - curl: container healthcheck
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 10001 appuser \
    && useradd --system --uid 10001 --gid appuser --home-dir /app --shell /usr/sbin/nologin appuser

WORKDIR /app

# Copy only the compiled binary with restrictive ownership
COPY --from=builder --chown=appuser:appuser /app/target/release/rust-to-do-be /app/rust-to-do-be
RUN chmod 0555 /app/rust-to-do-be

USER appuser

ENV SERVER_HOST=0.0.0.0 \
    SERVER_PORT=${APP_PORT} \
    RUST_LOG=rust_to_do_be=info,tower_http=info

EXPOSE ${APP_PORT}

HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
    CMD curl -fsS "http://127.0.0.1:${SERVER_PORT}/health" || exit 1

CMD ["/app/rust-to-do-be"]
