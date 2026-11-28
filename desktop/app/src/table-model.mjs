// 表は原稿のタブ区切りを明示して挿入する。引用符や罫線から列を推定しない。
export function tableGrid(value,header=false){
 const text=String(value).replace(/\r\n/g,'\n').replace(/\n$/,'');
 if(/[\r\x00-\x08\x0b-\x1f\x7f\ufffe\uffff]/.test(text))throw Error('表の内容に使えない制御文字があります');
 const rows=text.split('\n').map(row=>row.split('\t')),columns=rows[0].length;
 if(rows.some(row=>row.length!==columns))throw Error('各行の列数をそろえてください。セルはタブで区切ります');
 if(!rows.some(row=>row.some(cell=>cell.trim())))throw Error('表の内容を入力してください');
 if(header&&(rows.length<2||!rows[0].some(cell=>cell.trim())||!rows.slice(1).some(row=>row.some(cell=>cell.trim()))))throw Error('見出し行と、空でない本文の行を用意してください');
 if(rows.some(row=>row.some(cell=>/^［＃(?:ここから|ここで)(?:表|箇条書き|番号付きリスト|キャプション)/.test(cell))))throw Error('表やリストなどの範囲をセルの中へ入れないでください');
 return rows;
}
export function tableSelection(source,from,to){
 const start=from===0?0:source.lastIndexOf('\n',from-1)+1;
 if(from===to)return {from:start,to:start,data:'項目\t内容\n例\t説明',header:true,inserting:true};
 const last=source[to-1]==='\n'?to-1:to,stop=source.indexOf('\n',last),end=stop<0?source.length:stop;
 return {from:start,to:end,data:source.slice(start,end).replace(/\r\n/g,'\n').replace(/\r$/,''),header:false,inserting:false};
}
export function tableMarkup(data,header=false,eol='\n'){
 const rows=tableGrid(data,header);return `［＃ここから表${header?'、先頭行は見出し':''}］`+eol+rows.map(row=>row.join('\t')).join(eol)+eol+'［＃ここで表終わり］';
}
export function tableEdit(source,from,to,data,header=false){
 const selection=tableSelection(source,from,to),eol=source.includes('\r\n')?'\r\n':'\n';
 return {from:selection.from,to:selection.to,insert:tableMarkup(data,header,eol)+(selection.inserting?eol:source[selection.to-1]==='\r'?'\r':'')};
}
