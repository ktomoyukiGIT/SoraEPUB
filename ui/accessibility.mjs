// 制作者が確認した値だけを保存する。既定値や適合性宣言は生成しない。
export const MODES = ["auditory", "tactile", "textual", "visual", "chartOnVisual", "chemOnVisual", "diagramOnVisual", "mathOnVisual", "musicOnVisual", "textOnVisual", "colorDependent"];
export const FEATURES = ["alternativeText", "ARIA", "audioDescription", "braille", "ChemML", "closedCaptions", "describedMath", "displayTransformability", "fullRubyAnnotations", "highContrastAudio", "highContrastDisplay", "horizontalWriting", "index", "largePrint", "latex", "latex-chemistry", "longDescription", "MathML", "MathML-chemistry", "none", "openCaptions", "pageBreakMarkers", "pageNavigation", "readingOrder", "rubyAnnotations", "signLanguage", "structuralNavigation", "synchronizedAudioText", "tableOfContents", "tactileGraphic", "tactileObject", "taggedPDF", "timingControl", "transcript", "ttsMarkup", "unknown", "unlocked", "verticalWriting", "withAdditionalWordSegmentation", "withoutAdditionalWordSegmentation"];
export const HAZARDS = ["flashing", "motionSimulation", "sound", "none", "noFlashingHazard", "noMotionSimulationHazard", "noSoundHazard", "unknown", "unknownFlashingHazard", "unknownMotionSimulationHazard", "unknownSoundHazard"];
export const isAccessibilityEmpty = value => !value || Object.entries(value).every(([key,v])=>key==='summary'?v==='':Array.isArray(v)&&v.length===0);
export function validateAccessibility(value={}) {
 if(!value||typeof value!=='object'||Array.isArray(value))throw Error('アクセシビリティ書誌の形式が不正です');
 const keys=['access_modes','sufficient_modes','features','hazards','summary'];
 if(Object.keys(value).some(k=>!keys.includes(k)))throw Error('未対応のアクセシビリティ書誌項目があります');
 if(Object.values(value).some(v=>v===null||v===undefined))throw Error('アクセシビリティ書誌にnullは指定できません');
 const terms=(values,allowed)=>{if(!Array.isArray(values)||values.some(v=>!allowed.includes(v))||new Set(values).size!==values.length)throw Error('アクセシビリティの値が未対応、空、または重複しています');};
 terms(value.access_modes??[],MODES);terms(value.features??[],FEATURES);terms(value.hazards??[],HAZARDS);
 for(const values of [value.features??[],value.hazards??[]])if(values.length>1&&values.some(v=>['none','unknown'].includes(v)))throw Error('none・unknownは他の値と併記できません');
 for(const group of [['flashing','noFlashingHazard','unknownFlashingHazard'],['motionSimulation','noMotionSimulationHazard','unknownMotionSimulationHazard'],['sound','noSoundHazard','unknownSoundHazard']])if((value.hazards??[]).filter(v=>group.includes(v)).length>1)throw Error('同じ危険要因について有無・未確認を併記できません');
 const combinations=value.sufficient_modes??[];if(!Array.isArray(combinations))throw Error('利用方法は組合せの配列で指定してください');
 const seen=new Set();for(const group of combinations){terms(group,MODES.slice(0,4));const key=[...group].sort().join(',');if(!group.length||seen.has(key))throw Error('利用方法の組合せが空、または重複しています');seen.add(key);}
 const summary=value.summary??'';
 if(typeof summary!=='string'||(summary!==''&&!summary.trim())||[...summary].some(c=>{const n=c.codePointAt(0);return !([9,10,13].includes(n)||(n>=32&&n<=0xd7ff)||(n>=0xe000&&n<=0xfffd)||(n>=0x10000&&n<=0x10ffff));}))throw Error('説明文に空白だけ、または使用できない制御文字があります');
 return value;
}

