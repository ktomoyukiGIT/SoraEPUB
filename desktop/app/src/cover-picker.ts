export type CoverImages={
 list:()=>Promise<{paths:string[],folder?:string|null,skipped?:number}>,
 read:(path:string)=>Promise<Uint8Array>
};
// 一覧では画像データを読まず、選択中の一枚だけを保持する。
export function coverPicker(initial:string,paths:string[],images:CoverImages,onBusy:(busy:boolean)=>void,purpose='表紙',allowUnchanged=true){
 const host=document.createElement('aside');host.className='metadata-cover';
 const heading=document.createElement('h3');heading.textContent=purpose;
 const frame=document.createElement('div');frame.className='cover-frame';const img=document.createElement('img');img.id='cover-preview';img.alt=`選択した${purpose}`;img.hidden=true;const empty=document.createElement('span');empty.textContent=`${purpose}なし`;frame.append(img,empty);
 const info=document.createElement('p');info.className='cover-info';info.id='cover-info';info.setAttribute('role','status');
 const folder=document.createElement('p');folder.className='cover-folder';folder.textContent='画像フォルダを確認しています…';
 const details=document.createElement('details');details.className='cover-choices';details.open=!initial;
 const summary=document.createElement('summary');summary.textContent='画像フォルダから選ぶ';
 const filter=document.createElement('input');filter.type='search';filter.placeholder='画像名で絞り込む';filter.setAttribute('aria-label',`${purpose}の画像名を絞り込む`);
 const select=document.createElement('select');select.id='cover-images';select.size=5;select.setAttribute('aria-label',`${purpose}にする画像`);
 const path=document.createElement('input');path.type='hidden';path.name='cover_path';path.value=initial||'';
 const remove=document.createElement('button');remove.type='button';remove.textContent=`${purpose}を外す`;remove.id='cover-remove';
 const count=document.createElement('p');count.className='cover-info';
 details.append(summary,filter,select,count);host.append(heading,frame,info,folder,details,remove,path);
 let all=[...new Set([...paths,...(initial?[initial]:[])])].sort(),url='',revision=0,closed=false,busy=false,invalid=false;let cancelLoad:(()=>void)|null=null;
 const setBusy=(value:boolean)=>{busy=value;onBusy(value)};
 function options(){const q=filter.value.toLocaleLowerCase(),visible=all.filter(p=>p.toLocaleLowerCase().includes(q));select.replaceChildren(...visible.map(p=>new Option(p,p,false,p===path.value)));if(!visible.includes(path.value))select.selectedIndex=-1;count.textContent=visible.length?`${visible.length}枚`:'選べる画像がありません';}
 async function preview(value:string){
  cancelLoad?.();cancelLoad=null;path.value=value;path.dispatchEvent(new Event('change',{bubbles:true}));invalid=false;const turn=++revision;img.hidden=true;img.removeAttribute('src');empty.hidden=false;empty.textContent=value?'読み込んでいます…':`${purpose}なし`;info.textContent=value;remove.disabled=!value;
  if(url){URL.revokeObjectURL(url);url=''}setBusy(Boolean(value));if(!value)return;
  try{const data=await images.read(value);if(closed||turn!==revision)return;const candidate=URL.createObjectURL(new Blob([data],{type:/\.png$/i.test(value)?'image/png':/\.gif$/i.test(value)?'image/gif':'image/jpeg'}));url=candidate;
   await new Promise<void>((resolve,reject)=>{cancelLoad=()=>reject(Error('選択変更'));img.onload=()=>{cancelLoad=null;resolve()};img.onerror=()=>{cancelLoad=null;reject(Error('画像形式を確認してください'))};img.src=candidate});
   if(closed||turn!==revision)return;img.hidden=false;empty.hidden=true;info.textContent=`${value} · ${img.naturalWidth} × ${img.naturalHeight} px`;
  }catch{if(closed||turn!==revision)return;invalid=true;empty.textContent='画像を表示できません';info.textContent=`${value} が見つからないか、読み込めません。画像フォルダを確認してください。`;
  }finally{if(!closed&&turn===revision)setBusy(false)}
 }
 select.onchange=()=>{if(select.value)preview(select.value)};filter.oninput=options;remove.onclick=()=>{filter.value='';preview('');options()};
 options();preview(initial||'');
 images.list().then(result=>{if(closed)return;all=[...new Set([...all,...result.paths])].sort();folder.textContent=result.folder|| (all.length?'ファイル内の画像':'先に編集画面で画像フォルダを選んでください');folder.title=result.folder||'';options();if(result.skipped)count.textContent+=`（一覧に表示できない画像等 ${result.skipped}件）`;}).catch(()=>{if(closed)return;folder.textContent='画像フォルダを開けません。編集画面で選び直してください。'});
 return {host,path,validate:()=>{if(busy)throw Error(`${purpose}の読み込みが終わるまでお待ちください`);if(invalid&&(!allowUnchanged||path.value!==initial))throw Error(`選んだ画像を表示できません。別の画像を選ぶか、${purpose}を外してください`);},dispose:()=>{closed=true;revision++;cancelLoad?.();cancelLoad=null;img.onload=img.onerror=null;if(url)URL.revokeObjectURL(url)}};
}
