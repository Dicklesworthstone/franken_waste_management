/* Evaluate the displayed intervention across overlapping anchor groups. No network, persisted scores or partial totals. */
const Regions = (() => {
  "use strict";
  const {el,row,action,make,fmt,table}=Atlas;
  const scope=state=>JSON.stringify([state.year,state.options,state.alternative]);
  const litres=v=>Math.floor(v*1000+.5);
  function comparison(db,id,state) {
    const {options:p,year,alternative}=state;
    const members=db.groups[id].members;
    const rows=members.map(k=>db.records[k]);
    if (rows.some(r=>p.gauge==="common"&&!r.common || p.gauge==="second"&&r.rain[year].length<2)) {
      return "gauge";
    }
    if (p.thermal && rows.some(r=>!r.temp[year])) return "temperature";
    const source=Fleet.prepare(db,id,year,p);
    const test=Fleet.variants(source.settings,db.rules)[alternative];
    if (!test) throw new Error("Missing fleet comparison");
    const base=Fleet.season(source,source.settings);
    const other=Fleet.season(source,test,false,alternative==="dedicated");
    const from=litres(base.deficit), to=litres(other.deficit);
    const pointChanges=base.sites.map((s,i)=>litres(other.sites[i].deficit)-litres(s.deficit));
    return {id,from,to,change:to-from,trips:other.trips-base.trips,pointChanges,
      shared:new Set(source.inputs.map(x=>x.station)).size<3,stations:source.inputs.map(x=>x.station),
      key:[...members].sort().join("|"), start:source.settings.start};
  }

  // Apply restrictions globally, in identifier order. Never select anchors by a favourable outcome.
  function sample(rows, choice) {
    if (choice==="all") return rows;
    const points=new Set(), gauges=new Set(), triples=new Set();
    return rows.filter(r=>{
      if (choice==="triples") {
        if (triples.has(r.key)) return false;
        triples.add(r.key);
        return true;
      }
      const members=r.key.split("|");
      if (members.some(k=>points.has(k))) return false;
      if (choice==="no_shared_points_or_gauges" && r.stations.some(k=>gauges.has(k))) return false;
      members.forEach(k=>points.add(k));
      r.stations.forEach(k=>gauges.add(k));
      return true;
    });
  }

  function mount(db, state, selectGroup, labels, place) {
    let serial=0, stamp="", results=[], shown=[], current=0;
    const size=12, keys=Object.keys(db.groups).sort(), panel=el("regional");
    const text=(k,v)=>{el(k).textContent=v;};
    const open=id=>{
      if (stamp!==scope(state())) throw new Error("The comparison settings changed");
      selectGroup(id);
      el("hero").scrollIntoView({block:"start"});
    };
    function draw() {
      const order=el("changeFilter").value;
      const region=el("changeState").value;
      const subsetChoice=el("overlap").value;
      const cohort=sample(results,subsetChoice).filter(v=>!region || db.records[v.id].state===region);
      const masks=v=>v.change<0 && Math.max(...v.pointChanges)>0;
      const mixed=v=>Math.min(...v.pointChanges)<0 && Math.max(...v.pointChanges)>0;
      const better=cohort.filter(x=>x.change<0).length, worse=cohort.filter(x=>x.change>0).length;
      const same=cohort.length-better-worse;
      el("batchFigures").replaceChildren(...[[better,"Less unmet"],[same,"Tied"],[worse,"More unmet"]].map(([n,k])=>
        row("div","",make("strong",fmt(n)),make("span",k))));
      const hidden=cohort.filter(masks).length;
      text("tradeoffs",fmt(cohort.length)+" groups in this selection. "+
        (better?"Of "+fmt(better)+" with lower total shortfall, "+fmt(hidden)+" leave at least one point worse off. ":"")+
        fmt(cohort.filter(mixed).length)+" have changes in opposite directions.");
      const subset=cohort.filter(v=>{
        return order==="all" || order==="better"&&v.change<0 || order==="worse"&&v.change>0 ||
          order==="masked"&&masks(v) || order==="mixed"&&mixed(v) ||
          order==="tie"&&v.change===0 || order==="lost"&&v.from===0&&v.to>0 ||
          order==="solved"&&v.from>0&&v.to===0;
      });
      const seen=new Set();
      shown=[];
      for (const v of subset) {
        seen.add(v.key);
        shown.push(v);
      }
      shown.sort((a,b)=>Math.abs(b.change)-Math.abs(a.change) || b.from-a.from || (a.id<b.id?-1:1));
      current=Math.max(0,Math.min(current,Math.max(0,Math.ceil(shown.length/size)-1)));
      const start=current*size;
      text("changeCount",!shown.length?"No groups match these filters.":fmt(start+1)+"–"+fmt(Math.min(start+size,shown.length))+
        " of "+fmt(shown.length)+" groups · "+fmt(seen.size)+" distinct triples");
      el("older").disabled=current===0;
      el("newer").disabled=start+size>=shown.length;
      const rows=shown.slice(start,start+size).map(r=>{
        const button=action(place(db.records[r.id]),()=>open(r.id));
        button.dataset.anchor=r.id;
        const station=r.shared?"Shared":"Distinct";
        const sign=x=>x>0?"+":"";
        const change=(v,tag)=>make(tag,sign(v)+fmt(v/1000,3),v>0?"warn":"");
        return [button,make("span",r.id,"mono"),station,fmt(r.from/1000,3),fmt(r.to/1000,3),
          change(r.change,"strong"),...r.pointChanges.map(v=>change(v,"span")),sign(r.trips)+fmt(r.trips)];
      });
      el("differences").replaceChildren(...(rows.length?[table(["Open group","Anchor","Gauges","Base m³",
        "Test m³","Change m³","A m³","B m³","C m³","Trips ±"],rows,
        "Largest absolute changes first. A, B and C show individual changes, rounded separately.")]:[]));
    }

    function cancel(note) {
      serial++;
      results=[];
      current=0;
      el("chartResults").hidden=true;
      el("differences").replaceChildren();
      el("scan").disabled=false;
      el("stopScan").hidden=true;
      el("progress").hidden=true;
      text("batchStatus",note);
    }
    function sync() {
      const p=state();
      const marked=scope(p);
      if (stamp!==marked) {
        cancel("Run the selected comparison to see every eligible group.");
        stamp=marked;
      }
      text("batchTitle",p.year+" · "+labels[p.options.policy]+" vs "+labels[p.alternative]);
    }
    async function run() {
      cancel("Starting the regional comparison…");
      const token=serial, selected=state(), computed=[];
      let gauge=0, temperature=0, last=performance.now();
      el("scan").disabled=true;
      el("progress").max=keys.length;
      el("progress").value=0;
      el("progress").hidden=false;
      el("stopScan").hidden=false;
      for (let i=0;i<keys.length;i++) {
        if (token!==serial) return;
        const v=comparison(db,keys[i],selected);
        if (v==="gauge") gauge++;
        else if (v==="temperature") temperature++;
        else computed.push(v);
        if (performance.now()-last>28) {
          el("progress").value=i+1;
          text("batchStatus",fmt(i+1)+" of "+fmt(keys.length)+" groups checked");
          await new Promise(done=>setTimeout(done,0));
          last=performance.now();
        }
      }
      if (token!==serial) return;
      if (stamp!==scope(state()) || gauge+temperature+computed.length!==keys.length) {
        throw new Error("Regional comparison incomplete");
      }
      results=computed;
      el("progress").hidden=true;
      el("stopScan").hidden=true;
      el("scan").disabled=false;
      text("batchStatus",fmt(results.length)+" groups compared. "+fmt(gauge)+" excluded for rain gauge choice and "+
        fmt(temperature)+" more for temperature. "+fmt(results.filter(r=>r.shared).length)+" groups use a gauge more than once.");
      el("changeState").value="";
      el("overlap").value="all";
      el("changeFilter").value="all";
      el("chartResults").hidden=false;
      draw();
    }
    el("compareAll").onclick=()=>{panel.open=true;panel.scrollIntoView({block:"start"});};
    el("scan").onclick=run;
    el("stopScan").onclick=()=>cancel("Stopped. No partial totals displayed.");
    const states=[...new Set(keys.map(k=>db.records[k].state))].sort();
    Atlas.select(el("changeState"),[["","All states"],...states.map(s=>[s,s])]);
    for (const k of ["changeState","changeFilter","overlap"]) el(k).onchange=()=>{current=0;draw();};
    el("older").onclick=()=>{current--;draw();};
    el("newer").onclick=()=>{current++;draw();};
    return {sync,results:()=>results.map(item=>({...item,stations:[...item.stations],pointChanges:[...item.pointChanges]}))};
  }
  return {mount};
})();
