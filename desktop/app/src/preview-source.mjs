// Rustが作った位置対応だけを使う。文字列検索で原稿中の同じ単語を推測しない。
export function sourcePosition(spans,position,backward=false){
 if(!spans?.length)return null;
 const span=spans.find(s=>backward?s[0]<position&&position<=s[1]:s[0]<=position&&position<s[1])||spans.at(-1);
 return span[2]+(span[3]===1?Math.max(0,Math.min(position-span[0],span[1]-span[0])):0);
}
export function prepareSourceClick(doc,book,maps){
 const leaves=[];const visit=blocks=>{for(const b of blocks){if(b.blocks)visit(b.blocks);else leaves.push(b)}};for(const [i,c] of book.chapters.entries()){visit(c.blocks);for(const note of book.notes||[])if(note.chapter===i)visit(note.blocks);}
 return [...doc.querySelectorAll('p,h2,h3,h4,h5,h6,figure,hr.separator,div.page-break,div.section-start')].map((element,index)=>{element.setAttribute('data-preview-block',String(index));const b=leaves[index];return {text:b?.text??b?.content?.text,spans:maps?.[index]||[]}});
}
export function sourceClickPosition(element,hitNode,hitOffset,target,mapping){
 if(!mapping||typeof mapping.text!=='string')return null;
 const logical=mapping.text;if(logical==='')return sourcePosition(mapping.spans,0);let cursor=0,found=null,valid=true,backward=false;
 const contains=(e,n)=>!!n&&(e===n||e.contains(n));
 function walk(node,rubyStart=null){
  if(found!==null||!valid)return;
  if(node.nodeType===3){const value=node.nodeValue||'';while(logical[cursor]==='\n'&&!value.startsWith('\n'))cursor++;
   if(logical.slice(cursor,cursor+value.length)!==value){valid=false;return}
   if(node===hitNode){found=cursor+Math.max(0,Math.min(hitOffset,value.length));backward=hitOffset===value.length&&value.length>0;}cursor+=value.length;return;
  }
  if(node.nodeType!==1)return;
  if(node.matches('rt,rp')){if(contains(node,hitNode)||contains(node,target))found=rubyStart??cursor;return}
  if(node.matches('.kunten')){if(contains(node,hitNode)||contains(node,target))found=Math.max(0,cursor-(cursor>1&&logical.charCodeAt(cursor-1)>=0xdc00&&logical.charCodeAt(cursor-1)<=0xdfff?2:1));return}
  if(node.matches('.note-ref,.cross-reference,.external-link')){if(contains(node,hitNode)||contains(node,target))found=cursor;cursor+=Number(node.getAttribute('data-source-length'))||0;return}
  if(node.matches('img.gaiji,.iteration-glyph')){if(contains(node,hitNode)||contains(node,target))found=cursor;cursor+=1;return}
  if(node.localName==='ruby')rubyStart=cursor;
  for(const child of node.childNodes)walk(child,rubyStart);
 }
 walk(element);
 if(!valid||found===null)return null;
 return sourcePosition(mapping.spans,found??0,backward);
}
export function caretAtPoint(doc,x,y,element){
 let hit=null;
 if(typeof doc.caretPositionFromPoint==='function'){const p=doc.caretPositionFromPoint(x,y);if(p)hit={node:p.offsetNode,offset:p.offset}}
 if(!hit&&typeof doc.caretRangeFromPoint==='function'){const r=doc.caretRangeFromPoint(x,y);if(r)hit={node:r.startContainer,offset:r.startOffset}}
 const distance=r=>Math.max(r.left-x,0,x-r.right)**2+Math.max(r.top-y,0,y-r.bottom)**2;
 // WebKitではiframe内のcaret APIが別の位置を返す場合があるので実矩形も照合する。
 if(hit?.node.nodeType===3&&element.contains(hit.node)&&hit.node.length){const r=doc.createRange(),at=Math.min(hit.offset,hit.node.length-1);r.setStart(hit.node,at);r.setEnd(hit.node,Math.min(at+1,hit.node.length));if(distance(r.getBoundingClientRect())<1)return hit;}
 const walker=doc.createTreeWalker(element,4);let node,best=null,score=Infinity;
 while(node=walker.nextNode()){let offset=0;for(const c of node.nodeValue||''){const r=doc.createRange();r.setStart(node,offset);r.setEnd(node,offset+c.length);const rect=r.getBoundingClientRect();if(rect.width&&rect.height){const d=distance(rect);if(d<score){score=d;best={node,offset};if(d===0)return best}}offset+=c.length;}}
 return best||{node:null,offset:0};
}
export function closestSourceBlock(doc,target,x,y){
 const direct=target?.closest?.('[data-source-line]');if(direct)return direct;
 let best=null,distance=Infinity;for(const e of doc.querySelectorAll('[data-source-line]')){const r=e.getBoundingClientRect();if(!r.width||!r.height)continue;const d=Math.max(r.left-x,0,x-r.right)**2+Math.max(r.top-y,0,y-r.bottom)**2;if(d<distance){distance=d;best=e}}return best;
}
