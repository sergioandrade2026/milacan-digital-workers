CREATE TABLE core_template_editors(user_id TEXT PRIMARY KEY REFERENCES core_users(id) ON DELETE CASCADE,username TEXT NOT NULL UNIQUE CHECK(username ~ '^[a-z][a-z0-9_]{2,31}$'));
