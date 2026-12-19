import {accessibilityPane,validateAccessibility,isAccessibilityEmpty} from '/accessibility.mjs';
import {createPlatform} from '/platform.mjs';
import {previewPayload,splitPreviewPages,previewPageForLine,serializePreviewPage,rememberNoteReturn} from '/preview.mjs';
import {findMatches,nextMatch,replaceMatches,utf8OffsetToIndex} from '/search.mjs';
import {EditHistory} from '/history.mjs';
import {decodeText, safeImagePath, imageReferences, lineRange, previewLineIndex, sectionTree} from '/helpers.mjs';
const $ = id => document.getElementById(id);
const editorHistory=new EditHistory();
let previewPages=[],previewPage=0,previewUrls=[],pageSource=null,pageLine=null,framePosition=null;
let lastSearchSelection=null;
let forceSaveAs=false;
let beforeInput=null, lastEditorState={text:'',start:0,end:0,scrollTop:0};
let candidates = [], assets = [], revision = 0, timer, dirty = false, renderedSource = null, pendingLine = null, resetPreview = true;
let bookMetadata={}, bookExtras={}, accessibilityDraft;
$('metadataButton').onclick=()=>{accessibilityDraft=accessibilityPane(bookMetadata.accessibility);$('accessibilityFields').replaceChildren(accessibilityDraft.host);$('accessibilityError').textContent='';$('metadataDialog').showModal();};
$('applyAccessibility').onclick=()=>{try{const value=accessibilityDraft.value();if(isAccessibilityEmpty(value))delete bookMetadata.accessibility;else bookMetadata.accessibility=value;changed();$('accessibilityError').textContent='アクセシビリティ書誌を反映しました';}catch(e){$('accessibilityError').textContent=e.message;}};
$('identifier').value = `urn:uuid:${crypto.randomUUID()}`;
$('source').value = '';
const input = () => ({...bookExtras,title:$('title').value,creator:$('creator').value,identifier:$('identifier').value,writing_mode:$('mode').value,source:$('source').value,assets,...(Object.keys(bookMetadata).length?{metadata:bookMetadata}:{})});
const projectSnapshot=()=>JSON.stringify({format:'soraepub-project',version:!isAccessibilityEmpty(bookMetadata.accessibility)?6:bookMetadata.split_at_large_headings?5:1,...input()},null,2);
function resetEditorPosition(){editorHistory.clear();beforeInput=null;pendingLine=null;resetPreview=true;const t=$('source');t.setSelectionRange(0,0);t.scrollTop=0;t.scrollLeft=0;lastEditorState=editorSnapshot();updateHistoryButtons();refreshSearch();}
function status(text) { $('status').textContent = text; }
async function download(blob,name,saveAs=false){return platform.saveBlob(blob,name,saveAs);}
function editorSnapshot(){const t=$('source');return {text:t.value,start:t.selectionStart,end:t.selectionEnd,scrollTop:t.scrollTop};}
function updateHistoryButtons(){$('undo').disabled=!editorHistory.past.length;$('redo').disabled=!editorHistory.future.length;}
function applyHistory(direction){const state=editorHistory[direction]();if(!state)return;const t=$('source');t.value=state.text;t.focus({preventScroll:true});t.setSelectionRange(state.start,state.end);t.scrollTop=state.scrollTop;lastEditorState=editorSnapshot();beforeInput=null;updateHistoryButtons();changed();}
function insert(before,after=''){
 const t=$('source'), previous=editorSnapshot();
 t.setRangeText(before+t.value.slice(t.selectionStart,t.selectionEnd)+after,t.selectionStart,t.selectionEnd,'end');
 t.focus({preventScroll:true});lastEditorState=editorSnapshot();editorHistory.record(previous,lastEditorState);updateHistoryButtons();changed();
}
$('undo').onclick=()=>applyHistory('undo');$('redo').onclick=()=>applyHistory('redo');
$('source').addEventListener('beforeinput',event=>{
 if(event.inputType==='historyUndo'||event.inputType==='historyRedo'){event.preventDefault();applyHistory(event.inputType==='historyUndo'?'undo':'redo');return;}
 beforeInput=editorSnapshot();
});
$('source').addEventListener('input',event=>{
 const after=editorSnapshot();editorHistory.record(beforeInput||lastEditorState,after,event.inputType||null);lastEditorState=after;beforeInput=null;updateHistoryButtons();
});
$('source').addEventListener('compositionend',()=>editorHistory.breakGroup());
$('source').addEventListener('keydown',event=>{
 if(event.isComposing||event.altKey||!(event.metaKey||event.ctrlKey))return;
 const key=event.key.toLowerCase();
 if(key==='z'||(key==='y'&&event.ctrlKey)){event.preventDefault();applyHistory(event.shiftKey||key==='y'?'redo':'undo');}
});

