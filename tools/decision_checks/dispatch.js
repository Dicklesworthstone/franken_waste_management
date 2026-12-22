/* One selected group and one model revision. Do not reinterpret links when either changes. */
const {el,make,link,action,row,select,table,facts,fmt,coordinates}=Atlas;
const {code,badge,clock,date,calendar}=Board;
const db=Atlas.open(), {records,groups,rules}=db;
const sample=Object.hasOwn(groups,"hh:1000046")?"hh:1000046":Object.keys(groups)[0];
const policies=rules.options.policy;
const labels={pressure:"Fullest first",oldest:"Oldest call",nearest:"Shortest drive",dedicated:"Separate yards",
  no_haul:"No haulage",extra_truck:"One more truck",extra_slot:"One more daily load",extra_bay:"One more bay",
  both:"Extra bay and load",reserve:"Protect late slots",open:"All slots open",protected_truck:"Extra truck + reserve",
  no_outage:"No interruptions"};
const waits={closed:"Yard or fleet offline",shift:"Too late to return",quota:"Daily limit reached",
  protected:"Held for later",bay:"No bay before close",busy:"All trucks busy"};
const sum=(arr,fn)=>arr.reduce((s,v)=>s+fn(v),0);
const vol=(v,places=1)=>v>1e-9&&v<.5*10**(-places)?"<"+(10**(-places)).toFixed(places)+" m³":fmt(v,places)+" m³";
const money=v=>"$"+fmt(v);
const litre=v=>Math.floor(v*1000+.5);
const iso=(year,d)=>calendar(year,d).toISOString().slice(0,10);
const city=r=>(r.city||r.state).toLowerCase().replace(/\b\w/g,l=>l.toUpperCase());
const place=r=>city(r)+", "+r.state;
const defaults={...rules.defaults};
const changed=options=>Object.fromEntries(Object.entries(options).filter(([k,v])=>v!==defaults[k]));
const quick=["policy","fleet","bays","loads"];
let selection,source,baseline,active,options,alternative,day,annual,choices,regions,timing,newYear;
const inputs={};
const inputGroups=[
  ["Weather and interruptions",[
    ["gauge","Rain gauge",["Nearest", "Second at each point", "Same station both years"]],
    ["outage","Each point loses",["Nothing","Treatment","Pump"]],
    ["interruption","Shared outage",["None","One truck","Yard"]],
    ["days","Days affected"],["start","Outage date"],["thermal","Use snow and melt"]
  ]],
  ["Yard and travel",[
    ["shift","Shift hours"],["unload","Unload min"],["speed","Speed km/h"],["detour","Road % of direct"],
    ["trigger","Call at tank %"],["booking","Bookings",["All open","Protect late slots"]]
  ]],
  ["Water balance at every point",[
    ["cover","Surface",["Active","Covered","Capped","Mixed"]],["divert","Divert %"],["moisture","Moisture m³/day"],
    ["tank","Tank m³"],["sump","Sump m³"],["pump","Pump m³/day"]
  ]],
  ["Local treatment at every point",[
    ["outlet","Treat m³/day"],["load","Tracer kg/day"],["concentration","Tracer mg/L"]
  ]]
];

function fields() {
  for (const [title,controls] of inputGroups) {
    const grid=make("div",null,"grid");
    const section=row("fieldset","",make("legend",title),grid);
    for (const [k,description,caption] of controls) {
      const control=make(caption||k==="start"?"select":"input");
      inputs[k]=control;
      control.id="set-"+k;
      const label=make("label",description);
      if (caption) select(control,rules.options[k].map((v,i)=>[v,caption[i]]));
      else if (k==="thermal") {control.type="checkbox";label.className="check";}
      else if (k!=="start") {
        const [a,b]=rules.bounds[k];
        control.type="number";
        control.min=a; control.max=b; control.step=1; control.required=true;
        control.title=a+" to "+b;
      }
      if (k==="thermal") label.prepend(control);
      else label.append(control);
      grid.append(label);
    }
    el("assumptionList").append(section);
  }
  for (const k of quick) {
    const control=el(k);
    if (k==="policy") select(control,policies.map(v=>[v,labels[v]]));
    else {
      const [low,high]=rules.bounds[k];
      select(control,Array.from({length:high-low+1},(_,i)=>[i+low,i+low]));
    }
  }
}

