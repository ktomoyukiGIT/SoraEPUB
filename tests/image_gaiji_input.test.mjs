import {test} from 'node:test';
import assert from 'node:assert/strict';
import {imageGaijiMarkup as markup,imageGaijiSelection as selection} from '../desktop/app/src/image-gaiji-model.mjs';
test('画像外字は明示記法と任意の明示ルビを生成する',()=>{
 assert.equal(markup('art/mark.PNG','「記号」'),'※［＃画像外字（art/mark.PNG）：「記号」］');
 assert.equal(markup('mark.gif','説明','よみ'),'｜※［＃画像外字（mark.gif）：説明］《よみ》');
 for(const path of ['../a.png','/a.png','a//b.png','a/./b.png','a\\b.png','https://a.png','図.png','a.svg',''])assert.throws(()=>markup(path,'説明'));
 for(const alt of ['', ' ', '説明\n次', '説明］','《説明》','\u0000','\uFFFE','\ud800'])assert.throws(()=>markup('a.png',alt));
 for(const reading of ['よみ\n次','《よみ》','｜よみ','|よみ','［＃太字］'])assert.throws(()=>markup('a.png','説明',reading));
});
test('選択した画像注記1つと読みだけを編集し、複数・部分選択を拒否する',()=>{
 const old='［＃ヘブライ文字「SHIN」（fig1317_33.png、横27×縦19）入る］《シン》';
 const source=`前😀${old}後${old}`,from='前😀'.length;
 assert.deepEqual(selection(source,from,from+old.length),{path:'fig1317_33.png',alt:'ヘブライ文字「SHIN」',reading:'シン',selected:old});
 assert.equal(selection(markup('a.jpg','説明','よみ'),0,markup('a.jpg','説明','よみ').length).reading,'よみ');
 assert.deepEqual(selection('本文',1,1),{path:'',alt:'',reading:'',selected:''});
 for(const [text,start,end] of [[old,0,old.indexOf('《')],[old,1,old.length],[old+old,0,old.length*2],['本文',0,2],['｜'+old,1,old.length+1]])assert.throws(()=>selection(text,start,end));
});
