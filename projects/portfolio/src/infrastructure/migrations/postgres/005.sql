-- Store only page metadata beside the compiled AST for inexpensive gallery queries.
ALTER TABLE portfolio_template_pages ADD COLUMN info JSONB GENERATED ALWAYS AS (data::jsonb->'info') STORED;
CREATE TABLE portfolio_template_defaults(version BIGINT PRIMARY KEY);
