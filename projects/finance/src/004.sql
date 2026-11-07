-- New migrations are immutable; this adds defense in depth to the application checks.
CREATE TABLE finance_audit (
 id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
 account TEXT NOT NULL, actor TEXT NOT NULL, action TEXT NOT NULL, entity TEXT NOT NULL,
 created BIGINT NOT NULL DEFAULT(extract(epoch from clock_timestamp())::bigint)
);
CREATE INDEX finance_audit_account_date ON finance_audit(account,created DESC,id DESC);
CREATE FUNCTION finance_no_rewrite() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN RAISE EXCEPTION 'Financial evidence is append-only' USING ERRCODE='23000'; END $$;
CREATE TRIGGER finance_receipt_append_only BEFORE UPDATE OR DELETE ON finance_inter_receipts FOR EACH ROW EXECUTE FUNCTION finance_no_rewrite();
CREATE TRIGGER finance_audit_append_only BEFORE UPDATE OR DELETE ON finance_audit FOR EACH ROW EXECUTE FUNCTION finance_no_rewrite();

CREATE FUNCTION finance_order_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' THEN
  IF OLD.payment_mode<>'test' OR OLD.status='paid' THEN RAISE EXCEPTION 'Bank payment records cannot be deleted' USING ERRCODE='23000'; END IF;
  RETURN OLD;
 END IF;
 IF TG_OP='UPDATE' AND ROW(NEW.account,NEW.id,NEW.item_id,NEW.name,NEW.kind,NEW.buyer,NEW.amount,NEW.discount,NEW.created,NEW.payment_mode)
  IS DISTINCT FROM ROW(OLD.account,OLD.id,OLD.item_id,OLD.name,OLD.kind,OLD.buyer,OLD.amount,OLD.discount,OLD.created,OLD.payment_mode) THEN
  RAISE EXCEPTION 'Order terms are immutable' USING ERRCODE='23000';
 END IF;
 IF TG_OP='UPDATE' AND OLD.status IN('paid','simulated_paid') AND ROW(NEW.status,NEW.paid_at) IS DISTINCT FROM ROW(OLD.status,OLD.paid_at) THEN
  RAISE EXCEPTION 'A settlement cannot be overwritten' USING ERRCODE='23000';
 END IF;
 IF (NEW.status='simulated_paid' AND NEW.payment_mode<>'test') OR (NEW.status='paid' AND NEW.payment_mode='test')
  OR (NEW.status IN('paid','simulated_paid') AND NEW.paid_at IS NULL) THEN
  RAISE EXCEPTION 'Invalid payment mode or settlement' USING ERRCODE='23000';
 END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER finance_order_guard BEFORE INSERT OR UPDATE OR DELETE ON finance_orders FOR EACH ROW EXECUTE FUNCTION finance_order_guard();
CREATE FUNCTION finance_charge_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'Bank requests cannot be deleted' USING ERRCODE='23000'; END IF;
 IF ROW(NEW.account,NEW.id,NEW.item_id,NEW.txid,NEW.identity_hash,NEW.request_hash,NEW.request_ciphertext,NEW.amount,NEW.created,NEW.environment)
  IS DISTINCT FROM ROW(OLD.account,OLD.id,OLD.item_id,OLD.txid,OLD.identity_hash,OLD.request_hash,OLD.request_ciphertext,OLD.amount,OLD.created,OLD.environment) THEN
  RAISE EXCEPTION 'Bank request terms are immutable' USING ERRCODE='23000';
 END IF;
 IF OLD.state='paid' AND ROW(NEW.state,NEW.paid_at,NEW.received) IS DISTINCT FROM ROW(OLD.state,OLD.paid_at,OLD.received) THEN
  RAISE EXCEPTION 'Bank settlement cannot be overwritten' USING ERRCODE='23000';
 END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER finance_charge_guard BEFORE UPDATE OR DELETE ON finance_inter_charges FOR EACH ROW EXECUTE FUNCTION finance_charge_guard();

-- Deferred checks see the final transaction, after both bank evidence and order are written.
CREATE FUNCTION finance_verify_settlement() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE c finance_inter_charges%ROWTYPE; total NUMERIC; o finance_orders%ROWTYPE;
BEGIN
 SELECT * INTO c FROM finance_inter_charges WHERE account=NEW.account AND id=NEW.id;
 SELECT * INTO o FROM finance_orders WHERE account=NEW.account AND id=NEW.id;
 IF o.status='paid' OR c.state='paid' THEN
  SELECT COALESCE(sum(amount),0) INTO total FROM finance_inter_receipts WHERE account=NEW.account AND charge_id=NEW.id AND environment=c.environment;
  IF c.id IS NULL OR c.state<>'paid' OR c.bank_status<>'CONCLUIDA' OR c.paid_at IS NULL OR c.amount<>c.received OR total<>c.amount THEN
   RAISE EXCEPTION 'Settlement requires matching bank receipts' USING ERRCODE='23000';
  END IF;
  IF o.id IS NOT NULL AND (o.status<>'paid' OR o.item_id<>c.item_id OR o.payment_mode<>c.environment OR o.amount<>c.amount OR o.paid_at<>c.paid_at) THEN
   RAISE EXCEPTION 'Order and bank settlement mismatch' USING ERRCODE='23000';
  END IF;
 END IF;
 RETURN NULL;
END $$;
CREATE CONSTRAINT TRIGGER finance_order_settlement AFTER INSERT OR UPDATE ON finance_orders DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION finance_verify_settlement();
CREATE CONSTRAINT TRIGGER finance_charge_settlement AFTER INSERT OR UPDATE ON finance_inter_charges DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION finance_verify_settlement();

CREATE FUNCTION finance_state_audit() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='INSERT' OR NEW.status IS DISTINCT FROM OLD.status THEN
  INSERT INTO finance_audit(account,actor,action,entity) VALUES(NEW.account,'system','order.'||NEW.status,NEW.id);
 END IF;
 RETURN NULL;
END $$;
CREATE TRIGGER finance_order_audit AFTER INSERT OR UPDATE ON finance_orders FOR EACH ROW EXECUTE FUNCTION finance_state_audit();

CREATE TABLE finance_admin_mfa(actor TEXT PRIMARY KEY,ciphertext TEXT NOT NULL,enabled BIGINT NOT NULL DEFAULT 0 CHECK(enabled IN(0,1)),expires BIGINT NOT NULL,last_step BIGINT NOT NULL DEFAULT -1);
CREATE TABLE finance_admin_mfa_attempts(actor TEXT PRIMARY KEY,started BIGINT NOT NULL,count BIGINT NOT NULL);
CREATE TABLE finance_admin_mfa_recovery(actor TEXT NOT NULL REFERENCES finance_admin_mfa(actor),digest TEXT NOT NULL,PRIMARY KEY(actor,digest));
