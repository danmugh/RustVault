# RustVault

[![CI](https://github.com/your-org/rustvault/actions/workflows/ci.yml/badge.svg)](https://github.com/your-org/rustvault/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.82%2B-orange.svg)](https://www.rust-lang.org)

A production-grade trading vault REST API built with Rust. Handles authentication, API key management, order lifecycle, double-entry wallets, real-time event streaming, and analytics — all in a single binary backed by PostgreSQL and Redis.

---

## Table of Contents

- [Features](#features)
- [Architecture](#architecture)
- [Quick Start](#quick-start)
- [API Reference](#api-reference)
- [Environment Variables](#environment-variables)
- [Development](#development)
- [Observability](#observability)
- [Tech Stack](#tech-stack)

---

## Features

- **JWT authentication** with short-lived access tokens and rotating refresh tokens
- **API key management** with prefix-based identification and scope support
- **Order service** with a strict state machine (pending > filled > settled, or cancelled)
- **Double-entry ledger wallets** with `NUMERIC(18,8)` precision and `SELECT FOR UPDATE` on withdrawals
- **Cursor-based pagination** on orders and transaction history (no OFFSET)
- **Real-time SSE stream** scoped per authenticated user
- **Analytics endpoints** for order summaries and wallet balances
- **Prometheus metrics** on every route at `/metrics`
- **Swagger UI** with full OpenAPI 3.0 spec at `/docs`
- **Structured JSON logging** via `tracing`
- **X-Request-ID** passthrough on every response

---

## Architecture

```
rustvault/
├── crates/
│   ├── api/       Actix Web server, routes, middleware, OpenAPI spec
│   ├── auth/      JWT issuance/validation, API key hashing, rate limiting
│   ├── orders/    Order model, state machine, cursor pagination
│   ├── wallet/    Wallet model, double-entry ledger, atomic balance ops
│   ├── data/      Analytics queries, SSE broadcast, aggregation models
│   └── common/    AppError, Config, shared types
├── migrations/    SQLx migration files (applied at startup)
├── Dockerfile     3-stage build: deps cache > app build > alpine runtime
└── docker-compose.yml
```

```
                        ┌─────────────────────┐
                        │      Client         │
                        └─────────┬───────────┘
                                  │ HTTPS
                        ┌─────────▼───────────┐
                        │   Actix Web API     │
                        │  ┌───────────────┐  │
                        │  │  JWT / ApiKey │  │
                        │  │   Middleware  │  │
                        │  └──────┬────────┘  │
                        │         │           │
              ┌─────────┤    Routes layer     ├──────────┐
              │         └─────────────────────┘          │
              ▼                                          ▼
     ┌────────────────┐                        ┌─────────────────┐
     │    PostgreSQL  │                        │     Redis       │
     │ users          │                        │ rate-limit      │
     │ api_keys       │                        │ counters        │
     │ orders         │                        └─────────────────┘
     │ wallets        │
     │ ledger_entries │
     └────────────────┘
```

---

## Quick Start

### Option 1: Docker Compose (recommended)

```bash
git clone https://github.com/danmugh/rustvault.git
cd rustvault

cp .env.example .env
# Edit .env and set a strong JWT_SECRET (min 32 chars)

docker compose up --build
```

The API is available at `http://localhost:8080`.
Swagger UI is at `http://localhost:8080/docs`.

### Option 2: Local development

```bash
# Start backing services
docker compose up postgres redis -d

# Copy and configure environment
cp .env.example .env

# Run the server (migrations applied automatically on startup)
cargo run -p api
```

### Verify it's working

```bash
curl http://localhost:8080/api/v1/health
# {"status":"ok","version":"0.1.0","checks":{"database":"ok"}}
```

---

## API Reference

All routes are prefixed with `/api/v1`. Protected routes require a `Bearer` token in the `Authorization` header.

Interactive docs are available at **`/docs`** (Swagger UI) and the raw spec at **`/api-docs/openapi.json`**.

### Health

| Method | Path | Auth | Description |
|--------|------|------|-------------|
| GET | `/health` | No | Liveness and database connectivity check |

### Auth

| Method | Path | Auth | Description |
|--------|------|------|-------------|
| POST | `/auth/register` | No | Register a new user |
| POST | `/auth/login` | No | Log in, receive access + refresh tokens |
| POST | `/auth/refresh` | No | Rotate tokens using a valid refresh token |

**Register / Login request body:**
```json
{ "email": "user@example.com", "password": "s3cur3p@ssword" }
```

**Token response:**
```json
{
  "access_token": "eyJ...",
  "refresh_token": "eyJ...",
  "token_type": "Bearer",
  "expires_in": 900
}
```

### API Keys

| Method | Path | Auth | Description |
|--------|------|------|-------------|
| POST | `/api-keys` | Bearer | Create a new API key |
| GET | `/api-keys` | Bearer | List active API keys |
| DELETE | `/api-keys/{id}` | Bearer | Revoke an API key |

> The full raw key is returned only once at creation time and never stored in plain text.

### Orders

| Method | Path | Auth | Description |
|--------|------|------|-------------|
| POST | `/orders` | Bearer | Place a new order |
| GET | `/orders` | Bearer | List orders (filtered, cursor-paginated) |
| GET | `/orders/{id}` | Bearer | Get a single order |
| GET | `/orders/{id}/status` | Bearer | Get order status only |
| PUT | `/orders/{id}/cancel` | Bearer | Cancel a pending order |

**Order state machine:**
```
pending --> filled --> settled
   |
   +--> cancelled
```

**List query parameters:**

| Param | Type | Description |
|-------|------|-------------|
| `status` | string | Filter by `pending`, `filled`, `settled`, `cancelled` |
| `from` | RFC3339 | Created at or after |
| `to` | RFC3339 | Created at or before |
| `limit` | integer | Page size, 1-100 (default 20) |
| `cursor` | string | Opaque cursor from previous `next_cursor` |

### Wallets

| Method | Path | Auth | Description |
|--------|------|------|-------------|
| POST | `/wallets` | Bearer | Create a wallet for a currency |
| GET | `/wallets` | Bearer | List all wallets |
| GET | `/wallets/{id}` | Bearer | Get a single wallet |
| POST | `/wallets/{id}/deposit` | Bearer | Credit funds |
| POST | `/wallets/{id}/withdraw` | Bearer | Debit funds (checks balance atomically) |
| GET | `/wallets/{id}/transactions` | Bearer | Cursor-paginated ledger entries |

**Deposit / Withdraw request body:**
```json
{ "amount": "100.50", "description": "optional note" }
```

> Amounts are passed as decimal strings to preserve precision. Balances are stored as `NUMERIC(18,8)`.

### Analytics and Streaming

| Method | Path | Auth | Description |
|--------|------|------|-------------|
| GET | `/data/orders/summary` | Bearer | Aggregated order counts and volume |
| GET | `/data/wallets/summary` | Bearer | Balance per currency |
| GET | `/data/stream` | Bearer | Server-Sent Events stream of real-time order events |

**SSE event format:**
```
data: {"event":"order.created","data":{...}}

data: {"event":"order.cancelled","data":{...}}
```

---

## Environment Variables

Copy `.env.example` to `.env` before starting the server.

| Variable | Required | Default | Description |
|----------|----------|---------|-------------|
| `DATABASE_URL` | Yes | | PostgreSQL connection URL |
| `JWT_SECRET` | Yes | | HMAC-SHA256 signing secret, min 32 chars. Generate: `openssl rand -hex 32` |
| `REDIS_URL` | No | `redis://127.0.0.1:6379` | Redis connection URL |
| `HOST` | No | `0.0.0.0` | Bind address |
| `PORT` | No | `8080` | Listen port |
| `DB_MAX_CONNECTIONS` | No | `10` | Postgres connection pool size |
| `RUST_LOG` | No | `info` | Log level filter, e.g. `info,sqlx=warn` |

The server refuses to start if `DATABASE_URL` or `JWT_SECRET` are missing or if `JWT_SECRET` is shorter than 32 characters.

---

## Development

```bash
# Run unit tests (no database required)
cargo test --all

# Run all tests including integration tests (requires DATABASE_URL)
DATABASE_URL=postgres://rustvault:rustvault_secret@localhost:5432/rustvault \
  cargo test --all -- --include-ignored

# Lint
cargo clippy --all-targets --all-features -- -D warnings

# Format
cargo fmt --all

# Run benchmarks (criterion)
cargo bench -p orders   # state machine benchmarks
cargo bench -p auth     # key hashing benchmarks

# Apply migrations manually
sqlx migrate run --source migrations
```

---

## Observability

| Endpoint | Description |
|----------|-------------|
| `GET /api/v1/health` | Liveness probe with database status |
| `GET /metrics` | Prometheus metrics for all HTTP routes |
| `GET /docs` | Swagger UI (OpenAPI 3.0) |
| `GET /api-docs/openapi.json` | Raw OpenAPI spec |

Every response includes an `X-Request-ID` header. Pass your own to correlate across services, or let the server generate one.

Logs are emitted as structured JSON. Example:
```json
{"timestamp":"2025-01-01T00:00:00Z","level":"INFO","message":"Starting RustVault","version":"0.1.0"}
```

---

## Tech Stack

| Layer | Technology |
|-------|-----------|
| Language | Rust 1.82 |
| Web framework | Actix Web 4 |
| Database | PostgreSQL 16 with SQLx 0.7 |
| Cache / Rate-limiting | Redis 7 |
| Authentication | JWT (jsonwebtoken 9), Argon2 password hashing |
| Decimal arithmetic | bigdecimal 0.3 (no floating-point in financial fields) |
| Observability | tracing, tracing-subscriber (JSON), actix-web-prom |
| API docs | utoipa 4, utoipa-swagger-ui 7 |
| Benchmarks | criterion 0.5 |
| Containerization | Docker (multi-stage), Docker Compose |
| CI | GitHub Actions |

