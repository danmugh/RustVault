CREATE TABLE orders (
    id           UUID             PRIMARY KEY DEFAULT uuid_generate_v4(),
    user_id      UUID             NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    asset_pair   TEXT             NOT NULL,
    side         TEXT             NOT NULL CHECK (side IN ('buy', 'sell')),
    quantity     DOUBLE PRECISION NOT NULL CHECK (quantity > 0),
    price        DOUBLE PRECISION NOT NULL CHECK (price > 0),
    status       TEXT             NOT NULL DEFAULT 'pending'
                                  CHECK (status IN ('pending', 'filled', 'settled', 'cancelled')),
    created_at   TIMESTAMPTZ      NOT NULL DEFAULT now(),
    updated_at   TIMESTAMPTZ      NOT NULL DEFAULT now()
);

CREATE INDEX ON orders(user_id);
CREATE INDEX ON orders(status);
CREATE INDEX ON orders(created_at DESC, id DESC);