function syncControls() {
  for (const k of quick) el(k).value=options[k];
  el("year").value=source.year;
  const dates=Array.from({length:source.days},(_,d)=>[d,date(source.year,d)]);
  select(inputs.start,[[-1,"Wettest 3 days"],...dates],options.start);
  for (const [k,node] of Object.entries(inputs)) {
    if (k==="thermal") node.checked=options.thermal;
    else node.value=options[k];
  }
  el("calendar").min=iso(source.year,0);
  el("calendar").max=iso(source.year,source.days-1);
  el("cursor").max=source.days-1;
  el("feedback").textContent="";
}

function readControls() {
  const next={...options};
  for (const [k,node] of Object.entries(inputs)) {
    if (!node.checkValidity()) {node.reportValidity();return null;}
    next[k]=k==="thermal"?node.checked:k in rules.bounds?Number(node.value):node.value;
  }
  return next;
}

function groupFilter() {
  const terms=Atlas.terms(el("find").value), region=el("region").value;
  const filter=el("support").value, y=source.year;
  const keys=Object.keys(records).filter(k=>{
    const r=records[k];
    if ((region&&region!==r.state)||!terms.every(t=>[r.name,r.city,r.state,k].join(" ").toLowerCase().includes(t))) return false;
    if (filter==="all") return true;
    if (filter==="omitted") return !Object.hasOwn(groups,k);
    if (!Object.hasOwn(groups,k)) return false;
    const rows=groups[k].members.map(id=>records[id]);
    if (filter==="shared") return new Set(rows.map(s=>s.rain[y][0][0])).size<3;
    return rows.every(s=>filter==="ready"||filter==="common"&&s.common||
      filter==="second"&&s.rain[y].length>=2||filter==="thermal"&&s.temp[y]);
  });
  matches.show(keys,selection);
  el("unavailable").hidden=keys.length>0;
  el("unavailable").textContent=keys.length?"":"No matching anchors. Clear the search or change coverage.";
  el("exclusions").textContent="Of "+fmt(db.summary.anchors)+" records, "+fmt(db.summary.missing_terrain)+
    " lack terrain, "+fmt(db.summary.missing_rain)+" lack complete rain for both years and "+
    fmt(db.summary.no_pair)+" have no eligible pair. Filters for temperature and alternate gauges use "+y+".";
}
const omission={missing_terrain:"Incomplete terrain",missing_rain:"Missing a rain year",no_pair:"No eligible pair"};
const matches=Atlas.pager(k=>[make("b",place(records[k])+" · "+k),make("small",
  (records[k].name||"")+" · "+(omission[records[k].status]||"Three points"))],k=>{
  if (!Object.hasOwn(groups,k)) {
    const note=el("unavailable");
    note.hidden=false;
    note.replaceChildren(k+" · "+omission[records[k].status]+". This record cannot anchor a run. ",
      link("storm.html#"+encodeURIComponent(k),"Inspect it in Storm operations"));
    return;
  }
  if (tryRun(k,source.year,options,alternative)) {
    el("finder").hidden=true;
    el("hero").scrollIntoView({block:"start"});
  } else {
    el("unavailable").hidden=false;
    el("unavailable").textContent=el("feedback").textContent;
  }
});

