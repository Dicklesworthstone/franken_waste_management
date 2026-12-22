/* A point selection owns its terrain and weather options. Run the water ledger only on complete days. */
const {el,make,mapNode,link,action,row,select,table,facts,fmt,coordinates}=Atlas;
const db=Atlas.open(), records=db.records, reference=Storm.reference(db);
window.StormStudy=reference;
const scene=await StormScene.mount(db.runtime);
const layer=DrainPanel.mount(db.physics,scene.displayEngine,showDay);
delete db.runtime;
const own=(obj,key)=>Object.hasOwn(obj,key);
const place=r=>[r.city,r.state].filter(Boolean).join(", ");
const names=Object.keys(records).sort((a,b)=>records[a].name.localeCompare(records[b].name,"en-US")||a.localeCompare(b));
const query=new Map(names.map(k=>[k,[k,records[k].name,place(records[k])].join(" ").toLocaleLowerCase("en-US")]));
const year=()=>el("year").value, length=()=>year()==="2024"?366:365;
const dateAt=i=>new Date(Date.UTC(Number(year()),0,i+1));
const dateString=(i,full=false)=>dateAt(i).toLocaleDateString("en-US",
  {timeZone:"UTC",month:"short",day:"numeric",year:full?"numeric":undefined});
const slotDate=r=>r.first==null ? "None" : dateString(Math.floor(r.first/24))+" · "+String(r.first%24).padStart(2,"0")+":00";
const distance=m=>m==null?"unknown separation":fmt(m)+" m apart";
const cubic=(v,d=1)=>v>0 && v<.5*10**(-d)?"< "+(10**(-d)).toFixed(d)+" m³":fmt(v,d)+" m³";
const money=v=>"$"+fmt(v,2);
const width=p=>(2*p.half+1)*Storm.spacing;
let params={...db.defaults}, key="", dual=false, serial=0, cases=[], index=0, day=null;
const matches=Atlas.pager(k=>{
  const r=records[k], y=year();
  return [make("b",r.name||k),make("small",k+" · "+place(r)),
    make("small",(!r.full ? r.grid==null?"No point":"Gaps in terrain" :
      !r.rain[y]?"No complete gauge":r.temp[y]?"Rain and temperature":"Rain only")+
      (peers(k).length?" · Linked":""))];
},k=>{
  selectKey(k);
  finder(false);
  el("identity").scrollIntoView({block:"start"});
});
function peers(k) { return records[k].links.filter(other=>own(records,other)); }
function linkEvidence(a,b) {
  return records[a].source==="echo"?db.links[a][b]:db.links[b][a];
}
function filter() {
  const y=year(), tokens=Atlas.terms(el("find").value);
  const state=el("state").value, program=el("program").value;
  const rows=names.filter(k=>{
    const r=records[k];
    if ((state&&r.state!==state)||(program&&r.source!==program)||!tokens.every(t=>query.get(k).includes(t))) return false;
    switch(el("support").value) {
      case "full":return r.full;
      case "ready":return r.full && r.rain[y];
      case "thermal":return r.full && r.temp[y];
      case "gauges":return r.full && r.rain[y]?.length>1;
      case "pair":return peers(k).length;
      case "markers":return r.point && r.markers?.length && StormScene.markers(r).length;
      case "missing":return r.grid==null;
      case "grey":return !r.full && r.grid!=null;
      case "gap":return !r.rain[y];
      default:return true;
    }
  });
  el("available").textContent=fmt(rows.length)+" matches · "+fmt(rows.filter(k=>records[k].full&&records[k].rain[y]).length)+
    " with a usable rain year in "+y+". Multiple records can describe one place.";
  matches.show(rows,key);
}
function finder(open) {
  el("catalog").hidden=!open;
  el("browse").setAttribute("aria-expanded",String(open));
  el("browse").textContent=open?"Close search":"Find another point";
  if (open) {filter();el("find").focus();}
}
function clearSearch() {
  for (const id of ["state","program","find","support"]) el(id).value="";
  filter();
}
function gauges(preserve=false) {
  const r=records[key], y=year(), rain=r.rain[y]||[], old=el("gauge").value;
  select(el("gauge"),rain.length?rain.map(([id],i)=>[id,i?"Second":"Nearest"]):[["","Unavailable"]],
    preserve&&rain.some(pair=>pair[0]===old)?old:rain[0]?.[0]);
  el("gauge").disabled=rain.length<2;
  const temp=r.temp[y];
  el("thermometer").textContent=temp?temp[0]+" · "+fmt(temp[1]/1000,1)+" km · "+
    fmt(db.stations[temp[0]].years[y].hourly)+" extrema with hourly flags":
    "Temperature extrema incomplete or missing within 25 km.";
  if (params.start>=length()) params.start=-1;
  select(el("start"),[[-1,"Wettest three days"],...Array.from({length:length()},(_,i)=>[i,dateString(i)])],params.start);
  el("day").max=String(length()-1);
}
function describeGauge() {
  const id=el("gauge").value, g=db.stations[id];
  const pair=records[key].rain[year()]?.find(([station])=>station===id);
  el("station").textContent=g ? g.name+" · "+id+" · "+fmt(pair[1]/1000,1)+" km · "+g.years[year()].trace+" trace days counted at zero." :
    "No complete precipitation series within 25 km.";
}
function refuseLocator(message) {
  serial++;
  key="";
  cases=[];
  el("simulation").hidden=el("identity").hidden=el("controls").hidden=el("linkEvidence").hidden=true;
  el("status").hidden=false;
  el("status").textContent="FWASTE-REF-253 · "+message;
  el("proof").textContent="";
  document.body.dataset.ready="true";
}
function selectKey(id,second="",save=true,station="") {
  if (!own(records,id)) {
    refuseLocator("Unknown locator. Choose a retained point in the catalog.");
    return;
  }
  key=id;
  const r=records[key], candidates=peers(id);
  el("identity").hidden=el("controls").hidden=false;
  dual=!!second&&candidates.includes(second);
  el("altPanel").hidden=!candidates.length;
  el("record").textContent=r.name||id;
  el("where").textContent=[key,place(r),coordinates(r.point),r.method,r.reference].filter(Boolean).join(" · ");
  const links=el("recordLinks");
  links.replaceChildren();
  if (r.source==="echo") links.append(link("facilities.html#"+encodeURIComponent(key),"EPA facility & water history ↗"));
  else {
    links.append(link("national.html#"+encodeURIComponent(key),"Program record ↗"),
      link("relief.html#"+encodeURIComponent(key),"Terrain section ↗"),
      link("facilities.html#national="+encodeURIComponent(key),"EPA leads ↗"));
  }
  if (second&&!dual) {
    links.append(make("span","FWASTE-REF-253 · Unlinked comparison. Select a direct lead.","notice"));
    save=false;
  }
  select(el("alt"),candidates.map(k=>[k,k+" · "+distance(linkEvidence(id,k).meters).replace(" apart","")]),dual?second:candidates[0]);
  day=null;
  index=0;
  gauges();
  if (station) {
    el("gauge").value=station;
    if (el("gauge").value!==station) {
      refuseLocator("Gauge unavailable. Reopen a supported comparison.");
      return;
    }
  }
  matches.mark(key);
  render(save);
}
function pairedRun(a,b,y,station,start) {
  params={...db.defaults,start};
  refreshControls();
  el("year").value=y;
  finder(false);
  selectKey(a,b,true,station);
}
const inspector=Pairs.makeInspector(db,pairedRun,()=>finder(false));
function exactRun(keys,station) {
  if (keys.length!==2||params.start<0||!Object.entries(db.defaults).every(([k,v])=>k==="start"||params[k]===v))
    return null;
  const [a,b]=keys;
  return db.pairs.years[year()].find(r=>r.a===a&&r.b===b&&r.start===params.start&&r.stations.includes(station));
}
function navigation() {
  const parts=Atlas.locationKey().split("|");
  if (parts.length>2) {
    const [a,b,y,station,start,pin]=parts;
    const r=own(db.pairs.years,y)&&db.pairs.years[y].find(x=>x.a===a&&x.b===b);
    if (parts.length===6&&pin===db.pair_pin&&r&&r.stations.includes(station)&&String(r.start)===start) {
      pairedRun(a,b,y,station,r.start);
    } else refuseLocator("Unknown or older comparison. Use Compare nationwide for this edition.");
    return;
  }
  selectKey(parts[0]||"echo:2202787",parts[1],false);
}

