CREATE TABLE core_account_types(kind TEXT PRIMARY KEY CHECK(kind IN('individual','organization')),label TEXT NOT NULL,enabled BIGINT NOT NULL DEFAULT 1 CHECK(enabled IN(0,1)));
INSERT INTO core_account_types VALUES('individual','Individual',1),('organization','Organização',1);
CREATE TABLE core_accounts(id TEXT PRIMARY KEY,name TEXT NOT NULL,kind TEXT NOT NULL REFERENCES core_account_types(kind),active BIGINT NOT NULL DEFAULT 1 CHECK(active IN(0,1)),trade_name TEXT NOT NULL DEFAULT '',document TEXT NOT NULL DEFAULT '',phone TEXT NOT NULL DEFAULT '',responsible TEXT NOT NULL DEFAULT '',country TEXT NOT NULL DEFAULT '',postal_code TEXT NOT NULL DEFAULT '',street TEXT NOT NULL DEFAULT '',number TEXT NOT NULL DEFAULT '',complement TEXT NOT NULL DEFAULT '',district TEXT NOT NULL DEFAULT '',city TEXT NOT NULL DEFAULT '',region TEXT NOT NULL DEFAULT '',created_at BIGINT NOT NULL DEFAULT((extract(epoch from now())::bigint)));
CREATE TABLE core_members(user_id TEXT NOT NULL REFERENCES core_users(id),account_id TEXT NOT NULL REFERENCES core_accounts(id),role TEXT NOT NULL CHECK(role IN('owner','manager','editor','viewer')),PRIMARY KEY(user_id,account_id));
CREATE UNIQUE INDEX core_single_owner ON core_members(account_id) WHERE role='owner';
CREATE TABLE core_permissions(user_id TEXT NOT NULL,account_id TEXT NOT NULL,permission TEXT NOT NULL CHECK(permission IN('profile.write','plans.manage','modules.manage','team.manage','portfolio.use','wms.use')),allowed BIGINT NOT NULL CHECK(allowed IN(0,1)),PRIMARY KEY(user_id,account_id,permission),FOREIGN KEY(user_id,account_id) REFERENCES core_members(user_id,account_id) ON DELETE CASCADE);

CREATE TABLE core_sessions(token_hash TEXT PRIMARY KEY,user_id TEXT NOT NULL REFERENCES core_users(id) ON DELETE CASCADE,account_id TEXT REFERENCES core_accounts(id),expires_at BIGINT NOT NULL);
CREATE INDEX core_session_user ON core_sessions(user_id);
CREATE INDEX core_session_account ON core_sessions(account_id);
CREATE INDEX core_session_expiry ON core_sessions(expires_at);
