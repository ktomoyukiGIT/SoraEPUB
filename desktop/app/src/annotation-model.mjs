// 注記の入力条件・原稿への適用。変換側の受理範囲と同じ値を用いる。
const number=(key,label,value='',min=0,max=65535,optional=false)=>({key,label,value,min,max,optional,type:'text',inputmode:'numeric'});
const scope={key:'scope',label:'付ける範囲',value:'range',options:[['range','選択した行（未選択なら現在の行）'],['line','1行だけ（行頭に指定）']]};
export function annotationForm(action){
 const first=number('first','最初の行の字下げ',2),rest=number('rest','折り返した行の字下げ',1),measure=number('measure','字詰め（空欄なら指定しない）','',1,65535,true);
 const forms={
  separator:{title:'区切り線',note:'本文の文字方向に沿う線を中央に置きます。縦書きでは縦線、横書きでは横線です。長さは本文の全角文字を目安とし、行の長さに収めます。',fields:[{key:'style',label:'線の種類',value:'実線',options:[['実線','実線'],['破線','破線'],['点線','点線']]},number('length','長さ（字）',10,1)]},
  alignment:{title:'文字揃え',note:'縦書きでは左揃えが上揃え、右揃えが下揃えです。両端揃えは折り返した行を揃え、最後の行は行頭に寄せます。字下げなどと併用するときは、別の注記で内側に指定してください。',fields:[{key:'alignment',label:'揃え方',value:'中央揃え',options:[['左揃え','左揃え（縦書き：上）'],['右揃え','右揃え（縦書き：下）'],['中央揃え','中央揃え'],['両端揃え','両端揃え']]},scope]},
  indent:{title:'字下げ',fields:[first,scope]},
  hanging:{title:'凸凹字下げ',note:'二つの値は、どちらも天（行の始まり）からの字数です。最初の行と折り返した行を別々に指定します。',fields:[first,rest,scope]},
  compound:{title:'配置を組み合わせる',note:'必要な項目だけ指定してください。字上げは行末の余白です。地付き揃えと字詰めの組合せは「地付き揃え」で指定します。',fields:[number('first','最初の行の字下げ（省略時0）','',0,65535,true),number('rest','折り返した行の字下げ（省略時は最初の行と同じ）','',0,65535,true),number('end','行末の余白（地からの字上げ）','',0,65535,true),measure,scope]},
  ground:{title:'地付き揃え',note:'まとまりを地へ寄せ、行頭を揃えます。天側は最低2字あけます。',fields:[measure,scope]},
  end:{title:'地付き・字上げ',note:'各行の末尾を揃えます。0字なら地付きになります。',fields:[number('end','地からの字上げ',0),scope]},
  measure:{title:'字詰め',fields:[number('measure','1行の字数',20,1),scope]},
  large:{title:'大きな文字',fields:[number('steps','大きさの段階',1,1,6)]},
  small:{title:'小さな文字',fields:[number('steps','小ささの段階',1,1,6)]},
  referenceTarget:{title:'参照先を置く',note:'現在行の前に、本文に表示しない参照先を置きます。IDは本の中で重複させず、半角英数字・_・-の1〜64文字で指定します。',fields:[{key:'id',label:'参照先ID',value:''}]},
  crossReference:{title:'本の中への参照',note:'参照先IDと表示文字を指定します。参照先は「参照先を置く」で作れます。表示文字は装飾やルビを含まない1行の文字です。',fields:[{key:'id',label:'参照先ID',value:''},{key:'label',label:'表示文字',value:''}]},
  externalLink:{title:'外部リンク',note:'http:// または https:// で始まるASCII表記のURLと表示文字を指定します。日本語URLは符号化した表記を使います。クリックすると既定のブラウザで開きます。',fields:[{key:'url',label:'URL',value:''},{key:'label',label:'表示文字',value:''}]},
  chapter:{title:'章・節' ,note:'階層は「第一章／第一節」のように／で区切ります。本文に章名は挿入しません。',fields:[{key:'path',label:'章・節の名前',value:''}]},
  inlineHeading:{title:'同行見出し',note:'見出しにする文字を1行の中で選択してください。',fields:[{key:'level',label:'見出しの大きさ',value:'中',options:[['大','大見出し'],['中','中見出し'],['小','小見出し']]}]},
  windowHeading:{title:'窓見出し',note:'見出しにする文字を1行の中で選択してください。本文2行分または3行分の窓の中央に配置します。',fields:[{key:'level',label:'見出しの大きさ',value:'中',options:[['大','大見出し'],['中','中見出し'],['小','小見出し']]},{key:'lines',label:'行取り',value:'2',options:[['2','2行取り'],['3','3行取り']]}]},
 };
 return forms[action];
}
function valuesFor(action,raw){
 const form=annotationForm(action);if(!form)throw Error('注記の種類を選んでください');
 const values={};for(const f of form.fields){const value=String(raw[f.key]??f.value).trim();
  if(f.options){if(!f.options.some(([v])=>v===value))throw Error(`${f.label}を選んでください`);values[f.key]=value;}
  else if(f.min!==undefined){if(!value&&f.optional){values[f.key]=null;continue}const ascii=value.replace(/[０-９]/g,c=>String.fromCharCode(c.charCodeAt(0)-0xfee0));if(!/^\d+$/.test(ascii)||Number(ascii)<f.min||Number(ascii)>f.max)throw Error(`${f.label}は${f.min}〜${f.max}の整数で指定してください`);values[f.key]=Number(ascii);}
  else {if(!value||/[\r\n［］]/.test(value))throw Error(`${f.label}を1行で入力してください`);values[f.key]=value;}
 }return values;
}
export function annotationSpec(action,raw={}){
 const v=valuesFor(action,raw);let name,end;
 switch(action){
  case 'referenceTarget':case 'crossReference':
   if(!/^[A-Za-z0-9_-]{1,64}$/.test(v.id))throw Error('参照先IDは半角英数字・_・-の1〜64文字で指定してください');
   if(action==='referenceTarget')return {kind:'marker',before:`［＃参照先：${v.id}］`};
   if(/[\x00-\x1f\x7f《》｜]/.test(v.label))throw Error('表示文字にはルビ・注記・制御文字を含めないでください');
   return {kind:'replacement',singleLine:true,before:`［＃参照（${v.id}）：${v.label}］`};
  case 'externalLink':
   if(!validExternalUrl(v.url))throw Error('HTTP(S)のASCII表記URLを指定してください（認証情報は使えません）');
   if(/[\x00-\x1f\x7f《》｜]/.test(v.label))throw Error('表示文字にはルビ・注記・制御文字を含めないでください');
   return {kind:'replacement',singleLine:true,before:`［＃外部リンク（${v.url}）：${v.label}］`};
  case 'separator':return {kind:'marker',before:`［＃区切り線、${v.style}、${v.length}字］`};
  case 'alignment':name=v.alignment;end=v.alignment;break;
  case 'indent':name=`${v.first}字下げ`;end='字下げ';break;
  case 'hanging':name=`${v.first}字下げ、折り返して${v.rest}字下げ`;end='字下げ';break;
  case 'compound':{const parts=[];if(v.first!==null)parts.push(`${v.first}字下げ`);if(v.rest!==null)parts.push(`折り返して${v.rest}字下げ`);if(v.end!==null)parts.push(`地から${v.end}字上げ`);if(v.measure!==null)parts.push(`${v.measure}字詰め`);if(!parts.length)throw Error('配置を一つ以上指定してください');if(parts.length===1){if(v.rest!==null)parts.unshift('0字下げ');else if(v.end!==null)parts.unshift('0字下げ');else if(v.measure!==null){name=parts[0];end='字詰め';break}}name=parts.join('、');end='字下げ';break;}
  case 'ground':name='地付き揃え'+(v.measure===null?'':`、${v.measure}字詰め`);end='地付き揃え';break;
  case 'end':name=v.end===0?'地付き':`地から${v.end}字上げ`;end=v.end===0?'地付き':'字上げ';break;
  case 'measure':name=`${v.measure}字詰め`;end='字詰め';break;
  case 'large':case 'small':name=`${v.steps}段階${action==='large'?'大きな文字':'小さな文字'}`;return {kind:'inline',before:`［＃${name}］`,after:`［＃${action==='large'?'大きな文字':'小さな文字'}終わり］`};
  case 'chapter':if(v.path.split('／').some(p=>!p.trim()))throw Error('章・節の名前を空にしないでください');return {kind:'marker',before:`［＃章：${v.path}］`};
  case 'inlineHeading':case 'windowHeading':name=`${action==='windowHeading'&&v.lines==='3'?'3行取り':''}${action==='inlineHeading'?'同行':'窓'}${v.level}見出し`;return {kind:'inline',singleLine:true,before:`［＃${name}］`,after:`［＃${name}終わり］`};
 }
 return v.scope==='line'?{kind:'line',before:`［＃${name}］`,after:''}:{kind:'range',before:`［＃ここから${name}］`,after:`［＃ここで${end}終わり］`};
}
export function annotationEdit(source,from,to,spec){
 if(spec.singleLine&&/[\r\n]/.test(source.slice(from,to)))throw Error('文字は1行の中で選んでください');
 if(spec.kind==='replacement')return {from,to,insert:spec.before};
 if(spec.kind==='inline')return {from,to,insert:spec.before+source.slice(from,to)+spec.after};
 if(spec.kind==='marker'){// マーカーは本文を置き換えず、現在行の前に独立行として挿入する。
  const start=from===0?0:source.lastIndexOf('\n',from-1)+1;return {from:start,to:start,insert:spec.before+(source.includes('\r\n')?'\r\n':'\n')};
 }
 const start=from===0?0:source.lastIndexOf('\n',from-1)+1;
 const last=to>from&&source[to-1]==='\n'?to-1:to;
 const stop=source.indexOf('\n',last),end=stop<0?source.length:stop;
 let body=source.slice(start,end);if(body.endsWith('\r'))body=body.slice(0,-1);
 if(spec.kind==='line'){if(body.includes('\n'))throw Error('1行だけを選んでください。複数行には範囲指定を使います');return {from:start,to:end,insert:spec.before+body+(spec.after||'')+(source[end-1]==='\r'?'\r':'')};}
 const eol=source.includes('\r\n')?'\r\n':'\n';
 return {from:start,to:end,insert:spec.before+eol+body+eol+spec.after+(source[end-1]==='\r'?'\r':'')};
}

export function validExternalUrl(value){
 if(value.length>8192||!/^https?:\/\//.test(value)||/[^\x21-\x7e]|[\\"<>`{}|^]|%(?![0-9a-fA-F]{2})/.test(value))return false;
 const authority=value.replace(/^https?:\/\//,'').split(/[/?#]/)[0];
 if(!authority||authority.includes('@'))return false;
 const tail=value.replace(/^https?:\/\//,'').slice(authority.length);if(/[\[\]]/.test(tail)||(tail.match(/#/g)||[]).length>1)return false;
 let host=authority,port;
 if(host.startsWith('[')){const m=host.match(/^\[([^\]]+)\](?::(.*))?$/);if(!m)return false;try{new URL('http://['+m[1]+']/')}catch{return false}port=m[2];}
 else{const parts=host.split(':');if(parts.length>2)return false;host=parts[0];port=parts[1];if(!host.split('.').every(p=>p.length>0&&p.length<=63&&/^[A-Za-z0-9](?:[A-Za-z0-9-]*[A-Za-z0-9])?$/.test(p)))return false;}
 return port===undefined||/^\d+$/.test(port)&&Number(port)>0&&Number(port)<=65535;
}