const controls=[
  ["geometry","half","Side of square",v=>fmt(width({half:v}))+" m"],
  ["geometry","east","East (+) / west (−)",v=>v*25+" m"],
  ["geometry","north","North (+) / south (−)",v=>v*25+" m"],
  ["geometry","divert","Exterior runoff diverted",v=>v+"%"],
  ["duration","days","Duration",v=>v+" days"],
  ["serviceControls","trucks","Daily truck slots"],
  ["serviceControls","pump","Pump · m³/day"],
  ["serviceControls","outlet","Treatment · m³/day"],
  ["serviceControls","trigger","Dispatch threshold · %"],
  ["capacity","sump","Sump · m³"],
  ["capacity","tank","Tank · m³"],
  ["capacity","load","Treatment · kg/day"],
  ["capacity","concentration","Cutoff · mg/L"],
  ["capacity","moisture","Moisture · m³/day"]
];
function knob([where,id,text,display]) {
  const [lo,hi]=db.limits[id];
  const label=make("label",text);
  label.htmlFor=id;
  const slider=make("input");
  Object.assign(slider,{type:"range",id,min:lo,max:hi,step:1,value:params[id]});
  const value=make(display?"output":"input");
  value.id=id+"Value";
  if (!display) {
    Object.assign(value,{type:"number",min:lo,max:hi,step:1,required:true,value:params[id]});
    value.setAttribute("aria-label",text+" exact value");
    value.oninput=()=>value.setCustomValidity("");
    value.onchange=()=>{
      const n=value.valueAsNumber;
      if (!Number.isInteger(n)||n<lo||n>hi) {
        value.setCustomValidity("Enter a whole number from "+lo+" to "+hi+". The model still uses "+params[id]+".");
        value.reportValidity();return;
      }
      value.setCustomValidity("");
      slider.value=String(n);
      slider.dispatchEvent(new Event("input"));
    };
  }
  el(where).append(row("div","knob",row("div","line",label,value),slider));
  slider.oninput=()=>{
    params[id]=+slider.value;
    if (!display) value.setCustomValidity("");
    value.value=display?display(params[id]):params[id];
    slider.setAttribute("aria-valuetext",String(value.value));
    render();
  };
}
function refreshControls() {
  for (const [,id,,display] of controls) {
    if (!display) el(id+"Value").setCustomValidity("");
    el(id).value=params[id];
    el(id+"Value").value=display?display(params[id]):params[id];
    el(id).setAttribute("aria-valuetext",String(el(id+"Value").value));
  }
  el("cover").value=params.cover;
  el("outage").value=params.outage;
  el("thermal").checked=params.thermal;
}
function reset() {
  params={...db.defaults};
  refreshControls();
  el("year").value="2025";
  day=null;
  index=0;
  if (key) {gauges();render();}
}

