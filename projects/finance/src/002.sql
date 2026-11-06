CREATE TABLE finance_inter_connections (
 account TEXT PRIMARY KEY,
 ciphertext TEXT NOT NULL,
 updated BIGINT NOT NULL
);
CREATE TABLE finance_inter_charges (
 account TEXT NOT NULL,
 id TEXT NOT NULL,
 item_id TEXT NOT NULL,
 txid TEXT NOT NULL UNIQUE,
 identity_hash TEXT NOT NULL,
 request_hash TEXT NOT NULL,
 request_ciphertext TEXT NOT NULL,
 amount BIGINT NOT NULL CHECK(amount>0),
 expires BIGINT NOT NULL,
 created BIGINT NOT NULL,
 PRIMARY KEY(account,id)
);
CREATE INDEX finance_inter_charges_account_created ON finance_inter_charges(account,created DESC);
CREATE INDEX finance_inter_charges_account_item ON finance_inter_charges(account,item_id);
