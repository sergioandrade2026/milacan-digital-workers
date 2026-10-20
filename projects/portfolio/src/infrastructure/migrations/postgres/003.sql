-- Replace user-controlled IDs once, retaining scoped aliases for already shared URLs.
CREATE TABLE portfolio_item_aliases (
    account TEXT NOT NULL,
    old_id TEXT NOT NULL,
    item_id TEXT NOT NULL,
    PRIMARY KEY(account,old_id),
    FOREIGN KEY(account,item_id) REFERENCES items(account,id) ON DELETE CASCADE DEFERRABLE INITIALLY DEFERRED
);
CREATE UNIQUE INDEX portfolio_item_alias_uuid ON portfolio_item_aliases(old_id) INCLUDE(account,item_id);
CREATE TEMP TABLE portfolio_uuid_reset ON COMMIT DROP AS
    SELECT account,id AS old_id,replace(gen_random_uuid()::text,'-','') AS new_id FROM items;
CREATE UNIQUE INDEX ON portfolio_uuid_reset(account,old_id);
INSERT INTO portfolio_item_aliases SELECT account,old_id,new_id FROM portfolio_uuid_reset;
UPDATE items AS item SET id=map.new_id,
    data=jsonb_set(jsonb_set(item.data::jsonb,'{id}',to_jsonb(map.new_id)),'{sku}',to_jsonb(map.new_id))::text
    FROM portfolio_uuid_reset AS map WHERE item.account=map.account AND item.id=map.old_id;
UPDATE images AS image SET item=map.new_id FROM portfolio_uuid_reset AS map
    WHERE image.account=map.account AND image.item=map.old_id;
-- The optional module shares this schema. Its excluded products must stay excluded.
DO $$ BEGIN
    IF to_regclass(current_schema() || '.attendant_settings') IS NOT NULL THEN
        UPDATE attendant_settings AS settings SET data=jsonb_set(settings.data::jsonb,'{excluded_items}',
            COALESCE((SELECT jsonb_agg(COALESCE(map.new_id,excluded.value))
                FROM jsonb_array_elements_text(settings.data::jsonb->'excluded_items') AS excluded(value)
                LEFT JOIN portfolio_uuid_reset AS map ON map.account=settings.account AND map.old_id=excluded.value),'[]'::jsonb))::text
            WHERE jsonb_typeof(settings.data::jsonb->'excluded_items')='array';
    END IF;
END $$;
CREATE INDEX IF NOT EXISTS portfolio_images_item ON images(account,item);

CREATE INDEX portfolio_images_pending_optimization ON images(account,id) WHERE mime<>'image/webp';
