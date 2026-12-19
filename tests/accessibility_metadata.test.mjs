import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {validateAccessibility, isAccessibilityEmpty, MODES, FEATURES, HAZARDS} from '../ui/accessibility.mjs';

test('UIの選択肢はコアの許容語彙と一致する',()=>{
 const source=readFileSync(new URL('../crates/soraepub-core/src/metadata_accessibility.rs',import.meta.url),'utf8');
 for(const [name,values] of Object.entries({MODES,FEATURES,HAZARDS}))assert.deepEqual([...source.match(new RegExp(`pub const ${name}[^=]*= &\\[([\\s\\S]*?)\\];`))[1].matchAll(/"([^"]+)"/g)].map(m=>m[1]),values);
});

test('未設定・明示的なunknown・noneを区別する',()=>{
 assert.equal(isAccessibilityEmpty({}),true);
 assert.equal(isAccessibilityEmpty({hazards:['unknown']}),false);
 assert.equal(isAccessibilityEmpty({hazards:['none']}),false);
 validateAccessibility({});
});
test('ANDの組合せと代替方法、要約を保持する',()=>{
 const value={access_modes:['textual','visual'],sufficient_modes:[['textual'],['auditory','visual']],features:['tableOfContents'],hazards:['unknown'],summary:'未確認の事項<&'};
 const before=JSON.stringify(value);validateAccessibility(value);assert.equal(JSON.stringify(value),before);
});
test('誤記・空の組合せ・重複・矛盾する危険情報を拒否する',()=>{
 for(const value of [{features:['madeUp']},{features:null},{summary:null},{features:['none','ARIA']},{hazards:['unknown','sound']},{hazards:['sound','noSoundHazard']},{access_modes:['textual','textual']},{sufficient_modes:[[]]},{sufficient_modes:[['textual','visual'],['visual','textual']]},{summary:'  '},{summary:'\u0000'},{conformsTo:'WCAG'}])assert.throws(()=>validateAccessibility(value));
});
