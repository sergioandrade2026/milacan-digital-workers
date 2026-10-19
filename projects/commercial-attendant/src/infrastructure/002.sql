CREATE TABLE attendant_service_key(id TEXT PRIMARY KEY CHECK(id='n8n'),digest TEXT NOT NULL UNIQUE,created BIGINT NOT NULL,expires BIGINT NOT NULL);
