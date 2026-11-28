import {annotationForm,annotationSpec} from './annotation-model.mjs';
export function requestAnnotation(action:string,initial:Record<string,string>={}):Promise<any|null>{
 const config=annotationForm(action);
 return new Promise(resolve=>{
  const dialog=document.createElement('dialog');dialog.id='annotation-dialog';dialog.className='dlg annotation-dialog';
  const form=document.createElement('form'),heading=document.createElement('h2');heading.textContent=config.title;form.append(heading);
  const note=document.createElement('p');note.className='note';note.textContent=config.note||'字数を指定してください。半角・全角の数字を使えます。';form.append(note);
  const controls=new Map<string,HTMLInputElement|HTMLSelectElement>();
  for(const field of config.fields){const label=document.createElement('label');label.className='field';const text=document.createElement('span');text.textContent=field.label;const input=field.options?document.createElement('select'):document.createElement('input');input.name=field.key;input.setAttribute('aria-label',field.label);if(field.options){for(const [value,name] of field.options)input.append(new Option(name,value));}else if(field.inputmode){input.setAttribute('inputmode',field.inputmode);}input.value=String(initial[field.key]??field.value);label.append(text,input);form.append(label);controls.set(field.key,input);}
  const caption=document.createElement('p');caption.textContent='挿入する注記';const preview=document.createElement('pre');preview.className='annotation-preview';preview.setAttribute('aria-label','挿入する注記');
  const error=document.createElement('p');error.className='annotation-error';error.setAttribute('role','alert');
  const buttons=document.createElement('div');buttons.className='buttons';const cancel=document.createElement('button');cancel.type='button';cancel.textContent='戻る';const apply=document.createElement('button');apply.type='submit';apply.textContent='挿入';apply.className='primary';buttons.append(cancel,apply);form.append(caption,preview,error,buttons);dialog.append(form);
  const values=()=>Object.fromEntries([...controls].map(([k,c])=>[k,c.value]));
  const update=()=>{try{const spec=annotationSpec(action,values());preview.textContent=spec.kind==='range'?`${spec.before}\n本文\n${spec.after}`:['marker','replacement'].includes(spec.kind)?spec.before:`${spec.before}本文${spec.after||''}`;error.textContent='';apply.disabled=false;}catch(e){preview.textContent='';error.textContent=(e as Error).message;apply.disabled=true;}};
  const finish=(value:any)=>{dialog.close();dialog.remove();resolve(value)};cancel.onclick=()=>finish(null);dialog.oncancel=e=>{e.preventDefault();finish(null)};
  form.oninput=update;form.onchange=update;form.onsubmit=e=>{e.preventDefault();try{finish(annotationSpec(action,values()))}catch(e){error.textContent=(e as Error).message}};
  document.body.append(dialog);update();dialog.showModal();const first=controls.values().next().value;first?.focus();if(first instanceof HTMLInputElement)first.select();
  heading.style.cursor='move';heading.onpointerdown=e=>{const r=dialog.getBoundingClientRect(),x=e.clientX,y=e.clientY;dialog.style.margin='0';dialog.style.left=r.left+'px';dialog.style.top=r.top+'px';heading.setPointerCapture(e.pointerId);heading.onpointermove=m=>{dialog.style.left=Math.max(0,Math.min(innerWidth-dialog.offsetWidth,r.left+m.clientX-x))+'px';dialog.style.top=Math.max(0,Math.min(innerHeight-dialog.offsetHeight,r.top+m.clientY-y))+'px'};heading.onpointerup=()=>heading.onpointermove=null;};
 });
}
