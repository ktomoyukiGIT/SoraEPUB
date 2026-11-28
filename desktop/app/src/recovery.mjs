// 編集世代と保存完了を分け、古い非同期応答が現在の原稿を消さないようにする。
export function createRecovery({invoke,state,snapshot,apply,confirmReplace,notify,setBusy,clock=globalThis}) {
 let enabled=false,token='',paused=false,busy=false,running=false,again=false,lastWritten=0,idle,period;
 const report=error=>notify('作業バックアップ：保存できません',String(error));
 const schedule=()=>{clock.clearTimeout(idle);if(enabled&&!paused)idle=clock.setTimeout(()=>void flush(),2000)};
 function pause(){paused=true;clock.clearTimeout(idle)}
 function resume(){paused=false;if(state().dirty)schedule()}
 async function flush(){
  if(!enabled||paused||busy||state().blocked||!state().dirty)return;
  if(state().composing){schedule();return}
  if(running){again=true;return}
  const revision=state().revision;if(revision<=lastWritten)return;
  const current=token,payload=snapshot();running=true;notify('作業バックアップ：保存中…');
  try {const time=await invoke('recovery_save',{token:current,revision,...payload});if(current===token){lastWritten=Math.max(lastWritten,revision);if(typeof time==='number'&&time>0)notify('作業バックアップ：'+new Date(time).toLocaleTimeString('ja-JP'))}}
  catch(error){if(current===token)report(error)}
  finally{running=false;if(again||state().revision>revision){again=false;schedule()}}
 }
 async function saved(revision){
  if(!enabled)return;const current=token;
  try{await invoke('recovery_saved',{token:current,revision});if(current===token){lastWritten=Math.max(lastWritten,revision);if(!state().dirty)notify('作業バックアップ：待機');else schedule()}}catch(error){report(error)}
 }
 async function replace(){
  if(!enabled)return;const next=await invoke('recovery_begin');if(typeof next!=='string')throw Error('作業コピーの切替に失敗しました');token=next;lastWritten=0;notify('作業バックアップ：待機');
 }
 async function finish(){
  pause();if(!enabled)return;try{await invoke('recovery_finish',{token})}catch(error){resume();report(error);throw error}
 }
 async function prompt(all=false){
  if(!enabled||busy)return;
  await flush();pause();busy=true;setBusy(true);
  try{
   const id=await invoke('recovery_prompt',{all});if(typeof id!=='string')return;
   if(state().dirty&&!await confirmReplace())return;
   const result=await invoke('recovery_restore',{id});if(!result||typeof result.token!=='string'||!result.input)throw Error('復旧する内容を確認できません');
   token=result.token;lastWritten=0;await apply(result);notify('作業バックアップ：復旧しました（未保存）');
  }catch(error){report(error)}finally{busy=false;setBusy(false);resume()}
 }
 async function start(){
  busy=true;setBusy(true);
  try{
   const result=await invoke('recovery_init');
   if(!result||result.enabled!==true||typeof result.token!=='string'){notify('作業バックアップ：利用できません');return}
   enabled=true;token=result.token;notify(result.warnings?.length?'作業バックアップ：過去のコピーに問題があります':'作業バックアップ：待機',result.warnings?.join('\n'));
   period=clock.setInterval(()=>void flush(),15000);
  }catch(error){report(error)}finally{busy=false;setBusy(false)}
  if(enabled)await prompt(false);
 }
 return {start,flush,saved,replace,finish,pause,resume,prompt,changed:schedule,get busy(){return busy},get enabled(){return enabled},stop(){pause();clock.clearInterval(period)}};
}
