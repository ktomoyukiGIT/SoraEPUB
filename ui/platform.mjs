import {createBrowserTransport,createInvokeTransport} from './transport.mjs';

export async function createDesktopPlatform({invoke,windowApi,env=globalThis}){
 const css=await invoke('book_css');
 if(typeof css!=='string')throw new Error('書籍スタイルを取得できませんでした');
 const stylesheetUrl=env.URL.createObjectURL(new Blob([css],{type:'text/css'}));
 return {
  kind:'desktop',request:createInvokeTransport({invoke,stylesheetUrl}),
  async saveBlob(blob,name,saveAs=false){return invoke('save_file',{kind:name.endsWith('.epub')?'epub':name.endsWith('.txt')?'text':'project',data:Array.from(new Uint8Array(await blob.arrayBuffer())),...(saveAs?{saveAs:true}:{})});},
  async confirmReplaceAll(count){return invoke('confirm_replace_all',{count});},
  async acceptOpenedFile(){return invoke('accept_project');},
  async resetSavePath(){return invoke('reset_save_path');},
  async confirmReplace(kind){return invoke('confirm_replace',{kind});},
  async openFile(kind){const file=await invoke('open_file',{kind});return file?new File([new Uint8Array(file.data)],file.name):null;},
  async imageFolder(){
   const result=await invoke('image_folder');if(!result)return null;
   return {...result,files:result.files.map(file=>({path:file.path,file:{size:file.size,async arrayBuffer(){const data=await invoke('read_image',{path:file.path});return new Uint8Array(data).buffer;}}}))};
  },
  async installCloseGuard(isDirty,onError){
   let confirming=false;
   const close=async(quitting=false)=>{
    if(confirming)return;confirming=true;
    try{if(!isDirty()||await invoke('confirm_discard')){if(quitting)env.document.body.inert=true;await invoke('exit_confirmed');}else if(quitting)await invoke('cancel_quit');}catch(error){if(quitting){env.document.body.inert=false;await invoke('cancel_quit').catch(()=>{});}onError(error);}finally{confirming=false;}
   };
   await windowApi.getCurrentWindow().onCloseRequested(event=>{event.preventDefault();return close();});
   env.addEventListener('soraepub-quit-requested',()=>close(true));
  }
 };
}
export async function createPlatform(env=globalThis){
 if(env.__TAURI__?.core?.invoke)return createDesktopPlatform({invoke:env.__TAURI__.core.invoke,windowApi:env.__TAURI__.window,env});
 return {
  kind:'browser',request:createBrowserTransport(env.fetch),
  async saveBlob(blob,name){const url=env.URL.createObjectURL(blob),a=env.document.createElement('a');a.href=url;a.download=name;a.click();env.setTimeout(()=>env.URL.revokeObjectURL(url),5000);return true;},
  async confirmReplace(kind){return env.confirm(kind==='text'?'未保存の本文を置き換えますか？':'未保存の編集を置き換えますか？');},
  async installCloseGuard(){}
 };
}
