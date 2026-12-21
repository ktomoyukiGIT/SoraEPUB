"""検査不能・指摘ありを成功に見せない一覧の契約と原本保護。"""
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location('quality_review', Path(__file__).resolve().parents[1] / 'tools/quality/review.py')
review = importlib.util.module_from_spec(spec)
spec.loader.exec_module(review)


class ReviewContract(unittest.TestCase):
    def make_report(self, root, status='pass', warning=False):
        book = root / 'book.epub'
        book.write_bytes(b'untouched fixture')
        directory = root / 'output'
        run = directory / 'fresh-run'
        run.mkdir(parents=True)
        raw = {'checker': {'checkerVersion': '5.4.0', 'nFatal': 0, 'nError': 0,
                          'nWarning': int(warning), 'nUsage': 0},
               'messages': [{'ID': 'CSS-001', 'severity': 'WARNING', 'message': '要確認'}] if warning else []}
        (run / 'report.json').write_text(json.dumps(raw))
        (run / 'process.log').write_text('fixture log')
        summary = {'tool': 'EPUBCheck', 'expected_version': '5.4.0', 'complete': True,
                   'results': [{'book': str(book), 'status': status, 'returncode': int(warning),
                                'report': str(run / 'report.json'), 'log': str(run / 'process.log')}]}
        (run / 'summary.json').write_text(json.dumps(summary))
        return book, directory, run, summary

    def test_finished_with_findings_is_not_tool_failure(self):
        with tempfile.TemporaryDirectory() as tmp:
            b, d, _, _ = self.make_report(Path(tmp), 'findings', True)
            rows = review.collect('EPUBCheck', [b], d, {'status': 'finished', 'returncode': 1})
            self.assertEqual(rows[0]['state'], 'findings')
            self.assertEqual(rows[0]['counts']['warning'], 1)

    def test_pass_needs_valid_raw_report(self):
        with tempfile.TemporaryDirectory() as tmp:
            b, d, run, _ = self.make_report(Path(tmp))
            self.assertEqual(review.collect('EPUBCheck', [b], d, {'status': 'finished', 'returncode': 0})[0]['state'], 'pass')
            raw = json.loads((run / 'report.json').read_text())
            raw['messages'] = [{'ID': 'INFO-001', 'severity': 'INFO', 'message': '情報'}]
            (run / 'report.json').write_text(json.dumps(raw))
            self.assertEqual(review.collect('EPUBCheck', [b], d, {'status': 'finished', 'returncode': 0})[0]['issues'], [])
            (run / 'report.json').write_text('{broken')
            self.assertEqual(review.collect('EPUBCheck', [b], d, {'status': 'finished', 'returncode': 0})[0]['state'], 'blocked')

    def test_timeout_and_stale_latest_never_pass(self):
        with tempfile.TemporaryDirectory() as tmp:
            b, d, run, summary = self.make_report(Path(tmp))
            self.assertEqual(review.collect('EPUBCheck', [b], d, {'status': 'timeout', 'returncode': -9})[0]['state'], 'blocked')
            (run / 'summary.json').unlink()
            (d / 'latest-run.json').write_text(json.dumps(summary))
            self.assertEqual(review.collect('EPUBCheck', [b], d, {'status': 'finished', 'returncode': 0})[0]['state'], 'blocked')

    def test_wrong_version_subject_status_or_external_report_is_blocked(self):
        for change in ['version', 'book', 'status', 'external', 'complete']:
            with self.subTest(change=change), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                b, d, run, summary = self.make_report(root)
                if change == 'version':
                    raw = json.loads((run / 'report.json').read_text()); raw['checker']['checkerVersion'] = 'other'
                    (run / 'report.json').write_text(json.dumps(raw))
                elif change == 'book':
                    summary['results'][0]['book'] = str(root / 'other.epub')
                elif change == 'status':
                    summary['results'][0]['status'] = 'findings'
                elif change == 'external':
                    external = root / 'external.json'; external.write_text((run / 'report.json').read_text())
                    summary['results'][0]['report'] = str(external)
                else:
                    summary['complete'] = False
                (run / 'summary.json').write_text(json.dumps(summary))
                self.assertEqual(review.collect('EPUBCheck', [b], d, {'status': 'finished', 'returncode': 0})[0]['state'], 'blocked')

    def test_aggregate_keeps_incomplete_distinct_from_findings(self):
        self.assertEqual(review.aggregate([{'state': 'pass'}, {'state': 'findings'}]), 'findings')
        self.assertEqual(review.aggregate([{'state': 'findings'}, {'state': 'blocked'}]), 'blocked')
        self.assertEqual(review.aggregate([]), 'blocked')

    def test_ace_manual_review_remains_findings_with_location(self):
        with tempfile.TemporaryDirectory() as tmp:
            b, d, run, _ = self.make_report(Path(tmp))
            raw = {'@type': 'earl:report', 'earl:assertedBy': {'doap:release': {'doap:revision': '1.4.6'}},
                   'earl:result': {'earl:outcome': 'pass'}, 'assertions': [{
                       'earl:testSubject': {'url': 'chapter.xhtml'},
                       'earl:test': {'dct:title': 'manual-reading-order'},
                       'earl:result': {'earl:outcome': 'cantTell', 'earl:pointer': {'css': ['p']}}}]}
            (run / 'report.json').write_text(json.dumps(raw))
            summary = {'tool': 'Ace', 'expected_version': '1.4.6', 'complete': True,
                       'results': [{'book': str(b), 'status': 'findings', 'returncode': 0,
                                    'report': str(run / 'report.json'), 'log': str(run / 'process.log')}]}
            (run / 'summary.json').write_text(json.dumps(summary))
            row = review.collect('Ace', [b], d, {'status': 'finished', 'returncode': 0})[0]
            self.assertEqual(row['state'], 'findings')
            self.assertTrue(row['review_required'])
            self.assertEqual(row['issues'][0]['file'], 'chapter.xhtml')
            self.assertEqual(row['issues'][0]['pointer'], {'css': ['p']})

    def test_html_escapes_names_and_findings_and_omits_external_links(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            row = {'tool': 'Ace', 'book': '<script>.epub', 'state': 'findings',
                   'issues': [{'description': '<img src=x onerror=evil>'}],
                   'report': str(root.parent / 'outside.json')}
            rendered = review.render({'state': 'findings', 'results': [row]}, root)
            self.assertIn('&lt;script&gt;', rendered)
            self.assertNotIn('<img src=x', rendered)
            self.assertIn('default-src', rendered)
            self.assertNotIn('href="../', rendered)

    def test_missing_tool_still_writes_report_and_preserves_book(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp); b = root / 'book.epub'; b.write_bytes(b'original')
            with patch.object(review, 'run_process', side_effect=AssertionError('must not launch')):
                code = review.main([str(b), '--tool', 'epubcheck', '--epubcheck-jar', str(root / 'missing.jar'), '--output', str(root / 'reports')])
            self.assertEqual(code, 1)
            self.assertEqual(b.read_bytes(), b'original')
            summary = json.loads(next((root / 'reports').glob('*/summary.json')).read_text())
            self.assertEqual(summary['state'], 'blocked')
            self.assertTrue(next((root / 'reports').glob('*/index.html')).is_file())
            # ファイルを保存先フォルダに指定しても原本を変更しない。
            self.assertEqual(review.main([str(b), '--output', str(b)]), 1)
            self.assertEqual(b.read_bytes(), b'original')


if __name__ == '__main__':
    unittest.main()
