/* A link fixes the observations, procedure, three cells, shared service and inspected hour. */
const {el,make,link,action,row,select,table,fmt,coordinates}=Atlas;
const db=Atlas.open(), keys=Object.keys(db.groups).sort(), {clock,storage}=RainPlot;
const names=["A","B","C"], stateLabels={complete:"Complete",missing:"Missing station year",clock:"Different standard clocks"};
const reasons={complete:"Complete",absent:"No dates",calendar:"Incomplete calendar",moved:"Coordinates changed",
  missing:"Missing hour",flag:"Flagged hour",source:"Other source",partial:"Partial day",sum:"Day sum differs"};
const signed=(value,n=0)=>(value>0?"+":"")+fmt(value,n);
const volume=litres=>fmt(litres/1000,3)+" m³";
const place=k=>[db.records[k].city,db.records[k].state].filter(Boolean).join(", ")||k;
const groupName=k=>place(k)+" · "+db.records[k].name+" · "+k;
const stamp=(year,d)=>new Date(Date.UTC(+year,0,d+1)).toISOString().slice(0,10);
const minutes=m=>Math.floor(m/60).toString().padStart(2,"0")+":"+String(m%60).padStart(2,"0");
const offset=n=>"UTC"+(n>=0?"+":"−")+Math.abs(n);
const fragment=values=>"#"+encodeURIComponent(JSON.stringify(values));
let key,year,trucks,outage,source,pair,at,day,hour,fixed=null,pass=0;
const dates=HourlyDates.panel(db,stamp,start=>choose(key,year,trucks,"outlet",at,start,6,start));

function browse() {
  const terms=Atlas.terms(el("query").value);
  const matches=keys.filter(k=>terms.every(t=>groupName(k).toLocaleLowerCase("en-US").includes(t)));
  const cells=matches.slice(0,60).map(k=>[action(groupName(k),()=>{
    el("finder").open=false;
    choose(k,year,trucks,outage);
    el("anchor").focus();
  }),...["2024","2025"].map(y=>stateLabels[db.support[y][k]])]);
  el("matches").replaceChildren(table(["Open group","2024","2025"],cells,
    matches.length>60?"First 60 of "+fmt(matches.length)+" matches. Refine your search.":fmt(matches.length)+" matches"));
}

function evidence() {
  const ids=db.groups[key].members, picks=ids.map(k=>db.links[k][year]);
  const gauges=picks.flatMap(p=>p.eligible.length?[p.eligible[0][0]]:[]), n=new Set(gauges).size;
  el("overlap").textContent="Nearest complete digital gauge within 25 km at each point. "+
    gauges.length+" of 3 points have a match across "+n+" distinct gauge"+(n===1?"":"s")+
    ". A single storm can affect all three. Distances use the recorded location for a complete year and the inventory location for excluded years.";
  const all=[];
  const cards=ids.map((id,i)=>{
    const {eligible,rejected}=picks[i], picked=eligible[0];
    const card=row("div","site",make("h3",names[i]+" · "+place(id)),make("code",id+" · "+coordinates(db.records[id].point)));
    if (picked) {
      const [g,distance]=picked, station=db.catalog[g], obs=station.years[year];
      card.append(make("p",station.name+" · "+fmt(distance)+" m"),make("code",g+" · "+offset(station.offset)),
        make("p",fmt(Hourly.mm(obs.total),3)+" mm · "+fmt(obs.rows*24)+" hours"),
        make("small","CSV rows "+fmt(obs.first_row)+"–"+fmt(obs.last_row)+
          (pair?" · selected date at row "+fmt(obs.first_row+day):"")));
    } else {
      card.append(make("p",rejected.length?"No complete year at a nearby station.":"No qualifying gauge or nearby inventory station.","warn"));
    }
    for (const [g,d] of [...eligible,...rejected]) {
      const station=db.catalog[g], y=station.years[year];
      all.push([names[i],g,station.name,fmt(d),offset(station.offset),g===picked?.[0]?"Selected":reasons[y.status],
        fmt(y.rows),fmt(station.inventory_row),y.first_bad_row?fmt(y.first_bad_row):null]);
    }
    return card;
  });
  el("sources").replaceChildren(...cards);
  el("alternates").replaceChildren(table(["Point","Station","Name","m","Clock","Screen","Days","Inventory row","First bad row"],
    all,"Only complete stations compete. A tie goes to the lowest station ID."));
  const receipts=Object.fromEntries([...new Set(gauges)].map(g=>[g,{
    station_csv_sha256:db.catalog[g].sha256, inventory_row:db.catalog[g].inventory_row,
    first_row:db.catalog[g].years[year].first_row,last_row:db.catalog[g].years[year].last_row
  }]));
  el("proof").textContent=JSON.stringify({study:db.pin,model:db.model,timing:db.timing,known_from:db.known_from,
    shared_haulage:db.dispatch_pin,receipt:db.receipt,sources:db.sources,stations:receipts,anchor:key,year},null,2);
}

