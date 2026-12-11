import os
import sqlite3
from contextlib import closing
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import macos_tcc


class MacosTccTests(unittest.TestCase):
    def test_client_type_distinguishes_bundle_ids_and_paths(self):
        self.assertEqual(macos_tcc.client_type("com.kerwincarpede.nimble.test"), 0)
        self.assertEqual(macos_tcc.client_type("/tmp/nimble"), 1)

    def test_grants_all_services_against_sqlite_tcc_schema(self):
        with tempfile.TemporaryDirectory() as folder:
            db_path = Path(folder) / "TCC.db"
            with closing(sqlite3.connect(db_path)) as conn, conn:
                conn.execute(
                    """
                    CREATE TABLE access (
                        service TEXT NOT NULL,
                        client TEXT NOT NULL,
                        client_type INTEGER NOT NULL,
                        auth_value INTEGER NOT NULL,
                        auth_reason INTEGER NOT NULL,
                        auth_version INTEGER NOT NULL,
                        csreq BLOB,
                        policy_id INTEGER,
                        indirect_object_identifier_type INTEGER,
                        indirect_object_identifier TEXT DEFAULT 'UNUSED',
                        indirect_object_code_identity BLOB,
                        flags INTEGER,
                        last_modified INTEGER NOT NULL,
                        PRIMARY KEY (service, client, client_type, indirect_object_identifier)
                    );
                    """
                )
            macos_tcc.grant_clients(
                ["com.kerwincarpede.nimble.test", "/tmp/bin/nimble"],
                db_path=db_path,
                use_sudo=False,
                now=1700000000,
            )
            with closing(sqlite3.connect(db_path)) as conn, conn:
                rows = conn.execute(
                    "SELECT service, client, client_type, auth_value FROM access ORDER BY client, service"
                ).fetchall()
            self.assertEqual(len(rows), 2 * len(macos_tcc.SERVICES))
            self.assertIn(
                ("kTCCServiceAccessibility", "com.kerwincarpede.nimble.test", 0, 2),
                rows,
            )
            self.assertIn(
                ("kTCCServiceListenEvent", "/tmp/bin/nimble", 1, 2),
                rows,
            )

    def test_refuses_to_run_outside_ci_without_explicit_flag(self):
        with mock.patch.dict(os.environ, {}, clear=True):
            self.assertEqual(macos_tcc.main([]), 2)

    def test_fails_with_the_database_error_when_grants_cannot_be_written(self):
        env = {"GITHUB_ACTIONS": "true", "RUNNER_ENVIRONMENT": "github-hosted"}
        csrutil = mock.Mock(stdout="", returncode=0)
        with (
            mock.patch.dict(os.environ, env, clear=True),
            mock.patch.object(macos_tcc.sys, "platform", "darwin"),
            mock.patch.object(macos_tcc.subprocess, "run", return_value=csrutil),
            mock.patch.object(
                macos_tcc,
                "grant_clients",
                side_effect=PermissionError("Error: attempt to write a readonly database"),
            ),
            mock.patch("builtins.print") as printed,
        ):
            self.assertEqual(macos_tcc.main([]), 1)
        output = " ".join(str(arg) for call in printed.call_args_list for arg in call.args)
        self.assertIn("::error::", output)
        self.assertIn("attempt to write a readonly database", output)

    def test_sudo_write_failure_reports_sqlite_stderr(self):
        failed = mock.Mock(returncode=1, stdout="", stderr="Error: unable to open database file")
        with mock.patch.object(macos_tcc.subprocess, "run", return_value=failed):
            with self.assertRaisesRegex(PermissionError, "unable to open database file"):
                macos_tcc.grant_clients(["com.kerwincarpede.nimble.test"], db_path=Path("/nowhere/TCC.db"))


if __name__ == "__main__":
    unittest.main()
