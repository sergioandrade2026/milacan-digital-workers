CREATE TABLE IF NOT EXISTS categories(account TEXT NOT NULL,id TEXT NOT NULL,name TEXT NOT NULL,parent TEXT,PRIMARY KEY(account,id),FOREIGN KEY(account,parent) REFERENCES categories(account,id));
CREATE UNIQUE INDEX IF NOT EXISTS category_names ON categories(account,COALESCE(parent,''),lower(name));
CREATE TABLE IF NOT EXISTS items(account TEXT NOT NULL,id TEXT NOT NULL,data TEXT NOT NULL,created_at BIGINT GENERATED ALWAYS AS IDENTITY,PRIMARY KEY(account,id));
CREATE TABLE IF NOT EXISTS images(account TEXT NOT NULL,id TEXT NOT NULL,item TEXT,path TEXT NOT NULL,mime TEXT NOT NULL,created BIGINT NOT NULL DEFAULT((extract(epoch from now())::bigint)),PRIMARY KEY(account,id));
CREATE TABLE IF NOT EXISTS settings(account TEXT PRIMARY KEY,slug TEXT NOT NULL UNIQUE,data TEXT NOT NULL);