function links() {
  const route=[db.pin,db.model,key,year,trucks,outage,at,day,hour];
  if (fixed!==null) route.push(db.timing,fixed);
  Atlas.setKey(JSON.stringify(route));
  el("share").href=fragment(route);
  el("dispatchLink").href="dispatch.html"+fragment([db.dispatch_pin,db.dispatch_model,key,year,
    {fleet:trucks,outage,start:outage==="outlet"?(source?.settings.start??-1):-1},"extra_truck",day]);
  const dir=location.pathname.endsWith("/data/atlas/current/hourly.html")?"data/atlas/current":"$atlas_dir";
  const replay=' --study "'+dir+'/hourly.json" --pin '+db.pin+" --as-of "+db.known_from+" --id "+key+" --year "+year;
  const program=fixed===null?"hourly.py "+(pair?"compare":"inspect")+replay+
    (pair?" --fleet "+trucks+" --outage "+outage+" --expect-model "+db.model:""):
    "hourly_timing.py"+replay+" --date "+stamp(year,fixed)+" --expect-method "+db.timing+
      ' --trace --out "${out:?Set out to a new private JSON file}"';
  el("reproduce").textContent=(dir==="$atlas_dir"?"# Set atlas_dir to the directory holding this edition.\n":"")+
    "python3 -I -B tools/decision_checks/"+program;
}

function annual() {
  const r=pair.measured,u=pair.uniform,d=pair.change,p=pair.settings;
  el("place").textContent=place(key);
  el("scenario").textContent=year+" · "+trucks+(trucks===1?" tanker":" tankers")+" · "+
    (outage==="none"?"outlet available":"outlet shut "+stamp(year,p.start).slice(5)+" through "+stamp(year,p.start+3).slice(5));
  el("values").replaceChildren(...[["Uniform day",volume(u.deficit_l)],["Recorded hours",volume(r.deficit_l)],
    ["Difference",signed(d.deficit_l/1000,3)+" m³"]].map(([k,v])=>row("div","",make("span",k),make("b",v))));
  el("signal").dataset.change=String(r.feasible!==u.feasible);
  el("signal").textContent=r.feasible===u.feasible?(r.feasible?"Both schedules stay within storage.":"Both schedules exceed storage."):
    (u.feasible?"Only the uniform day stays within storage.":"Only recorded hours stay within storage.");
  const difference=(n,noun)=>n===0?"the same number of "+noun:fmt(Math.abs(n))+(n<0?" fewer ":" more ")+noun;
  el("fleetNote").textContent="With recorded hours the fleet has "+difference(d.trips,"trips")+" and "+
    difference(d.deferred,"deferrals")+". Each tank starts empty on January 1.";
  const lines=[["Shortfall · m³","deficit_l",.001,3],["Trips","trips"],["Deferrals","deferred"],
    ["Yard queue · min","queue_min"],["Truck duty · min","duty_min"],["Treated · m³","treated",1,2],
    ["Hauled · m³","hauled",1,2],["Still held · m³","held",1,2],["Tracer outside · kg","uncontained_kg",1,3]]
    .map(([label,k,scale=1,n=0])=>[label,fmt(u[k]*scale,n),fmt(r[k]*scale,n),signed((r[k]-u[k])*scale,n)]);
  el("compareTable").replaceChildren(table(["Whole group","Uniform","Recorded","Change"],lines));
  const other=Hourly.compare(HourlyDates.forDate(Hourly.prepare(db,key,year,3-trucks,outage),fixed));
  const [one,two]=trucks===1?[pair,other]:[other,pair];
  const outcome=field=>{
    const delta=two[field].deficit_l-one[field].deficit_l;
    return delta===0?"stays the same":(delta>0?"rises":"falls")+" by "+volume(Math.abs(delta));
  };
  el("truckTest").textContent="With a second truck, annual shortfall "+outcome("uniform")+" under uniform rain and "+
    outcome("measured")+" with recorded hours.";
  el("dateEffect").textContent=outage==="outlet"?el("truckTest").textContent:"";
  el("stations").replaceChildren(...pair.inputs.map(({id},i)=>{
    const button=action("",()=>focusPoint(i));
    const city=make("b",db.records[id].city||id);
    city.append(make("span",", "+db.records[id].state,"region"));
    button.append(make("strong",names[i]),city,make("span",volume(r.by_site_l[i])+" shortfall"));
    return button;
  }));
}

