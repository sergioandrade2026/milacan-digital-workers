-- Global integration configuration is encrypted; the protection key stays outside PostgreSQL.
CREATE TABLE attendant_integration_config (
    id TEXT PRIMARY KEY CHECK(id='meta'),
    ciphertext TEXT NOT NULL,
    updated BIGINT NOT NULL
);
