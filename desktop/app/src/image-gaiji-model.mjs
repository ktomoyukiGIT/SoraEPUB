// 画像の用途は利用者が決める。既存注記の解釈や原稿の一括変更はしない。
const invalidText=/[\u0000-\u001f\u007f-\u009f\uFFFE\uFFFF［］《》]/u;
export function imageGaijiMarkup(path,alt,reading=''){
 if(!path.split('/').every(p=>p&&p!=='.'&&p!=='..'&&/^[A-Za-z0-9_.-]+$/.test(p))||!/\.(png|jpe?g|gif)$/i.test(path))throw Error('画像は画像フォルダ内のPNG・JPEG・GIFを選んでください');
 const textValid=s=>!invalidText.test(s)&&![...s].some(c=>c.codePointAt(0)>=0xd800&&c.codePointAt(0)<=0xdfff);
 if(!alt.trim()||!textValid(alt))throw Error('代替説明を1行で入力してください。［ ］《 》や制御文字は使えません');
 if(!textValid(reading)||/[｜|]/u.test(reading))throw Error('読みを1行で入力してください。注記・ルビの区切り文字は使えません');
 const note=`※［＃画像外字（${path}）：${alt}］`;
 return reading?`｜${note}《${reading}》`:note;
}
export function imageGaijiSelection(source,from,to){
 const selected=source.slice(from,to);
 if(!selected)return {path:'',alt:'',reading:'',selected};
 // 選択した注記だけをフォームへ移す。説明の意味や寸法から用途を推定しない。
 const m=/^(?:｜)?※［＃画像外字（([^（）]+)）：([^［］\r\n]+)］(?:《([^《》\r\n]+)》)?$/u.exec(selected);
 const old=/^(?:｜)?［＃([^［］\r\n]+?)（([^、（）]+)(?:、横[0-9]+×縦[0-9]+)?）入る］(?:《([^《》\r\n]+)》)?$/u.exec(selected);
 if((!m&&!old)||source[from-1]==='｜'||source.slice(to).startsWith('《'))throw Error('置き換える画像注記を1つだけ選んでください。読みや直前の｜がある場合は、それも選択してください');
 return {path:m?m[1]:old[2],alt:m?m[2]:old[1],reading:(m?m[3]:old[3])||'',selected};
}
