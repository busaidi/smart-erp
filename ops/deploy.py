#!/usr/bin/python3 -I
"""Root-owned entry point for the restricted Smart ERP SSH key."""
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time
from datetime import datetime, timezone
from pathlib import Path

BASE = Path("/opt/smart-erp")
RELEASES = BASE / "releases"
CURRENT = BASE / "current"
BACKUPS = Path("/var/backups/smart-erp")
STORAGE = Path("/var/lib/smart-erp/storage")
UNITS = ("smart-erp.service", "smart-erp-worker.service")
SITE = "erp.omanskylight.com"
REQUIRED = ("REVISION", "smart-erp", "public/build/manifest.json", "resources/views/app.html", "lang/ar.json")


def run(*args, **options):
    return subprocess.run(args, check=True, **options)


def unpack(stream, dest, group):
    """Copy only ordinary runtime files into a fresh, private directory."""
    budget = 256 * 1024 * 1024
    with tarfile.open(fileobj=stream, mode="r|gz") as archive:
        for index, item in enumerate(archive):
            parts = item.name.split("/")
            if index >= 10000 or any(p in ("", ".", "..") or p.startswith(".") for p in parts):
                raise ValueError("Invalid package path or too many files")
            if item.name not in ("smart-erp", "REVISION", "public/favicon.ico", "public/robots.txt") and not (
                parts[0] == "lang" or parts[:2] in (["public", "build"], ["resources", "views"])
                or (item.isdir() and item.name == "public")
            ):
                raise ValueError("Unexpected package entry")
            if item.isdir():
                continue
            budget -= item.size
            if not item.isreg() or item.issparse() or item.size < 0 or budget < 0:
                raise ValueError("Invalid package member")
            path = dest / item.name
            path.parent.mkdir(parents=True, exist_ok=True)
            with archive.extractfile(item) as source, path.open("xb") as target:
                shutil.copyfileobj(source, target)
            os.chown(path, 0, group)
            path.chmod(0o750 if item.name == "smart-erp" else 0o640)

    if not all((dest / name).is_file() and (dest / name).stat().st_size for name in REQUIRED):
        raise ValueError("Incomplete package")
    revision = (dest / "REVISION").read_text().strip()
    if not re.fullmatch("[a-f0-9]{40}", revision):
        raise ValueError("Invalid revision")
    for directory, _, _ in os.walk(dest):
        os.chown(directory, 0, group)
        os.chmod(directory, 0o750)
    return revision


def backup():
    stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S%fZ")
    path = BACKUPS / f"before-{stamp}.dump"
    with tempfile.NamedTemporaryFile(dir=BACKUPS) as tmp:
        run("runuser", "-u", "postgres", "--", "pg_dump", "-p", "55437",
            "-Fc", "-d", "smart_erp", stdout=tmp, timeout=300)
        os.fsync(tmp.fileno())
        run("pg_restore", "--list", tmp.name, stdout=subprocess.DEVNULL, timeout=30)
        os.link(tmp.name, path)
    print(f"Verified database backup {path.name}", flush=True)


def migrate(release):
    run("systemd-run", "--quiet", "--collect", "--wait", "--pipe",
        "-p", "User=smart-erp", "-p", f"WorkingDirectory={release}",
        "-p", "EnvironmentFile=/etc/smart-erp/production.env", "-p", "NoNewPrivileges=yes",
        "-p", "PrivateTmp=yes", "-p", "ProtectHome=yes", "-p", "ProtectSystem=strict",
        "-p", f"ReadWritePaths={STORAGE}", "-p", "RuntimeMaxSec=300",
        "/usr/bin/env", f"APP_BASE_PATH={release}", str(release / "smart-erp"),
        "migrate", "--force", "--no-interaction", stdin=subprocess.DEVNULL, timeout=340)


def switch(release):
    link = BASE / ".next"
    link.unlink(missing_ok=True)
    link.symlink_to(release)
    os.replace(link, CURRENT)


def health(release):
    binary = release / "smart-erp"
    for _ in range(20):
        try:
            for unit in UNITS:
                run("systemctl", "is-active", "--quiet", unit)
                pid = run("systemctl", "show", "-p", "MainPID", "--value", unit,
                          capture_output=True, text=True).stdout.strip()
                if Path(f"/proc/{pid}/exe").resolve() != binary:
                    raise RuntimeError("Wrong process revision")
            for endpoint in ("up", "login"):
                result = run("curl", "--silent", "--max-time", "4", "--resolve",
                             f"{SITE}:443:127.0.0.1", "-o", "/dev/null", "-w", "%{http_code}",
                             f"https://{SITE}/{endpoint}", capture_output=True, text=True)
                if result.stdout != "200":
                    raise RuntimeError("HTTP health check failed")
            return
        except (OSError, subprocess.CalledProcessError, RuntimeError):
            time.sleep(1)
    raise RuntimeError("Services or HTTPS endpoints did not become healthy")


def activate(release):
    previous = CURRENT.resolve(strict=True)
    if previous.parent != RELEASES or release.parent != RELEASES:
        raise ValueError("Invalid release directory")
    backup()
    # Migration 000023 retires the tables required by the previous login handler.
    run("systemctl", "stop", *UNITS, timeout=100)
    try:
        migrate(release)
        switch(release)
        run("systemctl", "start", *UNITS, timeout=100)
        health(release)
        time.sleep(2)
        health(release)
    except BaseException:
        print("Activation failed. Stopping services until a compatible release is deployed.", flush=True)
        run("systemctl", "stop", *UNITS, timeout=100)
        raise
    return previous


def prune(previous, current):
    # Never remove the original installation or manually managed files.
    managed = sorted(p for p in RELEASES.iterdir() if re.fullmatch(r"cd-\d{20}-[a-f0-9]{40}", p.name))
    for path in managed[:-5]:
        if path not in (current, previous) and path.is_dir() and not path.is_symlink():
            shutil.rmtree(path)
    dumps = sorted(p for p in BACKUPS.iterdir() if re.fullmatch(r"before-\d{8}T\d{12}Z\.dump", p.name))
    for path in dumps[:-10]:
        path.unlink()


def main():
    import fcntl
    import grp

    os.umask(0o027)
    os.chdir(BASE)
    with (BASE / ".deploy.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        with tempfile.TemporaryDirectory(dir=RELEASES) as tmp:
            stage = Path(tmp)
            revision = unpack(sys.stdin.buffer, stage, grp.getgrnam("smart-erp").gr_gid)
            (stage / "storage").symlink_to(STORAGE)
            stamp = datetime.now(timezone.utc).strftime("%Y%m%d%H%M%S%f")
            release = RELEASES / f"cd-{stamp}-{revision}"
            stage.rename(release)
        print(f"Deploying {revision}", flush=True)
        previous = activate(release)
        print(f"Healthy revision {revision}", flush=True)
        prune(previous, release)


if __name__ == "__main__":
    main()
