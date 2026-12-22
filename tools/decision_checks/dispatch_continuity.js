/* Keep one continuous queue and three continuous water balances across December 31.
   No new-year state is imputed. Verify the entire earlier prefix before comparing 2025. */
const Continuity = (() => {
  "use strict";
  const check=(pass,text)=>{if(!pass) throw new Error(text);};
  const split=366, months=[31,28,31,30,31,30,31,31,30,31,30,31];
  const litres=x=>Math.floor(x*1000+.5);
  const close=(a,b)=>Math.abs(a-b)<=Math.max(1e-7,1e-10*Math.max(Math.abs(a),Math.abs(b)));
  const fields=["snow_m3","fast","slow","sump","tank","held","residual_kg"];
  const water=["surface","excluded","treated","hauled","deficit"];
  const mass=["treated_kg","hauled_kg","uncontained_kg"];
  const flows=["input","input_kg",...water,...mass,"trips","duty_min","queue_min","road_m"];
  const sum=(array,fn=x=>x)=>array.reduce((n,x)=>n+fn(x),0);

  function modes(data,key) {
    if (!Object.hasOwn(data.groups,key)) return [];
    const rows=data.groups[key].members.map(id=>data.records[id]);
    if (rows.some(x=>!x.common)) return [];
    const same=rows.every(x=>x.temp["2024"] && x.temp["2024"][0]===x.temp["2025"]?.[0]);
    return same?["liquid","snow"]:["liquid"];
  }
  function calendars(db,key,mode) {
    check(modes(db,key).includes(mode),"Unavailable station pair");
    const prepare=y=>Fleet.prepare(db,key,y,{gauge:"common",thermal:mode==="snow",outage:"none",start:0,days:0});
    const a=prepare("2024"), b=prepare("2025");
    check(JSON.stringify(a.inputs)===JSON.stringify(b.inputs),"Changed station or geometry");
    const weather=a.weather.map((s,i)=>{
      const t=b.weather[i];
      const rain=s.rain.concat(t.rain);
      const temperature=s.temperature?s.temperature.concat(t.temperature):null;
      check(s.rain.length===split && rain.length===731 && (!temperature || temperature.length===731),
        "Incomplete two-year series");
      return {...s,rain,temperature,total:s.total+t.total};
    });
    return [a,b,{...a,days:731,weather}];
  }
  function earlier(before,whole) {
    const same=(a,b)=>a.length<=b.length && a.every((x,i)=>Object.keys(x).every(k=>x[k]===b[i][k]));
    for (const k of ["tickets","delays"]) {
      const prefix=whole[k].filter(x=>x.day<split);
      check(before[k].length===prefix.length && same(before[k],prefix),"Earlier service changed");
    }
    before.sites.forEach((x,i)=>check(x.rows.length===split && whole.sites[i].rows.length===731 &&
      same(x.rows,whole.sites[i].rows),"Earlier stocks changed"));
  }
  function year(op,prior) {
    const offset=prior?split:0;
    const out={};
    for (const k of flows) out[k]=op[k]-(prior?.[k]??0);
    for (const [k,inflow,sinks] of [["held","input",water],["residual_kg","input_kg",mass]]) {
      out[k]=op[k];
      check(close(out[inflow]+(prior?.[k]??0),op[k]+sum(sinks,s=>out[s])),"New Year balance failed");
      op.sites.forEach((site,i)=>{
        const first=prior?.sites[i];
        check(close((first?.[k]??0)+site[inflow]-(first?.[inflow]??0),
          site[k]+sum(sinks,s=>site[s]-(first?.[s]??0))),"Point balance failed");
      });
    }
    const jobs=op.tickets.filter(j=>j.day>=offset);
    check(jobs.length===out.trips && close(sum(jobs,j=>j.m3),out.hauled)
      && close(sum(jobs,j=>j.kg),out.hauled_kg),"New Year pickups differ from storage ledger");
    out.prior_calls=jobs.filter(j=>j.since<offset*24).length;
    out.deficit_l=litres(out.deficit);
    out.point_l=op.sites.map(site=>litres(sum(site.rows.slice(offset),v=>v.deficit)));
    const daily=Array.from({length:365},(_,i)=>sum(op.sites,s=>s.rows[offset+i].deficit));
    check(close(sum(daily),out.deficit),"New Year shortfall mismatch");
    out.later_l=litres(sum(daily.slice(31)));
    let d=0;
    out.month_l=months.map(n=>{
      const v=sum(daily.slice(d,d+n));
      d+=n;
      return litres(v);
    });
    return out;
  }
  function difference(reset,continuous) {
    const schedule=(op,start)=>{
      const records=Array.from({length:365},()=>[]);
      for (const j of op.tickets) if (j.day>=start) {
        records[j.day-start].push(j.site,j.pickup,litres(j.m3));
      }
      return records;
    };
    const a=schedule(reset,0), b=schedule(continuous,split);
    const changed=f=>{
      const days=a.map((_,i)=>i).filter(f);
      return {first:days[0]??null,last:days.at(-1)??null,count:days.length};
    };
    return {
      pickups:changed(i=>a[i].join("/")!==b[i].join("/")),
      unmet:changed(i=>reset.sites.some((s,j)=>
        litres(s.rows[i].deficit)!==litres(continuous.sites[j].rows[split+i].deficit)))
    };
  }
  function pair(sources,event,fleet,details) {
    check(["normal","interrupted"].includes(event) && (fleet===1||fleet===2),"Unavailable scenario");
    const [a,b,c]=sources.map((s,i)=>{
      const loss=event==="interrupted";
      const p={...s.settings,fleet,start:i===1?0:365,outage:loss?"outlet":"none",days:loss?[1,3,4][i]:0};
      check(p.start+p.days<=s.days,"New Year outage outside calendar");
      return Fleet.season(s,p,true);
    });
    earlier(a,c);
    check(b.sites.every((s,i)=>s.rows.every((r,d)=>r.outage===c.sites[i].rows[d+split].outage)),
      "Different loss of service in 2025");
    if (details) Object.assign(details,{reset:b,continued:c});
    const opening=a.sites.map(s=>Object.fromEntries(fields.map(k=>[k,s[k]])));
    return {opening,reset:year(b),continued:year(c,a),changes:difference(b,c)};
  }
  function group(db,key,mode) {
    const series=calendars(db,key,mode);
    const inputs=series[0].inputs;
    const result={gauges:inputs.map(s=>s.station),
      thermometers:mode==="snow"?inputs.map(s=>s.thermometer[0]):null};
    for (const event of ["normal","interrupted"]) {
      result[event]={one:pair(series,event,1),two:pair(series,event,2)};
    }
    return result;
  }
  return {modes,calendars,pair,group,split,litres};
})();
