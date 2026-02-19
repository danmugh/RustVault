FROM rust:1.79-alpine AS builder

RUN apk add --no-cache musl-dev openssl-dev openssl-libs-static pkgconfig

WORKDIR /build

COPY Cargo.toml Cargo.lock ./
COPY crates/api/Cargo.toml    crates/api/
COPY crates/auth/Cargo.toml   crates/auth/
COPY crates/orders/Cargo.toml crates/orders/
COPY crates/wallet/Cargo.toml crates/wallet/
COPY crates/data/Cargo.toml   crates/data/
COPY crates/common/Cargo.toml crates/common/

RUN mkdir -p crates/api/src && printf 'fn main() {}' > crates/api/src/main.rs && \
    touch crates/api/src/lib.rs && \
    for c in auth orders wallet data common; do \
        mkdir -p crates/$c/src && touch crates/$c/src/lib.rs; \
    done

RUN cargo build --release --bin rustvault

COPY crates/ crates/
COPY migrations/ migrations/
RUN find crates -name "*.rs" | xargs touch && \
    cargo build --release --bin rustvault

FROM alpine:3.20 AS runtime

RUN apk add --no-cache ca-certificates libgcc

WORKDIR /app

COPY --from=builder /build/target/release/rustvault /app/rustvault
COPY migrations/ /app/migrations/

EXPOSE 8080

ENTRYPOINT ["/app/rustvault"]
