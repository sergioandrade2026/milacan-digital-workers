-- Publish only the currently released offer. Preserve existing subscriptions and limits.
ALTER TABLE core_plans ADD COLUMN published INTEGER NOT NULL DEFAULT 0 CHECK(published IN(0,1));
UPDATE core_plans SET published=1 WHERE key='basic';
UPDATE core_plans SET enabled=0 WHERE key IN('pro','premium','ultimate');
