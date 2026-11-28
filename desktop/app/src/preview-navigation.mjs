// 元原稿の段落開始位置で対応先を選ぶ。複数行段落や空行を次ページへ飛ばさない。
export function previewLocation(pages,line){
 let best=null;
 for(const [page,p] of pages.entries())for(const start of p.lines){
  if(start<=line&&(!best||start>best.line))best={page,line:start};
 }
 if(best)return best;
 for(const [page,p] of pages.entries())if(p.lines.length)return {page,line:p.lines[0]};
 return {page:0,line:0};
}
