// 画面のプレビュー/出力を接続する境界。専用アプリのinvoke実装は別途接続する。
const commands=new Map([['/api/preview','preview'],['/api/export','export']]);
function commandFor(path){if(!commands.has(path))throw new Error(`未対応の操作: ${path}`);return commands.get(path);}
export function createBrowserTransport(fetcher=globalThis.fetch){
 return async (path,payload)=>{
  commandFor(path);
  const response=await fetcher(path,{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(payload)});
  if(!response.ok)throw new Error(await response.text());
  return response;
 };
}
export function createInvokeTransport({invoke,stylesheetUrl}){
 if(typeof invoke!=='function'||typeof stylesheetUrl!=='string'||!stylesheetUrl)throw new Error('専用アプリの呼出先とCSS参照が必要です');
 return async (path,payload)=>{
  const command=commandFor(path);
  try{
   const result=await invoke(command,{input:payload});
   if(command==='preview'){
    if(typeof result?.xhtml!=='string')throw new Error('プレビューの応答形式が不正です');
    return new Response(JSON.stringify({...result,xhtml:result.xhtml.replace('../styles/book.css',stylesheetUrl)}),{headers:{'Content-Type':'application/json'}});
   }
   const data=result instanceof Uint8Array?result:Array.isArray(result)&&result.every(n=>Number.isInteger(n)&&n>=0&&n<=255)?new Uint8Array(result):null;
   if(!data)throw new Error('EPUBの応答形式が不正です');
   return new Response(data,{headers:{'Content-Type':'application/epub+zip'}});
  }catch(error){throw error instanceof Error?error:new Error(String(error));}
 };
}
