// 通常検索は文字どおり、正規表現モードだけで式・置換参照を解釈する。
export function findMatches(text,query,caseSensitive=true,regex=false){
  if(!query)return [];
  const escaped=query.replace(/[.*+?^${}()|[\]\\]/g,'\\$&');
  const pattern=new RegExp(regex?query:escaped,`gu${caseSensitive?'':'i'}${regex?'m':''}`);
  return Array.from(text.matchAll(pattern),m=>({start:m.index,end:m.index+m[0].length,...(regex?{matched:m[0],captures:m.slice(1),groups:m.groups}:{} )}));
}
export function nextMatch(matches,start,end,backward=false,skipEmpty=false){
  if(!matches.length)return null;
  const candidates=skipEmpty?matches.filter(m=>!(m.start===start&&m.end===end)):matches;
  if(backward)return [...candidates].reverse().find(m=>m.end<=start)||matches.at(-1);
  return candidates.find(m=>m.start>=end)||matches[0];
}
export function replacementForMatch(text,match,replacement,regex=false){
  if(!regex)return replacement;
  const escaped=replacement.replace(/\\([nrt\\])/g,(_,c)=>({n:'\n',r:'\r',t:'\t','\\':'\\'})[c]);
  return escaped.replace(/\$\$|\$&|\$`|\$'|\$<([^>]+)>|\$(\d{1,2})/g,(token,name,number)=>{
    if(token==='$$')return '$';
    if(token==='$&')return match.matched;
    if(token==='$`')return text.slice(0,match.start);
    if(token==="$'")return text.slice(match.end);
    if(name!==undefined)return match.groups===undefined?token:(match.groups[name]??'');
    const n=Number(number),captures=match.captures||[];
    if(n>0&&n<=captures.length)return captures[n-1]??'';
    if(number.length===2&&Number(number[0])>0&&Number(number[0])<=captures.length)return (captures[Number(number[0])-1]??'')+number[1];
    return token;
  });
}
export function replaceMatches(text,matches,replacement,regex=false){
  const pieces=[];let from=0,firstLength=0;
  for(const [i,match] of matches.entries()){
    const value=replacementForMatch(text,match,replacement,regex);
    if(i===0)firstLength=value.length;
    pieces.push(text.slice(from,match.start),value);from=match.end;
  }
  pieces.push(text.slice(from));
  return {text:pieces.join(''),count:matches.length,start:matches[0]?.start??0,end:(matches[0]?.start??0)+firstLength};
}
export function utf8OffsetToIndex(text,byteOffset){
  let bytes=0,index=0;
  for(const c of text){const code=c.codePointAt(0),length=code<=0x7f?1:code<=0x7ff?2:code<=0xffff?3:4;if(bytes+length>byteOffset)return index;bytes+=length;index+=c.length;}
  return index;
}