function evaluate(s,series,p) {
  const calculate=(overrides,even=false,detail=false)=>Storm.solve(series,s.site,{...p,...overrides},db.physics,even,detail);
  const run=calculate({},false,true);
  const slots=Array.from({length:7},(_,trucks)=>trucks===p.trucks?run:calculate({trucks}));
  return {...s,series,run,slots,even:calculate({},true),normal:calculate({outage:"none"})};
}
function reason(record,gauge,other) {
  if (!record.full) return record.grid==null ? "No usable coordinate. Choose a reported point." :
    "A terrain sample is missing. Choose a complete window.";
  const y=year();
  if (!record.rain[y]) return "No complete rain year within 25 km. Try the other year or a different point.";
  if (!record.rain[y].some(([id])=>id===gauge)) return "The selected rain gauge is outside the available pair. Choose a shared gauge.";
  if (params.thermal&&!record.temp[y]) return "Temperature pair unavailable. Turn off snow or select another year.";
  if (params.thermal&&other&&record.temp[y][0]!==other.temp[y]?.[0])
    return "The temperature stations differ. Use liquid-only weather for a controlled comparison.";
  return "";
}

function describePair() {
  el("compare").setAttribute("aria-pressed",String(dual));
  el("compare").textContent=dual?"Single point":"Compare points";
  el("linkEvidence").hidden=!dual;
  if (!dual) return;
  const k=el("alt").value, item=records[k], l=linkEvidence(key,k);
  const note=el("linkEvidence");
  note.className=l.registry_conflict?"notice":"callout";
  const swap=link("storm.html#"+encodeURIComponent(k+"|"+key),"Make B the primary coordinate ↗");
  swap.onclick=e=>{
    e.preventDefault();
    const gauge=el("gauge").value;
    const shared=item.rain[year()]?.some(([id])=>id===gauge);
    selectKey(k,key,true,shared?gauge:"");
  };
  note.replaceChildren(make("b","B · "+(item.name||k)+" · "+distance(l.meters)),
    make("p",k+" · "+coordinates(item.point)+" · "+l.via.join(" + ")+(l.registry_conflict?" · Conflicting registry IDs.":".")+
      " Direct lead only. The comparison uses identical weather and assumptions."),
    swap);
}
async function render(save=true) {
  if (!key) return;
  const request=++serial;
  document.body.dataset.ready="false";
  const keys=[key];
  if (dual) keys.push(el("alt").value);
  const match=exactRun(keys,el("gauge").value);
  if (save) Atlas.setKey((match?[...keys,year(),el("gauge").value,params.start,db.pair_pin]:keys).join("|"));
  describePair();
  describeGauge();
  const gauge=el("gauge").value, y=year(), base=records[key];
  if (match) el("linkEvidence").append(make("p","National comparison · "+
    y+" · gauge "+(match.stations.indexOf(gauge)+1)+" · "+gauge+" · outage fixed at "+dateString(params.start)+
    ". The URL restores this comparison. Changing a control returns to a point link."));
  el("status").hidden=true;
  el("supportNote").hidden=true;
  el("stressDate").textContent="";
  const error=reason(base,gauge);
  const altError=dual ? reason(records[keys[1]],gauge,base) : "";
  if (!base.full) {
    el("status").hidden=false;
    el("status").textContent="FWASTE-REF-253 · "+error;
    el("simulation").hidden=true;
    el("proof").textContent=JSON.stringify({study:db.pin,record:key,full:false,point:base.point},null,2);
    cases=[];
    document.body.dataset.ready="true";
    return;
  }
  const current=await Promise.all(keys.filter(k=>records[k].full).map(async k=>{
    const {field,grid}=await reference.terrain(k);
    return {key:k,record:records[k],field,grid,site:Storm.catchment(field,params)};
  }));
  if (request!==serial) return;
  el("simulation").hidden=false;
  for (const [i,s] of current.entries()) el("label"+i).textContent=(i?"B":"A")+" · "+s.key;
  scene.show(current);
  const markers=el("markers");
  markers.replaceChildren();
  for (const s of current) {
    if (!s.record.markers) continue;
    const points=StormScene.markers(s.record);
    markers.append(make("p",s.key+" · Locations from reported feature coordinates only. Ground height is for display. No hydraulic connection is assumed.","note"));
    if (points.length) markers.append(table(["Key","Feature","East m","North m","Row"],
      points.map(p=>[p.permit,p.number,fmt(p.x,1),fmt(-p.z,1),p.row]),"Feature coordinates inside the window"));
    for (const [k,issues] of Object.entries(s.record.withheld)) markers.append(make("p",k+" withheld · "+issues.join(", "),"note"));
  }
  const proof={study:db.pin,known_from:db.known_from,parents:db.pins,terrain_receipt:db.receipt,
    weather:db.noaa,model:db.model_pin,pairs:db.pair_pin,stations:{},response:db.response,terrain:{}};
  for (const s of current) {
    const sources=s.record.source==="echo" ? db.sources:db.base_sources;
    proof.terrain[s.key]={point:s.record.point,grid:s.record.grid,valid:s.grid.valid,root:s.record.source==="echo"?"storm":"relief",
      tiles:s.grid.tiles.map(tile=>[tile,sources[tile]])};
  }
  if (error||altError) {
    el("supportNote").hidden=false;
    el("supportNote").textContent="FWASTE-REF-253 · "+(error||("B · "+altError+" Its operating results are withheld."));
  }
  el("outcome").hidden=el("results").hidden=!!error;
  if (!error) {
    const series=reference.weather(key,y,params.thermal,gauge);
    for (const k of [series.station,series.thermometer].filter(Boolean)) {
      const {years,...station}=db.stations[k];
      proof.stations[k]={...station,year:y,trace:years[y].trace,hourly:years[y].hourly};
    }
    cases=current.slice(0,altError?1:2).map(s=>evaluate(s,series,params));
    if (index>=cases.length) index=0;
    const start=cases[0].run.start, stop=Math.min(length()-1,start+params.days-1);
    el("stressDate").textContent=params.outage==="none"||!params.days?"All selected services available.":
      dateString(start)+" – "+dateString(stop)+(params.start<0?" · Retrospective stress.":"")+
      (start+params.days>length()?" Stops at year end.":"");
    display();
  } else cases=[];
  el("proof").textContent=JSON.stringify(proof,null,2);
  document.body.dataset.ready="true";
}
function title(n) {return n?"B":"A";}
function compareRows() {
  const rows=[
    ["Additional contributing area",s=>fmt(s.site.upslope_m2)+" m²"],
    ["Cell area",s=>fmt(s.site.cell_m2)+" m²"],
    ["Run-on after diversion",s=>cubic(s.run.runon)],
    ["Shortfall at selected timing",s=>cubic(s.run.deficit)],
    ["First hour above storage",s=>slotDate(s.run)],
    ["Shortfall without interruption",s=>cubic(s.normal.deficit)],
    ["Shortfall with even precipitation",s=>cubic(s.even.deficit)],
    ["Peak tank before service",s=>cubic(s.run.peak)],
    ["Concentration blocks treatment",s=>fmt(s.run.blocked_hours)+" h"],
    ["Mass limit restricts treatment",s=>fmt(s.run.limited_hours)+" h"],
    ["Truck trips",s=>fmt(s.run.trips)],
    ["Service charges",s=>money(s.run.service_usd)]
  ];
  const header=cases.map((s,i)=>title(i)+" · "+s.key);
  el("cases").replaceChildren(table(["Selected cases",...header],
    rows.map(([name,get])=>[name,...cases.map(get)]),"Annual comparison"));
  el("relocation").replaceChildren(table(["Center",...header],
    ["Selected","West","East","North","South"].map((v,i)=>[v,...cases.map(s=>fmt(s.site.offsets_m2[i])+" m²")]),
    "Additional uphill area"));
}
function service() {
  const assumed=db.physics.assumptions;
  const displayRow=(r,max)=>{
    const bar=row("div","band",make("div"));
    bar.firstChild.style.width=(max>0?100*r.deficit/max:0)+"%";
    return row("div",null,make("b",cubic(r.deficit),r.first==null?"":"warn"),bar);
  };
  el("service").textContent=fmt(assumed.tanker)+" m³ per trip · $"+fmt(assumed.trip_usd)+" per trip · $"+
    fmt(assumed.treatment_usd_m3)+" per treated m³. Select a slot count to apply it to all points.";
  const max=Math.max(...cases.flatMap(s=>s.slots.map(r=>r.deficit)));
  const lines=Array.from({length:7},(_,i)=>{
    const button=action(String(i),()=>{el("trucks").value=String(i);el("trucks").dispatchEvent(new Event("input"));});
    button.setAttribute("aria-label",i+" truck slots per day");
    button.setAttribute("aria-pressed",String(i===params.trucks));
    return [button,...cases.flatMap(s=>{
      const r=s.slots[i];
      return [displayRow(r,max),fmt(r.trips),money(r.service_usd)];
    })];
  });
  const t=table(["Slots",...cases.flatMap((_,i)=>[title(i)+" shortfall","Trips","Charges"])],lines,"Dispatch alternatives");
  t.querySelectorAll("tbody tr")[params.trucks].setAttribute("data-selected","");
  el("costs").replaceChildren(t);
  el("conclusion").textContent=cases.map((s,i)=>{
    const valid=s.slots.findIndex(v=>v.first===null);
    return title(i)+" · "+(valid<0 ? "Every tested schedule leaves a shortfall." :
      "First schedule without a shortfall uses "+valid+" daily "+(valid===1?"slot.":"slots."));
  }).join(" ");
}
function annual(s) {
  const r=s.run;
  const flows=[
    ["Input",r.input,r.input_kg],["Exterior excluded",r.excluded,0],["Fast release",r.surface,0],
    ["Treated",r.treated,r.treated_kg],["Hauled",r.hauled,r.hauled_kg],
    ["Above storage",r.deficit,r.uncontained_kg],["Still held",r.held,r.residual_kg]
  ];
  el("ledger").replaceChildren(table(["Account","Water · m³","Tracer · kg"],flows.map(([name,w,m])=>[name,fmt(w,3),fmt(m,3)]),
    s.key+" · "+year()));
  el("balance").replaceChildren(facts([["Water still held",cubic(r.snow_m3,3)+" snow · "+cubic(r.fast+r.slow,3)+
    " in both routing stores · "+cubic(r.sump+r.tank,3)+" sump and tank"],
    ["Pumped internally",cubic(r.pumped,3)],["Largest daily residuals",r.error_m3.toExponential(3)+" m³ · "+r.error_kg.toExponential(3)+" kg"]]));
  el("recipe").textContent=JSON.stringify({id:s.key,year:year(),station:s.series.station,settings:params,
    assumptions:db.physics.assumptions,study:db.pin},null,2);
}
function display() {
  const s=cases[index], r=s.run;
  const summary=cases.length===1 ?
    [["Uphill area",fmt(s.site.upslope_m2)+" m²"],["Precipitation",fmt(r.rain,1)+" mm"],
      ["Tank high",cubic(r.peak)],["Shortfall",cubic(r.deficit),r.first!=null]]:
    cases.flatMap((v,i)=>[[title(i)+" · uphill area",fmt(v.site.upslope_m2)+" m²"],
      [title(i)+" · shortfall",cubic(v.run.deficit),v.run.first!=null]]);
  el("headlines").replaceChildren(...summary.map(([label,v,flag])=>
    row("div",null,make("small",label),make("strong",v,flag?"warn":""))));
  el("conditions").textContent=width(params)+" m square · "+fmt(db.physics.cover[params.cover]*100,1)+"% slow branch · "+
    fmt(params.trucks)+" truck slots/day · "+year()+(params.thermal?" with snow":" liquid only");
  compareRows();
  service();
  el("inspect").replaceChildren(...cases.map((v,i)=>{
    const b=action(title(i)+" · "+v.key,()=>{index=i;display();});
    b.setAttribute("aria-pressed",String(index===i));return b;
  }));
  el("yearNote").textContent=s.key+" · "+s.series.station+" · "+fmt(s.series.total,1)+
    " mm across "+r.days+" days. Tank and sump volumes are daily highs. Tap a day or use the slider for closing stocks.";
  annual(s);
  chart(s);
  layer.update({key:s.key,site:s.site,series:s.series,params:{...params},year:year(),date:dateString,
    pin:db.pin,model:db.model_pin});
  if (day==null) day=r.first==null ? s.series.wet : Math.floor(r.first/24);
  showDay(Math.min(day,r.days-1));
  el("first").disabled=r.first==null;
  el("peak").disabled=r.peak_day==null;
  if (el("allDays").open) dayTable();
}

