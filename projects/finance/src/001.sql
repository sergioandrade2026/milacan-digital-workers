CREATE TABLE finance_prices(account TEXT NOT NULL,item_id TEXT NOT NULL,cents BIGINT NOT NULL CHECK(cents>=0 AND cents<=99999999999),discount_bps BIGINT NOT NULL DEFAULT 0 CHECK(discount_bps BETWEEN 0 AND 9900),show_price BIGINT NOT NULL DEFAULT 0 CHECK(show_price IN(0,1)),share_price BIGINT NOT NULL DEFAULT 0 CHECK(share_price IN(0,1)),PRIMARY KEY(account,item_id));
CREATE TABLE finance_orders(account TEXT NOT NULL,id TEXT NOT NULL,item_id TEXT NOT NULL,name TEXT NOT NULL,kind TEXT NOT NULL,buyer TEXT NOT NULL,amount BIGINT NOT NULL CHECK(amount>0),discount BIGINT NOT NULL CHECK(discount>=0),status TEXT NOT NULL CHECK(status IN('pending','simulated_paid')),created BIGINT NOT NULL,expires BIGINT NOT NULL,paid_at BIGINT,PRIMARY KEY(account,id));
CREATE UNIQUE INDEX finance_orders_token ON finance_orders(id);
CREATE INDEX finance_sales_account_date ON finance_orders(account,paid_at DESC) WHERE status='simulated_paid';
CREATE INDEX finance_sales_account_product ON finance_orders(account,item_id,paid_at DESC) WHERE status='simulated_paid';
CREATE INDEX finance_pending_expiry ON finance_orders(expires) WHERE status='pending';
DO $$ BEGIN
IF to_regclass(current_schema()||'.items') IS NOT NULL THEN
INSERT INTO finance_prices(account,item_id,cents,show_price)
SELECT i.account,i.id,(i.data::jsonb->>'price')::bigint,CASE WHEN COALESCE(s.data::jsonb->>'hide_price','true')='false' THEN 1 ELSE 0 END
FROM items i LEFT JOIN settings s ON s.account=i.account
WHERE jsonb_typeof(i.data::jsonb->'price')='number' AND (i.data::jsonb->>'price')::numeric BETWEEN 0 AND 99999999999
ON CONFLICT DO NOTHING;
UPDATE items SET data=(data::jsonb-'price')::text WHERE data::jsonb ? 'price';
END IF; END $$;
