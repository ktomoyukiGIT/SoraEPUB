import test from 'node:test';
import assert from 'node:assert/strict';
import { diagnosticLines, manuscriptPageStarts } from '../desktop/app/src/source-positions.mjs';
test('診断行はUTF-8バイト位置・CRLF・絵文字・順不同の位置に対応する', () => {
    const source = '日本語😀\r\n二行\n三行', bytes = new TextEncoder().encode(source);
    const offsets = [bytes.length, 0, 3, new TextEncoder().encode('日本語😀\r\n').length, new TextEncoder().encode('日本語😀\r').length];
    assert.deepEqual(diagnosticLines(source, offsets.map(byte_offset => ({ byte_offset }))), [3, 1, 1, 2, 1]);
    assert.deepEqual(diagnosticLines('', [{ byte_offset: 0 }]), [1]);
});
test('改ページ・改丁・改見開き・フォームフィードの頁境界を表示する', () => {
    assert.deepEqual(manuscriptPageStarts('本文\n［＃改ページ］\n次\n［＃改丁］\n次\n［＃改見開き］\n前\f後'), [1, 3, 5, 7, 8]);
    assert.deepEqual(manuscriptPageStarts('文中の［＃改ページ］は構造注記ではない'), [1]);
});

test('注記の前後の空白は保持し、CRLFだけを改行として扱う', () => {
    for (const annotation of ['［＃改ページ］', '［＃改丁］', '［＃改見開き］']) {
        assert.deepEqual(manuscriptPageStarts(`本文\n${annotation}　\n次`), [1]);
        assert.deepEqual(manuscriptPageStarts(`本文\n ${annotation}\n次`), [1]);
        assert.deepEqual(manuscriptPageStarts(`本文\r\n${annotation}\r\n次`), [1, 3]);
    }
});
