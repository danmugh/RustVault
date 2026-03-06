CREATE TABLE wallets (
    id         UUID           PRIMARY KEY DEFAULT uuid_generate_v4(),
    user_id    UUID           NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    currency   TEXT           NOT NULL,
    balance    NUMERIC(18, 8) NOT NULL DEFAULT 0 CHECK (balance >= 0),
    created_at TIMESTAMPTZ    NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ    NOT NULL DEFAULT now(),
    UNIQUE (user_id, currency)
);

CREATE TABLE ledger_entries (
    id          UUID           PRIMARY KEY DEFAULT uuid_generate_v4(),
    wallet_id   UUID           NOT NULL REFERENCES wallets(id) ON DELETE CASCADE,
    amount      NUMERIC(18, 8) NOT NULL CHECK (amount > 0),
    direction   TEXT           NOT NULL CHECK (direction IN ('credit', 'debit')),
    description TEXT           NOT NULL DEFAULT '',
    created_at  TIMESTAMPTZ    NOT NULL DEFAULT now()
);

CREATE INDEX ON wallets(user_id);
CREATE INDEX ON ledger_entries(wallet_id);
CREATE INDEX ON ledger_entries(created_at DESC, id DESC);