function dateTables() {
  const u=pair.uniform, r=pair.measured, site=pair.inputs[at];
  const rows=[u,r].map(x=>x.operation.sites[at].rows[day]);
  const start=Math.min(source.days-7,Math.max(0,day-3));
  const week=r.operation.sites[at].rows.slice(start,start+7);
  const maxRain=Math.max(1,...week.map(v=>v.rain));
  el("weekHead").textContent=names[at]+" · Daily rain and modeled shortfall in orange";
  el("week").replaceChildren(...week.map((v,i)=>{
    const button=action("",()=>inspectDate(v.day));
    const amount=make("i");
    amount.style.height=v.rain>0?Math.max(2,40*v.rain/maxRain)+"px":"0";
    button.append(amount,make("span",stamp(year,start+i).slice(5).replace("-","/")),make("b"));
    button.dataset.loss=String(v.deficit>1e-9);
    button.title=stamp(year,v.day)+" · "+fmt(v.rain,3)+" mm · "+fmt(v.deficit,3)+" m³ shortfall";
    button.setAttribute("aria-label",button.title);
    button.setAttribute("aria-pressed",String(v.day===day));
    return button;
  }));
  el("selectedDate").textContent=names[at]+" · "+place(site.id)+" · "+stamp(year,day)+" · "+
    (rows[0].outage==="outlet"?"outlet shut":"outlet available");
  el("calls").replaceChildren(table(["Point · m³","Uniform","Recorded"],
    [["Inlet","inlet"],["Treated","treated"],["Hauled","hauled"],["Shortfall","deficit"],
      ["End tank","tank"],["End sump","sump"]].map(([label,k])=>[label,...rows.map(x=>fmt(x[k],3))])));
  const events=[];
  for (const [x,label] of [[r,"Recorded"],[u,"Uniform"]]) {
    for (const t of x.operation.tickets) if (t.day===day) {
      events.push([label,names[t.site],t.truck+1,minutes(t.booked),minutes(t.pickup),minutes(t.unload),fmt(t.m3,2)]);
    }
  }
  el("ledger").replaceChildren(events.length?table(["Rain","Point","Truck","Booked","Pickup","Unload","m³"],
    events,"All pickups on this date"):make("p","Neither schedule has a pickup on this date.","note"));
  const days=Array.from({length:24},(_,h)=>{
    const j=24*day+h, a=u.hours[at][j], b=r.hours[at][j], w=source.weather[at];
    return [clock(h),fmt(w.hourly[j],3),fmt(w.rain[day]/24,3),...[b,a].flatMap(v=>
      [v.inlet,v.tank,v.sump,v.treated,v.hauled,v.deficit].map(q=>fmt(q,3)))];
  });
  const fields=["Inlet","Tank","Sump","Treated","Hauled","Shortfall"];
  el("dailyRows").replaceChildren(table(["From","Rec. mm","Unif. mm",...["R","U"].flatMap(t=>fields.map(f=>t+" "+f))],
    days,"R = recorded hours, U = uniform day. Volumes in m³. Stocks are at the end of the hour."));
}