function groupInfo() {
  const {year:y,inputs}=source, rows=inputs.map(s=>records[s.id]), p=source.settings;
  el("place").textContent=place(rows[0]);
  el("which").textContent=selection+" · "+y;
  Board.map(rows);
  el("mapNote").textContent="Reported points, north up. Lines show relative position. A hypothetical yard adds a 5 km spur.";
  const gauges=new Set(inputs.map(s=>s.station)).size;
  el("markerWarning").textContent=[fmt(db.summary.groups)+" overlapping groups",
    fmt(db.summary.distinct_sets)+" distinct triples",gauges+" distinct rain gauge"+(gauges===1?"":"s")+" in this run",
    p.thermal?"Snow and melt":"Liquid only",p.days&&[p.outage,p.interruption].some(k=>k!=="none")?
    "Interruption from "+date(y,p.start)+" for "+p.days+" days"+(options.start===-1?" · retrospective storm":""):
    "No interruption"].join("  /  ");
  const cards=el("locations");
  cards.replaceChildren();
  inputs.forEach((s,i)=>{
    const r=rows[i];
    const head=row("div","line",badge(i),make("h3",place(r)));
    cards.append(row("div","location",head,make("p",r.name,"note name"),make("strong",null),
      row("div","strip",make("i")),make("small",null),
      row("div","titleline",make("span",fmt(s.road_m/1000,1)+" km · "+s.drive_min+" min each way","note"),
        link("storm.html#"+encodeURIComponent(s.id),"Terrain ↗"))));
  });
  el("origin").replaceChildren(table(["Point","HH report","Location","Rain gauge","Other retained gauge",
    "Temperature","Annual depth","Direct","Estimated leg","Upslope"],inputs.map((s,i)=>{
    const r=rows[i],other=r.rain[y].find(([k])=>k!==s.station);
    return [badge(i),link("national.html#"+encodeURIComponent(s.id),s.id),coordinates(r.point),
      s.station+" · "+fmt(s.gauge_m)+" m",other?other[0]+" · "+fmt(other[1])+" m":"None",
      s.thermometer?s.thermometer.join(" · ")+" m":"Off",fmt(source.weather[i].total,1)+" mm",fmt(s.radial_m)+" m",
      fmt(s.road_m)+" m",fmt(s.cell.upslope_m2)+" m²"];
  }),"NOAA observations and USGS terrain for each 50,625 m² square"),
  make("p","HH points must have complete terrain and two full years of precipitation. Choose the first two compatible neighbours within 60 km in distance and ID order. Every pair needs at least 3 km separation and no common direct ECHO link. The grouped points can belong to unrelated organizations.","note"));
  el("proof").textContent=JSON.stringify({dispatch:db.pin,storm:db.storm_pin,terrain:db.relief_pin,
    model:db.model,timing:db.timing,continuity:db.continuity,known_from:db.known_from,solver:db.response.solver,
    settings:source.settings,assumptions:rules.assumptions},null,2);
  const address=location.pathname.split("/").at(-2);
  const where=address==="current"&&el("edition").textContent==="CURRENT"?"data/atlas/current":"$atlas_dir";
  el("reproduce").textContent=(where==="$atlas_dir"?"# Set atlas_dir to this page’s directory.\n":"")+
    'python3 -I -B tools/decision_checks/dispatch.py run --study "'+where+'/dispatch.json" --pin '+db.pin+
    " --expect-model "+db.model+" --as-of "+db.known_from+" --id "+selection+" --year "+y+
    " --settings '"+JSON.stringify(changed(options))+"' --trace --compare";
}

function metrics(name,r,other) {
  const cell=row("div","",make("small",name),make("strong",vol(r.deficit)),
    make("small",fmt(r.trips)+" trips · "+fmt(r.duty_min/60,1)+" h on trips"));
  el("summary").append(cell);
  if (other) {
    const delta=litre(r.deficit)-litre(other.deficit);
    el("summary").append(row("div","change",make("small","Difference"),
      make("strong",(delta>0?"+":delta<0?"−":"")+vol(Math.abs(delta)/1000)),
      make("small",delta===0?"Equal to the litre":delta>0?"More unmet":"Less unmet")));
  }
}

function fixedCapacity(s) {
  const times=Board.bounds(s);
  const items=["fleet","bays","loads"].map((key,i)=>{
    const peak=times[key];
    return [["Tankers","Bays","Loads/day"][i],!peak?"0":peak.required+" · "+date(source.year,peak.day)+
      " at "+clock(peak.minute)+(peak.pool?" · "+peak.pool:"")];
  });
  return row("div","",make("h3",s.title+(s.separate?" · per yard":"")),facts(items));
}

