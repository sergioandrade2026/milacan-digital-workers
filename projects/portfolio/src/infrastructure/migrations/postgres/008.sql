CREATE TABLE portfolio_domains (
 host TEXT PRIMARY KEY,
 account TEXT NOT NULL,
 token TEXT NOT NULL,
 verified_at BIGINT NOT NULL DEFAULT 0,
 checked_at BIGINT NOT NULL DEFAULT 0,
 created BIGINT NOT NULL
);
CREATE INDEX portfolio_domains_account ON portfolio_domains(account,created);
CREATE INDEX portfolio_domains_verified ON portfolio_domains(checked_at) WHERE verified_at>0;