function plot(h) {
  hour=h;
  RainPlot.draw(source,pair,at,day,h,plot);
  links();
}
function inspectDate(next, h=hour) {
  day=next;
  el("day").value=stamp(year,day);
  el("dateTrack").value=String(day);
  el("dateTrack").setAttribute("aria-valuetext",stamp(year,day));
  el("prevDay").disabled=day===0;
  el("nextDay").disabled=day===source.days-1;
  el("pointYear").textContent=names[at]+" · "+place(pair.inputs[at].id);
  el("clock").textContent=pair.inputs[at].station+" · "+offset(pair.inputs[at].offset)+" standard time";
  plot(h);
  dateTables();
  evidence();
}
function focusPoint(i, index) {
  at=i;
  Array.from(el("stations").children).forEach((b,n)=>b.setAttribute("aria-pressed",String(i===n)));
  const marks=RainPlot.landmarks(source,pair,i);
  function jump(j) {inspectDate(Math.floor(j/24),j%24);}
  el("gap").textContent=marks.shortfall?"Shortfall gap":"Storage gap";
  el("pulse").title="Wettest hour at this point in the group's wettest three days, or the annual peak if dry";
  for (const id of ["pulse","gap","change"]) {
    const j=marks[id];
    el(id).disabled=j<0;
    el(id).onclick=()=>jump(j);
  }
  jump(index??marks.pulse);
}

function selectGroup(k) {
  choose(k,year,trucks,outage,0,fixed,6,fixed);
  el("controls").scrollIntoView({block:"start"});
}
async function population() {
  const token=++pass, complete=keys.filter(k=>db.support[year][k]==="complete");
  el("allGroups").disabled=true;
  el("cases").replaceChildren();
  const results=[];
  for (const k of complete) {
    el("status").textContent="Comparing "+(results.length+1)+" of "+complete.length+" groups…";
    await new Promise(done=>requestAnimationFrame(done));
    if (token!==pass) return;
    results.push(Hourly.compare(HourlyDates.forDate(Hourly.prepare(db,k,year,trucks,outage),fixed)));
  }
  const changed=results.filter(r=>r.uniform.feasible!==r.measured.feasible);
  const distinct=rows=>new Set(rows.map(r=>db.groups[r.anchor].members.slice().sort().join("|"))).size;
  const trips=results.filter(r=>r.change.trips!==0).length;
  el("status").textContent=changed.length+" of "+results.length+" groups change storage feasibility. They use "+
    distinct(changed)+" distinct sets of points. Trip counts change for "+trips+" groups.";
  const cells=results.sort((a,b)=>b.change.deficit_l-a.change.deficit_l).map(r=>[
    action(place(r.anchor)+" · "+r.anchor,()=>selectGroup(r.anchor)),fmt(r.uniform.deficit_l/1000,3),
    fmt(r.measured.deficit_l/1000,3),signed(r.change.deficit_l/1000,3),signed(r.change.trips),signed(r.change.deferred),
    r.uniform.feasible===r.measured.feasible?r.uniform.feasible?"Both fit":"Both exceed":r.uniform.feasible?"Uniform fits":"Recorded fits"]);
  el("cases").replaceChildren(table(["Group","Uniform m³","Recorded m³","Change m³","Δ trips","Δ deferrals","Storage"],
    cells,"Annual shortfall, largest increase first. Open a group to see its hours."));
  el("allGroups").disabled=false;
}

