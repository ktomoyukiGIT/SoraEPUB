"""試験実行器の範囲・結果・接続先保護を、実ブラウザなしで回帰確認する。"""
import contextlib
import importlib.util
import io
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location('browser_runner', Path(__file__).resolve().parents[1] / 'tools/test_browsers.py')
runner = importlib.util.module_from_spec(spec)
spec.loader.exec_module(runner)


class BrowserRunnerTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        (self.root / 'tests').mkdir()
        self.out = self.root / 'results'
        self.out.mkdir()
        # 本物の子Pythonを動かし、選んだ試験と接続先が渡されることも確認。
        source = (
            "import os, sys\n"
            "assert sys.argv[1] == 'http://127.0.0.1:4391'\n"
            "assert os.environ['SORAEPUB_TEST_API_URL'] == sys.argv[1]\n"
            "assert os.environ['SORAEPUB_TEST_BASE'] == sys.argv[1]\n"
            "assert os.environ['SORAEPUB_TEST_API_PORT'] == '4391'\n"
            "print('fixture passed')\n"
        )
        for name in ['sample_api.py', 'gui_smoke.py']:
            (self.root / 'tests' / name).write_text(source)
        self.env = {'SORAEPUB_TEST_BASE': 'http://127.0.0.1:4391',
                    'PLAYWRIGHT_MODULE': '/not-installed-for-api-only'}

    def run_suite(self, *args, env=None):
        with patch.object(runner, 'ROOT', self.root), patch.object(sys, 'argv', [
            'runner', '--output-root', str(self.out), *args,
        ]), patch.dict(os.environ, env or self.env, clear=True), patch.object(
            runner.urllib.request, 'urlopen', return_value=io.BytesIO(b'css')
        ) as request, contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            self.request = request
            code = runner.main()
        return code, request

    def summary(self):
        latest = json.loads((self.out / 'latest-run.json').read_text())
        return json.loads(Path(latest['summary']).read_text())

    def test_selected_pass_ignores_old_failure_and_keeps_legacy_record(self):
        previous = [{'test': 'old', 'ok': False}]
        (self.out / 'latest.json').write_text(json.dumps(previous))
        code, _ = self.run_suite('--only', 'sample_api.py')
        self.assertEqual(code, 0)
        summary = self.summary()
        self.assertEqual(summary['scope'], 'selected')
        self.assertEqual([x['test'] for x in summary['results']], ['sample_api.py'])
        self.assertTrue(summary['complete'] and summary['ok'])
        saved = self.out / summary['run_id'] / 'previous-latest.json'
        self.assertEqual(json.loads(saved.read_text()), previous)

    def test_current_failure_is_not_hidden_by_old_success(self):
        (self.out / 'latest.json').write_text('[{"test":"old","ok":true}]')
        (self.root / 'tests/sample_api.py').write_text('raise SystemExit(7)')
        code, _ = self.run_suite('--only', 'sample_api.py')
        self.assertEqual(code, 1)
        summary = self.summary()
        self.assertTrue(summary['complete'])
        self.assertFalse(summary['ok'])
        self.assertEqual(summary['results'][0]['code'], 7)

    def test_inherited_api_url_is_replaced_with_selected_endpoint(self):
        env = dict(self.env, SORAEPUB_TEST_API_URL='http://127.0.0.1:4317')
        self.assertEqual(self.run_suite('--only', 'sample_api.py', env=env)[0], 0)

    def test_all_scope_and_old_run_logs_are_preserved(self):
        self.assertEqual(self.run_suite('--only', 'sample_api.py')[0], 0)
        first = self.summary()
        old_log = self.out / first['run_id'] / 'sample_api.py.log'
        data = old_log.read_bytes()
        self.assertEqual(self.run_suite()[0], 0)
        current = self.summary()
        self.assertEqual(current['scope'], 'all')
        self.assertEqual(len(current['results']), 2)
        self.assertNotEqual(current['run_id'], first['run_id'])
        self.assertEqual(old_log.read_bytes(), data)

    def test_normal_gui_is_rejected_before_any_request(self):
        env = dict(self.env, SORAEPUB_TEST_BASE='http://127.0.0.1:4317')
        with self.assertRaises(SystemExit) as error:
            self.run_suite('--only', 'sample_api.py', env=env)
        self.assertEqual(error.exception.code, 2)
        self.request.assert_not_called()
        self.assertFalse((self.out / 'latest.json').exists())

    def test_mismatched_ports_are_rejected(self):
        env = dict(self.env, SORAEPUB_TEST_API_PORT='4392')
        with self.assertRaises(SystemExit) as error:
            self.run_suite('--only', 'sample_api.py', env=env)
        self.assertEqual(error.exception.code, 2)

    def test_empty_selection_is_rejected(self):
        with self.assertRaises(SystemExit) as error:
            self.run_suite('--only')
        self.assertEqual(error.exception.code, 2)


if __name__ == '__main__':
    unittest.main()