function totalsTable(scenarios) {
  const audit=[];
  for (const s of scenarios) {
    const r=s.result;
    audit.push([s.title+" · m³",r.input,r.excluded,r.surface,r.treated,r.hauled,r.held,r.deficit],
      [s.title+" · kg",r.input_kg,null,null,r.treated_kg,r.hauled_kg,r.residual_kg,r.uncontained_kg]);
  }
  el("balance").replaceChildren(table(["Annual balance","Input","Diverted","Surface","Treated","Hauled","End stock","Unmet"],
    audit.map(([title,...values])=>[title,...values.map(v=>v==null?"—":fmt(v,3))]),"Water volume and conservative tracer mass"),
    make("p","Water includes bypass, surface flow, drainage and waste moisture. Tracer enters with infiltrating water and moisture. Each row balances before rounding. A booked load leaves the tank only at pickup.","note"));
  const rows=scenarios.flatMap(({title,result:r})=>r.sites.map((s,i)=>[title,badge(i),fmt(s.rain,1),fmt(s.peak,1),
    fmt(s.peak_sump,1),fmt(s.trips),fmt(r.waiting[i]),fmt(s.blocked_hours),fmt(s.limited_hours),
    s.first==null?"None":date(source.year,Math.floor(s.first/24))+" "+clock((s.first%24)*60),
    fmt(s.deficit,2),fmt(s.uncontained_kg,3)]));
  const waitsByType=scenarios.map(({title,result:r})=>[title,...rules.waits.map(k=>fmt(r.delayed[k])),fmt(r.partial),
    fmt(r.empty),fmt(r.queue_min),fmt(r.driving_min),fmt(r.road_m/1000,1)]);
  el("individual").replaceChildren(table(["Run","Point","Rain mm","Peak tank m³","Peak sump m³","Trips","Delayed calls",
    "Conc. hours","Load hours","First unmet hour begins","Unmet m³","Tracer unmet kg"],rows,
    "Concentration and daily mass can limit local treatment"),
    table(["Run",...rules.waits.map(k=>waits[k]),"Partial incl. empty","Empty","Queue min","Driving min","Travel km"],
      waitsByType,"Delay reasons count point-hours. Partial loads and empty runs count trips."));
}

function holdout() {
  const target=el("holdout");
  const a=options;
  const pairs={};
  const same=()=>policies.map(k=>baseline[k]??(k===a.policy?active.result:null));
  const ranks={};
  try {
    for (const y of db.years) {
      const historical=y===source.year?source:Fleet.prepare(db,selection,y,a);
      pairs[y]=historical;
      ranks[y]=y===source.year?same().map(r=>r.deficit):
        policies.map(policy=>Fleet.season(historical,{...historical.settings,policy}).deficit);
    }
  } catch (e) {
    target.replaceChildren(make("p","Two-year comparison unavailable. "+e.message,"notice"));
    return;
  }
  const prior=ranks["2024"].map(litre), next=ranks["2025"].map(litre);
  const selectIndex=prior.indexOf(Math.min(...prior));
  const other=pairs["2024"].inputs.filter((s,i)=>s.station!==pairs["2025"].inputs[i].station).length;
  const delta=next[selectIndex]-next[0];
  const result=delta===0?"ties the fixed fullest-first rule":vol(Math.abs(delta)/1000,2)+
    (delta>0?" more unmet than":" less unmet than")+" the fixed fullest-first rule";
  const lines=policies.map((k,i)=>[labels[k],vol(ranks["2024"][i],2),vol(ranks["2025"][i],2)]);
  const t=table(["Priority","2024","2025"],lines,"Annual unmet storage");
  t.querySelectorAll("tbody tr")[selectIndex].dataset.selected="";
  target.replaceChildren(t,make("p",labels[policies[selectIndex]]+" is selected for 2024. In 2025 "+
    (delta===0?"it ":"it leaves ")+result+".","callout"),
    make("p",fmt(other)+" of three points change rain gauges. "+
      (options.start===-1?"Each year uses its own retrospective three-day maximum.":
      "The interruption starts on the same day index in each year, including leap day.")+
      " Both years start empty.","note"));
}

function variants() {
  const p=source.settings;
  choices=Fleet.variants(p,rules);
  const tableRows=[[p.policy,active.result]];
  baseline={};
  for (const [name,trial] of Object.entries(choices)) {
    baseline[name]=Fleet.season(source,trial,false,name==="dedicated");
    tableRows.push([name,baseline[name]]);
  }
  select(el("versus"),Object.keys(choices).map(k=>[k,labels[k]]),alternative);
  const lines=tableRows.map(([name,r])=>{
    const b=action(labels[name],()=>switchCase(name));
    b.dataset.case=name;
    b.disabled=name===p.policy;
    return [b,vol(r.deficit),fmt(r.trips),fmt(r.queue_min),fmt(sum(r.waiting,x=>x)),money(r.service_usd)];
  });
  el("compareTable").replaceChildren(table(["Try a change","Unmet","Trips","Bay wait min","Delays","Service"],
    lines,"Annual results for "+source.year));
  el("serviceNote").textContent="Illustrative service uses "+money(rules.assumptions.trip_usd)+" per trip and "+
    money(rules.assumptions.treatment_usd_m3)+" per m³ treated locally. No vehicle ownership cost, standby, waiting charges, "+
    "unmet-volume penalty or measured tariff is included.";
}

