import {test} from 'node:test';
import assert from 'node:assert/strict';
import {findMatches,nextMatch,replaceMatches,utf8OffsetToIndex} from '../ui/search.mjs';
import {EditHistory} from '../ui/history.mjs';
test('日本語・記号は正規表現として展開せず文字どおり検索する',()=>{
 assert.deepEqual(findMatches('猫と猫、a+b.* a+b.*','a+b.*'),[{start:4,end:9},{start:10,end:15}]);
 assert.deepEqual(findMatches('猫と猫','猫'),[{start:0,end:1},{start:2,end:3}]);
 assert.deepEqual(findMatches('本文',''),[]);
 assert.equal(findMatches('Sky sky SKY','sky',false).length,3);
 assert.equal(findMatches('Sky sky SKY','sky',true).length,1);
});
test('検索は末尾・先頭で折り返し、選択中の一致を飛ばして進む',()=>{
 const matches=findMatches('猫と猫と猫','猫');
 assert.deepEqual(nextMatch(matches,0,1),{start:2,end:3});
 assert.deepEqual(nextMatch(matches,4,5),{start:0,end:1});
 assert.deepEqual(nextMatch(matches,0,1,true),{start:4,end:5});
 assert.equal(nextMatch([],0,0),null);
});
test('一括置換はリテラルを保ち、注記や絵文字も扱いUndoで一度に戻せる',()=>{
 const source='😀猫［＃注記］猫';
 const result=replaceMatches(source,findMatches(source,'猫'),'$&犬');
 assert.equal(result.text,'😀$&犬［＃注記］$&犬');assert.equal(result.count,2);
 assert.equal(result.start,2);assert.equal(result.end,5);
 const history=new EditHistory();history.record({text:source,start:2,end:3},{text:result.text,start:2,end:5});
 assert.equal(history.undo().text,source);assert.equal(history.redo().text,result.text);
 assert.equal(replaceMatches('aaaa',findMatches('aaaa','aa'),'').text,'');
});
test('UTF-8の診断位置をサロゲートペアを含むUTF-16の原稿位置へ変換する',()=>{
 const source='日本😀語\r\n猫';
 assert.equal(utf8OffsetToIndex(source,0),0);
 assert.equal(utf8OffsetToIndex(source,6),2);
 assert.equal(utf8OffsetToIndex(source,8),2);
 assert.equal(utf8OffsetToIndex(source,10),4);
 assert.equal(utf8OffsetToIndex(source,15),7);
 assert.equal(utf8OffsetToIndex(source,999),source.length);
});

test('正規表現は選択式でUnicode・行頭末・改行またぎ・不正式を扱う',()=>{
 const source='猫12\n犬34\n😀56';
 const matches=findMatches(source,'^(?<name>.+?)(\\d+)$',true,true);
 assert.equal(matches.length,3);assert.deepEqual(matches[2].captures,['😀','56']);assert.equal(matches[2].start,8);
 assert.equal(findMatches(source,'猫12\\n犬34',true,true).length,1);
 assert.equal(findMatches('Sky SKY','sky',false,true).length,2);
 assert.throws(()=>findMatches(source,'[',true,true),SyntaxError);
});
test('正規表現置換はキャプチャ・名前・全体・ドル・改行・未一致グループを展開する',()=>{
 const source='猫12 犬34';
 const matches=findMatches(source,'(?<name>猫|犬)(\\d+)',true,true);
 const result=replaceMatches(source,matches,'$2:$<name>:$&:$$\\n',true);
 assert.equal(result.text,'12:猫:猫12:$\n 34:犬:犬34:$\n');
 assert.equal(result.end,'12:猫:猫12:$\n'.length);
 assert.equal(replaceMatches('b',findMatches('b','(a)?b',true,true),'[$1][$2]',true).text,'[][$2]');
 assert.equal(replaceMatches('a',findMatches('a','(a)',true,true),'$10/$0/$<x>',true).text,'a0/$0/$<x>');
 const history=new EditHistory();history.record({text:source,start:0,end:0},{text:result.text,start:0,end:result.end});
 assert.equal(history.undo().text,source);
});
test('ゼロ幅一致をUnicodeの途中で分けずに置換し、次の一致へ進む',()=>{
 const source='😀猫\n犬';const matches=findMatches(source,'(?=.)',true,true);
 assert.deepEqual(matches.map(m=>m.start),[0,2,4]);
 assert.equal(replaceMatches(source,matches,'|',true).text,'|😀|猫\n|犬');
 assert.equal(nextMatch(matches,0,0,false,true).start,2);
 assert.equal(nextMatch(matches,4,4,false,true).start,0);
 assert.equal(nextMatch(matches,0,0,true,true).start,4);
 assert.equal(replaceMatches('',findMatches('','^',true,true),'先頭',true).text,'先頭');
});
