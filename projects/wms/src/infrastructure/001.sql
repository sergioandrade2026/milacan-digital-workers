CREATE TABLE wms_items (
 account TEXT NOT NULL, id TEXT NOT NULL, name TEXT NOT NULL, unit TEXT NOT NULL,
 quantity BIGINT NOT NULL CHECK(quantity>=0), threshold BIGINT NOT NULL CHECK(threshold>=0),
 order_quantity BIGINT NOT NULL CHECK(order_quantity>0), supplier TEXT NOT NULL DEFAULT '',
 automatic BIGINT NOT NULL DEFAULT 0 CHECK(automatic IN(0,1)),
 interval_minutes BIGINT NOT NULL DEFAULT 1440 CHECK(interval_minutes BETWEEN 1 AND 10080),
 next_due BIGINT NOT NULL DEFAULT 0, version BIGINT NOT NULL DEFAULT 1,
 active BIGINT NOT NULL DEFAULT 1 CHECK(active IN(0,1)), PRIMARY KEY(account,id)
);
CREATE INDEX wms_item_search ON wms_items(account,lower(name)) WHERE active=1;
CREATE INDEX wms_due ON wms_items(next_due,account,id) WHERE active=1 AND automatic=1 AND quantity<threshold;
CREATE TABLE wms_alerts (
 account TEXT NOT NULL, id TEXT NOT NULL, item_id TEXT NOT NULL, created BIGINT NOT NULL,
 resolved BIGINT, PRIMARY KEY(account,id), FOREIGN KEY(account,item_id) REFERENCES wms_items(account,id)
);
CREATE UNIQUE INDEX wms_active_alert ON wms_alerts(account,item_id) WHERE resolved IS NULL;
CREATE INDEX wms_alert_inbox ON wms_alerts(account,created DESC) WHERE resolved IS NULL;
CREATE TABLE wms_alert_reads (
 account TEXT NOT NULL, alert_id TEXT NOT NULL, user_id TEXT NOT NULL,
 PRIMARY KEY(account,alert_id,user_id), FOREIGN KEY(account,alert_id) REFERENCES wms_alerts(account,id) ON DELETE CASCADE
);
CREATE TABLE wms_movements (
 account TEXT NOT NULL,id TEXT NOT NULL,item_id TEXT NOT NULL,actor TEXT NOT NULL,
 delta BIGINT NOT NULL,balance BIGINT NOT NULL,reason TEXT NOT NULL,created BIGINT NOT NULL,
 PRIMARY KEY(account,id),FOREIGN KEY(account,item_id) REFERENCES wms_items(account,id)
);
CREATE INDEX wms_movement_history ON wms_movements(account,created DESC);
CREATE TABLE wms_requests (
 account TEXT NOT NULL,id TEXT NOT NULL,item_id TEXT NOT NULL,automatic BIGINT NOT NULL,
 status TEXT NOT NULL CHECK(status IN('sending','succeeded','failed','uncertain','cancelled')),
 created BIGINT NOT NULL,finished BIGINT,http_status BIGINT,
 PRIMARY KEY(account,id),FOREIGN KEY(account,item_id) REFERENCES wms_items(account,id)
);
CREATE UNIQUE INDEX wms_single_dispatch ON wms_requests(account,item_id) WHERE status='sending';
CREATE INDEX wms_request_history ON wms_requests(account,created DESC);
CREATE INDEX wms_stale_requests ON wms_requests(created) WHERE status='sending';