function selectCase(name, requestedDay) {
  const p=choices[name];
  alternative=name;
  el("versus").value=name;
  regions.sync();
  for (const button of el("compareTable").querySelectorAll("[data-case]")) {
    button.setAttribute("aria-pressed",String(button.dataset.case===name));
  }
  const result=Fleet.season(source,p,true,name==="dedicated");
  const compared={result,params:p,separate:name==="dedicated",title:labels[name]};
  timing.sync();
  el("timeCommand").textContent=el("reproduce").textContent.replace("dispatch.py run","dispatch_timing.py")
    .replace(" --trace --compare"," --versus "+name+' --expect-method '+db.timing+' --out "${calendar_out:?Set calendar_out}"');
  const changes=result.sites.map((s,i)=>{
    const from=litre(active.result.sites[i].deficit), to=litre(s.deficit), delta=to-from;
    return [badge(i),fmt(from/1000,3),fmt(to/1000,3),make("strong",(delta>0?"+":"")+fmt(delta/1000,3),delta>0?"warn":"")];
  });
  el("pointEffects").replaceChildren(table(["Point","Base","Test","Change"],changes,"Annual unmet storage in m³"));
  const cases=[active,compared];
  annual=cases.map(s=>s.result.sites[0].rows.map((_,i)=>sum(s.result.sites,r=>r.rows[i].deficit)));
  el("summary").replaceChildren();
  metrics(active.title,active.result);
  metrics(compared.title,result,active.result);
  const current=active.result;
  const fixed=source.settings;
  const total=current.sites.length;
  el("message").textContent=fmt(current.conflicts)+" decision hours had competing calls. "+
    fmt(current.delayed.busy)+" point-hours waited on trucks and "+fmt(current.delayed.quota)+
    " hit the daily limit. "+(name==="dedicated"?"Separate yards use "+total*fixed.fleet+" trucks in total.":
    "The selected fleet has "+fixed.fleet+" tanker"+(fixed.fleet===1?"":"s")+" and "+fixed.bays+" receiving bay"+(fixed.bays===1?"":"s")+".");
  el("capacity").replaceChildren(...cases.map(fixedCapacity));
  Board.calendarPlot(source,annual);
  totalsTable(cases);
  const open=d=>showDay(cases,d);
  const largest=values=>values.indexOf(Math.max(...values));
  const gaps=annual[0].map((x,i)=>Math.abs(x-annual[1][i]));
  const blocked=Array(source.days).fill(0);
  current.delays.forEach(j=>blocked[j.day]++);
  const jump=()=>Math.max(...gaps)>1e-6?largest(gaps):
    Math.max(...annual[0])>1e-6?largest(annual[0]):Math.max(...blocked)?largest(blocked):source.settings.start;
  el("worst").onclick=()=>open(largest(annual[0]));
  el("worst").disabled=Math.max(...annual[0])<1e-9;
  el("split").disabled=Math.max(...gaps)<1e-9;
  el("split").onclick=()=>open(largest(gaps));
  el("busy").disabled=Math.max(...blocked)===0;
  el("busy").onclick=()=>open(largest(blocked));
  el("stormStart").disabled=!fixed.days || (fixed.outage==="none"&&fixed.interruption==="none");
  el("stormStart").onclick=()=>open(fixed.start);
  el("back").onclick=()=>open(day-1);
  el("ahead").onclick=()=>open(day+1);
  el("cursor").oninput=()=>open(+el("cursor").value);
  el("calendar").onchange=()=>{
    const value=el("calendar").valueAsNumber;
    const n=(value-Date.UTC(+source.year,0,1))/86400000;
    open(Number.isInteger(n)&&n>=0&&n<source.days?n:day);
  };
  el("yearChart").onclick=e=>{
    const box=el("yearChart").getBoundingClientRect();
    open(Math.min(source.days-1,Math.max(0,Math.floor(source.days*(e.clientX-box.left)/box.width))));
  };
  open(requestedDay??jump());
}

