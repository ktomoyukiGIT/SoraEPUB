"""外部検査が未実施・壊れた出力を合格にしないための契約試験。"""
from pathlib import Path
import sys
import tempfile
import unittest
from zipfile import ZipFile, ZIP_STORED
from epub_validation import (ace_report, broken_reference, check_epub, compare_ace_baseline, epubcheck_report,
                             fingerprint, new_run, run_process)


class EpubCheckContract(unittest.TestCase):
    def report(self):
        return {'checker': {'checkerVersion': '5.4.0', 'nFatal': 0, 'nError': 0,
                            'nWarning': 0, 'nUsage': 0}, 'messages': []}

    def test_warning_is_failure_even_with_success_exit(self):
        data = self.report()
        data['checker']['nWarning'] = 1
        data['messages'] = [{'ID': 'CSS-001', 'severity': 'WARNING', 'message': 'warning'}]
        self.assertEqual(epubcheck_report(data, 0, '5.4.0')['status'], 'findings')

    def test_missing_or_wrong_version_never_passes(self):
        for invalid in ({}, {'messages': []}, {'checker': {}, 'messages': []}):
            with self.assertRaises(ValueError):
                epubcheck_report(invalid, 0, '5.4.0')
        data = self.report()
        with self.assertRaises(ValueError):
            epubcheck_report(data, 0, 'different')
        data['checker']['nError'] = False
        with self.assertRaises(ValueError):
            epubcheck_report(data, 0, '5.4.0')

    def test_exit_failure_and_usage_are_not_publication_pass(self):
        self.assertEqual(epubcheck_report(self.report(), 1, '5.4.0')['status'], 'tool_error')
        data = self.report()
        data['checker']['nUsage'] = 1
        self.assertEqual(epubcheck_report(data, 1, '5.4.0')['status'], 'tool_error')

    def test_missing_process_timeout_and_absent_report(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            missing = run_process([str(root / 'missing')], root / 'missing.log', 1)
            self.assertEqual(missing['status'], 'tool_error')
            timed = run_process([sys.executable, '-c', 'import time; time.sleep(5)'], root / 'timeout.log', .05)
            self.assertEqual(timed['status'], 'timeout')
            result = check_epub(root / 'missing.jar', root / 'book.epub', root / 'absent',
                                sys.executable, 5, '5.4.0')
            self.assertEqual(result['status'], 'invalid_report')

    def test_runs_do_not_reuse_stale_reports_and_negative_keeps_original(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            a, b = new_run(root), new_run(root)
            self.assertNotEqual(a, b)
            source, target = root / 'source.epub', root / 'negative.epub'
            with ZipFile(source, 'w') as archive:
                archive.writestr('mimetype', 'application/epub+zip', compress_type=ZIP_STORED)
                archive.writestr('OEBPS/nav.xhtml', '<ol><li>目次</li></ol>')
                archive.writestr('image.bin', bytes(range(256)))
            original = fingerprint(source)
            broken_reference(source, target)
            self.assertEqual(fingerprint(source), original)
            with ZipFile(source) as before, ZipFile(target) as after:
                self.assertEqual(before.namelist(), after.namelist())
                self.assertEqual(after.infolist()[0].compress_type, ZIP_STORED)
                self.assertEqual(before.read('image.bin'), after.read('image.bin'))
                self.assertIn(b'missing-quality.xhtml', after.read('OEBPS/nav.xhtml'))


class AceContract(unittest.TestCase):
    def report(self):
        return {'@type': 'earl:report',
                'earl:assertedBy': {'doap:release': {'doap:revision': '1.4.6'}},
                'earl:result': {'earl:outcome': 'pass'},
                'assertions': [{'earl:testSubject': {'url': 'chapter.xhtml'},
                                'earl:result': {'earl:outcome': 'pass'}, 'assertions': []}]}

    def test_missing_unknown_and_empty_reports_do_not_pass(self):
        for data in ({}, {'earl:result': {'earl:outcome': 'pass'}},
                     {**self.report(), 'assertions': []},
                     {**self.report(), 'earl:result': {'earl:outcome': 'unknown'}}):
            with self.assertRaises(ValueError):
                ace_report(data, 0)

    def test_real_report_shape_uses_title_not_id_and_keeps_file_pointer(self):
        data = self.report()
        data['assertions'][0]['assertions'] = [{
            'earl:test': {'dct:title': 'image-alt', 'earl:impact': 'critical'},
            'earl:result': {'earl:outcome': 'fail', 'dct:description': 'missing alt',
                            'earl:pointer': {'css': ['img']}},
        }]
        # 不整合な最上位passでも葉に指摘があれば合格にしない。
        result = ace_report(data, 0)
        self.assertEqual(result['status'], 'findings')
        self.assertEqual(result['findings'][0]['rule'], 'image-alt')
        self.assertEqual(result['findings'][0]['file'], 'chapter.xhtml')
        self.assertEqual(result['findings'][0]['pointer'], {'css': ['img']})

    def test_tool_failure_is_not_pass_and_fail_is_not_dropped(self):
        self.assertEqual(ace_report(self.report(), 1)['status'], 'tool_error')
        data = self.report()
        data['earl:result']['earl:outcome'] = 'fail'
        self.assertEqual(ace_report(data, 0)['status'], 'findings')

    def test_unknown_leaf_and_manual_review_are_not_silent_pass(self):
        data = self.report()
        data['assertions'][0]['assertions'] = [{'earl:test': {'dct:title': 'review'},
                                               'earl:result': {'earl:outcome': 'cantTell'}}]
        self.assertEqual(ace_report(data, 0)['status'], 'findings')
        data['assertions'][0]['assertions'][0]['earl:result']['earl:outcome'] = 'unknown'
        with self.assertRaises(ValueError):
            ace_report(data, 0)

    def test_baseline_detects_new_rules_excess_counts_missing_samples_and_incomplete(self):
        baseline = {'version': '1.4.6', 'samples': ['own.epub'], 'allowed_rule_counts': {'known': 1}}
        result = {'book': '/tmp/own.epub', 'status': 'findings', 'outcome': 'fail',
                  'findings': [{'rule': 'known'}]}
        self.assertEqual(compare_ace_baseline([result], baseline), [])
        for modified in (
            {**result, 'findings': [{'rule': 'new'}]},
            {**result, 'findings': [{'rule': 'known'}, {'rule': 'known'}]},
            {**result, 'book': '/tmp/other.epub'},
            {**result, 'status': 'timeout'},
            {**result, 'findings': []},
        ):
            self.assertTrue(compare_ace_baseline([modified], baseline))
        self.assertTrue(compare_ace_baseline([], baseline))


if __name__ == '__main__':
    unittest.main()
