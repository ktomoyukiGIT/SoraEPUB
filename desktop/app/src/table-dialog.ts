import {tableGrid,tableSelection,tableEdit} from './table-model.mjs';
export function requestTable(source:string,from:number,to:number):Promise<any|null>{
 const initial=tableSelection(source,from,to);
 return new Promise(resolve=>{
  const dialog=document.createElement('dialog');dialog.id='table-dialog';dialog.className='dlg table-dialog';
  const form=document.createElement('form'),heading=document.createElement('h2');heading.textContent='表を挿入';
  const note=document.createElement('p');note.className='note';note.textContent='セルはタブ、行は改行で区切ります。表計算ソフトからタブ区切りで貼り付けることもできます。表は縦書きの本でも横組みです。セル結合やセル内の改行は使いません。';
  const label=document.createElement('label');label.className='field';label.textContent='表の内容';
  const data=document.createElement('textarea');data.id='table-data';data.setAttribute('aria-label','表の内容');data.value=initial.data;data.rows=7;data.spellcheck=false;label.append(data);
  const check=document.createElement('label'),header=document.createElement('input');header.id='table-header';header.type='checkbox';header.checked=initial.header;check.append(header,' 先頭行を列の見出しにする');
  const count=document.createElement('p');count.className='note';count.setAttribute('aria-live','polite');
  const preview=document.createElement('div');preview.className='table-input-preview';preview.setAttribute('aria-label','入力した文字の配置');
  const error=document.createElement('p');error.className='annotation-error';error.setAttribute('role','alert');
  const buttons=document.createElement('div');buttons.className='buttons';const cancel=document.createElement('button');cancel.type='button';cancel.textContent='戻る';const apply=document.createElement('button');apply.type='submit';apply.className='primary';apply.textContent='挿入';buttons.append(cancel,apply);form.append(heading,note,label,check,count,preview,error,buttons);dialog.append(form);
  const update=()=>{preview.replaceChildren();try{const rows=tableGrid(data.value,header.checked);count.textContent=`${rows.length}行 × ${rows[0].length}列`;const table=document.createElement('table');for(const [i,row] of rows.entries()){const tr=document.createElement('tr');for(const value of row){const cell=document.createElement(header.checked&&i===0?'th':'td');cell.textContent=value;tr.append(cell)}table.append(tr)}preview.append(table);error.textContent='';apply.disabled=false;}catch(e){count.textContent='';error.textContent=(e as Error).message;apply.disabled=true;}};
  const finish=(value:any)=>{dialog.close();dialog.remove();resolve(value)};cancel.onclick=()=>finish(null);dialog.oncancel=e=>{e.preventDefault();finish(null)};
  data.onkeydown=e=>{if(e.key==='Tab'&&!e.shiftKey&&!e.metaKey&&!e.ctrlKey&&!e.altKey){e.preventDefault();data.setRangeText('\t',data.selectionStart,data.selectionEnd,'end');update()}};
  form.oninput=form.onchange=update;form.onsubmit=e=>{e.preventDefault();try{finish(tableEdit(source,from,to,data.value,header.checked))}catch(e){error.textContent=(e as Error).message}};
  document.body.append(dialog);update();dialog.showModal();data.focus();
  heading.style.cursor='move';heading.onpointerdown=e=>{const r=dialog.getBoundingClientRect(),x=e.clientX,y=e.clientY;heading.setPointerCapture(e.pointerId);dialog.style.margin='0';dialog.style.left=r.left+'px';dialog.style.top=r.top+'px';heading.onpointermove=m=>{dialog.style.left=Math.max(0,Math.min(innerWidth-dialog.offsetWidth,r.left+m.clientX-x))+'px';dialog.style.top=Math.max(0,Math.min(innerHeight-dialog.offsetHeight,r.top+m.clientY-y))+'px'};heading.onpointerup=()=>heading.onpointermove=null;};
 });
}
