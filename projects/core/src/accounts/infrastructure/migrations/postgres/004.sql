CREATE TABLE core_company(singleton BIGINT PRIMARY KEY CHECK(singleton=1),account_id TEXT NOT NULL UNIQUE REFERENCES core_accounts(id));
