CREATE TABLE attendant_settings(account TEXT PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE attendant_keys(account TEXT PRIMARY KEY, digest TEXT NOT NULL UNIQUE, created BIGINT NOT NULL, expires BIGINT NOT NULL);
CREATE TABLE attendant_events(id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY, account TEXT NOT NULL, operation TEXT NOT NULL, outcome TEXT NOT NULL, created BIGINT NOT NULL);
CREATE INDEX attendant_events_account ON attendant_events(account,created DESC);
CREATE TABLE attendant_limits(account TEXT NOT NULL, minute BIGINT NOT NULL, requests BIGINT NOT NULL, PRIMARY KEY(account,minute));
