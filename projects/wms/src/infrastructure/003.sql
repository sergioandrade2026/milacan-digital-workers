-- Move legacy catalog balances once. Existing WMS ledgers always win.
DO $migration$
BEGIN
 IF to_regclass(current_schema() || '.items') IS NOT NULL THEN
  WITH added AS (
   INSERT INTO wms_items(account,id,catalog_id,catalog_active,name,unit,quantity,threshold,order_quantity)
   SELECT account,id,id,CASE WHEN COALESCE((data::jsonb->>'active')::boolean,false) THEN 1 ELSE 0 END,
          data::jsonb->>'name','un',((data::jsonb->>'stock')::numeric*1000)::bigint,0,1000
   FROM items WHERE data::jsonb->>'kind'='product' AND jsonb_typeof(data::jsonb->'stock')='number'
   ON CONFLICT(account,id) DO NOTHING RETURNING account,id,quantity
  )
  INSERT INTO wms_movements(account,id,item_id,actor,delta,balance,reason,created)
  SELECT account,replace(gen_random_uuid()::text,'-',''),id,'migration',quantity,quantity,
         'Saldo legado migrado do catálogo',(extract(epoch from now())::bigint) FROM added;
  UPDATE items SET data=(data::jsonb-'stock')::text WHERE data::jsonb ? 'stock';
 END IF;
END
$migration$;