function switchCase(name) {
  selectCase(name);
  el("dispatchDay").scrollIntoView({block:"start"});
}

function ticket(s,j) {
  const at=el("ticket");
  at.replaceChildren(row("div","wrap",row("strong","",badge(j.site),s.title+" · Tanker "+(j.truck+1)+" → Bay "+(j.bay+1)),
    make("span",vol(j.m3)+" loaded · "+fmt(j.kg,3)+" kg of tracer"),
    make("span",fmt(j.unload-j.gate)+" min at gate")),
    make("small","Called "+date(source.year,Math.floor(j.since/24))+" "+clock(j.since%24*60)+
      " · Booked "+clock(j.booked)+" with "+vol(j.tank)+" in the tank and "+vol(j.sump)+" in the sump."),
    row("div","wrap",...["Depart","At cell","Loaded","At yard","Bay","Done"].map((label,i)=>
      make("span",label+" "+clock(j[["depart","arrive","pickup","gate","unload","finish"][i]])))));
}

function showDay(cases,d) {
  if (!Number.isInteger(d)||d<0||d>=source.days) throw new Error("Shift outside this year");
  day=d;
  const y=source.year;
  el("dateHeading").textContent=date(y,day)+", "+y;
  el("calendar").value=iso(y,day);
  el("cursor").value=String(day);
  el("cursor").setAttribute("aria-valuetext",date(y,day));
  el("back").disabled=!day;
  el("ahead").disabled=day===source.days-1;
  el("picked").textContent=[date(y,day),vol(annual[0][day]),vol(annual[1][day])].join("  /  ");
  Board.marker(source,day);
  el("lanes").replaceChildren();
  el("ticket").textContent="Select a coloured trip to follow its ticket.";
  const wait=[], tickets=[], limits=[], capacity=[];
  el("dayMetrics").replaceChildren();
  for (const s of cases) {
    const {result:r,title,params}=s;
    const jobs=r.tickets.filter(j=>j.day===day);
    Board.ceiling(source,s,day).forEach((limit,i)=>{
      const n=jobs.filter(j=>j.pool===i).length;
      if (n>limit.upper) throw new Error("More trips than physically possible");
      capacity.push([title+(s.separate?" · "+code(i):""),clock(limit.first_gate),String(limit.trucks),
        String(limit.by_truck),String(limit.by_bay),String(limit.slots),make("b",String(limit.upper)),String(n)]);
    });
    const delays=r.delays.filter(j=>j.day===day);
    Board.lane(el("lanes"),source,s,d,jobs,j=>ticket(s,j));
    for (const j of jobs) {
      if (tickets.length===0) ticket(s,j);
      const open=action(title,()=>ticket(s,j));
      tickets.push([open,badge(j.site),String(j.truck+1),String(j.bay+1),...[j.booked,j.depart,j.arrive,j.pickup,
        j.gate,j.unload,j.finish].map(clock),fmt(j.m3,2),fmt(j.kg,3)]);
    }
    for (const j of delays) wait.push([title,badge(j.site),clock(j.at),waits[j.reason],vol(j.tank),vol(j.sump)]);
    const daily=r.sites.map((t,i)=>{
      const x=t.rows[day];
      return [badge(i),fmt(x.rain,1),fmt(x.tank,1),fmt(x.sump,1),fmt(x.treated,1),fmt(x.hauled,1),fmt(x.deficit,2)];
    });
    el("dayMetrics").append(row("div","",make("h3",title),
      table(["Point","mm","Tank","Sump","Treated","Hauled","Unmet"],daily,"Precipitation, ending stocks and daily volumes in m³")));
    const ceiling=params.loads*(s.separate?3:1);
    const full=jobs.length===ceiling;
    const last=jobs.length?Math.max(...jobs.map(j=>j.pickup)):null;
    limits.push(title+" booked "+jobs.length+" of "+ceiling+" slots"+
      (last===null?"":(full?" and made the final pickup at ":" with the last pickup at ")+clock(last))+
      ". "+delays.filter(j=>j.reason==="quota").length+" calls hit a daily limit.");
  }
  el("atQuota").textContent=limits.join(" ");
  el("dayCap").replaceChildren(table(["Run","Earliest gate","Tankers","Truck limit","Bay limit","Slots","Cap","Booked"],
    capacity,"Best-case limits for "+date(y,d)+" · separate yards shown individually"));
  el("delayCaption").textContent="Delayed calls on this shift · "+wait.length;
  el("ticketList").replaceChildren(tickets.length?table(["Run","From","Truck","Bay","Booked","Depart","Arrive",
    "Loaded","Gate","Unload","Done","m³","kg"],tickets,"Trips in booking order for each run"):make("p","No trips."));
  if (!tickets.length) el("ticket").textContent="There were no booked trips on this shift.";
  el("waitList").replaceChildren(wait.length?table(["Run","From","Time","First binding limit","Tank","Sump"],wait,
    "Unserved requests after any pickup at this hour"):make("p","No delays."));
  [...el("locations").children].forEach((card,i)=>{
    const a=cases[0].result.sites[i].rows[d], b=cases[1].result.sites[i].rows[d];
    card.querySelector("strong").textContent=fmt(a.rain,1)+" mm · "+vol(a.hauled)+" hauled";
    const limit=source.settings.tank+source.settings.sump;
    card.querySelector("i").style.width=(limit?Math.min(100,100*(a.tank+a.sump)/limit):0)+"%";
    card.querySelector("small").textContent=vol(a.tank+a.sump)+" of "+vol(limit,0)+" held · "+
      vol(a.deficit)+" vs "+vol(b.deficit)+" unmet";
  });
  save();
}

