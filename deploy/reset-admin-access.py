"""Explicit operator recovery of the existing default platform administrator."""
import os
import sys
import secrets
from pathlib import Path

import psycopg
from psycopg import sql
from argon2 import PasswordHasher


def reset():
    schema = os.environ.get("NUMAMATSU_DATABASE_SCHEMA", "numamatsu")
    # Match the application's Argon2id parameters; the password is temporary.
    temporary = "Aa1!" + secrets.token_urlsafe(24)
    password_hash = PasswordHasher(time_cost=2, memory_cost=19456, parallelism=1).hash(temporary)
    output = Path(os.environ.get("NUMAMATSU_RECOVERY_OUTPUT", "/recovery-output/admin-recovery.txt"))
    fd = os.open(output, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600)
    with os.fdopen(fd, "w") as file:
        os.fchmod(file.fileno(), 0o600)
        file.write(temporary + "\n")
        file.flush()
        os.fsync(file.fileno())
    with psycopg.connect(os.environ["DATABASE_URL"]) as connection:
        with connection.cursor() as cursor:
            cursor.execute(sql.SQL("SET LOCAL search_path TO {}").format(sql.Identifier(schema)))
            cursor.execute("SET LOCAL lock_timeout TO '15s'")
            cursor.execute("SET LOCAL statement_timeout TO '30s'")
            cursor.execute(
                "SELECT id FROM core_users WHERE email=%s AND platform_admin=1 FOR UPDATE",
                ("admin@numamatsu.local",),
            )
            rows = cursor.fetchall()
            if len(rows) != 1:
                raise RuntimeError("Expected exactly one existing default administrator")
            user_id = rows[0][0]
            cursor.execute(
                "UPDATE core_users SET password_hash=%s,active=1,verified=1,"
                "must_change_password=1 WHERE id=%s",
                (password_hash, user_id),
            )
            cursor.execute("DELETE FROM core_sessions WHERE user_id=%s", (user_id,))
            cursor.execute("DELETE FROM core_tokens WHERE user_id=%s", (user_id,))
            cursor.execute(
                "INSERT INTO core_audit(actor_id,action,entity_id) VALUES(%s,%s,%s)",
                (user_id, "administrator.recovered", user_id),
            )
    print("Administrator recovered with a random temporary password in the protected server recovery file. Retrieve through SSH, change at next login and delete the file. MFA was not removed.")


if __name__ == "__main__":
    try:
        reset()
    except Exception:
        # Database errors may contain connection details. Keep them out of CI logs.
        sys.exit("Administrator recovery failed; transaction rolled back. Check server configuration.")
