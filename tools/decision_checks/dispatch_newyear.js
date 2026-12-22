/* The two-year experiment deliberately has its own controls. Only the HH anchor follows the main shift. */
const NewYear = (() => {
  "use strict";
  const {el,row,table,fmt,make,mapNode}=Atlas;
  const {split}=Continuity;
  const {badge,date,clock}=Board;
  const volume=x=>fmt(x,3)+" m³";
  const total=(v,k)=>v.reduce((n,x)=>n+x[k],0);
  const text=(id,s)=>{ el(id).textContent=s; };
  const names=["Reset","Continuous"];
  const offset=i=>i?split:0;
  function ledger(result) {
    const {opening,reset,continued}=result;
    const both=[reset,continued];
    const lines=Array.from({length:12},(_,i)=>[new Date(Date.UTC(2025,i,1))
      .toLocaleDateString("en-US",{month:"long",timeZone:"UTC"}),...both.map(r=>fmt(r.month_l[i]/1000,3))]);
    el("spanMonths").replaceChildren(table(["2025","Reset","Continuous"],lines,"Unmet storage · m³"));
    const ledger=[["Opening water, m³","0",fmt(total(opening,"held"),3)]];
    for (const [k,title] of [["input","Incoming"],["excluded","Excluded"],["surface","Surface"],
      ["treated","Treated"],["hauled","Hauled"],["deficit","Unmet"],["held","Closing water"]]) {
      ledger.push([title+", m³",...both.map(r=>fmt(r[k],3))]);
    }
    ledger.push(["Opening tracer, kg","0",fmt(total(opening,"residual_kg"),3)]);
    for (const [k,title] of [["input_kg","Incoming"],["treated_kg","Treated"],["hauled_kg","Hauled"],
      ["uncontained_kg","Unmet"],["residual_kg","Closing tracer"]]) {
      ledger.push([title+", kg",...both.map(r=>fmt(r[k],3))]);
    }
    for (const [k,title] of [["trips","Trips"],["prior_calls","December calls served"],
      ["duty_min","Trip minutes"],["queue_min","Bay wait, min"]]) {
      ledger.push([title,...both.map(r=>fmt(r[k]))]);
    }
    el("spanBalance").replaceChildren(table(["2025","Reset","Continuous"],ledger,"Balances and work during 2025"));
  }

  function drawPair(runs) {
    const data=runs.map((op,j)=>Array.from({length:365},(_,i)=>op.sites.reduce((value,s)=>{
      const r=s.rows[i+offset(j)];
      return value+r.sump+r.tank;
    },0)));
    const chart=el("stockLines");
    chart.replaceChildren();
    const top=Math.max(100,Math.ceil(Math.max(...data.flat())/100)*100);
    const y=v=>142-v/top*134;
    for (let i=0;i<12;i++) {
      const x=(Date.UTC(2025,i,1)-Date.UTC(2025,0,1))/86400000*3+1.5;
      chart.append(mapNode("path",{d:"M"+x+" 8v134",stroke:"#3b5656","stroke-width":1.5}));
    }
    for (const v of [0,top/2,top]) {
      chart.append(mapNode("path",{d:"M0 "+y(v)+"h1095",stroke:"#51706d","stroke-width":1}));
    }
    for (let j=0;j<2;j++) {
      chart.append(mapNode("polyline",{points:data[j].map((v,i)=>(3*i+1.5)+","+y(v)).join(" "),
        stroke:j?"#cee889":"#f9a478","stroke-width":j?2:4,"vector-effect":"non-scaling-stroke",
        fill:"none","stroke-linejoin":"round"}));
    }
    const marker=mapNode("line",{y1:1,y2:149,stroke:"white","stroke-width":1.5,
      "vector-effect":"non-scaling-stroke"});
    chart.append(marker);
    text("spanScale","0 – "+fmt(top)+" m³ · monthly grid");
    return d=>{
      for (const a of ["x1","x2"]) marker.setAttribute(a,d*3+1.5);
      text("spanDate",date("2025",d)+", 2025");
      text("spanReset","Reset · "+volume(data[0][d]));
      text("spanContinuous","Continuous · "+volume(data[1][d]));
      const range=el("spanRange");
      range.value=String(d);
      range.setAttribute("aria-valuetext",date("2025",d)+", reset "+volume(data[0][d])+
        ", continuous "+volume(data[1][d]));
      const rows=runs.flatMap((r,j)=>r.sites.map((s,k)=>{
        const day=d+offset(j), values=s.rows[day];
        const pickups=r.tickets.filter(t=>t.site===k && t.day===day);
        const list=pickups.map(t=>clock(t.pickup)+(t.since<offset(j)*24?"*":"")).join(", ");
        const figures=["inlet","sump","tank","treated","hauled","deficit"].map(key=>fmt(values[key],3));
        return [names[j],badge(k),...figures,list||"—"];
      }));
      el("spanShift").replaceChildren(table(["Calendar","Point","Inflow","Sump","Tank","Treated","Hauled","Unmet","Pickup"],
        rows,date("2025",d)+" · volumes in m³ · * marks a call received in December"));
    };
  }

  function show(series,p,r,detail) {
    const {reset,continued,opening,changes}=r;
    const {pickups,unmet}=changes;
    const card=(label,value,foot)=>row("div","",make("small",label),make("strong",value),make("small",foot));
    el("spanFigures").replaceChildren(
      card("Stored on January 1",volume(total(opening,"held")),fmt(total(opening,"residual_kg"),3)+" kg of tracer"),
      card("Reset · 2025 unmet",volume(reset.deficit_l/1000),fmt(reset.trips)+" trips"),
      card("Continuous · 2025 unmet",volume(continued.deficit_l/1000),fmt(continued.trips)+" trips"));
    const span=days=>fmt(days.count)+(days.count===1?" day":" days")+(days.count?" ("+date("2025",days.first)+
      (days.first===days.last?"":" to "+date("2025",days.last))+")":"");
    const jobs=continued.trips-reset.trips;
    const message=jobs?fmt(Math.abs(jobs))+(jobs>0?" more":" fewer")+" trips in the continuous run. ":
      "The two runs make the same number of trips. ";
    const pickupNote=pickups.count?"Pickups change on "+span(pickups)+". ":"The pickup schedules match. ";
    const stockNote=unmet.count?"At least one point’s shortfall changes on "+span(unmet)+". ":
      "Daily shortfalls match at every point. ";
    text("spanMessage",message+pickupNote+stockNote+"Volumes are compared to the litre. "+
      (p.event==="interrupted"?"Treatment is unavailable for the first three days of 2025 in both runs.":"No outage is imposed."));
    const values=opening.map((x,i)=>{
      const s=series.inputs[i];
      return [badge(i),s.station,s.thermometer?.[0]||"Off",
        ...["snow_m3","fast","slow","sump","tank","held","residual_kg"].map(k=>fmt(x[k],3))];
    });
    el("spanOpening").replaceChildren(table(["Point","Rain","Temperature","Snow","Fast","Slow","Sump",
      "Tank","Total","Tracer, kg"],values,"Midnight entering 2025 · station IDs and stored water in m³"));
    ledger(r);
    const inspect=drawPair([detail.reset,detail.continued]);
    const chart=el("stockLines");
    chart.onclick=e=>{
      const {left,width}=chart.getBoundingClientRect();
      inspect(Math.max(0,Math.min(364,Math.floor((e.clientX-left)*365/width))));
    };
    el("spanRange").oninput=e=>inspect(+e.target.value);
    for (const [id,d] of [["spanFirst",pickups.first],["spanLast",pickups.last],
      ["spanLoss",unmet.first],["spanEnd",unmet.last]]) {
      el(id).disabled=d==null;
      el(id).onclick=d==null?null:()=>inspect(d);
    }
    inspect(pickups.first??unmet.first??0);
  }

  function mount(db,place) {
    const panel=el("newYear"), output=el("spanResult");
    let selected=null, result=null, serial=0;
    function update() {
      result=null;
      output.hidden=true;
      const stamp=++serial;
      if (!selected || !panel.open) return;
      const mode=el("spanWeather").value;
      const id=selected, fleet=+el("spanFleet").value, event=el("spanEvent").value;
      const modes=Continuity.modes(db,id);
      text("spanTitle",place(db.records[id])+" · "+id);
      text("spanCommand","");
      if (!modes.includes(mode)) {
        text("spanStatus",!modes.length?
          "At least one point has no retained rain station for both years. Find another group or use Moreno Valley.":
          "No common thermometer at every point. Select All liquid to keep the same rain stations.");
        return;
      }
      text("spanStatus","Checking the full 2024 history and both 2025 schedules…");
      setTimeout(()=>{
        if (stamp!==serial || !panel.open) return;
        try {
          const series=Continuity.calendars(db,id,mode), detail={};
          const row=Continuity.pair(series,event,fleet,detail);
          show(series[0],{event},row,detail);
          const command=el("reproduce").textContent.split(" --year ")[0].replace("dispatch.py run","dispatch_continuity.py");
          text("spanCommand",command+" --mode "+mode+" --expect-method "+db.continuity+' --out "$year_out"');
          text("spanStatus","Both runs use the same 2025 weather. All 366 earlier days matched in the continuous replay.");
          result={id,mode,event,fleet,row};
          output.hidden=false;
        } catch (e) {
          text("spanStatus","Cannot compare calendars. "+e.message);
        }
      },0);
    }
    for (const id of ["spanWeather","spanEvent","spanFleet"]) el(id).onchange=update;
    panel.ontoggle=update;
    return {sync:key=>{if(key!==selected){selected=key;update();}},report:()=>result};
  }
  return {mount};
})();
