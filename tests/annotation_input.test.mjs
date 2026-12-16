import {test} from 'node:test';
import assert from 'node:assert/strict';
import {annotationSpec as spec,annotationEdit as edit} from '../desktop/app/src/annotation-model.mjs';
test('凸凹字下げは天からの2値を独立指定できる',()=>{
 for(const [first,rest] of [[7,2],[0,5],[65535,0]])assert.equal(spec('hanging',{first,rest}).before,`［＃ここから${first}字下げ、折り返して${rest}字下げ］`);
 assert.equal(spec('hanging',{first:'７',rest:'２',scope:'line'}).before,'［＃7字下げ、折り返して2字下げ］');
});
test('地付き揃えの字詰めは任意で、単一の終了注記を使う',()=>{
 assert.deepEqual(spec('ground',{measure:'１３'}),{kind:'range',before:'［＃ここから地付き揃え、13字詰め］',after:'［＃ここで地付き揃え終わり］'});
 assert.equal(spec('ground',{}).before,'［＃ここから地付き揃え］');
 assert.equal(spec('ground',{measure:37,scope:'line'}).before,'［＃地付き揃え、37字詰め］');
});
test('配置は指定項目だけを連結し、字詰め単独と余白単独も有効な注記になる',()=>{
 assert.equal(spec('compound',{first:4,rest:1,end:3,measure:23}).before,'［＃ここから4字下げ、折り返して1字下げ、地から3字上げ、23字詰め］');
 assert.equal(spec('compound',{measure:17}).after,'［＃ここで字詰め終わり］');
 assert.equal(spec('compound',{end:3}).before,'［＃ここから0字下げ、地から3字上げ］');
 assert.equal(spec('compound',{rest:4}).before,'［＃ここから0字下げ、折り返して4字下げ］');
 assert.throws(()=>spec('compound',{}));
 for(const value of ['-1','1.5','65536','一','2字','1e2'])assert.throws(()=>spec('indent',{first:value}));
 assert.throws(()=>spec('ground',{measure:0}));
 assert.throws(()=>spec('large',{steps:7}));
});
test('配置は行の途中を選んでも行全体へ適用し、次行を巻き込まず空行を保持する',()=>{
 const source='前\n甲乙\n\n丙丁\n後',result=edit(source,3,9,spec('hanging',{first:5,rest:2}));
 assert.equal(source.slice(0,result.from)+result.insert+source.slice(result.to),'前\n［＃ここから5字下げ、折り返して2字下げ］\n甲乙\n\n丙丁\n［＃ここで字下げ終わり］\n後');
 assert.throws(()=>edit(source,2,9,spec('indent',{first:3,scope:'line'})));
 const line=edit(source,3,3,spec('indent',{first:4,scope:'line'}));assert.equal(line.insert,'［＃4字下げ］甲乙');
});
test('改行とマーカーは先頭/末尾/CRLFで本文を失わない',()=>{
 const mark={kind:'marker',before:'［＃改ページ］'};assert.equal(edit('前\r\n本文',3,3,mark).insert,'［＃改ページ］\r\n');assert.deepEqual(edit('\n本文',0,0,mark),{from:0,to:0,insert:'［＃改ページ］\n'});
 const r=edit('前\r\n本文\r\n後',4,4,spec('ground',{}));assert.equal(r.insert,'［＃ここから地付き揃え］\r\n本文\r\n［＃ここで地付き揃え終わり］\r');
 assert.equal(edit('',0,0,spec('indent',{first:2})).insert,'［＃ここから2字下げ］\n\n［＃ここで字下げ終わり］');
});
test('章名/文字段階/見出しを固定の仮文字なしで入力する',()=>{
 assert.equal(spec('chapter',{path:'一章／二節'}).before,'［＃章：一章／二節］');assert.throws(()=>spec('chapter',{path:'章／'}));
 assert.equal(spec('large',{steps:4}).before,'［＃4段階大きな文字］');
 assert.equal(spec('windowHeading',{level:'小'}).before,'［＃窓小見出し］');
 assert.deepEqual(spec('windowHeading',{level:'中',lines:'3'}),{kind:'inline',singleLine:true,before:'［＃3行取り窓中見出し］',after:'［＃3行取り窓中見出し終わり］'});
 assert.throws(()=>spec('windowHeading',{lines:'4'}));
 assert.throws(()=>edit('甲\n乙',0,3,spec('windowHeading',{level:'中'})));
});
test('区切り線は3種と任意の字数、選択本文は置き換えない',()=>{
 for(const style of ['実線','破線','点線']){const s=spec('separator',{style,length:'２３'});assert.deepEqual(s,{kind:'marker',before:`［＃区切り線、${style}、23字］`});assert.equal(edit('前\n本文\n後',2,4,s).insert,`${s.before}\n`)}
 for(const length of [0,-1,1.5,65536,''])assert.throws(()=>spec('separator',{length}));
 assert.throws(()=>spec('separator',{style:'二重線'}));
});
test('文字揃えは1行と範囲で同じ揃え方を使い、取消やUndoのため単一編集を返す',()=>{
 for(const alignment of ['左揃え','右揃え','中央揃え','両端揃え']){
  const range=spec('alignment',{alignment});assert.equal(range.before,`［＃ここから${alignment}］`);assert.equal(range.after,`［＃ここで${alignment}終わり］`);
  const line=spec('alignment',{alignment,scope:'line'});assert.equal(edit('本文',1,1,line).insert,`［＃${alignment}］本文`);
 }
 assert.throws(()=>spec('alignment',{alignment:'不明'}));
});
