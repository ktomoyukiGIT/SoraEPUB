export function noteEdit(source,at,kind,body){
 if(!['脚注','文末注'].includes(kind)||!body.trim())throw Error('注の本文を入力してください');
 if(/［＃(?:(?:ここから|ここで)(?:脚注|文末注)|注参照：)/.test(body))throw Error('注の中に別の注は入れられません');
 let n=1;while(source.includes(`：n${String(n).padStart(3,'0')}］`))n++;
 const id=`n${String(n).padStart(3,'0')}`,ref=`［＃注参照：${id}］`,definition=`${at===source.length||!source.endsWith('\n')?'\n':''}［＃ここから${kind}：${id}］\n${body}\n［＃ここで${kind}終わり］\n`;
 return {id,ref,changes:at===source.length?[{from:at,insert:ref+definition}]:[{from:at,insert:ref},{from:source.length,insert:definition}]};
}
