CREATE TABLE attendant_meta_jobs (
    seq BIGINT GENERATED ALWAYS AS IDENTITY UNIQUE,
    message_id TEXT PRIMARY KEY,
    account TEXT NOT NULL,
    phone_id TEXT NOT NULL,
    generation TEXT NOT NULL,
    recipient TEXT NOT NULL,
    payload TEXT NOT NULL,
    state TEXT NOT NULL CHECK(state IN('queued','running','delivered','blocked','failed')),
    attempts BIGINT NOT NULL DEFAULT 0,
    due BIGINT NOT NULL,
    lease_until BIGINT NOT NULL DEFAULT 0,
    created BIGINT NOT NULL
);
CREATE INDEX attendant_meta_jobs_due ON attendant_meta_jobs(state,due,lease_until,seq);
CREATE INDEX attendant_meta_jobs_conversation ON attendant_meta_jobs(account,recipient,seq) WHERE state IN('queued','running');
CREATE TABLE attendant_meta_replies (
    id TEXT PRIMARY KEY,
    account TEXT NOT NULL,
    source_message TEXT NOT NULL,
    phone_id TEXT NOT NULL,
    recipient TEXT NOT NULL,
    digest TEXT NOT NULL,
    state TEXT NOT NULL CHECK(state IN('sending','sent','failed','uncertain')),
    provider_id TEXT NOT NULL DEFAULT '',
    lease_until BIGINT NOT NULL,
    created BIGINT NOT NULL,
    UNIQUE(account,source_message)
);
CREATE INDEX attendant_meta_replies_provider ON attendant_meta_replies(account,provider_id) WHERE provider_id<>'';
