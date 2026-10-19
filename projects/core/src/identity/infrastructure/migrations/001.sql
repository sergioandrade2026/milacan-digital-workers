CREATE TABLE core_users(id TEXT PRIMARY KEY,name TEXT NOT NULL,email TEXT NOT NULL UNIQUE,password_hash TEXT NOT NULL,platform_admin INTEGER NOT NULL DEFAULT 0 CHECK(platform_admin IN(0,1)),active INTEGER NOT NULL DEFAULT 1 CHECK(active IN(0,1)),verified INTEGER NOT NULL DEFAULT 0 CHECK(verified IN(0,1)),created_at INTEGER NOT NULL DEFAULT(unixepoch()));
CREATE TABLE core_sessions(token_hash TEXT PRIMARY KEY,user_id TEXT NOT NULL REFERENCES core_users(id) ON DELETE CASCADE,account_id TEXT REFERENCES core_accounts(id),expires_at INTEGER NOT NULL);
CREATE TABLE core_tokens(token_hash TEXT PRIMARY KEY,user_id TEXT NOT NULL REFERENCES core_users(id) ON DELETE CASCADE,purpose TEXT NOT NULL CHECK(purpose IN('verify','reset')),expires_at INTEGER NOT NULL,UNIQUE(user_id,purpose));
CREATE TABLE core_attempts(key TEXT PRIMARY KEY,count INTEGER NOT NULL,window_start INTEGER NOT NULL);
CREATE TABLE core_audit(id INTEGER PRIMARY KEY,actor_id TEXT,account_id TEXT,action TEXT NOT NULL,entity_id TEXT NOT NULL,created_at INTEGER NOT NULL DEFAULT(unixepoch()));
CREATE INDEX core_session_user ON core_sessions(user_id);
CREATE INDEX core_session_account ON core_sessions(account_id);
CREATE INDEX core_session_expiry ON core_sessions(expires_at);
