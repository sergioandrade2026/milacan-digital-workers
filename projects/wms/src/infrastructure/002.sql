ALTER TABLE wms_items ADD COLUMN catalog_id TEXT;
ALTER TABLE wms_items ADD COLUMN catalog_active BIGINT NOT NULL DEFAULT 0 CHECK(catalog_active IN(0,1));
CREATE UNIQUE INDEX wms_catalog_product ON wms_items(account,catalog_id) WHERE catalog_id IS NOT NULL;
-- Unlinked legacy records retain their balance/history but cannot place supplier orders.
UPDATE wms_items SET active=0,automatic=0,version=version+1;
UPDATE wms_alerts SET resolved=(extract(epoch from now())::bigint) WHERE resolved IS NULL;
UPDATE wms_requests SET status='uncertain',finished=(extract(epoch from now())::bigint) WHERE status='sending';