let chartWidth=860;
const chartX=d=>55+(chartWidth-68)*(d+.5)/length();
function chart(s) {
  const svg=el("calendar"), days=s.run.rows;
  svg.replaceChildren();
  chartWidth=Math.max(310,Math.round(svg.clientWidth));
  const w=chartWidth, h=286, spacing=(w-68)/length();
  svg.setAttribute("viewBox","0 0 "+w+" "+h);
  const svgPath=(d,stroke,thick=1,fill="none")=>mapNode("path",{d,stroke,"stroke-width":thick,fill});
  const text=(x,y,label,anchor="start")=>mapNode("text",{x,y,"font-size":12,fill:"#36544f","text-anchor":anchor},label);
  const maxRain=Math.max(1,...days.map(d=>d.rain)), maxStock=Math.max(1,params.sump,params.tank);
  const maxDeficit=Math.max(1,...days.map(d=>d.deficit));
  const lineX=i=>chartX(i)-spacing/2;
  const a=s.run.start,b=Math.min(a+params.days,length());
  if (params.outage!=="none" && b>a) {
    svg.append(mapNode("rect",{x:lineX(a),y:10,width:lineX(b)-lineX(a),height:h-43,fill:"#ffe4aa"}));
  }
  for (let i=0;i<12;i++) {
    const x=lineX((Date.UTC(+year(),i,1)-Date.UTC(+year(),0,1))/86400000);
    svg.append(svgPath("M"+x+" 10V253","#d6e1d8"),text(x,274,"JFMAMJJASOND"[i]));
  }
  for (const [top,bottom,max,unit] of [[15,77,maxRain,"mm"],[97,182,maxStock,"m³"],[205,253,maxDeficit,"m³"]]) {
    svg.append(text(49,top+5,fmt(max,max<100?1:0),"end"),text(49,top+21,unit,"end"),
      text(49,bottom+2,"0","end"),svgPath("M54 "+bottom+"H"+(w-10),"#99b1a7"));
  }
  for (const [key,max,top,bottom,color] of [["rain",maxRain,15,77,"#3273a3"],["deficit",maxDeficit,205,253,"#b23b25"]]) {
    const path=days.map((d,i)=>d[key]>0?"M"+chartX(i)+" "+bottom+"v-"+((bottom-top)*d[key]/max):"").join("");
    if (path) svg.append(svgPath(path,color,Math.max(.85,spacing*.85)));
  }
  for (const [k,color] of [["peak","#097363"],["peak_sump","#b96b22"]]) {
    svg.append(svgPath(days.map((d,i)=>(i?"L":"M")+chartX(i)+" "+(182-85*d[k]/maxStock)).join(""),color,1.75));
  }
  const cursor=svgPath("M0 6V257","#112d30",1.6);
  cursor.id="cursor";
  svg.append(cursor);
}
function showDay(d) {
  const s=cases[index], v=s.run.rows[d];
  day=d;
  layer.day(d);
  el("day").value=d;
  el("cursor").setAttribute("transform","translate("+chartX(d)+" 0)");
  el("date").textContent=dateString(d,true);
  el("day").setAttribute("aria-valuetext",el("date").textContent);
  const vessel=(name,amount,cap,high)=>{
    const bar=row("div","vessel",make("div"));
    bar.firstChild.style.width=(cap?100*amount/cap:0)+"%";
    return row("div",null,row("div","titleline",make("b",name),make("span",cubic(amount)+" / "+fmt(cap)+" m³")),
      bar,make("small","Daily high "+cubic(high)));
  };
  const weather=[["Water equivalent",fmt(v.rain,1)+" mm"]];
  if (params.thermal) weather.push(["Temperature",fmt(s.series.temperature[d],1)+"°C"],
    ["Melt",fmt(v.melt,1)+" mm"],["Stored snow",fmt(v.snow,1)+" mm"]);
  weather.push(["Run-on",cubic(v.contact)],["To sump",cubic(v.inlet)],["Above storage",cubic(v.deficit)]);
  el("daily").replaceChildren(row("div","titleline",make("b",s.key+" · closing stocks"),
    make("span",v.outage==="none"?"No interruption":v.outage+" unavailable",v.outage==="none"?"badge":"badge warn")),
    row("div","flows",vessel("Sump",v.sump,params.sump,v.peak_sump),vessel("Tank",v.tank,params.tank,v.peak)),
    row("div","flows",facts(weather),facts([["Treated",cubic(v.treated)],["Hauled",cubic(v.hauled)],
      ["Treated tracer",fmt(v.load,3)+" kg"],["Tank tracer",v.concentration==null?"Empty":fmt(v.concentration,1)+" mg/L"]])));
}
function dayTable() {
  const s=cases[index];
  if (!s) return;
  el("dayRows").replaceChildren(table(["Date","mm","To sump","Sump","Tank","Treated","Hauled","Shortfall","kg treated","Service out"],
    s.run.rows.map(v=>[dateString(v.day),fmt(v.rain,1),...[v.inlet,v.sump,v.tank,v.treated,v.hauled,v.deficit].map(n=>fmt(n,2)),fmt(v.load,3),v.outage]),
    s.key+" · "+year()+" · water volumes in m³"));
}
el("allDays").ontoggle=()=>{if (el("allDays").open) dayTable();};
el("calendar").onclick=e=>{
  const rect=el("calendar").getBoundingClientRect();
  const pos=(e.clientX-rect.left)*chartWidth/rect.width;
  showDay(Math.min(length()-1,Math.max(0,Math.floor((pos-55)*length()/(chartWidth-68)))));
};
new ResizeObserver(()=>{
  const s=cases[index];
  if (s&&el("calendar").clientWidth>0&&Math.abs(el("calendar").clientWidth-chartWidth)>1) {
    chart(s);showDay(day);
  }
}).observe(el("calendar"));
el("day").oninput=()=>showDay(+el("day").value);
el("first").onclick=()=>showDay(Math.floor(cases[index].run.first/24));
el("peak").onclick=()=>showDay(cases[index].run.peak_day);
el("wet").onclick=()=>showDay(cases[index].series.wet);
function listOf(k) {return [...new Set(names.map(id=>records[id][k]))].sort().map(x=>[x,x.toUpperCase()]);}
select(el("state"),[["","All"],...listOf("state")]);
select(el("program"),[["","All"],...listOf("source")]);
select(el("cover"),Object.entries(db.physics.cover).map(([id,v])=>[id,id+" · "+fmt(v*100,1)+"% slow"]));
select(el("outage"),db.outages.map(k=>[k,{none:"None",all:"All services",outlet:"Treatment outlet",pump:"Pump",haul:"Truck access"}[k]]));
controls.forEach(knob);
refreshControls();
el("reset").onclick=reset;
el("browse").onclick=()=>{inspector.toggle(false);finder(el("catalog").hidden);};
el("demo").onclick=()=>{
  inspector.toggle(false);
  params={...db.defaults};refreshControls();el("year").value="2025";
  finder(false);selectKey("echo:2202787","hh:1003937");
};
el("clear").onclick=clearSearch;
el("change").onclick=()=>el("change").setAttribute("aria-expanded",String(el("inputs").classList.toggle("open")));
for (const name of ["find","state","program","support"]) el(name).oninput=filter;
el("year").onchange=()=>{
  day=null;gauges(true);
  if (!el("catalog").hidden) filter();
  render();
};
el("gauge").onchange=()=>{day=null;render();};
for (const id of ["thermal","outage","start","cover"]) el(id).onchange=()=>{
  params[id]=id==="thermal" ? el(id).checked : id==="start" ? +el(id).value : el(id).value;
  day=null;
  render();
};
el("compare").onclick=()=>{dual=!dual;index=0;render();};
el("alt").onchange=()=>{dual=true;index=0;render();};
window.addEventListener("hashchange",navigation);
el("fallback").setAttribute("role","status");
document.querySelector('a[href="#policy"]').onclick=e=>{e.preventDefault();el("policy").scrollIntoView();};
document.querySelector(".skip").onclick=e=>{e.preventDefault();inspector.toggle(false);finder(true);};
navigation();