function choose(k,y,n,o,i=0,d=null,h=0,start=null) {
  if (!Object.hasOwn(db.groups,k) || !["2024","2025"].includes(y) || ![1,2].includes(n) ||
      !["none","outlet"].includes(o) || ![0,1,2].includes(i) || !Number.isInteger(h) || h<0 || h>23 ||
      (d!==null && (!Number.isInteger(d) || d<0 || d>=(y==="2024"?366:365)))) {
    throw new Error("Invalid hourly comparison");
  }
  const status=db.support[y][k], ready=status==="complete";
  if (!ready && (i!==0 || (d!==null && d!==0) || h!==0 || start!==null)) throw new Error("No measured clock at this group");
  if (year!==y || trucks!==n || outage!==o || fixed!==start) {
    pass++;
    el("cases").replaceChildren();
    el("allGroups").disabled=false;
    el("status").textContent="";
  }
  [key,year,trucks,outage,at,day,hour]=[k,y,n,o,i,d??0,h];
  fixed=start;
  const stats=db.summary[year], complete=keys.filter(id=>db.support[year][id]==="complete");
  const choices=complete.map(id=>[id,groupName(id)]).sort((a,b)=>a[1].localeCompare(b[1],"en"));
  if (!ready) choices.unshift([key,groupName(key)+" · missing"]);
  select(el("anchor"),choices,key);
  el("year").value=year;
  el("trucks").value=String(trucks);
  el("outage").value=outage;
  el("scope").textContent=stats.groups+" of "+keys.length+" groups qualify in "+year+" ("+stats.distinct_sets+
    " distinct sets of points). "+stats.shared+" use the same station for at least two points. "+stats.missing+
    " lack complete nearby records and "+stats.clock+" span different station clocks.";
  el("work").hidden=!ready;
  el("showDates").hidden=!ready;
  el("fixedStart").textContent=!ready?"":fixed!==null?"All groups use "+stamp(year,fixed)+" as the first day without treatment.":
    outage==="outlet"?"Each group uses its own wettest window.":"Treatment available throughout the year.";
  el("unsupported").hidden=ready;
  el("unsupported").textContent=ready?"":"FWASTE-REF-253 · "+stateLabels[status]+
    ". No hourly comparison for this group in "+year+". Review the stations below or select a supported anchor.";
  source=pair=null;
  if (ready) {
    source=HourlyDates.forDate(Hourly.prepare(db,key,year,trucks,outage),fixed);
    pair=Hourly.compare(source,true);
    annual();
    el("day").min=stamp(year,0);
    el("day").max=stamp(year,source.days-1);
    el("dateTrack").max=String(source.days-1);
    focusPoint(i,d===null?undefined:d*24+h);
  } else {
    for (const id of ["timeline","ledger","calls","readout","values","stations","compareTable","dailyRows"]) el(id).replaceChildren();
    evidence();
    links();
  }
  dates.sync(source,pair);
  document.body.dataset.ready="true";
}

function restore() {
  const raw=Atlas.locationKey();
  if (!raw && !location.hash) {
    const start=Object.hasOwn(db.groups,"hh:1000372") && db.support["2024"]["hh:1000372"]==="complete"?
      "hh:1000372":keys.find(k=>db.support["2024"][k]==="complete")??keys[0];
    choose(start,"2024",2,"outlet");
    return;
  }
  let saved;
  try {saved=JSON.parse(raw);} catch {throw new Error("Unreadable hourly link");}
  if (!Array.isArray(saved) || ![4,6,9,11].includes(saved.length) || JSON.stringify(saved)!==raw ||
      typeof saved[2]!=="string" || saved[0]!==db.pin || saved[1]!==db.model) {
    throw new Error("This link requires the original hourly observations and software");
  }
  if (saved.length===4) choose(saved[2],saved[3],1,"outlet");
  else {
    if (saved[7]===null) throw new Error("Missing selected date");
    if (saved.length===11 && (saved[9]!==db.timing || !Number.isInteger(saved[10]))) {
      throw new Error("This link requires the original outage calendar");
    }
    choose(...saved.slice(2,9),...(saved.length===11?[saved[10]]:[]));
  }
}

