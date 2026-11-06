ALTER TABLE wms_items ADD COLUMN show_stock BIGINT NOT NULL DEFAULT 0 CHECK(show_stock IN(0,1));
ALTER TABLE wms_items ADD COLUMN share_stock BIGINT NOT NULL DEFAULT 0 CHECK(share_stock IN(0,1));
DO $$ BEGIN
IF to_regclass(current_schema()||'.settings') IS NOT NULL THEN
UPDATE wms_items i SET show_stock=1 FROM settings s WHERE i.account=s.account AND s.data::jsonb->>'hide_stock'='false';
END IF; END $$;
