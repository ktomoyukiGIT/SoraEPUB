import {test} from 'node:test';import assert from 'node:assert/strict';import {previewLocation} from '../desktop/app/src/preview-navigation.mjs';
test('複数行段落と空行は直前の段落へ対応する',()=>{const pages=[{lines:[0,3]},{lines:[8,11]}];assert.deepEqual(previewLocation(pages,5),{page:0,line:3});assert.deepEqual(previewLocation(pages,8),{page:1,line:8});assert.deepEqual(previewLocation(pages,99),{page:1,line:11})});
test('空ページと重複元行を含んでも移動先を安定させる',()=>{assert.deepEqual(previewLocation([{lines:[]},{lines:[2,2]}],0),{page:1,line:2});assert.deepEqual(previewLocation([],1),{page:0,line:0})});
