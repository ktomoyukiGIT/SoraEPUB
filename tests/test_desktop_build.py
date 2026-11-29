"""OS別のビルド経路。シェル・実ビルド・通常アプリは起動しない。"""
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

TOOLS = Path(__file__).resolve().parents[1] / 'tools'
sys.path.insert(0, str(TOOLS))
import build_desktop
from desktop_paths import desktop_binary


class DesktopBuildTests(unittest.TestCase):
    def test_native_commands_do_not_depend_on_cmd_or_macos_bundle(self):
        with tempfile.TemporaryDirectory(prefix='sora build 日本語 ') as folder:
            root = Path(folder).resolve()
            cli = root / 'desktop/node_modules/@tauri-apps/cli/tauri.js'
            cli.parent.mkdir(parents=True)
            cli.write_text('')
            for system in ['Darwin', 'Windows', 'Linux']:
                with self.subTest(system=system), patch.object(build_desktop, '__file__', str(root / 'tools/build_desktop.py')), patch('sys.argv', ['build_desktop.py']), patch.object(build_desktop.platform, 'system', return_value=system), patch.object(build_desktop.subprocess, 'run') as run, patch('builtins.print'):
                    build_desktop.main()
                    args, kwargs = run.call_args
                    command = args[0]
                    self.assertEqual(command[:2], ['node', str(cli)])
                    self.assertEqual(command[-3:], ['--', '--offline', '--locked'])
                    self.assertNotIn('shell', kwargs)
                    self.assertEqual('--no-bundle' in command, system != 'Darwin')
                    self.assertEqual(kwargs['cwd'], root / 'desktop')
                    self.assertIn('CARGO_HOME', kwargs['env'])
                    binary = desktop_binary(root, system=system)
                    self.assertEqual(binary.suffix == '.exe', system == 'Windows')
                    self.assertEqual('.app' in str(binary), system == 'Darwin')

    def test_missing_cli_does_not_start_install_or_build(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(build_desktop, '__file__', str(Path(folder) / 'tools/build_desktop.py')), patch('sys.argv', ['build_desktop.py']), patch.object(build_desktop.subprocess, 'run') as run:
            with self.assertRaises(SystemExit):
                build_desktop.main()
            run.assert_not_called()


if __name__ == '__main__':
    unittest.main()
