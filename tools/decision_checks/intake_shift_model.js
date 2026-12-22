/* Reconstruct lanes from the current assignment. Every clock is in integer minutes after opening. */
const ShiftModel=(()=>{
  "use strict";
  const {guard}=FieldReview;
  const sum=(rows,fn)=>rows.reduce((v,r,i)=>v+fn(r,i),0);
  const times=(n,f)=>Array.from({length:n},(_,i)=>f(i));
  const release=(r,d,days)=>Math.floor(r.assigned_kg*d/days);
  const zero=()=>0;
  const keys=["trucks","payload_t","loaders","bays","hours","load_min","unload_min","speed","detour",
    "week","weekday","strategy"];
  const claims={observed_trips:false,optimal_schedule:false,gate_acceptance:false,dispatch_authorized:false};
  function calendar(db,p,days){
    const start=db.shift_rules.choices.weekday.indexOf(p.weekday);
    return times(days,i=>i+1).filter(d=>(start+d-1)%7<p.week);
  }
  function routes(z,p){
    const lanes=[];
    for(const receiver of Object.keys(z.allocation_kg).sort()){
      z.allocation_kg[receiver].forEach((assigned_kg,origin)=>{
        if(!assigned_kg)return;
        const metres=z.receivers[receiver].distance_m[origin];
        guard(Number.isSafeInteger(assigned_kg*z.settings.days) && Number.isInteger(metres) &&
          metres>=0 && metres<=z.settings.radius*1000 && !z.receivers[receiver].excluded,
          "Invalid delivery amount or lane");
        const one_way_m=Math.ceil(metres*p.detour/100);
        const drive_min=Math.ceil(60*one_way_m/(1000*p.speed));
        lanes.push({origin,receiver,assigned_kg,metres,one_way_m,drive_min,
          minimum_trips:Math.ceil(assigned_kg/(1000*p.payload_t))});
      });
    }
    return lanes;
  }
  function bounds(p,days,open,closed,lost,count,lanes){
    const {load_min:load,unload_min:tip}=p;
    const end=p.hours*60,size=p.payload_t*1000;
    const duration=r=>load+tip+2*r.drive_min;
    const origins=times(count,i=>{
      const mine=lanes.filter(r=>r.origin===i).sort((a,b)=>duration(a)-duration(b));
      const limit=end*open.length;
      let budget=limit*p.trucks,loads=0;
      for(const r of mine){
        const trips=Math.min(r.minimum_trips,Math.floor(budget/duration(r)));
        budget-=duration(r)*trips;
        loads+=trips;
      }
      const work_min=sum(mine,r=>duration(r)*r.minimum_trips);
      const possible=Math.min(loads,p.loaders*open.length*Math.floor(end/load));
      return {work_min,at_least_trucks:Math.ceil(work_min/limit),
        at_least_loaders:Math.ceil(sum(mine,r=>r.minimum_trips)*load/limit),
        upper_kg:Math.min(size*possible,sum(mine,r=>r.assigned_kg))};
    });
    const receivers={},separate_gates_kg=times(count,zero);
    for(const k of new Set(lanes.map(r=>r.receiver))){
      const group=lanes.filter(r=>r.receiver===k);
      const work=new Set(open.filter(d=>k!==closed || d!==lost));
      // At each midnight grant credit for every kg released, plus all later slots at full payload.
      function ceiling(parts,slots){
        let left=work.size,best={upper_kg:Infinity};
        for(let d=0;d<=days;d++){
          if(work.has(d))left--;
          const later_slots_kg=slots*left*p.bays*size;
          const upper_kg=sum(parts,r=>release(r,d,days))+later_slots_kg;
          if(upper_kg<best.upper_kg)best={upper_kg,after_day:d,later_slots_kg};
        }
        return best;
      }
      const separate=group.map(r=>{
        let daily_slots=0;
        for(let t=0;t+tip+r.drive_min<=end;t+=tip)if(t>=load+r.drive_min)daily_slots++;
        const out=ceiling([r],daily_slots);
        separate_gates_kg[r.origin]+=out.upper_kg;
        return {origin:r.origin,daily_slots,...out};
      });
      const width=Math.max(...separate.map(s=>s.daily_slots));
      const slots_per_bay=width*work.size, shared=ceiling(group,width);
      receivers[k]={slots_per_bay,separate,shared,open_shifts:work.size,
        assigned_kg:sum(group,r=>r.assigned_kg),
        upper_kg:Math.min(sum(separate,r=>r.upper_kg),shared.upper_kg),
        at_least_bays:slots_per_bay?Math.ceil(sum(group,r=>r.minimum_trips)/slots_per_bay):null};
    }
    const fleet_kg=sum(origins,o=>o.upper_kg);
    const gate_kg=sum(Object.values(receivers),g=>g.upper_kg);
    const mixed_kg=sum(origins,(o,i)=>Math.min(o.upper_kg,separate_gates_kg[i]));
    return {fleet_kg,gate_kg,mixed_kg,origins,receivers,separate_gates_kg,
      upper_kg:Math.min(mixed_kg,gate_kg),minimum_trips:sum(lanes,r=>r.minimum_trips)};
  }

  // Work from the earliest free truck and loader at each origin. Destinations share appointment counters.
  function dispatch(frame,day,moved,allowed,first,n,fixed=[],releaseTable=null){
    const {p,count,days,lanes,closed,lost_day}=frame;
    const {load_min:load,unload_min:tip}=p;
    const end=p.hours*60;
    const trucks=times(count,()=>times(n-first,zero));
    const loaders=times(count,()=>times(p.loaders,zero));
    const reserved=times(count,()=>times(p.loaders,()=>[]));
    const gates={};
    const pool=times(count,()=>[]);
    lanes.forEach((r,j)=>{
      if(day!==lost_day || r.receiver!==closed)pool[r.origin].push(j);
      gates[r.receiver]??=new Uint8Array(Math.ceil(end/tip)+1);
    });
    for(const v of fixed){
      const r=lanes[v.lane];
      gates[r.receiver][v.unload/tip]++;
      reserved[r.origin][v.loader-1].push(v.start);
    }
    function firstFree(list){
      let k=0;
      for(let j=1;j<list.length;j++)if(list[j]<list[k])k=j;
      return k;
    }
    function next(i){
      const truck=firstFree(trucks[i]);
      while(true){
        const loader=firstFree(loaders[i]);
        const start=Math.max(trucks[i][truck],loaders[i][loader]);
        const blocked=reserved[i][loader].find(t=>t+load>start && t<start+load);
        if(blocked===undefined)return {start,truck,loader,origin:i};
        loaders[i][loader]=blocked+load;
      }
    }
    function earlier(a,b){
      if(a.rank!==b.rank)return a.rank<b.rank;
      if(a.back!==b.back)return a.back<b.back;
      if(a.kg!==b.kg)return a.kg>b.kg;
      return a.receiver<b.receiver;
    }
    const jobs=[];
    const turns=times(count,i=>(i+day-1)%count);
    while(turns.length){
      const {origin:i,truck,loader,start}=turns.map(next).sort((a,b)=>a.start-b.start)[0];
      let choice=null;
      for(const j of pool[i]){
        const available=allowed[j]-moved[j];
        if(available===0)continue;
        const r=lanes[j],arrive=start+load+r.drive_min;
        const bins=gates[r.receiver];
        let slot=Math.ceil(arrive/tip);
        while(bins[slot]>=p.bays)slot++;
        const back=(slot+1)*tip+r.drive_min;
        if(back>end)continue;
        const kg=Math.min(available,1000*p.payload_t);
        const since=releaseTable?releaseTable[j].findIndex(v=>v>moved[j])+1:
          Math.ceil((moved[j]+1)*days/r.assigned_kg);
        const rank=p.strategy==="oldest"?since:p.strategy==="far"?-r.one_way_m:0;
        const c={rank,back,kg,receiver:r.receiver,lane:j,arrive,slot,since};
        if(!choice || earlier(c,choice))choice=c;
      }
      if(!choice){turns.splice(turns.indexOf(i),1);continue}
      const {back,kg,receiver,lane,arrive,slot,since}=choice;
      const bay=++gates[receiver][slot];
      jobs.push({lane,kg,since,truck:first+truck+1,loader:loader+1,bay,start,arrive,
        unload:slot*tip,return:back});
      trucks[i][truck]=back;
      loaders[i][loader]=start+load;
      moved[lane]+=kg;
    }
    return jobs;
  }

  function promises(frame){
    const {lanes,days,work,hold}=frame;
    const moved=lanes.map(zero);
    // Never give extra trucks material needed by a later protected appointment.
    const free=lanes.map(()=>[]),bookings=[];
    for(let d=1;d<=days;d++){
      const allowed=lanes.map(r=>release(r,d,days));
      bookings.push(work.has(d)?dispatch(frame,d,moved,allowed,0,hold):[]);
      lanes.forEach((_,j)=>free[j].push(allowed[j]-moved[j]));
    }
    for(const line of free)for(let i=days-2;i>=0;i--)line[i]=Math.min(line[i],line[i+1]);
    return {free,bookings};
  }

  function holding(lanes,count,days,fixed,history){
    return times(count,i=>{
      const sources=lanes.map((r,j)=>({r,j})).filter(t=>t.r.origin===i);
      const demand=fixed.demand_kg[i],gap=demand-fixed.quota_kg[i];
      const rows=history.map((moved,k)=>{
        const day=k+1,unassigned_to_date_kg=Math.floor(gap*day/days);
        let before_kg=0,after_kg=0,oldest_day=null;
        for(const {r,j} of sources){
          const due=release(r,day,days);
          before_kg+=due-(history[k-1]?.[j]??0);
          after_kg+=due-moved[j];
          if(due>moved[j]){
            const age=Math.ceil((moved[j]+1)*days/r.assigned_kg);
            oldest_day=Math.min(oldest_day??day,age);
          }
        }
        return {day,before_kg,after_kg,oldest_day,unassigned_to_date_kg,
          combined_before_kg:before_kg+unassigned_to_date_kg};
      });
      const peak=k=>rows.reduce((a,b)=>a[k]>=b[k]?a:b);
      const limits=[1,3,7].map(n=>{
        const kg=Math.floor(demand*n/days),over=rows.filter(r=>r.before_kg>kg);
        return {days:n,kg,first_over:over[0]?.day??null,days_over:over.length};
      });
      return {peak:peak("before_kg"),peak_with_unassigned:peak("combined_before_kg"),limits,
        kg_nights:sum(rows.slice(0,-1),r=>r.after_kg),days:rows};
    });
  }
  function schedule(db,z,settings={},day=1,closed=null,lost_day=null,hold=0,response="rebook",daysOut=null){
    const {defaults,choices}=db.shift_rules;
    const p={...defaults,...settings},days=z.settings.days;
    guard(Object.keys(p).length===keys.length && keys.every(k=>choices[k].includes(p[k])) &&
      Number.isInteger(day) && day>=1 && day<=days && (hold===0 || choices.trucks.includes(hold)) &&
      hold<p.trucks,"Invalid fleet, calendar or day");
    const open=calendar(db,p,days),work=new Set(open),lanes=routes(z,p);
    guard((closed===null && lost_day===null) || (lanes.some(r=>r.receiver===closed) && work.has(lost_day)),
      "Choose an assigned gate and an operating day");
    guard(response==="rebook" || response==="cancel" && closed!==null,"Choose a gate before cancelling loads");
    const count=z.origins.length,frame={p,count,days,lanes,work,closed:response==="cancel"?null:closed,lost_day,hold};
    const limits=bounds(p,days,open,closed,lost_day,count,lanes);
    const protect=hold?promises(frame):null;
    const planned=lanes.map(zero),extra=lanes.map(zero),shifts=[],history=[];
    const moved=response==="cancel"?lanes.map(zero):planned;
    const totals={trips:0,partial:0,new_kg:0,delivered_kg:0,drive_m:0,vehicle_min:0,gate_wait_min:0};
    let detail=null,peak_pending_kg=0,cancelled_trips=0,cancelled_kg=0;
    for(let d=1;d<=days;d++){
      const allowed=lanes.map(r=>release(r,d,days)),before=moved.slice();
      let trips=[];
      if(work.has(d) && protect){
        const {bookings,free}=protect;
        const more=dispatch(frame,d,extra,free.map(line=>line[d-1]),hold,p.trucks,bookings[d-1],free);
        trips=bookings[d-1].concat(more).sort((a,b)=>a.start-b.start);
        for(const job of trips){
          const j=job.lane;
          job.since=Math.ceil((planned[j]+1)*days/lanes[j].assigned_kg);
          planned[j]+=job.kg;
        }
      }else if(work.has(d)){
        trips=dispatch(frame,d,planned,allowed,0,p.trucks);
      }
      const cancelled=[];
      if(response==="cancel"){
        trips=trips.filter(t=>{
          if(d===lost_day && lanes[t.lane].receiver===closed){
            cancelled.push(t);
            cancelled_trips++;
            cancelled_kg+=t.kg;
            return false;
          }
          t.since=Math.ceil((moved[t.lane]+1)*days/lanes[t.lane].assigned_kg);
          moved[t.lane]+=t.kg;
          return true;
        });
      }
      history.push(moved.slice());
      const delivered_kg=sum(trips,t=>t.kg),pending_kg=sum(allowed,(v,j)=>v-moved[j]);
      const today={day:d,open:work.has(d),closed:lost_day===d?closed:null,
        trips:trips.length,partial:sum(trips,t=>Number(t.kg<1000*p.payload_t)),
        delivered_kg,pending_kg,new_kg:sum(lanes,(r,j)=>allowed[j]-release(r,d-1,days)),
        drive_m:sum(trips,t=>2*lanes[t.lane].one_way_m),
        vehicle_min:sum(trips,t=>t.return-t.start),gate_wait_min:sum(trips,t=>t.unload-t.arrive)};
      guard(allowed.every((v,j)=>moved[j]>=before[j] && v>=moved[j]) &&
        (shifts.at(-1)?.pending_kg??0)+today.new_kg===pending_kg+delivered_kg,
        "Unreleased load or lost inventory");
      for(const k of Object.keys(totals))totals[k]+=today[k];
      peak_pending_kg=Math.max(peak_pending_kg,pending_kg);
      shifts.push(today);
      if(day===d || daysOut){
        const record={day:d,trips,cancelled,by_lane:lanes.map((r,j)=>({
          assigned_to_date_kg:allowed[j],delivered_before_kg:before[j],
          delivered_today_kg:moved[j]-before[j],pending_kg:allowed[j]-moved[j]}))};
        if(day===d)detail=record;
        if(daysOut)daysOut.push(record);
      }
    }
    lanes.forEach((r,j)=>{r.delivered_kg=moved[j]});
    const fixed=z.tests[z.settings.mode],assigned_kg=fixed.moved_kg,demand_kg=fixed.cuts_kg.demand;
    const pending_kg=assigned_kg-totals.delivered_kg;
    guard(totals.delivered_kg<=limits.upper_kg && limits.upper_kg<=assigned_kg &&
      pending_kg===shifts.at(-1).pending_kg && totals.new_kg===assigned_kg && totals.delivered_kg===sum(moved,v=>v),
      "Delivery exceeds a resource bound");
    guard(sum(planned,v=>v)===totals.delivered_kg+cancelled_kg,"Lost a surviving appointment");
    const summary={...totals,cancelled_kg,cancelled_trips,demand_kg,assigned_kg,allocation_gap_kg:demand_kg-assigned_kg,pending_kg,
      total_gap_kg:demand_kg-totals.delivered_kg,unavoidable_kg:assigned_kg-limits.upper_kg,
      open_days:open.length,peak_pending_kg};
    return {settings:p,origins:z.origins,interruption:z.settings,
      withheld:Object.keys(z.receivers).filter(k=>z.receivers[k].excluded).sort(),closed,lost_day,hold,
      response,holding:holding(lanes,count,days,fixed,history),bounds:limits,summary,detail,lanes,shifts,...claims};
  }
  return {keys,claims,calendar,schedule,routes,dispatch,release};
})();
