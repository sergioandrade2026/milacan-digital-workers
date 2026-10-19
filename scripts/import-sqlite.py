"""One-time, explicit SQLite -> PostgreSQL import. Requires psycopg[binary].

Run the application with `migrate` first. Never runs during startup or deploy.
DATABASE_URL must be supplied through the environment, never a CLI argument.
"""
import argparse
import datetime
import os
from pathlib import Path
import sqlite3


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--core", type=Path, required=True)
    parser.add_argument("--portfolio", type=Path)
    parser.add_argument("--apply", action="store_true", help="Import after making consistent backups")
    args = parser.parse_args()
    sources = []
    for path in [args.core, args.portfolio]:
        if path is None:
            continue
        if not path.is_file():
            parser.error(f"Source database not found: {path}")
        source = sqlite3.connect(path.resolve().as_uri() + "?mode=ro", uri=True)
        snapshot = sqlite3.connect(":memory:")
        source.backup(snapshot)
        source.close()
        sources.append((path, snapshot))
    tables = [
        "core_users", "core_account_types", "core_accounts", "core_members",
        "core_permissions", "core_tokens", "core_sessions", "core_attempts",
        "core_audit", "core_modules", "core_account_modules", "core_plans",
        "core_plan_versions", "core_plan_modules", "core_subscriptions", "core_usage",
        "categories", "items", "images", "settings",
    ]
    snapshots = {}
    for path, snapshot in sources:
        present = {r[0] for r in snapshot.execute("SELECT name FROM sqlite_master WHERE type='table'")}
        for table in tables:
            if table in present:
                snapshots[table] = snapshot
                count = snapshot.execute(f'SELECT count(*) FROM "{table}"').fetchone()[0]
                print(f"{table}: {count} rows")
    if not args.apply:
        print("Read-only preview. Add --apply to create backups and import into an empty target.")
        return
    import psycopg
    from psycopg import sql
    stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    for path, snapshot in sources:
        backup_dir = path.parent / ".migration-backups"
        backup_dir.mkdir(exist_ok=True)
        backup_path = backup_dir / f"{path.stem}-{stamp}.sqlite3"
        with sqlite3.connect(backup_path) as backup:
            snapshot.backup(backup)
        print(f"Consistent source backup: {backup_path}")
    schema = os.environ.get("NUMAMATSU_DATABASE_SCHEMA", "numamatsu")
    with psycopg.connect(os.environ["DATABASE_URL"]) as target:
        target.execute(sql.SQL("SET search_path TO {}").format(sql.Identifier(schema)))
        target.execute("SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || 'core',0))")
        target.execute("SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || 'portfolio',0))")
        for table in ["core_users", "core_accounts", "core_audit", "categories", "items", "images", "settings"]:
            count = target.execute(sql.SQL("SELECT count(*) FROM {}").format(sql.Identifier(table))).fetchone()[0]
            if count:
                raise RuntimeError("Target already has application data; import refused without changing it.")
        # Replace only bootstrap plan/type rows, before importing any customers.
        # This prevents restoring entitlements that were removed in the source.
        for table in ["core_plan_modules", "core_plan_versions", "core_plans", "core_account_types"]:
            target.execute(sql.SQL("DELETE FROM {}").format(sql.Identifier(table)))
        for table in tables:
            source = snapshots.get(table)
            if source is None:
                continue
            columns = [r[1] for r in source.execute(f'PRAGMA table_info("{table}")')]
            statement = sql.SQL("INSERT INTO {} ({}) {} VALUES ({})").format(
                sql.Identifier(table), sql.SQL(",").join(map(sql.Identifier, columns)),
                sql.SQL("OVERRIDING SYSTEM VALUE" if table == "core_audit" else ""),
                sql.SQL(",").join(sql.Placeholder() for _ in columns),
            )
            query = f'SELECT * FROM "{table}"'
            if table == "categories":
                query += " ORDER BY parent IS NOT NULL"
            if table == "items":
                query += " ORDER BY rowid"
            with target.cursor() as cursor:
                for row in source.execute(query):
                    cursor.execute(statement, row)
            expected = source.execute(f'SELECT count(*) FROM "{table}"').fetchone()[0]
            actual = target.execute(sql.SQL("SELECT count(*) FROM {}").format(sql.Identifier(table))).fetchone()[0]
            if expected != actual:
                raise RuntimeError(f"Row-count validation failed for {table}; transaction rolled back")
        target.execute("SELECT setval(pg_get_serial_sequence('core_audit','id'),COALESCE(max(id),1),count(*)>0) FROM core_audit")
    print("Import committed; row counts verified. Copy the portfolio images directory separately.")


if __name__ == "__main__":
    main()
