// プレビューには画像のバイト配列を送信しない。画像はブラウザ内で参照する。
export function previewPayload({assets, ...manuscript}) {
  return manuscript;
}

// XHTMLをHTMLのsrcdocへ渡すと、style内の &gt; はCSSとして復号されない。
// 本文のXMLエスケープは維持し、描画側が作ったスタイルだけを元のCSSへ戻す。
export function serializePreviewPage(doc) {
  const styles=[...doc.querySelectorAll('style')].map(s=>s.textContent);
  let index=0;
  return new XMLSerializer().serializeToString(doc).replace(/(<style\b[^>]*?)(?:\/>|>[\s\S]*?<\/style>)/g,(_,open)=>open+'>'+styles[index++].replace(/<\/style/gi,'<\\/style')+'</style>');
}

const sourceSelector='p,h2,h3,h4,h5,h6,figure,hr.separator,div.page-break,div.section-start';

// 原稿の明示的な改ページとEPUB章ファイルの境界だけで分ける。
// 表示領域のサイズや文字数による分割は行わない。
export function splitPreviewPages(doc, book) {
  const body=doc.querySelector('body');
  const elements=[...body.querySelectorAll(sourceSelector)];
  let index=0;
  function count(blocks){let n=0;for(const block of blocks)n+=block.blocks?count(block.blocks):1;return n;}
  for(const [i,chapter] of book.chapters.entries()){
    if(i&&elements[index])elements[index].setAttribute('data-preview-chapter-start','true');
    index+=count(chapter.blocks)+(book.notes||[]).filter(n=>n.chapter===i).reduce((sum,n)=>sum+count(n.blocks),0);
  }
  const events=[];
  function visit(node){
    if(node.nodeType!==1)return;
    if(node.matches('.redundant-page-break'))return;
    if(node.matches('.table-block')){if(node.querySelector('[data-preview-chapter-start]'))events.push({node,type:'before'});return;}
    if(node.matches('.page-break')){events.push({node,type:'explicit'});return;}
    if(node.matches('.generated-colophon'))events.push({node,type:'before'});
    if(node.matches('.illustration-page')){events.push({node,type:'before'},{node,type:'after'});return;}
    if(node.matches('.heading-chapter,.page-centered,[data-preview-chapter-start]'))events.push({node,type:'before'});
    for(const child of node.children)visit(child);
  }
  for(const child of body.children)visit(child);
  const range=doc.createRange();range.setStart(body,0);
  const fragments=[];
  let automatic=false, explicit=false;
  const meaningful=fragment=>Boolean(fragment.textContent.trim()||fragment.querySelector('img,hr.separator,p,h2,h3,h4,h5,h6'));
  for(const {node,type} of events){
    if(type==='after')range.setEndAfter(node);else range.setEndBefore(node);
    const fragment=range.cloneContents();
    const hasContent=meaningful(fragment);
    if(hasContent||(type==='explicit'&&!automatic)){
      fragments.push(fragment);
      if(type==='after')range.setStartAfter(node);else range.setStartBefore(node);
    }
    if(type==='after'){range.setStartAfter(node);automatic=true;explicit=false;}
    else if(type==='explicit'){automatic=false;explicit=true;}
    else if(hasContent){automatic=true;explicit=false;}
  }
  range.setEnd(body,body.childNodes.length);
  const tail=range.cloneContents();
  if(meaningful(tail)||explicit||!fragments.length)fragments.push(tail);
  return fragments.map((fragment,pageIndex)=>{
    const page=doc.cloneNode(false),html=doc.documentElement.cloneNode(false);
    page.append(html);
    html.append(doc.querySelector('head').cloneNode(true));
    const pageBody=body.cloneNode(false);pageBody.setAttribute('data-preview-page-index',String(pageIndex));pageBody.append(fragment);html.append(pageBody);
    if(pageBody.querySelector('.illustration-page'))pageBody.classList.add('image-document');
    if(pageBody.querySelector('.illustration-page,.generated-colophon.colophon-horizontal')){pageBody.classList.remove('vertical-rl');pageBody.classList.add('horizontal-tb');html.classList.remove('vertical-rl');html.classList.add('horizontal-tb')}
    return {doc:page,lines:[...pageBody.querySelectorAll('[data-source-line]')].map(el=>Number(el.dataset.sourceLine))};
  });
}

export function previewPageForLine(pages,line){
  for(let i=0;i<pages.length;i++)if(pages[i].lines.some(value=>value>=line))return i;
  return Math.max(0,pages.length-1);
}

// 共有注を使う編集プレビューでは、最後に押した参照へ一つの戻り先を合わせる。
// EPUBは別途、スクリプト不要の参照ごとの注として書き出す。
export function rememberNoteReturn(pages, displayed, reference) {
  if (!reference.matches('a.note-ref') || !reference.id) return;
  const target = reference.getAttribute('href')?.split('#')[1];
  if (!target) return;
  for (const doc of [...pages.map(p => p.doc), displayed]) {
    const backlink = doc.getElementById(target)?.querySelector('.note-backlinks a');
    backlink?.setAttribute('href', '#' + reference.id);
  }
}
