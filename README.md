# RustVault

B2B-grade REST API built with Rust, Actix Web, PostgreSQL, and Redis.

## Architecture

```
rustvault/
├── crates/
│   ├── api/      — Actix Web server, routes, middleware
│   ├── auth/     — JWT, API key management, RBAC        (Phase 2)
│   ├── orders/   — Order service with state machine     (Phase 3)
│   ├── wallet/   — Double-entry ledger wallet service   (Phase 4)
│   ├── data/     — Analytics & real-time query API      (Phase 5)
│   └── common/   — Shared types, errors, config
├── migrations/   — SQLx migration files
└── docker-compose.yml
```

## Quick Start

```bash
# Start PostgreSQL + Redis
docker compose up postgres redis -d

# Copy env and configure
cp .env.example .env

# Run the API (applies migrations automatically)
cargo run -p api
```

The API is now available at `http://localhost:8080`.

```bash
# Health check
curl http://localhost:8080/api/v1/health
# {"status":"ok","version":"0.1.0","checks":{"database":"ok"}}
```

## Running with Docker

```bash
docker compose up --build
```

## Development

```bash
# Unit tests (no database needed)
cargo test --all

# Integration tests (requires DATABASE_URL)
DATABASE_URL=postgres://rustvault:rustvault_secret@localhost:5432/rustvault \
  cargo test --all -- --include-ignored

# Lint
cargo clippy --all-targets -- -D warnings

# Format
cargo fmt --all
```

## Endpoints

| Phase | Method | Path | Description |
|-------|--------|------|-------------|
| 1 | GET | `/api/v1/health` | Liveness + DB check |
| 2 | POST | `/auth/register` | User registration |
| 2 | POST | `/auth/login` | JWT login |
| 2 | POST | `/api-keys` | Generate API key |
| 3 | POST | `/orders` | Create order |
| 3 | GET | `/orders/:id` | Fetch order |
| 4 | POST | `/wallets` | Create wallet |
| 4 | POST | `/wallets/:id/deposit` | Deposit funds |
| 5 | GET | `/data/orders/summary` | Aggregated stats |

## Tech Stack

Rust · Actix Web · PostgreSQL · SQLx · Redis · JWT · tracing · Docker
