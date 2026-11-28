// 本文の通常入力と注記挿入を一つの履歴で扱う。
export class EditHistory {
  constructor(limit=100){this.limit=limit;this.clear();}
  clear(){this.past=[];this.future=[];this.group=null;}
  breakGroup(){this.group=null;}
  record(before,after,kind=null,time=Date.now()){
    if(before.text===after.text)return;
    const last=this.past.at(-1);
    const grouped=kind && this.group===kind && time-this.time<750 && last && last.after.text===before.text && last.after.start===before.start && last.after.end===before.end;
    if(grouped)last.after={...after};
    else{this.past.push({before:{...before},after:{...after}});if(this.past.length>this.limit)this.past.shift();}
    this.group=kind;this.time=time;this.future=[];
  }
  undo(){const transaction=this.past.pop();if(!transaction)return null;this.future.push(transaction);this.breakGroup();return {...transaction.before};}
  redo(){const transaction=this.future.pop();if(!transaction)return null;this.past.push(transaction);this.breakGroup();return {...transaction.after};}
}