const platform=await createPlatform();
const request=platform.request;
if(platform.kind==='desktop')$('runtimeLabel').textContent='デスクトップ試作';
await platform.installCloseGuard(()=>dirty,error=>status(`終了確認エラー: ${error.message}`));
async function preview() {
 const payload=previewPayload(input());
 const current=++revision; status('プレビューを更新中…');
 try {
  const r=await request('/api/preview',payload), result=await r.json();if(current!==revision)return;
  if(typeof result.version==='string')$('appVersion').textContent=result.version;
  const lines=result.block_lines;
  renderOutline(result.book,lines,payload.source,result.navigation);
  await resolveImages(result.book);if(current!==revision)return;
  const doc=new DOMParser().parseFromString(result.xhtml,'application/xhtml+xml');
  doc.documentElement.setAttribute('data-version-in-header','true');
  doc.querySelectorAll('p,h2,h3,h4,h5,h6,figure,div.page-break,div.section-start').forEach((el,i)=>el.setAttribute('data-source-line',String(lines[i] ?? 0)));
  if(doc.querySelector('parsererror'))throw Error('プレビューを解析できませんでした');
  const urls=[];
  doc.querySelectorAll('img').forEach(img=>{ const path=img.getAttribute('src').replace('../images/',''),asset=assets.find(a=>a.path===path);if(asset){const u=URL.createObjectURL(new Blob([new Uint8Array(asset.data)],{type:asset.media_type}));urls.push(u);img.setAttribute('src',u);img.setAttribute('data-asset-path',path);}else{img.setAttribute('alt',`未登録の画像: ${path}`);} });
  const scroller=$('preview').contentDocument?.scrollingElement;
  framePosition=resetPreview?null:{left:scroller?.scrollLeft||0,top:scroller?.scrollTop||0};
  if(resetPreview)previewPage=0;
  resetPreview=false;
  const oldUrls=previewUrls;previewUrls=urls;
  previewPages=splitPreviewPages(doc,result.book);pageSource=payload.source;
  showPreviewPage(previewPage);
  // 新しい画像URLはページを切り替えても使用する。原稿の再描画時に前のURLだけを破棄する。
  oldUrls.forEach(URL.revokeObjectURL);
  $('diagnostics').replaceChildren();
  for(const d of result.diagnostics){
   const index=utf8OffsetToIndex(payload.source,d.byte_offset), line=payload.source.slice(0,index).split('\n').length;
   const li=document.createElement('li'),button=document.createElement('button');button.textContent=`${line}行目：${d.message}`;button.title=`UTF-8バイト位置 ${d.byte_offset}`;
   button.onclick=()=>{if(payload.source!==$('source').value){status('本文を更新中です。更新後の診断をクリックしてください');return;}
    const rest=payload.source.slice(index),close=rest.startsWith('［＃')?rest.indexOf('］'):-1;
    const length=close>=0?close+1:(rest.codePointAt(0)>0xffff?2:rest.length?1:0);centerEditorRange({start:index,end:index+length});
   };li.append(button);$('diagnostics').append(li);
  }
  if(!result.diagnostics.length){const li=document.createElement('li');li.textContent='対応範囲内の注記に問題はありません。';$('diagnostics').append(li);}
  status(dirty?'未保存の変更あり':'プレビュー更新済み');
 }catch(e){if(current===revision)status(`更新エラー: ${e.message}`);}
}
function changed(){refreshSearch();dirty=true;revision++;clearTimeout(timer);timer=setTimeout(preview,350);}
for(const id of ['source','title','creator','identifier','mode'])$(id).addEventListener('input',changed);
$('refresh').onclick=preview;
$('tools').onclick=e=>{if(e.target.tagName==='BUTTON'&&e.target.dataset.before!==undefined)insert(e.target.dataset.before.replaceAll('\\n','\n'),e.target.dataset.after.replaceAll('\\n','\n'));};
$('save').onclick=async()=>{
 $('save').disabled=true;
 try{
  const snapshot=projectSnapshot();
  const saved=await download(new Blob([snapshot],{type:'application/json'}),'SoraEPUB-project.json',forceSaveAs);
  if(saved){const unchanged=projectSnapshot()===snapshot;if(unchanged)dirty=false;status(!unchanged?'保存後に編集された変更があります':platform.kind==='desktop'?'制作データを保存しました':'制作データの保存を開始しました');}
  else status('保存をキャンセルしました');
 }catch(error){status(`保存エラー: ${error.message}`);}finally{$('save').disabled=false;forceSaveAs=false;}
};
$('exportText').onclick=async()=>{
 $('exportText').disabled=true;
 try{
  const saved=await download(new Blob([$('source').value],{type:'text/plain;charset=utf-8'}),'SoraEPUB.txt');
  status(saved?(platform.kind==='desktop'?'本文テキストを保存しました（UTF-8）':'本文テキストの保存を開始しました（UTF-8）'):'書き出しを取り消しました');
 }catch(e){status(`本文テキストを書き出せませんでした: ${e.message}`);}
 finally{$('exportText').disabled=false;}
};
$('export').onclick=async()=>{ $('export').disabled=true;try{status('EPUBを生成中…');const prepared=await (await request('/api/preview',previewPayload(input()))).json();await resolveImages(prepared.book);const r=await request('/api/export',input());const saved=await download(await r.blob(),'SoraEPUB.epub');status(saved?(platform.kind==='desktop'?'EPUBを保存しました':'EPUBの保存を開始しました'):'保存をキャンセルしました');}catch(e){status(`書き出しエラー: ${e.message}`);}finally{$('export').disabled=false;} };
async function loadTextFile(f){try{if(!f)return;if(dirty&&!await platform.confirmReplace('text'))return;const decoded=decodeText(new Uint8Array(await f.arrayBuffer()),$('encoding').value);$('source').value=decoded.text;if(platform.resetSavePath)await platform.resetSavePath();resetEditorPosition();$('encodingStatus').textContent=`読み込み: ${decoded.encoding==='utf-8'?'UTF-8':'Shift-JIS（Windows-31J）'}`;changed();}catch(e){status(e.message);}}
$('openText').onchange=async e=>{try{await loadTextFile(e.target.files[0]);}finally{e.target.value='';}};
async function loadProjectFile(f){try{if(!f)return;const p=JSON.parse(await f.text());if(p.format!=='soraepub-project'||![1,2,3,4,5,6].includes(p.version)||!['title','creator','identifier','source'].every(k=>typeof p[k]==='string')||!['vertical_rl','horizontal_tb'].includes(p.writing_mode)||!Array.isArray(p.assets)||!p.assets.every(a=>typeof a.path==='string'&&['image/png','image/jpeg','image/gif'].includes(a.media_type)&&Array.isArray(a.data)&&a.data.every(n=>Number.isInteger(n)&&n>=0&&n<=255)))throw Error('対応する制作データではありません');if(p.image_folder)throw Error('外部画像フォルダを使用する制作データは専用版で開いてください');if(p.metadata!==undefined&&(!p.metadata||typeof p.metadata!=='object'||Array.isArray(p.metadata)))throw Error('書誌情報の形式が不正です');validateAccessibility(p.metadata?.accessibility);if(dirty&&!await platform.confirmReplace('project'))return;bookMetadata=p.metadata??{};bookExtras=Object.fromEntries(['title_reading','creator_reading','publisher','date','description','cover_path'].filter(k=>p[k]!==undefined).map(k=>[k,p[k]]));for(const k of ['title','creator','identifier','source'])$(k).value=p[k];resetEditorPosition();$('mode').value=p.writing_mode;candidates=[];renderImageChoices();$('imageStatus').textContent='制作データ内の画像を使用しています';assets=p.assets;dirty=false;if(platform.acceptOpenedFile)await platform.acceptOpenedFile();renderAssets();preview();}catch(e){status(`読み込みエラー: ${e.message}`);}}
$('openProject').onchange=async e=>{try{await loadProjectFile(e.target.files[0]);}finally{e.target.value='';}};
function renderAssets(){ $('assetCount').textContent=`（${assets.length}枚）`;$('assets').replaceChildren();for(const a of assets){const li=document.createElement('li');li.textContent=a.path;const add=document.createElement('button');add.textContent='本文へ挿入';add.onclick=()=>insert(`\n［＃挿絵（${a.path}）入る］\n`);const remove=document.createElement('button');remove.textContent='削除';remove.onclick=()=>{assets=assets.filter(x=>x!==a);renderAssets();changed();};li.append(add,remove);$('assets').append(li);} }
$('openProjectButton').onclick=async()=>{try{if(platform.kind==='desktop')await loadProjectFile(await platform.openFile('project'));else $('openProject').click();}catch(e){status(`読み込みエラー: ${e.message}`);}};
$('openText').onclick=async e=>{if(platform.kind!=='desktop')return;e.preventDefault();try{await loadTextFile(await platform.openFile('text'));}catch(error){status(`読み込みエラー: ${error.message}`);}};
function setImageCandidates(entries,skipped=0){
 candidates=[];
 for(const c of entries){if(!/\.(png|jpe?g|gif)$/i.test(c.path))continue;if(!safeImagePath(c.path)||c.file.size>5*1024*1024){skipped++;continue;}candidates.push(c);}
 candidates.sort((a,b)=>a.path.localeCompare(b.path));$('imageFilter').value='';renderImageChoices();
 $('imageStatus').textContent=`${candidates.length}枚の画像${skipped?`（名前・サイズ制限により${skipped}枚を除外）`:''}`;changed();
}
$('images').onchange=e=>{setImageCandidates([...e.target.files].map(file=>({file,path:(file.webkitRelativePath||file.name).split('/').slice(file.webkitRelativePath?1:0).join('/')})));e.target.value='';};
$('images').onclick=async e=>{if(platform.kind!=='desktop')return;e.preventDefault();try{const result=await platform.imageFolder();if(result)setImageCandidates(result.files,result.skipped);}catch(error){status(`画像読み込みエラー: ${error.message}`);}};
function renderImageChoices(){
 const selected=$('imageChoice').value,query=$('imageFilter').value.trim().toLowerCase();
 $('imageChoice').replaceChildren();
 for(const [i,c] of candidates.entries()){
  if(!c.path.toLowerCase().includes(query))continue;
  const o=document.createElement('option');o.value=String(i);o.textContent=c.path;o.title=c.path;$('imageChoice').append(o);
 }
 const options=[...$('imageChoice').options];
 $('imageChoice').value=options.some(o=>o.value===selected)?selected:(options[0]?.value??'');
 $('insertImage').disabled=!options.length;
}
$('imageFilter').addEventListener('input',renderImageChoices);
async function registerImage(c){
 const ext=c.path.split('.').pop().toLowerCase();
 const a={path:c.path,media_type:ext==='png'?'image/png':ext==='gif'?'image/gif':'image/jpeg',data:Array.from(new Uint8Array(await c.file.arrayBuffer())),cover:false};
 assets=assets.filter(x=>x.path!==a.path);assets.push(a);return a;
}
async function resolveImages(book){
 const paths=imageReferences(book);
 let count=0;
 for(const path of paths){
  const c=candidates.find(c=>c.path===path);
  if(c && !assets.some(a=>a.path===path && a._file===c.file)){
   const asset=await registerImage(c);Object.defineProperty(asset,'_file',{value:c.file});count++;
  }
 }
 if(count){dirty=true;renderAssets();$('imageStatus').textContent=`原稿の参照画像を${count}枚取り込みました`;}
}
$('insertImage').onclick=async()=>{try{
 const value=$('imageChoice').value;if(value==='')return;const c=candidates[Number(value)];if(!c)return;
 const a=await registerImage(c);Object.defineProperty(a,'_file',{value:c.file});renderAssets();insert(`\n［＃挿絵（${a.path}）入る］\n`);
}catch(e){status(`画像読み込みエラー: ${e.message}`);}};
function renderOutline(book,lines,source,navigation){
 const outline=$('outline');outline.replaceChildren();
 const nodes=navigation??sectionTree(book);
 function count(items){return items.reduce((n,item)=>n+1+count(item.children),0);}
 const total=count(nodes);$('outlinePanel').hidden=!total;$('outlineCount').textContent=`（${total}件）`;
 function appendNodes(parent,nodes){for(const section of nodes){
  const li=document.createElement('li'),button=document.createElement('button');
  button.textContent=section.title;
  button.onclick=()=>{if(source!==$('source').value){status('本文を更新中です。更新後にもう一度クリックしてください');return;}const line=lines[section.index];centerEditorLine(line);if(renderedSource===source)centerPreviewLine(line);else{pendingLine=line;preview();}};
  li.append(button);
  if(section.children.length){const children=document.createElement('ul');appendNodes(children,section.children);li.append(children);}
  parent.append(li);
 }}
 appendNodes(outline,nodes);
}
function updatePageControls(){
 const count=previewPages.length;
 $('pageNumber').max=String(Math.max(1,count));$('pageNumber').value=String(previewPage+1);
 $('pageCount').textContent=`/ ${count}ページ`;
 $('previousPage').disabled=!count||previewPage===0;$('nextPage').disabled=!count||previewPage>=count-1;
}
function showPreviewPage(index,line=null){
 if(!previewPages.length)return;
 previewPage=Math.max(0,Math.min(previewPages.length-1,Math.trunc(index)||0));pageLine=line;
 updatePageControls();
 const frame=$('preview'),source=pageSource;
 frame.onload=()=>{
  const displayed=frame.contentDocument;if(!displayed)return;
  renderedSource=source;
  if(framePosition){displayed.scrollingElement?.scrollTo(framePosition.left,framePosition.top);framePosition=null;}
  displayed.addEventListener('click',event=>{
   const clicked=event.target.closest?.('a[href]');if(clicked){event.preventDefault();if(renderedSource!==$('source').value){status('本文を更新中です。更新後にもう一度クリックしてください');return;}}
   if(!displayed.getSelection()?.isCollapsed)return;
   const link=event.target.closest?.('a.cross-reference,a.external-link,a.note-ref,.note-backlinks a');
   if(link){event.preventDefault();if(link.matches('.external-link')){const url=link.getAttribute('href');if(/^https?:\/\//.test(url))window.open(url,'_blank','noopener,noreferrer');return}
    rememberNoteReturn(previewPages,displayed,link);
    const id=link.getAttribute('href').split('#')[1],index=previewPages.findIndex(p=>p.doc.getElementById(id));
    if(index>=0){if(index!==previewPage){showPreviewPage(index);frame.addEventListener('load',()=>frame.contentDocument?.getElementById(id)?.scrollIntoView({block:'center',inline:'center'}),{once:true})}else displayed.getElementById(id)?.scrollIntoView({block:'center',inline:'center'});}return;
   }
   const target=event.target.closest?.('[data-source-line]');if(!target)return;
   if(renderedSource!==$('source').value){status('本文を更新中です。更新後にもう一度クリックしてください');return;}
   centerEditorLine(Number(target.dataset.sourceLine));
  });
  displayed.addEventListener('keydown',event=>{
   if(event.key==='PageDown'||event.key==='PageUp'){event.preventDefault();showPreviewPage(previewPage+(event.key==='PageDown'?1:-1));}
  });
  if(pendingLine!==null&&source===$('source').value){const line=pendingLine;pendingLine=null;centerPreviewLine(line);return;}
  if(pageLine!==null){const target=pageLine;pageLine=null;centerDisplayedLine(target);}
 };
 frame.srcdoc=serializePreviewPage(previewPages[previewPage].doc);
}
$('previousPage').onclick=()=>{framePosition=null;showPreviewPage(previewPage-1);};
$('nextPage').onclick=()=>{framePosition=null;showPreviewPage(previewPage+1);};
$('pageNumber').onchange=()=>{framePosition=null;showPreviewPage(Number($('pageNumber').value)-1);};
function centerPreviewLine(line){
 if(!previewPages.length)return;
 const page=previewPageForLine(previewPages,line);
 if(page!==previewPage||$('preview').contentDocument?.body?.getAttribute('data-preview-page-index')!==String(page)){framePosition=null;showPreviewPage(page,line);}else centerDisplayedLine(line);
}
function centerDisplayedLine(line){
 const doc=$('preview').contentDocument;if(!doc)return;
 const elements=Array.from(doc.querySelectorAll('[data-source-line]'));
 const index=previewLineIndex(elements.map(el=>Number(el.dataset.sourceLine)),line);
 const target=elements[index];if(!target)return;
 const rect=target.getBoundingClientRect(), view=doc.defaultView;
 doc.scrollingElement?.scrollBy({left:rect.left+rect.width/2-view.innerWidth/2,top:rect.top+rect.height/2-view.innerHeight/2,behavior:'instant'});
}
function centerEditorLine(line){centerEditorRange(lineRange($('source').value,line));}
function centerEditorRange(range){
 const t=$('source'), style=getComputedStyle(t);
 const mirror=document.createElement('div');
 for(const key of ['font','lineHeight','letterSpacing','wordSpacing','paddingTop','paddingBottom','paddingLeft','paddingRight','tabSize','textIndent','wordBreak','overflowWrap'])mirror.style[key]=style[key];
 Object.assign(mirror.style,{position:'absolute',visibility:'hidden',pointerEvents:'none',left:'-100000px',top:'0',width:`${t.clientWidth}px`,boxSizing:'border-box',whiteSpace:'pre-wrap'});
 mirror.append(document.createTextNode(t.value.slice(0,range.start)));
 const marker=document.createElement('span');marker.textContent=t.value.slice(range.start,range.end)||'\u200b';mirror.append(marker);document.body.append(mirror);
 const top=marker.offsetTop, height=parseFloat(style.lineHeight)||20;mirror.remove();
 t.focus({preventScroll:true});t.setSelectionRange(range.start,range.end);
 t.scrollTop=Math.max(0,top-t.clientHeight/2+height/2);
 t.scrollLeft=0;
}
$('source').addEventListener('click',()=>{
 const t=$('source');if(t.selectionStart!==t.selectionEnd)return;
 const line=t.value.slice(0,t.selectionStart).split('\n').length-1;
 if(renderedSource===t.value)centerPreviewLine(line);
 else{pendingLine=line;clearTimeout(timer);preview();}
});
function searchState(){return {text:$('source').value,query:$('findText').value,sensitive:$('matchCase').checked,regex:$('useRegex').checked};}
function refreshSearch(){
 const state=searchState();let matches=[];
 try{
  matches=findMatches(state.text,state.query,state.sensitive,state.regex);
  $('searchStatus').textContent=state.query?`${matches.length}件の一致`:'検索語を入力してください';
 }catch(error){$('searchStatus').textContent=`正規表現が不正です: ${error.message}`;}
 for(const id of ['findPrevious','findNext','replaceOne','replaceAll'])$(id).disabled=!matches.length;
 return matches;
}
function openSearch(){
 $('searchPanel').hidden=false;
 const t=$('source'),selected=t.value.slice(t.selectionStart,t.selectionEnd);
 if(selected && !selected.includes('\n'))$('findText').value=selected;
 refreshSearch();$('findText').focus();$('findText').select();
}
function closeSearch(){$('searchPanel').hidden=true;$('source').focus({preventScroll:true});}
function moveSearch(backward=false){
 const t=$('source'),matches=refreshSearch(),state=searchState();
 const skip=lastSearchSelection&&Object.keys(state).every(k=>state[k]===lastSearchSelection[k])&&t.selectionStart===lastSearchSelection.start&&t.selectionEnd===lastSearchSelection.end&&t.selectionStart===t.selectionEnd;
 const match=nextMatch(matches,t.selectionStart,t.selectionEnd,backward,skip);
 if(!match)return;
 centerEditorRange(match);lastSearchSelection={...state,start:match.start,end:match.end};$('searchStatus').textContent=`${matches.indexOf(match)+1} / ${matches.length}件`;
}
function replaceEditorText(text,range){
 const t=$('source'),previous=editorSnapshot();if(previous.text===text){status('本文に変更はありません');return;}
 t.value=text;centerEditorRange(range);lastEditorState=editorSnapshot();editorHistory.record(previous,lastEditorState);beforeInput=null;updateHistoryButtons();changed();
}
$('searchButton').onclick=openSearch;$('closeSearch').onclick=closeSearch;
$('findText').oninput=refreshSearch;$('matchCase').onchange=refreshSearch;$('useRegex').onchange=refreshSearch;
$('findNext').onclick=()=>moveSearch();$('findPrevious').onclick=()=>moveSearch(true);
$('findText').onkeydown=e=>{if(e.key==='Enter'){e.preventDefault();moveSearch(e.shiftKey);}};
$('replaceOne').onclick=()=>{
 const t=$('source'),matches=refreshSearch();
 const match=matches.find(m=>m.start===t.selectionStart&&m.end===t.selectionEnd)||nextMatch(matches,t.selectionStart,t.selectionEnd);
 if(!match)return;
 const result=replaceMatches(t.value,[match],$('replaceText').value,$('useRegex').checked);
 replaceEditorText(result.text,{start:result.start,end:result.end});
};
$('replaceAll').onclick=async()=>{
 const original=$('source').value;
 const result=replaceMatches(original,refreshSearch(),$('replaceText').value,$('useRegex').checked);
 if(!result.count)return;
 if(platform.kind==='desktop'){try{if(!await platform.confirmReplaceAll(result.count))return;if($('source').value!==original){status('本文が変わりました。もう一度検索してください');return;}}catch(error){status(`置換確認エラー: ${error.message}`);return;}}
 replaceEditorText(result.text,{start:result.start,end:result.end});$('searchStatus').textContent=`${result.count}件を置換しました（⌘Z / Ctrl+Zで戻せます）`;
};
document.addEventListener('keydown',e=>{
 if($('metadataDialog').open)return;
 if((e.metaKey||e.ctrlKey)&&!e.altKey&&e.key.toLowerCase()==='f'){e.preventDefault();openSearch();}
 if(e.key==='Escape'&&!$('searchPanel').hidden){e.preventDefault();closeSearch();}
});
window.addEventListener('soraepub-source',e=>{if(renderedSource===$('source').value)centerEditorLine(e.detail);else status('プレビュー更新後にもう一度クリックしてください')});
refreshSearch();
window.addEventListener('beforeunload',e=>{if(platform.kind==='browser'&&dirty){e.preventDefault();e.returnValue='';}});
preview();
