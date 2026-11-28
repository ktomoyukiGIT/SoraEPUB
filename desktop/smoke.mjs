// 専用プロセス --smoke-test のみで実行する。ユーザーのウィンドウは操作しない。
const invoke=window.__TAURI__.core.invoke;
const wait=async(fn)=>{for(let i=0;i<400;i++){if(fn())return;await new Promise(r=>setTimeout(r,50));}throw new Error('画面の準備が時間内に完了しませんでした');};
try{
 await wait(()=>document.querySelector('#runtimeLabel')?.textContent==='デスクトップ試作'&&typeof document.querySelector('#openProject')?.onchange==='function'&&!document.querySelector('#status')?.textContent.includes('更新中'));
 const originalFetch=window.fetch.bind(window);
 window.fetch=(input,options)=>{const url=typeof input==='string'?input:input.url;if(url.includes('/api/')||/^https?:\/\/127\.0\.0\.1/.test(url))throw new Error('専用画面から変換HTTPを呼んではいけません');return originalFetch(input,options);};
 const source='青空《あおぞら》［＃「青空」は中見出し］\n山《やま》川《かわ》。\n本文（［＃割り注］補足の説明［＃割り注終わり］）。\n※［＃画像外字（g.gif）：字］\n［＃改ページ］\n［＃本文終わり］\n入力：試験';
 const gif=[71,73,70,56,57,97,1,0,1,0,128,0,0,0,0,0,255,255,255,33,249,4,1,0,0,0,0,44,0,0,0,0,1,0,1,0,0,2,2,68,1,0,59];
 const project={format:'soraepub-project',version:1,title:'',creator:'',identifier:'urn:test:desktop',writing_mode:'vertical_rl',source,assets:[{path:'g.gif',media_type:'image/gif',data:gif,cover:false}]};
 const file=new File([JSON.stringify(project)],'smoke.json',{type:'application/json'});
 await document.querySelector('#openProject').onchange({target:{files:[file],value:''}});
 const results=[];
 for(const mode of ['vertical_rl','horizontal_tb']){
  document.querySelector('#mode').value=mode;document.querySelector('#mode').dispatchEvent(new Event('input',{bubbles:true}));
  await wait(()=>{const b=document.querySelector('#preview').contentDocument?.body;return b?.classList.contains(mode.replaceAll('_','-'))&&document.querySelector('#pageCount').textContent==='/ 2ページ'&&!document.querySelector('#status').textContent.includes('更新中');});
  document.querySelector('#pageNumber').value='1';document.querySelector('#pageNumber').dispatchEvent(new Event('change'));
  await wait(()=>document.querySelector('#preview').contentDocument?.querySelector('ruby'));
  const doc=document.querySelector('#preview').contentDocument;
  const image=doc.querySelector('img.gaiji');await wait(()=>image.complete&&image.naturalWidth===1);
  if(getComputedStyle(doc.body).writingMode!==mode.replaceAll('_','-'))throw new Error('組方向のCSSが適用されません');
  if(doc.querySelectorAll('rt').length!==3||!doc.querySelector('.warichu'))throw new Error('ルビまたは割り注がありません');
  const buttons=[...document.querySelectorAll('#outline button')];if(buttons.length!==1||buttons[0].textContent!=='青空')throw new Error('中見出し目次が不正です');
  buttons[0].click();if(!document.querySelector('#source').value.slice(document.querySelector('#source').selectionStart,document.querySelector('#source').selectionEnd).startsWith('青空《'))throw new Error('原稿行移動が不正です');
  if(document.querySelector('#source').value!==source)throw new Error('原稿が変わりました');
  document.querySelector('#nextPage').click();await wait(()=>document.querySelector('#preview').contentDocument?.querySelector('.after-text'));
  results.push({mode,writingMode:getComputedStyle(doc.body).writingMode,ruby:3,imageWidth:1,outline:1,pages:2});
 }
 // 注記と検索は実WebViewの原稿を編集し、共有Undoで元へ戻す。
 const t=document.querySelector('#source');t.setSelectionRange(0,2);document.querySelector('#annotationButton').click();[...document.querySelectorAll('.annotation-categories button')].find(b=>b.textContent.includes('ルビ・文字')).click();[...document.querySelectorAll('#tools button')].find(b=>b.textContent==='太字').click();if(!t.value.startsWith('［＃太字］青空［＃太字終わり］'))throw new Error('実画面の注記挿入失敗');document.querySelector('#undo').click();if(t.value!==source)throw new Error('注記Undo失敗');
 t.setSelectionRange(0,0);document.querySelector('#searchButton').click();document.querySelector('#findText').value='青空';document.querySelector('#findText').dispatchEvent(new Event('input'));document.querySelector('#replaceText').value='大空';document.querySelector('#replaceOne').click();if(!t.value.startsWith('大空'))throw new Error('実画面の置換失敗');document.querySelector('#undo').click();if(t.value!==source)throw new Error('置換Undo失敗');document.querySelector('#closeSearch').click();
 await invoke('smoke_workspace',{action:'seed-save'});document.querySelector('#save').click();await wait(()=>document.querySelector('#status').textContent==='制作データを保存しました');
 const child=await invoke('smoke_workspace',{action:'new'});let rows=[];for(let i=0;i<100;i++){rows=await invoke('smoke_workspace',{action:'inspect'});if(rows.some(d=>d.label===child&&d.childText))break;await new Promise(r=>setTimeout(r,50))}if(!rows.some(d=>d.label===child&&d.childText&&!d.hasSavePath))throw new Error('書類の状態分離失敗');if(t.value!==source)throw new Error('他の窓の編集が混入しました');await invoke('smoke_workspace',{action:'close-child',target:child});
 document.querySelector('#pageNumber').value='1';document.querySelector('#pageNumber').dispatchEvent(new Event('change'));await invoke('open_preview');let detached=false;for(let i=0;i<100;i++){rows=await invoke('smoke_workspace',{action:'inspect'});if(rows.some(d=>d.label==='main'&&d.detached?.[0]==='horizontal-tb'&&d.detached?.[1]===1)){detached=true;break}await new Promise(r=>setTimeout(r,50))}if(!detached)throw new Error('実別窓のCSS/画像表示失敗');
 const bytes=await invoke('export',{input:project});if(bytes[0]!==80||bytes[1]!==75)throw new Error('EPUBを生成できません');
 await invoke('smoke_report',{report:{ok:true,version:document.querySelector('#appVersion').textContent,results,epubBytes:bytes.length,editing:true,independentDocuments:true,detachedPreview:true,nativeSave:true,epub:bytes}});
}catch(error){await invoke('smoke_report',{report:{ok:false,error:String(error),status:document.querySelector('#status')?.textContent}});}
