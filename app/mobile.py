"""Reuse only Play-installed application binaries across identical Android images."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile
import zipfile

from . import core

NAME = r'(?:base|split_[a-zA-Z0-9_.-]+)\.apk'
SOURCE = re.compile(r'package:(/data/app/(?:~~[\w=+-]+/)?' +
                    re.escape(core.PACKAGE) + r'-[\w=+-]+/(' + NAME + r'))')
LIMIT = 512 * 1024 * 1024


def digest(path):
    h = hashlib.sha256()
    with path.open('rb') as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b''):
            h.update(chunk)
    return h.hexdigest()


def capture(run, cache, tmp, listing):
    match = re.search(r'\bversionCode:(\d+)', listing)
    if not match or 'installer=com.android.vending' not in listing.split():
        return
    version = int(match[1])
    if cache.exists():
        try:
            with zipfile.ZipFile(cache) as archive:
                if int(archive.comment) >= version:
                    return
        except (ValueError, zipfile.BadZipFile):
            pass
    result = run('shell', 'pm', 'path', core.PACKAGE)
    files = result.stdout.decode().splitlines()
    if result.returncode or not 1 <= len(files) <= 48:
        return
    index = {}
    total = 0
    with zipfile.ZipFile(tmp / 'app.zip', 'w') as archive:
        archive.comment = str(version).encode()
        for line in files:
            source = SOURCE.fullmatch(line)
            if not source:
                return
            remote, name = source.groups()
            path = tmp / name
            if name in index or run('pull', remote, str(path), timeout=90).returncode:
                return
            total += path.stat().st_size
            if total > LIMIT:
                return
            with zipfile.ZipFile(path) as apk:
                apk.getinfo('AndroidManifest.xml')
            index[name] = digest(path)
            archive.write(path, name)
        if 'base.apk' not in index:
            return
        archive.writestr('index.json', json.dumps(index))
    (tmp / 'app.zip').replace(cache)


def install(run, cache, tmp):
    if not cache.is_file():
        return False
    with zipfile.ZipFile(cache) as archive:
        if sum(item.file_size for item in archive.infolist()) > LIMIT:
            return False
        index = json.loads(archive.read('index.json'))
        if not isinstance(index, dict) or 'base.apk' not in index or len(index) > 48:
            return False
        files = []
        for name in sorted(index):
            if not re.fullmatch(NAME, name):
                return False
            path = Path(archive.extract(name, tmp))
            if digest(path) != index[name]:
                return False
            files.append(str(path))
    command = 'install' if len(files) == 1 else 'install-multiple'
    result = run(command, *files, timeout=120)
    return result.returncode == 0 and b'Success' in result.stdout


def sync(paths, profile, serial, stopping=False):
    def run(*args, timeout=15):
        return core.adb(paths, '-s', serial, *args, timeout=timeout)

    marker = core.Profiles(paths).avd(profile) / 'install-mobile.pending'
    cache = paths.data / 'riot-mobile.zip'
    first = False
    try:
        result = run('shell', 'pm', 'list', 'packages', '-i', '--show-versioncode', core.PACKAGE)
        if result.returncode or result.stderr:
            return False
        listing = next((line for line in result.stdout.decode().splitlines()
                        if line.startswith('package:' + core.PACKAGE + ' ')), None)
        if not stopping and marker.exists():
            marker.unlink()
            first = True
        if not listing and not first:
            return False
        with core.locked(cache.with_suffix('.lock')), tempfile.TemporaryDirectory(dir=paths.data) as folder:
            if listing:
                capture(run, cache, Path(folder), listing)
            elif install(run, cache, Path(folder)):
                return False
    except (OSError, ValueError, KeyError, zipfile.BadZipFile, subprocess.SubprocessError):
        pass  # An optional cache must never prevent launching or closing Android.
    return first and not listing
