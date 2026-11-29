import { test } from 'node:test';
import assert from 'node:assert/strict';
import { defaults, normalizeAppearance, readAppearance, writeAppearance, editorPalette, contrast } from '../desktop/app/src/appearance.mjs';

test('破損・旧形式・範囲外の表示設定から起動できる', () => {
  assert.deepEqual(readAppearance({ getItem: () => '{bad' }), defaults());
  assert.deepEqual(readAppearance({ getItem() { throw Error('禁止'); } }), defaults());
  for (const value of [null, {}, false, [], { editor: null }]) assert.deepEqual(normalizeAppearance(value), defaults());
  const actual = normalizeAppearance({ previewZoom: 800, editor: { fontSize: -3, fontFamily: 'a; color:red', textColor: '#AbC123', backgroundColor: 'red' } });
  assert.equal(actual.previewZoom, 300); assert.equal(actual.editor.fontSize, 12);
  assert.equal(actual.editor.fontFamily, ''); assert.equal(actual.editor.textColor, '#abc123'); assert.equal(actual.editor.backgroundColor, null);
  assert.deepEqual(normalizeAppearance({ previewZoom: NaN, editor: { fontSize: Infinity } }), defaults());
});
test('表示設定の保存は原稿・書誌等を除いたアプリ設定だけ', () => {
  let saved;
  const input = { ...defaults(), source: '原稿', metadata: { title: '書名' }, editor: { ...defaults().editor, fontFamily: '游明朝', fontSize: 32 } };
  const expected = normalizeAppearance(input);
  writeAppearance({ setItem(k, value) { saved = value; } }, input);
  assert.deepEqual(JSON.parse(saved), expected); assert.ok(!saved.includes('原稿') && !saved.includes('書名'));
  assert.throws(() => writeAppearance({ setItem() { throw Error('空き不足'); } }, input), /空き不足/);
});
test('明暗・任意の背景でも注記・ルビ・カーソルの配色を見分けられる', () => {
  for (const bg of ['#ffffff', '#101010', '#ffeecc', '#00ff00', '#0000ff']) {
    const p = editorPalette('#123456', bg);
    for (const key of ['--muted', '--accent', '--annot', '--ruby', '--note']) assert.ok(contrast(p[key], bg) >= 4.5, key + bg);
  }
});
