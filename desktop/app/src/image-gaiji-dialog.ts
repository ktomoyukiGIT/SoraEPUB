import {coverPicker,type CoverImages} from './cover-picker';
import {imageGaijiMarkup,imageGaijiSelection} from './image-gaiji-model.mjs';

export function requestImageGaiji(source:string,from:number,to:number,paths:string[],images:CoverImages):Promise<string|null>{
 const initial=imageGaijiSelection(source,from,to);
 return new Promise(resolve=>{
  const dialog=document.createElement('dialog');dialog.id='image-gaiji-dialog';dialog.className='dlg image-gaiji-dialog';
  const form=document.createElement('form'),heading=document.createElement('h2');heading.textContent='画像外字を挿入';
  const note=document.createElement('p');note.className='note';note.textContent='本文の1文字相当として置く画像を選びます。縦横比を保って1字の大きさに収めます。通常の挿絵は独立した図版ページです。';
  const layout=document.createElement('div');layout.className='image-gaiji-layout';const fields=document.createElement('div');
  const apply=document.createElement('button');apply.type='submit';apply.className='primary';apply.textContent=initial.selected?'選択した注記を置き換える':'挿入';
  let busy=false;const picker=coverPicker(initial.path,paths,images,value=>{busy=value;apply.disabled=value},'画像外字',false);
  function field(name:string,label:string,value:string){const l=document.createElement('label');l.className='field';const span=document.createElement('span');span.textContent=label;const input=document.createElement('input');input.name=name;input.setAttribute('aria-label',label);input.value=value;l.append(span,input);fields.append(l);return input}
  const alt=field('gaiji-alt','代替説明（必須）',initial.alt),reading=field('gaiji-reading','読み（任意）',initial.reading);
  const original=document.createElement('pre');original.className='annotation-preview';original.textContent=initial.selected;
  if(initial.selected){const label=document.createElement('p');label.textContent='置き換える注記（選択した1箇所だけ）';fields.append(label,original)}
  const caption=document.createElement('p');caption.textContent='原稿に入れる注記';const preview=document.createElement('pre');preview.className='annotation-preview';preview.id='image-gaiji-markup';
  const error=document.createElement('p');error.className='annotation-error';error.setAttribute('role','alert');
  const buttons=document.createElement('div');buttons.className='buttons';const cancel=document.createElement('button');cancel.type='button';cancel.textContent='戻る';buttons.append(cancel,apply);
  fields.append(caption,preview);layout.append(picker.host,fields);form.append(heading,note,layout,error,buttons);dialog.append(form);
  const markup=()=>imageGaijiMarkup(picker.path.value,alt.value.trim(),reading.value.trim());
  const update=()=>{try{preview.textContent=markup();error.textContent=''}catch(e){preview.textContent='';error.textContent=(e as Error).message}};
  const finish=(value:string|null)=>{picker.dispose();dialog.close();dialog.remove();resolve(value)};
  cancel.onclick=()=>finish(null);dialog.oncancel=e=>{e.preventDefault();finish(null)};
  form.oninput=form.onchange=update;
  form.onsubmit=e=>{e.preventDefault();try{if(busy)throw Error('画像の読み込みが終わるまでお待ちください');picker.validate();finish(markup())}catch(e){error.textContent=(e as Error).message}};
  document.body.append(dialog);update();dialog.showModal();alt.focus();
  heading.style.cursor='move';heading.onpointerdown=e=>{const r=dialog.getBoundingClientRect(),x=e.clientX,y=e.clientY;dialog.style.margin='0';dialog.style.left=r.left+'px';dialog.style.top=r.top+'px';heading.setPointerCapture(e.pointerId);heading.onpointermove=m=>{dialog.style.left=Math.max(0,Math.min(innerWidth-dialog.offsetWidth,r.left+m.clientX-x))+'px';dialog.style.top=Math.max(0,Math.min(innerHeight-dialog.offsetHeight,r.top+m.clientY-y))+'px'};heading.onpointerup=()=>heading.onpointermove=null};
 });
}
