// --recovery-test の専用プロセスのみ。実ダイアログの選択は外から行う。
import {workspace as w} from '/app.js';
const invoke=window.__TAURI__.core.invoke,wait=ms=>new Promise(r=>setTimeout(r,ms));
const report=value=>invoke('smoke_workspace',{action:'recovery-report',target:JSON.stringify(value)});
try {
 const config=await invoke('smoke_workspace',{action:'recovery-phase'});await w.ready;
 if(config.phase==='edit'){
  await w.open(await invoke('smoke_workspace',{action:'load-user-project'}));
  const end=w.editor.state.doc.length;w.editor.dispatch({changes:{from:end,insert:'\n強制終了前の追加編集😀。\n［＃未対応の注記は保持］'}});
  const split=document.querySelector('#chapter-split');split.checked=true;split.dispatchEvent(new Event('change'));
  for(let i=0;i<300&&!/作業バックアップ：\d/.test(document.querySelector('#backup-status').textContent);i++)await wait(100);
  if(!/作業バックアップ：\d/.test(document.querySelector('#backup-status').textContent))throw Error('自動バックアップが完了しませんでした');
  await report({ok:true,phase:'ready-to-kill',input:w.input(),cursor:w.editor.state.selection.main.head,backup:document.querySelector('#backup-status').textContent,folder:await invoke('current_image_folder')});
 }else if(config.phase==='restore'){
  const expected=config.expected.input,current=w.input();
  for(const key of ['source','title','creator','title_reading','creator_reading','publisher','date','description','cover_path','identifier','writing_mode'])if(JSON.stringify(current[key])!==JSON.stringify(expected[key]))throw Error('復旧内容が異なります：'+key);
  const canonical=value=>JSON.stringify(value,(_key,v)=>v&&typeof v==='object'&&!Array.isArray(v)?Object.fromEntries(Object.keys(v).sort().map(k=>[k,v[k]])):v);const originalMetadata=(await invoke('preview',{input:expected})).book.metadata||{},restoredMetadata=(await invoke('preview',{input:current})).book.metadata||{};if(canonical(originalMetadata)!==canonical(restoredMetadata))throw Error('書誌/章分割設定の復旧');
  const rows=await invoke('smoke_workspace',{action:'inspect'});if(rows.find(r=>r.label==='main')?.hasSavePath)throw Error('元ファイルを保存先にしてしまいました');if(!w.dirty)throw Error('復旧が未保存になっていません');
  const bytes=new Uint8Array(await invoke('read_project_image',{path:'unused.gif'}));if(bytes.length<6||String.fromCharCode(...bytes.slice(0,6))!=='GIF89a')throw Error('未使用の旧埋込画像の復旧');
  await report({ok:true,phase:'restored',input:current,originalSaveTarget:false,unusedAssetBytes:bytes.length});
  // 復旧後の最初の保存先は本物の標準ダイアログで選ぶ。
  await w.save();if(w.dirty)throw Error('復旧後の保存が完了していません');
  w.editor.dispatch({changes:{from:w.editor.state.doc.length,insert:'\n通常保存の追加。'}});await w.save();
  await report({ok:true,phase:'saved',input:w.input()});
  await w.save(true);if(w.dirty)throw Error('別名保存が完了していません');
  w.editor.dispatch({changes:{from:w.editor.state.doc.length,insert:'\n別名保存後の追加。'}});await w.save();
  const savedSource=w.input().source;await w.open(await invoke('smoke_workspace',{action:'load-saved-project'}));if(w.input().source!==savedSource)throw Error('新しい.soraの読込');
  await report({ok:true,phase:'complete',input:w.input(),normalSave:true,saveAs:true,reopened:true,rawAnnotationRetained:w.input().source.includes('［＃未対応の注記は保持］')});window.dispatchEvent(new Event('soraepub-quit-requested'));
 }
}catch(error){await report({ok:false,error:String(error)});console.error(error)}
