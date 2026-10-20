CREATE TABLE core_team_invitations (
 id TEXT PRIMARY KEY,
 account_id TEXT NOT NULL REFERENCES core_accounts(id) ON DELETE CASCADE,
 inviter_id TEXT NOT NULL REFERENCES core_users(id),
 recipient_id TEXT NOT NULL REFERENCES core_users(id) ON DELETE CASCADE,
 role TEXT NOT NULL CHECK(role IN ('viewer','editor','manager')),
 permissions TEXT NOT NULL,
 status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending','accepted','declined','cancelled','expired')),
 created_at BIGINT NOT NULL,
 expires_at BIGINT NOT NULL,
 CHECK(inviter_id<>recipient_id)
);
CREATE UNIQUE INDEX core_team_invitation_pending ON core_team_invitations(account_id,recipient_id) WHERE status='pending';
CREATE INDEX core_team_invitation_inbox ON core_team_invitations(recipient_id,expires_at DESC) WHERE status='pending';
CREATE INDEX core_team_invitation_outbox ON core_team_invitations(account_id,created_at DESC) WHERE status='pending';