function save() {
  const loc=JSON.stringify([db.pin,db.model,selection,source.year,changed(options),alternative,day]);
  Atlas.setKey(loc);
  el("share").href="#"+encodeURIComponent(loc);
  if (db.hourly) {
    const go=el("hourlyLink");
    go.hidden=false;
    const route=[db.hourly.pin,db.hourly.model,selection,source.year];
    const available=db.hourly.eligible[source.year].includes(selection);
    const supported=options.fleet<=2 && (options.outage==="none" || options.outage==="outlet" && options.days===4);
    const manual=options.outage==="outlet" && options.start!==-1;
    if (supported) {
      route.push(options.fleet,options.outage);
      if (available && manual) route.push(0,day,6,db.hourly.timing,options.start);
    }
    go.textContent=!available?"Check hourly coverage ↗":!supported?"Hourly rain · default case ↗":
      manual?"Hourly rain · same outage dates ↗":"Check hourly rain ↗";
    go.title="Use NOAA hourly gauges and the standard yard, cells and service rules. "+
      (supported?"Keep truck count and treatment setting.":"Start with one truck and four days without treatment.");
    go.href="hourly.html#"+encodeURIComponent(JSON.stringify(route));
  }
}

function choose(key,year,params,comparison,requestedDay) {
  const prepared=Fleet.prepare(db,key,year,params);
  const current=Fleet.season(prepared,prepared.settings,true);
  options={...defaults,...params};
  selection=key;
  source=prepared;
  active={title:labels[options.policy],result:current,params:source.settings,separate:false};
  const available=Fleet.variants(source.settings,rules);
  const valid=Object.hasOwn(available,comparison);
  if (requestedDay!==undefined && !valid) throw new Error("Unknown saved comparison");
  alternative=valid?comparison:(available.extra_truck?"extra_truck":"dedicated");
  syncControls();
  groupInfo();
  newYear.sync(key);
  variants();
  holdout();
  selectCase(alternative,requestedDay);
  if (!el("finder").hidden) groupFilter();
  document.body.dataset.ready="true";
}
function tryRun(key,year,params,comparison) {
  try {
    choose(key,year,params,comparison);
    return true;
  } catch(e) {
    if (!source) throw e;
    for (const k of quick) el(k).value=options[k];
    el("year").value=source.year;
    el("feedback").textContent="Settings not applied. "+e.message+" The previous run is still displayed.";
    el("options").open=true;
    return false;
  }
}
function restore() {
  const key=Atlas.locationKey();
  if (location.hash && !key) throw new Error("Unreadable shift link");
  if (!key) {choose(sample,"2025",defaults,"extra_truck");return;}
  let values;
  try { values=JSON.parse(key); }
  catch { throw new Error("Cannot read the saved shift"); }
  if (!Array.isArray(values)||values.length!==7||JSON.stringify(values)!==key) {
    throw new Error("Incomplete or ambiguous shift link");
  }
  const [pin,model,k,y,p,c,d]=values;
  if (pin!==db.pin || model!==db.model) throw new Error("This shift uses other observations or software");
  if (typeof k!=="string"||typeof c!=="string"||!Number.isInteger(d)) throw new Error("Invalid shift link");
  choose(k,y,p,c,d);
}

