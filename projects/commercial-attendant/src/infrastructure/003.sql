CREATE TABLE attendant_meta_connections (
    account TEXT PRIMARY KEY,
    phone_id TEXT NOT NULL UNIQUE,
    waba_id TEXT NOT NULL,
    display_phone TEXT NOT NULL,
    token TEXT NOT NULL,
    expires BIGINT NOT NULL,
    generation TEXT NOT NULL,
    connected BIGINT NOT NULL
);
CREATE TABLE attendant_meta_attempts (
    account TEXT PRIMARY KEY,
    digest TEXT NOT NULL,
    expires BIGINT NOT NULL
);
CREATE TABLE attendant_meta_receipts (
    message_id TEXT PRIMARY KEY,
    account TEXT NOT NULL,
    delivered BOOLEAN NOT NULL DEFAULT FALSE,
    lease_until BIGINT NOT NULL,
    created BIGINT NOT NULL
);
CREATE INDEX attendant_meta_receipts_created ON attendant_meta_receipts(created);
