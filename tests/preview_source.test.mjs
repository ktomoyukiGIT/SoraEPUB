import {test} from 'node:test';import assert from 'node:assert/strict';
import {sourcePosition} from '../desktop/app/src/preview-source.mjs';
test('位置対応は同じ単語の検索をせずUTF-16と注記の境界を使う',()=>{
 const spans=[[0,3,0,1],[3,5,10,1],[5,11,25,0],[11,12,40,1]];
 assert.equal(sourcePosition(spans,4),11);assert.equal(sourcePosition(spans,8),25);assert.equal(sourcePosition(spans,11),40);assert.equal(sourcePosition(spans,5,true),12);assert.equal(sourcePosition(spans,12,true),41);assert.equal(sourcePosition([],3),null);
});
