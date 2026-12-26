import io
import os
import subprocess
import tarfile
import tempfile
import unittest
from pathlib import Path
from unittest.mock import call, patch

import deploy


def bundle(extra=None):
    data = io.BytesIO()
    with tarfile.open(fileobj=data, mode="w:gz") as tar:
        for name in deploy.REQUIRED:
            value = b"a" * 40 if name == "REVISION" else b"test"
            entry = tarfile.TarInfo(name)
            entry.size = len(value)
            tar.addfile(entry, io.BytesIO(value))
        if extra is not None:
            tar.addfile(extra)
    data.seek(0)
    return data


class DeploymentTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.base = Path(folder.name)
        self.old = self.base / "old"
        self.new = self.base / "new"
        self.old.mkdir()
        self.new.mkdir()

    @patch.object(os, "chown", create=True)
    def test_valid_runtime_files(self, _):
        self.assertEqual(deploy.unpack(bundle(), self.new, 0), "a" * 40)
        self.assertEqual((self.new / "smart-erp").read_bytes(), b"test")

    @patch.object(os, "chown", create=True)
    def test_rejects_paths_links_and_secrets(self, _):
        link = tarfile.TarInfo("public/build/link")
        link.type = tarfile.SYMTYPE
        link.linkname = "/tmp"
        for index, entry in enumerate([link, tarfile.TarInfo("lang/../../escape"), tarfile.TarInfo(".env")]):
            folder = self.new / str(index)
            folder.mkdir()
            with self.assertRaises(ValueError):
                deploy.unpack(bundle(entry), folder, 0)

    def exercise(self, failure=None):
        with patch.multiple(deploy, CURRENT=self.old, RELEASES=self.base):
            with patch.object(deploy, "backup") as backup, patch.object(deploy, "migrate") as migrate, \
                    patch.object(deploy, "switch") as switch, patch.object(deploy, "run") as run, \
                    patch.object(deploy, "health") as health:
                if failure == "health":
                    health.side_effect = RuntimeError("unhealthy")
                elif failure == "migration":
                    migrate.side_effect = subprocess.CalledProcessError(1, "migrate")
                elif failure == "backup":
                    backup.side_effect = OSError("disk full")
                with self.assertRaises((RuntimeError, OSError, subprocess.CalledProcessError)):
                    deploy.activate(self.new)
                backup.assert_called_once()
                if failure == "backup":
                    migrate.assert_not_called()
                if failure == "health":
                    switch.assert_called_once_with(self.new)
                    health.assert_called_once_with(self.new)
                    self.assertEqual(run.call_args_list, [
                        call("systemctl", action, *deploy.UNITS, timeout=100)
                        for action in ("stop", "start", "stop")
                    ])
                else:
                    switch.assert_not_called()
                    if failure == "backup":
                        run.assert_not_called()
                    else:
                        self.assertEqual(run.call_args_list, [call("systemctl", "stop", *deploy.UNITS, timeout=100)] * 2)

    def test_services_stop_before_schema_changes(self):
        with patch.multiple(deploy, CURRENT=self.old, RELEASES=self.base), \
                patch.object(deploy, "backup"), patch.object(deploy, "run") as run, \
                patch.object(deploy, "migrate") as migrate, patch.object(deploy, "switch") as switch, \
                patch.object(deploy, "health") as health, patch.object(deploy.time, "sleep"):
            migrate.side_effect = lambda _: run.assert_called_once_with("systemctl", "stop", *deploy.UNITS, timeout=100)
            deploy.activate(self.new)
            switch.assert_called_once_with(self.new)
            run.assert_called_with("systemctl", "start", *deploy.UNITS, timeout=100)
            self.assertEqual(health.call_args_list, [call(self.new), call(self.new)])

    def test_failed_backup_aborts_deploy(self):
        self.exercise("backup")

    def test_failed_migration_leaves_current_untouched(self):
        self.exercise("migration")

    def test_bad_release_stops_services_without_rollback(self):
        self.exercise("health")
