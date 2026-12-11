import array
import unittest
import tempfile
from pathlib import Path
import install_discord_privacy as installer
from unittest.mock import patch, Mock
from collections import deque
import threading
import discord_privacy as privacy


def stream(binary='chrome', pid='10', **properties):
    return {'properties': {'application.process.binary': binary,
                           'application.process.id': pid, **properties}}


class PolicyTests(unittest.TestCase):
    def test_discord_desktop_stream_and_identified_browser_are_excluded(self):
        for binary in ['Discord', '/opt/discord/Discord', 'discord.exe', 'discordcanary']:
            self.assertFalse(privacy.allowed(stream(binary), set()))
        browser = stream(**{'media.name': 'Discord | General'})
        self.assertFalse(privacy.allowed(browser, set()))

    def test_entire_identified_browser_process_is_excluded_but_other_meetings_remain(self):
        discord = stream(**{'media.url': 'https://discord.com/channels/@me'})
        blocked = privacy.blocked_pids([discord])
        self.assertFalse(privacy.allowed(stream(), blocked))
        self.assertTrue(privacy.allowed(stream(pid='11'), blocked))
        self.assertTrue(privacy.allowed(stream('teams-for-linux', '12'), blocked))

    def test_missing_stream_properties_are_resolved_from_client(self):
        client = {'index': 1, **stream('Discord')}
        row = privacy.enrich([{'index': 2, 'client': 1}], [client])[0]
        self.assertTrue(privacy.excluded(row, set()))
        self.assertFalse(privacy.allowed({'properties': {}}, set()))
        self.assertFalse(privacy.allowed(stream(**{'application.id': privacy.OWN_ID}), set()))

    def test_mix_sums_and_saturates_without_wrapping(self):
        block = array.array('h', [20000] * 960).tobytes()
        self.assertEqual(array.array('h', privacy.mix([block, block]))[0], 32767)
        self.assertEqual(privacy.mix([]), bytes(1920))

    def test_metadata_failure_is_not_successful_detection(self):
        result = type('Result', (), {'returncode': 0, 'stdout': b'[]'})()
        with patch.object(privacy.subprocess, 'run', return_value=result), \
             patch.object(privacy, 'metadata', side_effect=ValueError):
            self.assertEqual(privacy.filter_detection(['-f', 'json', 'list', 'sink-inputs']), 1)

    def test_stale_metadata_never_opens_an_audio_reader(self):
        for source, sinks in [({'name': 'mic', 'index': 1}, []),
                              ({'name': 'out', 'index': 1}, [{'index': 2, 'monitor_source': 'out'}])]:
            snapshot = Mock(value=(0, [], [], set()))
            stdout = Mock()
            stdout.buffer.write.side_effect = BrokenPipeError
            with patch.object(privacy, 'metadata', side_effect=[[source], sinks]), \
                 patch.object(privacy, 'Snapshot', return_value=snapshot), \
                 patch.object(privacy, 'Reader') as reader, \
                 patch.object(privacy.signal, 'signal'), \
                 patch.object(privacy.sys, 'stdout', stdout):
                with self.assertRaises(BrokenPipeError):
                    privacy.capture(['--raw', '--format=s16le', '--rate=48000', '--channels=1',
                                     '--latency-msec=20', '--device', source['name']])
                reader.assert_not_called()
                stdout.buffer.write.assert_called_once_with(bytes(1920))

    def test_unresolved_monitor_cannot_be_captured_as_a_microphone(self):
        source = {'name': 'unknown', 'index': 1, 'properties': {'device.class': 'monitor'}}
        with patch.object(privacy, 'metadata', side_effect=[[source], []]):
            with self.assertRaises(ValueError):
                privacy.capture(['--raw', '--format=s16le', '--rate=48000', '--channels=1',
                                 '--latency-msec=20', '--device', 'unknown'])

    def test_lookahead_holds_samples_until_policy_can_exclude_onset(self):
        reader = privacy.Reader.__new__(privacy.Reader)
        reader.lock = threading.Lock()
        reader.blocks = deque([(9.7, b'private')])
        with patch.object(privacy.time, 'monotonic', return_value=10):
            self.assertEqual(reader.take(), bytes(1920))
        with patch.object(privacy.time, 'monotonic', return_value=10.4):
            self.assertEqual(reader.take(), b'private')

    def test_unknown_capture_options_never_fall_back_to_mixed_audio(self):
        with self.assertRaises(ValueError):
            privacy.capture(['--device', 'default'])


class InstallerTests(unittest.TestCase):
    def test_install_is_scoped_idempotent_and_preserves_launcher(self):
        with tempfile.TemporaryDirectory() as temp:
            root=Path(temp)
            content='export PATH="$DEMO_DIR/host-bin:$PATH"'
            (root/'launch-demo').write_text(content)
            first=installer.install(root)
            self.assertEqual(first,installer.install(root))
            self.assertEqual((root/'launch-demo').read_text(),content)
            self.assertEqual((root/'host-bin/pactl').resolve(),root/'host-bin/discord-privacy.py')

    def test_existing_audio_command_is_preserved(self):
        with tempfile.TemporaryDirectory() as temp:
            root=Path(temp);(root/'launch-demo').write_text('export PATH="$DEMO_DIR/host-bin:$PATH"')
            (root/'host-bin').mkdir();(root/'host-bin/parec').write_text('existing')
            with self.assertRaises(FileExistsError):installer.install(root)
            self.assertEqual((root/'host-bin/parec').read_text(),'existing')


if __name__ == '__main__':
    unittest.main()