const labels={auditory:'聴覚',tactile:'触覚',textual:'文字情報',visual:'視覚',alternativeText:'画像の代替テキスト',displayTransformability:'表示の変更',tableOfContents:'目次',readingOrder:'読み順',structuralNavigation:'構造による移動',rubyAnnotations:'ルビ（一部を含む）',fullRubyAnnotations:'総ルビ',verticalWriting:'縦書き',horizontalWriting:'横書き',none:'該当なし（確認済み）',unknown:'不明（未確認）',flashing:'閃光あり',motionSimulation:'動きのシミュレーションあり',sound:'音に関する危険あり',noFlashingHazard:'閃光の危険なし（確認済み）',noMotionSimulationHazard:'動きの危険なし（確認済み）',noSoundHazard:'音の危険なし（確認済み）',unknownFlashingHazard:'閃光の危険は未確認',unknownMotionSimulationHazard:'動きの危険は未確認',unknownSoundHazard:'音の危険は未確認'};
Object.assign(labels,{
 chartOnVisual:'視覚的なグラフ',chemOnVisual:'視覚的な化学式',diagramOnVisual:'視覚的な図解',mathOnVisual:'視覚的な数式',musicOnVisual:'視覚的な楽譜',textOnVisual:'画像内の文字',colorDependent:'色に依存する情報',
 ARIA:'ARIAによる意味付け',audioDescription:'音声による映像説明',braille:'点字',ChemML:'ChemMLによる化学式',closedCaptions:'表示を切替できる字幕',describedMath:'数式の説明',highContrastAudio:'聞き取りやすい音声',highContrastDisplay:'高コントラスト表示',index:'索引',largePrint:'大活字',latex:'LaTeXによる数式','latex-chemistry':'LaTeXによる化学式',longDescription:'詳細な説明',MathML:'MathMLによる数式','MathML-chemistry':'MathMLによる化学式',openCaptions:'常時表示の字幕',pageBreakMarkers:'底本のページ区切り',pageNavigation:'底本のページによる移動',signLanguage:'手話',synchronizedAudioText:'音声と文字の同期',tactileGraphic:'触図',tactileObject:'触察できる立体物',taggedPDF:'タグ付きPDF',timingControl:'時間制限の調整',transcript:'音声の書き起こし',ttsMarkup:'読み上げ用マークアップ',unlocked:'支援技術の利用制限なし',withAdditionalWordSegmentation:'追加の分かち書きあり',withoutAdditionalWordSegmentation:'追加の分かち書きなし'
});
export function accessibilityPane(initial={}) {
 const host=document.createElement('section');host.className='accessibility-pane';
 const note=document.createElement('p');note.className='hint';note.textContent='書籍の内容と実際の出力を確認してから指定してください。本文や画像を変更した場合は再確認が必要です。すべて任意で、未設定の項目は出力しません。「危険なし」は確認した場合だけ選びます。ここでの指定は適合性の認証・宣言にはなりません。';host.append(note);
 const selected={};
 function choices(key,title,values){const details=document.createElement('details'),heading=document.createElement('summary');heading.textContent=title;details.append(heading);selected[key]=[];for(const v of values){const label=document.createElement('label'),check=document.createElement('input');check.type='checkbox';check.name=`accessibility-${key}`;check.value=v;check.checked=(initial[key]??[]).includes(v);label.append(check,`${labels[v]??v} (${v})`);label.style.display='block';details.append(label);selected[key].push(check);}host.append(details);}
 choices('access_modes','1. 内容に含まれる情報の種類（accessMode）',MODES);
 function area(key,title,help){const label=document.createElement('label');label.className='field';const text=document.createElement('span');text.textContent=title;const control=document.createElement('textarea');control.name=`accessibility-${key}`;control.rows=3;control.setAttribute('aria-label',title);const hint=document.createElement('p');hint.className='hint';hint.textContent=help;label.append(text,control,hint);host.append(label);return control;}
 const sufficient=area('sufficient_modes','2. 内容全体を理解できる利用方法（accessModeSufficient）','1行が1つの利用方法です。同時に必要なものは半角カンマで区切ります。別の方法は改行します。使用可能：textual（文字）、visual（視覚）、auditory（聴覚）、tactile（触覚）。例：textual,visual は両方が必要です。');sufficient.value=(initial.sufficient_modes??[]).map(v=>v.join(',')).join('\n');
 choices('features','3. 確認した支援機能（accessibilityFeature）',FEATURES);
 choices('hazards','4. 危険要因の有無（accessibilityHazard）',HAZARDS);
 const summary=area('summary','5. 利用上の説明（accessibilitySummary）','利用できる機能、制約、未確認の事項を具体的に記載してください。自動補完しません。');summary.value=initial.summary??'';
 return {host,value(){const result={...initial};for(const [key,checks] of Object.entries(selected)){delete result[key];const values=checks.filter(c=>c.checked).map(c=>c.value);if(values.length)result[key]=values;}delete result.sufficient_modes;if(sufficient.value.trim())result.sufficient_modes=sufficient.value.split(/\r?\n/).map(line=>line.split(',').map(s=>s.trim()));delete result.summary;if(summary.value!=='')result.summary=summary.value;validateAccessibility(result);return result;}};
}