function boot() {
  for (const id of ["anchor","year","trucks","outage"]) {
    el(id).onchange=()=>{
      const keep=id==="trucks" || id==="anchor";
      const start=keep?fixed:null;
      choose(el("anchor").value,el("year").value,Number(el("trucks").value),el("outage").value,
        id==="trucks"?at:0,id==="trucks"?day:start,id==="trucks"?hour:0,start);
    };
  }
  el("showDates").onclick=()=>el("dateStudy").scrollIntoView({block:"start"});
  el("backToChart").onclick=()=>el("scene").scrollIntoView({block:"start"});
  el("glencoe").onclick=()=>choose("hh:1007742","2024",2,"outlet");
  el("denton").onclick=()=>choose("hh:1000372","2024",2,"outlet");
  el("finder").ontoggle=()=>{if (el("finder").open) browse();};
  el("query").oninput=browse;
  el("dateTrack").oninput=e=>inspectDate(Number(e.target.value));
  el("day").onchange=e=>{
    const value=e.target.valueAsNumber;
    if (!Number.isFinite(value) || !e.target.validity.valid) { e.target.value=stamp(year,day);return; }
    inspectDate((value-Date.UTC(+year,0,1))/86400000);
  };
  el("prevDay").onclick=()=>inspectDate(day-1);
  el("nextDay").onclick=()=>inspectDate(day+1);
  el("allGroups").onclick=population;
  const p=db.rules.defaults;
  el("assumptions").textContent="Unless you choose a specific start, apply a four-day interruption from the earliest wettest three-day "+
    "group window, moving it back one day if necessary to finish by December 31. This uses hindsight. Each point has a "+
    p.tank+" m³ tank and "+p.sump+" m³ sump. From 06:00 to 18:00, one receiving bay accepts up to "+p.loads+
    " loads a day across the group. A case exceeds storage at more than 10⁻⁹ m³. Displayed shortfalls round to the nearest litre.";
  el("sourceNote").textContent="NOAA HPD v2.0, revision 02. Hours use station standard time with no daylight saving adjustment. "+
    "HR00 covers 00:00–01:00. Each hundredth of an inch is 0.254 mm. Require every hour and a consistent daily sum. "+
    "No station changes within a year and no filling missing observations. The first data row is CSV row 2.";
  restore();
  addEventListener("hashchange",()=>{
    try {
      el("studyBody").hidden=false;
      restore();
      el("error").hidden=true;
      el("error").textContent="";
    } catch (error) {
      document.body.dataset.ready="false";
      Atlas.fail(error);
    }
  });
  let resize;
  addEventListener("resize",()=>{
    cancelAnimationFrame(resize);
    resize=requestAnimationFrame(()=>{
      if (pair && !el("studyBody").hidden) {plot(hour); dates.stress();}
    });
  });
  window.HourlyStudy=Object.freeze({
    selected:()=>({key,year,trucks,outage,at,day,hour,available:!!pair}),
    balance:index=>RainStress.balance(pair,index),
    bounds:(k,y,rows)=>{
      const s=Hourly.prepare(db,k,y,1,"outlet");
      const result={};
      for (const mode of ["uniform","measured"]) {
        for (const n of [1,2]) result[mode+"-"+n]=RainStress.range(rows,s.settings.start,n,mode);
      }
      return result;
    },
    calendar:(k,y,from,to)=>{
      const s=Hourly.prepare(db,k,y,1,"outlet");
      return Array.from({length:to-from},(_,d)=>HourlyDates.run(s,from+d));
    },
    run:(k,y,n,o,trace=false)=>Hourly.compare(Hourly.prepare(db,k,y,n,o),trace)
  });
}
try {boot();} catch (e) {Atlas.fail(e);}
