/* One outage date at a time. Only identical end-of-day balances allow the rest of a run to be reused. */
const GateTiming=(()=>{
  "use strict";
  const {calendar,routes,dispatch,release,claims}=ShiftModel;
  const sum=values=>values.reduce((a,b)=>a+b,0);
  function* study(db,z,p,gate){
    const {days}=z.settings,open_days=calendar(db,p,days),lanes=routes(z,p),count=z.origins.length;
    FieldReview.guard(lanes.some(r=>r.receiver===gate),"Choose an assigned gate");
    const byOrigin=moved=>{
      const totals=Array(count).fill(0);
      lanes.forEach((r,j)=>{totals[r.origin]+=moved[j]});
      return totals;
    };
    const due=open_days.map(d=>lanes.map(r=>release(r,d,days)));
    const settings={...p},strategies={};
    delete settings.strategy;
    let completed=0;
    for(const strategy of db.shift_rules.choices.strategy){
      const frame={p:{...p,strategy},lanes,days,count,hold:0,closed:gate,lost_day:null};
      const prefix=[lanes.map(()=>0)],cancelled=[];
      for(const [index,day] of open_days.entries()){
        const moved=prefix.at(-1).slice();
        const trips=dispatch(frame,day,moved,due[index],0,p.trucks);
        cancelled.push(trips.filter(t=>lanes[t.lane].receiver===gate));
        prefix.push(moved);
        yield completed;
      }
      const open_kg=sum(prefix.at(-1)),rows=[];
      for(const [i,day] of open_days.entries()){
        frame.lost_day=day;
        const retained=prefix.at(-1).slice();
        for(const trip of cancelled[i])retained[trip.lane]-=trip.kg;
        let moved=prefix[i].slice(),rejoined=null;
        for(let j=i;j<open_days.length;j++){
          dispatch(frame,open_days[j],moved,due[j],0,p.trucks);
          if(moved.every((v,k)=>prefix[j+1][k]===v)){
            moved=prefix.at(-1);
            rejoined=open_days[j];
            break;
          }
          if((j-i)%8===7)yield completed;
        }
        rows.push({day,rejoined,cancelled_trips:cancelled[i].length,cancel_kg:sum(retained),
          rebook_kg:sum(moved),lost_kg:open_kg-sum(moved),
          rebook_by_origin_kg:byOrigin(moved),cancel_by_origin_kg:byOrigin(retained)});
        yield ++completed;
      }
      strategies[strategy]={open_kg,open_by_origin_kg:byOrigin(prefix.at(-1)),rows,
        rebook_better:rows.filter(r=>r.rebook_kg>r.cancel_kg).length,
        cancel_better:rows.filter(r=>r.cancel_kg>r.rebook_kg).length,
        above_open:rows.filter(r=>r.lost_kg<0).length};
    }
    return {gate,open_days,strategies,origins:z.origins,interruption:z.settings,settings,hold:0,...claims,
      withheld:Object.keys(z.receivers).filter(k=>z.receivers[k].excluded).sort()};
  }
  return {study};
})();
