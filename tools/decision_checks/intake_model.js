/* Exact source amounts stay on the 12-place grid through kg rounding. All prices are rounded metres. */
const IntakeModel=(()=>{
  "use strict";
  const unit=10n**12n, zero=0n, modes=["pace","reserve","peak"];
  function guard(ok,why){if(!ok) throw new Error(why)}
  function mass(text){
    if(text==null) return null;
    guard(typeof text==="string" && /^-?\d+(\.\d{1,12})?$/.test(text),"Unrecognized reported quantity");
    const [whole,fraction=""]=text.replace(/^-/,"").split(".");
    return BigInt(whole+fraction.padEnd(12,"0"))*(text.startsWith("-")?-1n:1n);
  }
  function number(n){
    const value=Number(n);
    guard(Number.isSafeInteger(value) && value>=0,"Quantity outside the integer range");
    return value;
  }
  function quantities(site,cfg){
    const rate=mass(site.annual_t), last=mass(site.balance_t), high=mass(site.peak_t);
    guard(rate>zero,"Unusable annual intake");
    const days=BigInt(cfg.days), scale=365n*unit;
    const demand=number((rate*days*BigInt(cfg.loss)*10n+scale-1n)/scale);
    const pace=number(rate*days*BigInt(cfg.surge)*10n/scale);
    const reserve=last==null?null:last<rate?0:number((last-rate)*1000n/unit);
    const peak=high==null?null:high<rate?0:number((high-rate)*1000n*days/scale);
    return {demand,limits:{pace,reserve,peak},
      amount:[pace,Math.min(pace,reserve??0),Math.min(pace,reserve??0,peak??0)]};
  }
  function split([a,b],[l,r,s],priority){
    const gaps=[Math.max(0,a-l),Math.max(0,b-r)];
    const missed=Math.max(0,gaps[0]+gaps[1]-s), moved=a+b-missed;
    const apart=Math.min(a,l+s)+Math.min(b,r+s);
    const lo=moved-Math.min(moved,b,r+s), hi=Math.min(a,l+s,moved);
    const den=BigInt(a+b), target=number((2n*BigInt(moved)*BigInt(a)+den)/(2n*den));
    const x=priority==="first"?hi:priority==="second"?lo:Math.max(lo,Math.min(hi,target));
    const cuts={demand:a+b,first:b+l+s,second:a+r+s,combined:l+r+s};
    guard(moved===Math.min(...Object.values(cuts)) && lo<=hi && apart>=moved,"Invalid joint limit");
    return {demand_kg:[a,b],pools_kg:[l,r,s],cuts_kg:cuts,moved_kg:moved,missed_kg:missed,
      apart_kg:apart,overcount_kg:apart-moved,first_range_kg:[lo,hi],quota_kg:[x,moved-x]};
  }
  function neighbors(data,ids,radius){
    const found=new Map();
    ids.forEach((id,side)=>{
      for(const [m,key] of data.neighbors[id]){
        if(m>1000*radius) break;
        if(ids.includes(key)) continue;
        if(!found.has(key)) found.set(key,[null,null]);
        found.get(key)[side]=m;
      }
    });
    return [...found].map(([id,dist])=>({id,dist,index:dist[0]==null?1:dist[1]==null?0:2}));
  }
  function allocate(quota,rows){
    const keys=Object.keys(rows).sort(), flow={}, left={}, steps=[];
    const distance=(k,i)=>rows[k].distance_m[i];
    for(const k of keys){
      flow[k]=[0,0];
      left[k]=rows[k].accepted_kg;
    }
    const order=i=>keys.filter(k=>distance(k,i)!=null).sort((a,b)=>distance(a,i)-distance(b,i));
    const orders=[order(0),order(1)];
    const difference=k=>distance(k,1)-distance(k,0);
    const shared=keys.filter(k=>distance(k,0)!=null && distance(k,1)!=null).sort((a,b)=>difference(a)-difference(b));
    let cost=0n;
    for(const [origin,goal] of quota.entries()){
      let remaining=goal;
      while(remaining){
        let receiver=orders[origin].find(k=>left[k]), replace=null;
        let price=receiver ? distance(receiver,origin) : Infinity;
        if(origin===1){
          const from=shared.find(k=>flow[k][0]), to=orders[0].find(k=>left[k]);
          if(from && to && difference(from)+distance(to,0)<price){
            receiver=from; replace=to; price=difference(from)+distance(to,0);
          }
        }
        guard(receiver && price>=0 && Number.isFinite(price),"Unreachable allocation");
        let kg=Math.min(remaining,left[replace??receiver]);
        if(replace){
          kg=Math.min(kg,flow[receiver][0]);
          flow[receiver][0]-=kg;
          flow[replace][0]+=kg;
        }
        guard(kg>0,"Empty assignment");
        remaining-=kg;
        left[replace??receiver]-=kg;
        flow[receiver][origin]+=kg;
        cost+=BigInt(kg)*BigInt(price);
        steps.push({origin,receiver,reassign_to:replace,kg,delta_m:price});
      }
    }
    let direct=0n;
    const total=[0,0];
    for(const k of keys){
      guard(flow[k][0]+flow[k][1]<=rows[k].accepted_kg,"Supply was counted twice");
      for(const i of [0,1]){
        const kg=flow[k][i];
        guard(kg>=0 && (!kg || distance(k,i)!=null),"Wrong-side assignment");
        total[i]+=kg;
        direct+=BigInt(kg)*BigInt(distance(k,i)??0);
      }
    }
    guard(direct===cost && total.every((n,i)=>n===quota[i]),"Shipment totals disagree");
    return {steps,allocation_kg:flow,kg_m:String(cost)};
  }
  function validate(data,cfg){
    guard(Object.keys(cfg).length===Object.keys(data.rules).length &&
      Object.entries(data.rules).every(([k,values])=>values.includes(cfg[k])),"Invalid intake settings");
  }
  function lost([a,b],[l,r,s]){
    return Math.max(0,Math.max(0,a-l)+Math.max(0,b-r)-s);
  }
  function compare(data,origins,settings,excluded=[]){
    validate(data,settings);
    guard(Array.isArray(origins) && [1,2].includes(origins.length) && new Set(origins).size===origins.length &&
      origins.every(k=>typeof k==="string" && Object.hasOwn(data.neighbors,k)),"Invalid origin");
    const candidates=neighbors(data,origins,settings.radius);
    guard(Array.isArray(excluded) && new Set(excluded).size===excluded.length &&
      excluded.every(k=>candidates.some(c=>c.id===k)),"Excluded receiver outside the case");
    const demand=origins.map(id=>quantities(data.sites[id],settings).demand);
    if(demand.length===1) demand.push(0);
    const pools=modes.map(()=>[0,0,0]), receivers={}, tests={};
    const mode=modes.indexOf(settings.mode);
    for(const {id,dist,index} of candidates){
      const q=quantities(data.sites[id],settings), off=excluded.includes(id);
      if(!off) pools.forEach((p,i)=>{p[index]+=q.amount[i]});
      receivers[id]={distance_m:dist,limits_kg:q.limits,excluded:off,accepted_kg:off?0:q.amount[mode]};
    }
    modes.forEach((name,i)=>{tests[name]=split(demand,pools[i],settings.priority)});
    const chosen=tests[settings.mode];
    for(const {id,index} of candidates){
      const next=pools[mode].slice();
      next[index]-=receivers[id].accepted_kg;
      receivers[id].loss_if_removed_kg=lost(demand,next)-chosen.missed_kg;
    }
    return {origins,settings,tests,receivers,...allocate(chosen.quota_kg,receivers)};
  }
  function sweep(data,params){
    const settings={...params,mode:data.defaults.mode,priority:data.defaults.priority};
    validate(data,settings);
    const amounts={}, rows=[], totals={};
    const keys=Object.keys(data.neighbors).sort();
    for(const id of keys) amounts[id]=quantities(data.sites[id],settings);
    function run(origins){
      const demand=[amounts[origins[0]].demand,amounts[origins[1]]?.demand??0];
      const sites=neighbors(data,origins,settings.radius);
      const record={origins,demand_kg:demand[0]+demand[1],receivers:sites.length};
      modes.forEach((mode,i)=>{
        const pool=[0,0,0], biggest=[0,0,0];
        for(const s of sites){
          const q=amounts[s.id].amount[i];
          pool[s.index]+=q;
          biggest[s.index]=Math.max(biggest[s.index],q);
        }
        const short=lost(demand,pool);
        const worst=Math.max(...biggest.map((n,j)=>{
          const after=pool.slice(); after[j]-=n;
          return lost(demand,after);
        }));
        const single=demand.reduce((acc,n,k)=>acc+Math.max(0,n-pool[k]-pool[2]),0);
        record[mode]=[short,short-single,worst];
      });
      rows.push(record);
    }
    for(const a of keys){
      run([a]);
      for(const [d,b] of data.neighbors[a]) if(a<b && d<=data.pair_radius_km*1000) run([a,b]);
    }
    for(const [index,group] of ["singles","pairs"].entries()){
      const cases=rows.filter(r=>r.origins.length===index+1);
      const results={count:cases.length,no_neighbor:cases.filter(r=>r.receivers===0).length};
      for(const mode of modes){
        const count=test=>cases.filter(r=>test(...r[mode])).length;
        results[mode]={covered:count(n=>!n),survives_any_one:count((n,o,w)=>!w),
          double_counted:count((n,o)=>o>0),false_fit:count((n,o)=>o>0 && n===o)};
      }
      totals[group]=results;
    }
    return {totals,rows,settings};
  }
  function historical(now,later,pct){
    if(!now || now.open!=="Y" || !(mass(now.annual_t)>0n))return null;
    const need=mass(now.annual_t)*BigInt(100+pct);
    const meets=value=>value==null?null:mass(value)*100n>=need;
    const stock=meets(now.balance_t),high=meets(now.peak_t);
    return {stock,high,reserve:stock===true,peak:stock===true && high===true,observed:meets(later?.annual_t)};
  }
  return {modes,compare,sweep,quantities,neighbors,validate,historical};
})();
