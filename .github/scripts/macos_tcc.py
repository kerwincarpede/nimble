#!/usr/bin/env python3
"""Grant macOS TCC permissions to the Nimble test build on CI runners only."""

from __future__ import annotations

import argparse
import os
import sqlite3
import subprocess
import sys
import time
from contextlib import closing
from pathlib import Path

SYSTEM_TCC_DB = Path("/Library/Application Support/com.apple.TCC/TCC.db")

SERVICES = (
    "kTCCServiceAccessibility",
    "kTCCServiceListenEvent",
    "kTCCServicePostEvent",
    "kTCCServiceScreenCapture",
)

DEFAULT_CLIENTS = (
    "com.kerwincarpede.nimble.test",
    "com.kerwincarpede.nimble",
)


def client_type(client: str) -> int:
    return 1 if client.startswith("/") else 0


def build_upsert_sql(columns: list[str], service: str, client: str, now: int) -> tuple[str, list[object]]:
    values: dict[str, object] = {
        "service": service,
        "client": client,
        "client_type": client_type(client),
        "auth_value": 2,
        "auth_reason": 4,
        "auth_version": 1,
        "csreq": None,
        "policy_id": None,
        "indirect_object_identifier_type": 0,
        "indirect_object_identifier": "UNUSED",
        "indirect_object_code_identity": None,
        "flags": 0,
        "last_modified": now,
    }
    present = [col for col in columns if col in values]
    if "service" not in present or "client" not in present or "auth_value" not in present:
        raise ValueError(f"Unsupported TCC access schema: {columns}")
    placeholders = ", ".join("?" for _ in present)
    sql = f"INSERT OR REPLACE INTO access ({', '.join(present)}) VALUES ({placeholders});"
    return sql, [values[col] for col in present]


def sql_literal(value: object) -> str:
    if value is None:
        return "NULL"
    if isinstance(value, int):
        return str(value)
    text = str(value).replace("'", "''")
    return f"'{text}'"


def render_statements(columns: list[str], clients: list[str], services=SERVICES, now: int | None = None) -> str:
    timestamp = int(time.time()) if now is None else now
    lines = []
    for client in clients:
        for service in services:
            sql, params = build_upsert_sql(columns, service, client, timestamp)
            fragments = sql.split("?")
            lines.append("".join(part + sql_literal(value) for part, value in zip(fragments, params)) + fragments[-1])
    return "\n".join(lines) + "\n"


def table_columns(db_path: Path, use_sudo: bool) -> list[str]:
    if not use_sudo:
        with closing(sqlite3.connect(db_path)) as conn, conn:
            return [row[1] for row in conn.execute("PRAGMA table_info(access);")]
    result = subprocess.run(
        ["sudo", "-n", "/usr/bin/sqlite3", "-bail", str(db_path), "PRAGMA table_info(access);"],
        capture_output=True,
        text=True,
        check=False,
    )
    if result.returncode != 0:
        raise PermissionError(result.stderr.strip() or f"sqlite3 exited with {result.returncode}")
    columns = []
    for line in result.stdout.splitlines():
        parts = line.split("|")
        if len(parts) >= 2 and parts[1]:
            columns.append(parts[1])
    return columns


def grant_clients(
    clients: list[str],
    db_path: Path = SYSTEM_TCC_DB,
    use_sudo: bool = True,
    services=SERVICES,
    now: int | None = None,
) -> bool:
    if not use_sudo:
        columns = table_columns(db_path, use_sudo=False)
        timestamp = int(time.time()) if now is None else now
        with closing(sqlite3.connect(db_path)) as conn, conn:
            for client in clients:
                for service in services:
                    sql, params = build_upsert_sql(columns, service, client, timestamp)
                    conn.execute(sql, params)
            conn.commit()
        return True

    columns = table_columns(db_path, use_sudo=True)
    inserts = render_statements(columns, clients, services=services, now=now)
    checks = [
        "SELECT count(*) FROM access WHERE auth_value = 2 AND service = "
        f"{sql_literal(service)} AND client = {sql_literal(client)} AND client_type = {client_type(client)};"
        for client in clients for service in services
    ]
    script = "BEGIN IMMEDIATE;\n" + inserts + "COMMIT;\n" + "\n".join(checks) + "\n"
    result = subprocess.run(
        ["sudo", "-n", "/usr/bin/sqlite3", "-bail", str(db_path)],
        input=script,
        capture_output=True,
        text=True,
        check=False,
    )
    if result.returncode != 0:
        raise PermissionError(result.stderr.strip() or f"sqlite3 exited with {result.returncode}")
    if result.stdout.splitlines() != ["1"] * len(checks):
        raise PermissionError("TCC did not retain every requested grant.")
    return True


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--client",
        action="append",
        dest="clients",
        help="Bundle identifier or absolute executable path to grant.",
    )
    parser.add_argument(
        "--db",
        type=Path,
        default=SYSTEM_TCC_DB,
        help="Path to the TCC.db file.",
    )
    parser.add_argument(
        "--allow-non-ci",
        action="store_true",
        help="Allow running outside GitHub Actions (for isolated macOS VMs only).",
    )
    args = parser.parse_args(argv)

    hosted = os.environ.get("GITHUB_ACTIONS") == "true" and os.environ.get("RUNNER_ENVIRONMENT") == "github-hosted"
    isolated_vm = args.allow_non_ci and os.environ.get("NIMBLE_MACOS_DESKTOP_VM") == "1"
    if sys.platform != "darwin" or not (hosted or isolated_vm):
        print(
            "Refusing to modify TCC outside GitHub-hosted macOS or an explicitly enabled isolated VM.",
            file=sys.stderr,
        )
        return 2

    clients = list(DEFAULT_CLIENTS)
    for client in args.clients or []:
        if client not in clients:
            clients.append(client)

    csr = subprocess.run(["csrutil", "status"], capture_output=True, text=True, check=False)
    if csr.stdout.strip():
        print(csr.stdout.strip(), flush=True)

    try:
        grant_clients(clients, db_path=args.db, use_sudo=True)
        print(f"Granted macOS TCC services to {len(clients)} client(s).", flush=True)
    except (PermissionError, ValueError, OSError, sqlite3.Error) as error:
        print(f"::error::Could not grant macOS permissions in {args.db}: {error}", flush=True)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
