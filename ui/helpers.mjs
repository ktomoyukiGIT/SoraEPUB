export function decodeText(bytes, encoding = 'auto') {
  if (encoding !== 'auto') return {text:new TextDecoder(encoding,{fatal:true}).decode(bytes),encoding};
  try { return {text:new TextDecoder('utf-8',{fatal:true}).decode(bytes),encoding:'utf-8'}; }
  catch { return {text:new TextDecoder('shift-jis',{fatal:true}).decode(bytes),encoding:'shift-jis'}; }
}
export function safeImagePath(path) {
  return path.split('/').every(p=>p && p!=='.' && p!=='..' && /^[A-Za-z0-9_.-]+$/.test(p));
}
export function imageReferences(book) {
  const paths=new Set();
  function visit(blocks){for(const b of blocks){if(b.type==='illustration')paths.add(b.path);if(b.type==='section_start'&&b.image)paths.add(b.image);for(const r of (b.content?.ranges??b.ranges??[])){if(r.kind?.gaiji_image)paths.add(r.kind.gaiji_image.path);}if(b.blocks)visit(b.blocks);}}
  for(const chapter of book.chapters)visit(chapter.blocks);
  return [...paths];
}
export function lineRange(text, line) {
  const rows=text.split('\n');
  const index=Math.max(0,Math.min(Math.trunc(line),rows.length-1));
  let start=0;
  for(let i=0;i<index;i++)start+=rows[i].length+1;
  return {start,end:start+rows[index].replace(/\r$/,'').length};
}
export function previewLineIndex(lines,line){
  const index=lines.findIndex(value=>value>=line);
  return index<0?lines.length-1:index;
}
export function sectionReferences(book) {
  let index=0;const sections=[];
  function visit(blocks){for(const b of blocks){if(b.blocks){visit(b.blocks);continue;}if(b.type==='section_start')sections.push({path:b.path,index});index++;}}
  for(const chapter of book.chapters)visit(chapter.blocks);
  return sections;
}

// EPUBと同様に章ファイルごとに共通の親をまとめ、原稿上の移動先を保持する。
export function sectionTree(book) {
 let index=0; const roots=[];
 for(const chapter of book.chapters){
  const tree=[];
  function visit(blocks){for(const block of blocks){
   if(block.blocks){visit(block.blocks);continue;}
   if(block.type==='section_start'){
    let siblings=tree;
    block.path.forEach((title,depth)=>{
     let node=siblings.find(node=>node.title===title);
     if(!node){node={title,index,children:[]};siblings.push(node);}
     if(depth===block.path.length-1&&!node.explicit){node.index=index;node.explicit=true;}
     siblings=node.children;
    });
   }
   index++;
  }}
  visit(chapter.blocks);roots.push(...tree);
 }
 return roots;
}
