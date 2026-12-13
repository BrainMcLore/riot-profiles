import tempfile
import unittest
from pathlib import Path
from subprocess import CompletedProcess
from unittest.mock import patch
from zipfile import ZipFile

from app import core, mobile


class MobileTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.paths = core.Paths(Path(tmp.name))
        self.profiles = core.Profiles(self.paths)
        self.profile = self.profiles.create('Test')
        self.source = ''
        self.installs = []
        self.names = ['base.apk', 'split_config.en.apk']
        mock = patch.object(core, 'adb', self.adb)
        mock.start()
        self.addCleanup(mock.stop)

    def adb(self, paths, flag, serial, *args, **kwargs):
        out = ''
        if args[:3] == ('shell', 'pm', 'list'):
            if self.source:
                out = f'package:{core.PACKAGE} versionCode:14 installer={self.source}'
        elif args[:3] == ('shell', 'pm', 'path'):
            out = '\n'.join(f'package:/data/app/~~ab==/{core.PACKAGE}-xyz==/{n}' for n in self.names)
        elif args[0] == 'pull':
            with ZipFile(args[2], 'w') as archive:
                archive.writestr('AndroidManifest.xml', 'sample')
        else:
            self.installs.append([args[0]] + [Path(p).name for p in args[1:]])
            out = 'Success'
        return CompletedProcess(args, 0, out.encode(), b'')

    def sync(self):
        return mobile.sync(self.paths, self.profile, 'device')

    def test_play_fallback_once(self):
        self.assertTrue(self.sync())
        self.assertFalse(self.sync())
        self.assertFalse(self.installs)

    def test_splits(self):
        self.source = 'com.android.vending'
        self.assertFalse(self.sync())
        self.assertFalse(self.installs)
        self.source = ''
        self.profile = self.profiles.create('Next')
        self.assertFalse(self.sync())
        self.assertFalse(self.sync())
        self.assertEqual(self.installs, [['install-multiple', *self.names]])

    def test_single(self):
        self.names = ['base.apk']
        self.source = 'com.android.vending'
        mobile.sync(self.paths, self.profile, 'device', stopping=True)
        self.source = ''
        self.profile = self.profiles.create('Single')
        self.assertFalse(self.sync())
        self.assertEqual(self.installs, [['install', 'base.apk']])

    def test_ignore_untrusted(self):
        self.source = 'other'
        self.sync()
        self.assertFalse((self.paths.data / 'riot-mobile.zip').exists())

    def test_broken_cache(self):
        (self.paths.data / 'riot-mobile.zip').write_bytes(b'bad')
        self.assertTrue(self.sync())
        self.assertFalse(self.installs)
