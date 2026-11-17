-- Earlier upgrades can leave deferred alias FK checks pending in this transaction.
SET CONSTRAINTS ALL IMMEDIATE;
CREATE INDEX items_account_page ON items(account,created_at DESC,id DESC);
