CREATE TABLE core_plans(key TEXT PRIMARY KEY,name TEXT NOT NULL,enabled BIGINT NOT NULL CHECK(enabled IN(0,1)));
CREATE TABLE core_plan_versions(plan_key TEXT NOT NULL REFERENCES core_plans(key),version BIGINT NOT NULL CHECK(version>0),max_members BIGINT NOT NULL CHECK(max_members>0),max_items BIGINT NOT NULL CHECK(max_items>0),max_domains BIGINT NOT NULL CHECK(max_domains>=0),PRIMARY KEY(plan_key,version));
CREATE TABLE core_plan_modules(plan_key TEXT NOT NULL,version BIGINT NOT NULL,module_key TEXT NOT NULL,PRIMARY KEY(plan_key,version,module_key),FOREIGN KEY(plan_key,version) REFERENCES core_plan_versions(plan_key,version));
CREATE TABLE core_subscriptions(account_id TEXT PRIMARY KEY REFERENCES core_accounts(id),plan_key TEXT NOT NULL,plan_version BIGINT NOT NULL,demo BIGINT NOT NULL CHECK(demo IN(0,1)),updated_at BIGINT NOT NULL DEFAULT((extract(epoch from now())::bigint)),FOREIGN KEY(plan_key,plan_version) REFERENCES core_plan_versions(plan_key,version));
CREATE TABLE core_usage(account_id TEXT PRIMARY KEY REFERENCES core_accounts(id),items BIGINT NOT NULL DEFAULT 0 CHECK(items>=0),domains BIGINT NOT NULL DEFAULT 0 CHECK(domains>=0));
INSERT INTO core_plans VALUES('basic','Basic',1),('pro','Pro',1),('premium','Premium',1),('ultimate','Ultimate',1);
INSERT INTO core_plan_versions VALUES('basic',1,1,100,0),('pro',1,5,1000,1),('premium',1,20,10000,3),('ultimate',1,100,50000,10);
INSERT INTO core_plan_modules VALUES('basic',1,'portfolio'),('pro',1,'portfolio'),('pro',1,'wms'),('premium',1,'portfolio'),('premium',1,'wms'),('ultimate',1,'portfolio'),('ultimate',1,'wms');
