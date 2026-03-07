# ── Stage 1: dependency cache ─────────────────────────────────────────────────
FROM rust:1.82-alpine AS deps

RUN apk add --no-cache musl-dev openssl-dev openssl-libs-static pkgconfig

WORKDIR /build

# Copy manifests only — source changes won't bust this layer
COPY Cargo.toml Cargo.lock ./
COPY crates/api/Cargo.toml    crates/api/
COPY crates/auth/Cargo.toml   crates/auth/
COPY crates/orders/Cargo.toml crates/orders/
COPY crates/wallet/Cargo.toml crates/wallet/
COPY crates/data/Cargo.toml   crates/data/
COPY crates/common/Cargo.toml crates/common/

# Stub every lib/main so Cargo can resolve and compile all dependencies
RUN mkdir -p crates/api/src && printf 'fn main() {}' > crates/api/src/main.rs && \
    touch crates/api/src/lib.rs && \
    for c in auth orders wallet data common; do \
        mkdir -p crates/$c/src && touch crates/$c/src/lib.rs; \
    done

RUN cargo build --release --bin rustvault

# ── Stage 2: application build ────────────────────────────────────────────────
FROM deps AS builder

# Copy real source — touch files so Cargo knows they changed
COPY crates/ crates/
COPY migrations/ migrations/
RUN find crates -name "*.rs" -exec touch {} +
RUN cargo build --release --bin rustvault

# ── Stage 3: minimal runtime ──────────────────────────────────────────────────
FROM alpine:3.20 AS runtime

RUN apk add --no-cache ca-certificates libgcc curl

# Run as non-root user
RUN addgroup -S rustvault && adduser -S rustvault -G rustvault

WORKDIR /app

COPY --from=builder /build/target/release/rustvault /app/rustvault
COPY migrations/ /app/migrations/

RUN chown -R rustvault:rustvault /app

USER rustvault

EXPOSE 8080

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -f http://localhost:8080/health || exit 1

ENTRYPOINT ["/app/rustvault"]
