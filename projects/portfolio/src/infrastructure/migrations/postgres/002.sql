CREATE UNIQUE INDEX IF NOT EXISTS portfolio_items_uuid ON items(id) INCLUDE(account);
CREATE INDEX IF NOT EXISTS portfolio_items_account_created ON items(account,created_at DESC,id);
