from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import Mock, patch

from app import core


class LaunchTests(unittest.TestCase):
    @patch('app.core.port_open', return_value=True)
    @patch('app.core.sdk_ready', return_value=True)
    @patch('app.core.running_port', return_value=None)
    @patch('app.core.free_emulator_port', return_value=5562)
    @patch('app.core.performance', return_value=('host', 2, 2048))
    @patch('app.core.adb')
    @patch('app.core.subprocess.Popen')
    def test_reuse_snapshot_after_memory_fluctuations(self, popen, adb, *_):
        popen.return_value.pid = 999
        with tempfile.TemporaryDirectory() as temporary:
            paths = core.Paths(Path(temporary))
            profile = core.Profiles(paths).create('Example')
            core.atomic_json(core.runtime_path(paths, profile), {'spec': ['host', 4, 3072]})
            core.start_profile(paths, profile)
            args = popen.call_args.args[0]
            self.assertNotIn('-no-snapshot-load', args)
            self.assertIn('3072', args)
            self.assertIn('4', args)
            adb.assert_called_once_with(paths, 'start-server', timeout=4)

    def test_performance_budgets(self):
        for inputs, expected in [
            (('auto', 4, 8000, 3300, 0), ('host', 2, 2048)),
            (('auto', 16, 15724, 6900, 0), ('host', 4, 3072)),
            (('auto', 8, 16000, 4800, 1), ('host', 2, 2560)),
            (('auto', 16, 32000, 11000, 2), ('host', 2, 2048)),
            (('software', 8, 16000, 8000, 0), ('software', 2, 3072)),
            (('eco', 8, 16000, 8000, 0), ('auto', 2, 2048)),
        ]:
            with self.subTest(inputs=inputs):
                self.assertEqual(core.budget(*inputs), expected)

    @patch('app.core.port_open', side_effect=[False, False, True])
    @patch('app.core.sdk_ready', return_value=True)
    @patch('app.core.running_port', return_value=None)
    @patch('app.core.free_emulator_port', return_value=5562)
    @patch('app.core.performance', return_value=('host', 4, 3072))
    @patch('app.core.adb')
    @patch('app.core.subprocess.Popen')
    def test_renderer_fallback_preserves_profile(self, popen, *_):
        popen.return_value.pid = 999
        popen.return_value.poll.return_value = 1
        with tempfile.TemporaryDirectory() as temporary:
            paths = core.Paths(Path(temporary))
            profiles = core.Profiles(paths)
            profile = profiles.create('Example')
            config = profiles.avd(profile) / 'config.ini'
            config.write_text('hw.gpu.mode=software')
            self.assertEqual(core.start_profile(paths, profile), (5562, True))
            self.assertEqual(popen.call_count, 2)
            for call, mode in zip(popen.call_args_list, ('host', 'software')):
                args = call.args[0]
                self.assertEqual(args[args.index('-gpu') + 1], mode)
                self.assertIn('-no-snapshot-load', args)
                self.assertNotIn('-wipe-data', args)
            self.assertEqual(config.read_text(), 'hw.gpu.mode=software')

    @patch('app.core.port_open', return_value=True)
    @patch('app.core.sdk_ready', return_value=True)
    @patch('app.core.running_port', return_value=None)
    @patch('app.core.free_emulator_port', return_value=5562)
    @patch('app.core.adb')
    @patch('app.core.subprocess.Popen')
    def test_new_profile_launch_uses_own_avd_and_port(self, popen, *_):
        popen.return_value.pid = 999
        with tempfile.TemporaryDirectory() as temporary:
            paths = core.Paths(Path(temporary))
            profile = core.Profiles(paths).create('Example')
            port, started = core.start_profile(paths, profile, cold=True)
            self.assertEqual((port, started), (5562, True))
            args = popen.call_args.args[0]
            self.assertIn('rp_' + profile['id'], args)
            self.assertIn('-no-snapshot-load', args)
            self.assertNotIn('-wipe-data', args)
            self.assertEqual(popen.call_args.kwargs['env']['ANDROID_AVD_HOME'], str(paths.avds))
            self.assertTrue((paths.data / 'android').is_dir())

    @patch('app.core.sdk_ready', return_value=True)
    @patch('app.core.running_port', return_value=5562)
    @patch('app.core.adb')
    @patch('app.core.subprocess.Popen')
    def test_running_profile_is_reused(self, popen, *_):
        with tempfile.TemporaryDirectory() as temporary:
            paths = core.Paths(Path(temporary))
            profile = core.Profiles(paths).create('Example')
            self.assertEqual(core.start_profile(paths, profile), (5562, False))
            popen.assert_not_called()

    @patch('app.core.adb')
    def test_rejects_commands_to_wrong_profile(self, adb):
        adb.side_effect = [Mock(stdout=b'', returncode=0), Mock(stdout=b'1', returncode=0),
                           Mock(stdout=b'rp_OTHER', returncode=0)]
        with tempfile.TemporaryDirectory() as temporary:
            with self.assertRaisesRegex(RuntimeError, 'другим'):
                core.wait_ready(core.Paths(Path(temporary)), {'id': 'a' * 32}, 5562)