function boot() {
  fields();
  const states=[...new Set(Object.values(records).map(r=>r.state))].sort();
  select(el("region"),[["","All states"],...states.map(s=>[s,s])]);
  el("population").textContent=fmt(db.summary.groups)+" anchor groups use "+fmt(db.summary.members)+
    " points. "+fmt(db.summary.common)+" groups support a common gauge per point in both years.";
  el("browse").onclick=()=>{
    el("finder").hidden=!el("finder").hidden;
    if (!el("finder").hidden) {groupFilter();el("find").focus();}
  };
  for (const name of ["find","region","support"]) el(name).oninput=groupFilter;
  el("year").onchange=()=>tryRun(selection,el("year").value,options,alternative);
  for (const k of quick) el(k).onchange=()=>{
    const value=k==="policy"?el(k).value:Number(el(k).value);
    tryRun(selection,source.year,{...options,[k]:value},alternative);
  };
  el("configure").onclick=()=>{
    el("options").open=true;
    el("options").scrollIntoView({block:"start"});
  };
  el("apply").onclick=()=>{
    const changes=readControls();
    if (changes && tryRun(selection,source.year,changes,alternative)) el("options").open=false;
  };
  el("cancel").onclick=()=>{syncControls();el("options").open=false;};
  el("reset").onclick=()=>choose(selection,source.year,defaults,"extra_truck");
  el("example").onclick=()=>choose(sample,"2025",defaults,"extra_truck");
  el("yard").onclick=()=>choose(selection,source.year,{...defaults,fleet:3,unload:75,loads:8},"extra_bay");
  el("reserve").onclick=()=>choose(selection,source.year,{...defaults,fleet:2},"reserve");
  el("versus").onchange=()=>selectCase(el("versus").value);
  const legend=el("clockline");
  for (const [k,c] of [["Reserved","#c7d6cf"],["Driving","#3d6964"],...Board.colours.map((v,i)=>[code(i),v]),
    ["Waiting","#b76036"],["Unloading","#88a19e"]]) {
    const swatch=make("i");
    swatch.style.setProperty("--c",c);
    legend.append(row("span","",swatch,k));
  }
  el("example").hidden=sample!=="hh:1000046";
  newYear=NewYear.mount(db,place);
  regions=Regions.mount(db,()=>({year:source.year,options,alternative}),k=>{
    choose(k,source.year,options,alternative);
    el("regional").open=false;
  },labels,place);
  timing=Timing.mount(()=>({source,alternative,labels,trial:choices[alternative],base:active.result,test:baseline[alternative]}),d=>{
    choose(selection,source.year,{...options,start:d},alternative,d);
    el("dispatchDay").scrollIntoView({block:"start"});
  });
  window.addEventListener("hashchange",restore);
  matchMedia("(max-width:620px)").addEventListener("change",()=>{
    if (source) selectCase(alternative,day);
  });
  window.addEventListener("resize",()=>{
    if (source) { Board.calendarPlot(source,annual); Board.marker(source,day); }
  });
  restore();
  window.DispatchStudy=Object.freeze({
    run:(id,y,p,trace=true,compare=true)=>Fleet.run(Fleet.prepare(db,id,y,p),trace,compare),
    regionResults:regions.results,
    calendarResults:timing.report,
    carryover:(key,mode)=>Continuity.group(db,key,mode),
    newYear:newYear.report,
    ceiling:()=>Board.ceiling(source,active,day)[0],
    selected:()=>({id:selection,year:source.year,settings:{...options},versus:alternative,day}),
    inspect:()=>({book:Board.bounds(active),other:Board.bounds({params:choices[alternative],
      result:Fleet.season(source,choices[alternative],true,alternative==="dedicated"),separate:alternative==="dedicated"})})
  });
}
boot();
