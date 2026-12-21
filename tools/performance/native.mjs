// 専用バンドルのdesktop-smoke.mjsとしてのみ使う。製品のinvokeは置換しない。
import {workspace as w} from '/app.js';
const rawInvoke=window.__TAURI__.core.invoke,invoke=(...args)=>(window.__nativePerfInvoke||rawInvoke)(...args),wait=ms=>new Promise(r=>setTimeout(r,ms));
const assert=(condition,message)=>{if(!condition)throw Error(message)};
const report=value=>rawInvoke('smoke_workspace',{action:'progress',target:'NATIVE_PERF '+JSON.stringify(value)});
const config=async()=>(await invoke('smoke_workspace',{action:'recovery-phase'})).expected;
const frame=()=>document.querySelector('#preview').contentDocument;
const errors=[],rows=[];let imageVisits=0,active,expected,fields,serial=0,operation='bootstrap',waitStage=null,heartbeat;
const pending=new Map();let sequence=0;
window.addEventListener('error',e=>errors.push(String(e.message)));
window.addEventListener('unhandledrejection',e=>errors.push(String(e.reason)));
const urls=new Set(),create=URL.createObjectURL.bind(URL),revoke=URL.revokeObjectURL.bind(URL);
URL.createObjectURL=b=>{const u=create(b);urls.add(u);return u};URL.revokeObjectURL=u=>{urls.delete(u);return revoke(u)};
const viewState=()=>({hidden:document.hidden,visibility:document.visibilityState,focused:document.hasFocus(),page:frame()?.body?.getAttribute('data-preview-page-index'),ready:frame()?.readyState,sourceReady:!!frame()?.__sourceClickReady,fonts:frame()?.fonts?.status,images:[...frame()?.images||[]].map(i=>({complete:i.complete,width:i.naturalWidth})),operation,waitStage});
const phase=label=>{operation=label;return report({kind:'phase',label,...viewState()})};
// BEGIN preview-event-wait
// フレーム差替え/loadで準備を確認する。背景で間引かれる短周期タイマーへ依存しない。
async function waitForPreviewDocument(getFrame, previous, timeout=90000, onStage=()=>{}) {
 const deadline=performance.now()+timeout;
 const timeoutError=stage=>Object.assign(Error('preview readiness timeout: '+stage),{stage});
 onStage('document');
 const doc=await new Promise((resolve,reject)=>{
  let finished=false,listeningFrame=null,listeningDoc=null,timer;
  const notice=()=>queueMicrotask(inspect);
  const observer=new MutationObserver(notice);
  const cleanup=()=>{observer.disconnect();clearTimeout(timer);listeningFrame?.removeEventListener('load',notice);listeningDoc?.removeEventListener('load',notice,true);listeningDoc?.removeEventListener('error',notice,true)};
  const finish=(error,value)=>{if(finished)return;finished=true;cleanup();error?reject(error):resolve(value)};
  function inspect(){
   if(finished)return;
   try{
    const frame=getFrame();if(!frame)return;
    if(frame!==listeningFrame){listeningFrame?.removeEventListener('load',notice);listeningFrame=frame;frame.addEventListener('load',notice);observer.disconnect();if(frame.parentNode)observer.observe(frame.parentNode,{childList:true})}
    const current=frame.contentDocument;
    if(current!==listeningDoc){listeningDoc?.removeEventListener('load',notice,true);listeningDoc?.removeEventListener('error',notice,true);listeningDoc=current;current?.addEventListener('load',notice,true);current?.addEventListener('error',notice,true)}
    if(current&&current!==previous&&current.__sourceClickReady&&[...current.images].every(i=>i.complete&&i.naturalWidth))finish(null,current);
   }catch(error){finish(error)}
  }
  timer=setTimeout(()=>finish(timeoutError('document')),timeout);inspect();
 });
 onStage('fonts');let timer;
 try{await Promise.race([doc.fonts.ready,new Promise((_,reject)=>{timer=setTimeout(()=>reject(timeoutError('fonts')),Math.max(1,deadline-performance.now()))})])}finally{clearTimeout(timer)}
 onStage(null);return doc;
}
// END preview-event-wait
async function settled(previous){
 try{
  await waitForPreviewDocument(()=>document.querySelector('#preview'),previous,90000,value=>{waitStage=value});
  assert(document.querySelectorAll('#problems-body tr').length===0,'プレビューの指摘');
 }catch(error){throw Error(String(error)+' '+JSON.stringify(viewState()))}
}
async function verify(){
 const input=w.input();assert(input.source===expected,'本文不一致');
 for(const [key,value] of Object.entries(fields))assert(JSON.stringify(input[key])===value,'指定書誌不一致 '+key);
 assert(input.assets.length===0,'画像本体を画面の原稿へ転送');
}
async function select(name){
 const token=String(++serial);await report({kind:'request',name,token});
 const until=performance.now()+30000;while((await config()).ready_token!==token){assert(performance.now()<until,'試験原稿受渡し時間切れ');await wait(50)}
 await phase('load-project');const start=performance.now(),previous=frame(),picked=await invoke('smoke_workspace',{action:'load-user-project'});
 expected=picked.project.source;fields=Object.fromEntries(['title','creator','identifier','writing_mode','metadata'].map(k=>[k,JSON.stringify(picked.project[k])]));
 await phase('open-project');await w.open(picked);await settled(previous);active=name;await verify();return performance.now()-start;
}
async function saveReopen(){
 await phase('save');const start=performance.now();await w.save();assert(!w.dirty,'実保存が完了しない');const save_ms=performance.now()-start;
 await phase('reopen');const t=performance.now(),previous=frame();await w.open(await invoke('smoke_workspace',{action:'load-saved-project'}));await settled(previous);await verify();return {save_ms,reopen_ms:performance.now()-t};
}
try{
 const cfg=await config();assert(cfg?.protocol==='soraepub-native-performance-v1','専用設定ではありません');assert(cfg.seconds>=30&&cfg.seconds<=14400,'試験時間');
 if(cfg.diagnostics){
  const traced=new Set(['preview','save_file','export','read_project_image','recovery_save','accept_project','publish_preview']);
  window.__nativePerfInvoke=async(command,args)=>{
   if(!traced.has(command))return rawInvoke(command,args);
   const id=++sequence,start=performance.now(),call={command,start,state:'reporting'};pending.set(id,call);await report({kind:'ipc-start',id,command});call.state='dispatched';let ok=false;
   try{const value=await rawInvoke(command,args);ok=true;return value}finally{pending.delete(id);await report({kind:'ipc-end',id,command,ok,ms:performance.now()-start})}
  };
 }
 if(cfg.diagnostics){for(const name of ['focus','blur','visibilitychange'])window.addEventListener(name,()=>void report({kind:'window-state',event:name,...viewState()}),true)}
 if(cfg.heartbeat_seconds){let previous=performance.now();heartbeat=setInterval(()=>{const now=performance.now();void report({kind:'heartbeat',timer_lag_ms:now-previous-cfg.heartbeat_seconds*1000,...viewState(),pending:[...pending].map(([id,p])=>({id,command:p.command,state:p.state,age_ms:now-p.start}))});previous=now},cfg.heartbeat_seconds*1000)}
 await w.ready;document.querySelector('#pv-auto').checked=false;document.querySelector('#pv-follow').checked=false;
 await report({kind:'ready',seconds:cfg.seconds,interval:cfg.interval,condition:cfg.condition,userAgent:navigator.userAgent});
 if(cfg.gate){await phase('start-gate');while(!(await config()).start)await wait(100)}
 const begin=performance.now();let n=0;
 while(performance.now()-begin<cfg.seconds*1000){
  const cycleStart=performance.now(),name=['large','large','images','images'][n%4];let load_ms=null;
  if(active!==name){load_ms=await select(name);await invoke('smoke_workspace',{action:'seed-save'})}
  const before=expected,addition=`\nネイティブ連続操作の確認${n}。`,t=performance.now();
  w.editor.dispatch({selection:{anchor:w.editor.state.doc.length}});w.insert(addition);expected+=addition;await verify();
  window.dispatchEvent(new CustomEvent('soraepub-menu',{detail:'undo'}));expected=before;await verify();
  window.dispatchEvent(new CustomEvent('soraepub-menu',{detail:'redo'}));expected=before+addition;await verify();
  const edit_ms=performance.now()-t;await phase('check');const previous=frame(),previewStart=performance.now();await w.check();await settled(previous);const preview_ms=performance.now()-previewStart;
  if(name==='images'){
   const indexes=w.pages.flatMap((p,i)=>p.doc.querySelector('img')?[i]:[]);assert(indexes.length===20,'画像ページ数');
   for(const i of indexes){operation='image-page:'+i;await report({kind:'image-page',cycle:n,page:i,...viewState()});const previous=frame();w.showPage(i);await settled(previous);imageVisits++}
  }
  // flushは既存の自動保存が進行中の場合、完了を待たず戻る。
  // 状態表示の完了と、監督側の実ファイル照合の両方を待つ。
  const backupStart=performance.now();await w.flushBackup();const backupDeadline=performance.now()+90000;
  while(!/作業バックアップ：\d/.test(document.querySelector('#backup-status').textContent)){
   assert(performance.now()<backupDeadline,'実作業コピー待機時間切れ '+document.querySelector('#backup-status').textContent);await wait(30);
  }
  const backup_ms=performance.now()-backupStart;
  await report({kind:'backup',cycle:n,name});
  const ackDeadline=performance.now()+30000;
  while((await config()).backup_ack!==n){assert(performance.now()<ackDeadline,'作業コピー照合時間切れ');await wait(50)}
  const persisted=await saveReopen();let export_ms=null;
  if(n%20===0){const t=performance.now();const bytes=await invoke('export',{input:w.input()});export_ms=performance.now()-t;assert(bytes.length>1000&&bytes[0]===80&&bytes[1]===75,'実EPUB生成');}
  assert(urls.size===(name==='images'?20:0),'Blob URLの生存数');assert(errors.length===0,'画面例外');
  const row={kind:'checkpoint',cycle:n,name,elapsed_seconds:(performance.now()-begin)/1000,load_ms,edit_ms,preview_ms,backup_ms,...persisted,export_ms,live_blob_urls:urls.size,imageVisits,cycle_ms:performance.now()-cycleStart};
  rows.push({...row,view:viewState()});await report({...row,view:viewState()});n++;await phase('interval');await wait(Math.max(0,cfg.interval*1000-(performance.now()-cycleStart)));
 }
 // 最後は画像入りで実ファイル出力を残す。切替前の全工程も保存済み。
 if(active!=='images'){await select('images');await invoke('smoke_workspace',{action:'seed-save'});await saveReopen()}
 const exportStart=performance.now(),epub=await invoke('export',{input:w.input()}),export_ms=performance.now()-exportStart;
 await verify();assert(errors.length===0,'画面例外');
 await invoke('smoke_report',{report:{ok:true,protocol:cfg.protocol,seconds:(performance.now()-begin)/1000,requested_seconds:cfg.seconds,rows,imageVisits,errors,final_export_ms:export_ms,epub}});
}catch(error){await invoke('smoke_report',{report:{ok:false,error:String(error),rows,imageVisits,errors,view:viewState()}})}finally{clearInterval(heartbeat)}
