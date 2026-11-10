//! Durable per-message delivery, conversation ordering and one scoped reply per event.
use super::{
    digest, error,
    meta::{random, Grant},
    now, Repository,
};
use numamatsu_storage::{params, OptionalExtension};
// The application has four delivery workers. Reserve capacity for other tenants.
const MAX_RUNNING_PER_ACCOUNT: i64 = 2;
#[derive(Clone, Debug)]
pub struct Job {
    pub message_id: String,
    pub account: String,
    pub phone_id: String,
    pub generation: String,
    pub recipient: String,
    pub payload: String,
    pub attempts: i64,
}
#[derive(Debug, PartialEq)]
pub enum ReplyClaim {
    Send(String),
    Sent(String),
}
impl Repository {
    pub fn enqueue_meta(&mut self, grant: &Grant, payload: &str) -> Result<bool, String> {
        let tx = self.connection.transaction().map_err(error)?;
        let changed=tx.execute("INSERT INTO attendant_meta_jobs(message_id,account,phone_id,generation,recipient,payload,state,due,created) VALUES($1,$2,$3,$4,$5,$6,'queued',$7,$7) ON CONFLICT(message_id) DO NOTHING",params![grant.message_id,grant.account,grant.phone_id,grant.generation,grant.recipient,payload,now()]).map_err(error)?;
        if changed == 1 {
            tx.execute("INSERT INTO attendant_meta_receipts(message_id,account,delivered,lease_until,created) VALUES($1,$2,FALSE,0,$3) ON CONFLICT DO NOTHING",params![grant.message_id,grant.account,now()]).map_err(error)?;
        }
        tx.commit().map_err(error)?;
        Ok(changed == 1)
    }
    pub fn next_meta_job(&mut self) -> Result<Option<Job>, String> {
        let tx = self.connection.transaction().map_err(error)?;
        tx.execute("UPDATE attendant_meta_jobs SET state='failed',payload='' WHERE state IN('queued','running') AND (created<$1 OR attempts>=6 AND lease_until<$2)",params![now()-86400,now()]).map_err(error)?;
        tx.execute("DELETE FROM attendant_meta_jobs WHERE created<$1 AND state IN('delivered','blocked','failed')",params![now()-7*86400]).map_err(error)?;
        tx.execute(
            "DELETE FROM attendant_meta_replies WHERE created<$1",
            params![now() - 7 * 86400],
        )
        .map_err(error)?;
        tx.execute(
            "DELETE FROM attendant_meta_receipts WHERE created<$1",
            params![now() - 7 * 86400],
        )
        .map_err(error)?;
        let job=tx.query_row("SELECT j.message_id,j.account,j.phone_id,j.generation,j.recipient,j.payload,j.attempts FROM attendant_meta_jobs j WHERE j.due<=$1 AND j.attempts<6 AND (j.state='queued' OR j.state='running' AND j.lease_until<$1) AND (SELECT count(*) FROM attendant_meta_jobs active WHERE active.account=j.account AND active.state='running' AND active.lease_until>$1)<$2 AND NOT EXISTS(SELECT 1 FROM attendant_meta_jobs older WHERE older.account=j.account AND older.recipient=j.recipient AND older.state IN('queued','running') AND older.seq<j.seq) ORDER BY j.seq LIMIT 1 FOR UPDATE OF j SKIP LOCKED",params![now(),MAX_RUNNING_PER_ACCOUNT],|r|Ok(Job{message_id:r.get(0)?,account:r.get(1)?,phone_id:r.get(2)?,generation:r.get(3)?,recipient:r.get(4)?,payload:r.get(5)?,attempts:r.get::<_,i64>(6)?+1})).optional().map_err(error)?;
        if let Some(j) = &job {
            // Row locks alone don't prevent different conversations of the same
            // account from racing. Serialize the capacity check by account, then
            // take a fresh READ COMMITTED snapshot before assigning the lease.
            let locked: bool = tx.query_row(
                "SELECT pg_try_advisory_xact_lock(hashtextextended(current_schema() || ':attendant_meta:' || $1,0))",
                params![j.account], |r| r.get(0),
            ).map_err(error)?;
            if !locked {
                return Ok(None);
            }
            let running: i64 = tx.query_row(
                "SELECT count(*) FROM attendant_meta_jobs WHERE account=$1 AND state='running' AND lease_until>$2",
                params![j.account,now()], |r| r.get(0),
            ).map_err(error)?;
            if running >= MAX_RUNNING_PER_ACCOUNT {
                return Ok(None);
            }
            tx.execute("UPDATE attendant_meta_jobs SET state='running',attempts=attempts+1,lease_until=$2 WHERE message_id=$1",params![j.message_id,now()+180]).map_err(error)?;
        }
        tx.commit().map_err(error)?;
        Ok(job)
    }
    pub fn finish_meta_job(&mut self, j: &Job, state: &str) -> Result<(), String> {
        if !["delivered", "blocked", "queued", "failed"].contains(&state) {
            return Err("Estado inválido.".into());
        }
        let state = if state == "queued" && j.attempts >= 6 {
            "failed"
        } else {
            state
        };
        let tx = self.connection.transaction().map_err(error)?;
        tx.execute("UPDATE attendant_meta_jobs SET state=$3,due=$4,lease_until=0,payload=CASE WHEN $3 IN('delivered','blocked','failed') THEN '' ELSE payload END WHERE message_id=$1 AND account=$2 AND state='running' AND attempts=$5",params![j.message_id,j.account,state,now()+(15i64<<j.attempts.min(6)),j.attempts]).map_err(error)?;
        if state == "delivered" {
            tx.execute("UPDATE attendant_meta_receipts SET delivered=TRUE,lease_until=0 WHERE message_id=$1 AND account=$2",params![j.message_id,j.account]).map_err(error)?;
        }
        tx.commit().map_err(error)
    }
    pub fn cancel_meta_jobs(&mut self, a: &str) -> Result<(), String> {
        self.connection.execute("UPDATE attendant_meta_jobs SET state='blocked',payload='',lease_until=0 WHERE account=$1 AND state IN('queued','running')",params![a]).map_err(error)?;
        Ok(())
    }
    pub fn claim_meta_reply(&mut self, g: &Grant, text: &str) -> Result<ReplyClaim, String> {
        let tx = self.connection.transaction().map_err(error)?;
        let valid:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM attendant_meta_jobs WHERE account=$1 AND message_id=$2 AND phone_id=$3 AND recipient=$4 AND generation=$5 AND state IN('running','queued','delivered'))",params![g.account,g.message_id,g.phone_id,g.recipient,g.generation],|r|r.get(0)).map_err(error)?;
        if !valid {
            return Err("Mensagem indisponível.".into());
        }
        let hash = digest(text);
        let id = random()[..32].to_owned();
        tx.execute("INSERT INTO attendant_meta_replies(id,account,source_message,phone_id,recipient,digest,state,lease_until,created) VALUES($1,$2,$3,$4,$5,$6,'sending',$7,$8) ON CONFLICT(account,source_message) DO NOTHING",params![id,g.account,g.message_id,g.phone_id,g.recipient,hash,now()+60,now()]).map_err(error)?;
        let (saved_id,state,provider,saved_hash,lease):(String,String,String,String,i64)=tx.query_row("SELECT id,state,provider_id,digest,lease_until FROM attendant_meta_replies WHERE account=$1 AND source_message=$2 FOR UPDATE",params![g.account,g.message_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).map_err(error)?;
        if state == "sent" {
            tx.commit().map_err(error)?;
            return Ok(ReplyClaim::Sent(provider));
        }
        if saved_id == id {
            tx.commit().map_err(error)?;
            return Ok(ReplyClaim::Send(id));
        }
        if state == "sending" && lease < now() {
            tx.execute(
                "UPDATE attendant_meta_replies SET state='uncertain' WHERE id=$1",
                params![saved_id],
            )
            .map_err(error)?;
            tx.commit().map_err(error)?;
            return Err("Envio em confirmação. A resposta não será repetida.".into());
        }
        if state == "failed" && saved_hash == hash {
            tx.execute(
                "UPDATE attendant_meta_replies SET state='sending',lease_until=$2 WHERE id=$1",
                params![saved_id, now() + 60],
            )
            .map_err(error)?;
            tx.commit().map_err(error)?;
            return Ok(ReplyClaim::Send(saved_id));
        }
        Err("Esta mensagem já possui uma resposta em processamento ou em confirmação.".into())
    }
    pub fn finish_meta_reply(
        &self,
        a: &str,
        id: &str,
        state: &str,
        provider: &str,
    ) -> Result<(), String> {
        if !["sent", "failed", "uncertain"].contains(&state) {
            return Err("Estado inválido.".into());
        }
        self.connection.execute("UPDATE attendant_meta_replies SET state=$3,provider_id=$4,lease_until=0 WHERE account=$1 AND id=$2 AND state='sending'",params![a,id,state,provider]).map_err(error)?;
        Ok(())
    }
    pub fn meta_reply_sent(&self, a: &str, message: &str) -> Result<bool, String> {
        self.connection.query_row("SELECT EXISTS(SELECT 1 FROM attendant_meta_replies WHERE account=$1 AND source_message=$2 AND state='sent')",params![a,message],|r|r.get(0)).map_err(error)
    }
    pub fn confirm_meta_status(
        &self,
        a: &str,
        phone: &str,
        id: &str,
        provider: &str,
    ) -> Result<(), String> {
        self.connection.execute("UPDATE attendant_meta_replies SET state='sent',provider_id=$4,lease_until=0 WHERE account=$1 AND phone_id=$2 AND id=$3 AND state IN('sending','uncertain')",params![a,phone,id,provider]).map_err(error)?;
        Ok(())
    }
    pub fn expire_meta_connection(&self, a: &str, generation: &str) -> Result<(), String> {
        self.connection.execute("UPDATE attendant_meta_connections SET expires=$3 WHERE account=$1 AND generation=$2",params![a,generation,now()-1]).map_err(error)?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn grant(a: &str, message: &str) -> Grant {
        Grant {
            account: a.into(),
            message_id: message.into(),
            phone_id: format!("{a}-phone"),
            recipient: "5511999999999".into(),
            generation: "generation".into(),
            expires: now() + 300,
        }
    }
    #[test]
    fn parallel_workers_bound_each_tenant_and_leave_capacity_for_others() {
        let mut r =
            Repository::open(numamatsu_storage::test_connection("delivery_capacity").unwrap())
                .unwrap();
        let schema: String = r
            .connection
            .query_row("SELECT current_schema()", params![], |row| row.get(0))
            .unwrap();
        for n in 0..8 {
            let mut event = grant("busy", &format!("busy-{n}"));
            event.recipient = format!("551199999990{n}");
            r.enqueue_meta(&event, "encrypted").unwrap();
        }
        r.enqueue_meta(&grant("other", "other-message"), "encrypted")
            .unwrap();
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(4));
        let mut claimed = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..4)
                .map(|_| {
                    let barrier = barrier.clone();
                    let schema = schema.clone();
                    scope.spawn(move || {
                        let mut worker = Repository::open(
                            numamatsu_storage::Connection::in_schema(&schema).unwrap(),
                        )
                        .unwrap();
                        barrier.wait();
                        worker.next_meta_job().unwrap()
                    })
                })
                .collect();
            handles
                .into_iter()
                .filter_map(|h| h.join().unwrap())
                .collect::<Vec<_>>()
        });
        while let Some(job) = r.next_meta_job().unwrap() {
            claimed.push(job);
        }
        assert_eq!(
            claimed.iter().filter(|j| j.account == "busy").count(),
            MAX_RUNNING_PER_ACCOUNT as usize
        );
        assert_eq!(claimed.iter().filter(|j| j.account == "other").count(), 1);
        let ids: std::collections::HashSet<_> = claimed.iter().map(|j| &j.message_id).collect();
        assert_eq!(ids.len(), claimed.len());
        let finished = claimed.iter().find(|j| j.account == "busy").unwrap();
        r.finish_meta_job(finished, "delivered").unwrap();
        assert_eq!(r.next_meta_job().unwrap().unwrap().account, "busy");
        assert!(r.next_meta_job().unwrap().is_none());
    }
    #[test]
    fn queues_are_durable_tenant_scoped_ordered_and_replies_are_idempotent() {
        let mut r =
            Repository::open(numamatsu_storage::test_connection("attendant_delivery").unwrap())
                .unwrap();
        let a = grant("a", "01");
        let b = grant("b", "02");
        let next = grant("a", "03");
        assert!(r.enqueue_meta(&a, "encrypted").unwrap());
        assert!(!r.enqueue_meta(&a, "another").unwrap());
        r.enqueue_meta(&b, "encrypted").unwrap();
        r.enqueue_meta(&next, "encrypted").unwrap();
        let first = r.next_meta_job().unwrap().unwrap();
        assert_eq!(first.message_id, "01");
        let second = r.next_meta_job().unwrap().unwrap();
        assert_eq!(second.account, "b");
        assert!(r.next_meta_job().unwrap().is_none());
        assert!(r
            .claim_meta_reply(
                &Grant {
                    account: "b".into(),
                    ..a.clone()
                },
                "Hello"
            )
            .is_err());
        assert!(r
            .claim_meta_reply(
                &Grant {
                    recipient: "other".into(),
                    ..a.clone()
                },
                "Hello"
            )
            .is_err());
        let ReplyClaim::Send(reply) = r.claim_meta_reply(&a, "Hello").unwrap() else {
            panic!()
        };
        assert!(r.claim_meta_reply(&a, "Hello").is_err());
        r.finish_meta_reply("a", &reply, "sent", "provider-1")
            .unwrap();
        assert_eq!(
            r.claim_meta_reply(&a, "Changed answer after retry")
                .unwrap(),
            ReplyClaim::Sent("provider-1".into())
        );
        r.finish_meta_job(&first, "delivered").unwrap();
        assert_eq!(r.next_meta_job().unwrap().unwrap().message_id, "03");
        let ReplyClaim::Send(reply) = r.claim_meta_reply(&b, "Hello").unwrap() else {
            panic!()
        };
        r.finish_meta_reply("b", &reply, "uncertain", "").unwrap();
        assert!(r.claim_meta_reply(&b, "Hello").is_err());
        r.confirm_meta_status("a", &b.phone_id, &reply, "wrong-account")
            .unwrap();
        assert!(!r.meta_reply_sent("b", "02").unwrap());
        r.confirm_meta_status("b", &b.phone_id, &reply, "provider-2")
            .unwrap();
        assert!(r.meta_reply_sent("b", "02").unwrap());
        r.cancel_meta_jobs("a").unwrap();
        assert!(r.claim_meta_reply(&next, "Hello").is_err());
    }
}
