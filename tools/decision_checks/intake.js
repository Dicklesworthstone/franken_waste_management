/* Selection-bound links reopen a case only after its sites and assumptions pass validation. */
FieldReview.start("intake",(db,save)=>{
  "use strict";
  const {el,make,action,select,link,fmt}=Atlas;
  const {guard,route,display,proof}=FieldReview;
  const {names}=IntakeHistory;
  const {dimensions,choices}=IntakeSurvey;
  const {validate,compare}=IntakeModel;
  const tabs=["local","trucks","survey","history"];
  const home=["1000046","1003918"];
  const name=k=>display(k,db.sites);
  const active=k=>Object.hasOwn(db.neighbors,k);
  const keys=Object.keys(db.neighbors).sort((a,b)=>name(a).localeCompare(name(b),"en-US")||a.localeCompare(b));
  const choicesFor=keys.map(k=>[k,name(k)+" · "+db.sites[k].state+" · "+k]);
  const priorities={proportional:"Demand shares",first:"A first",second:"B first"};
  const assumptions={
    pace:"Allow extra intake at a fraction of the reported daily average, including sites with a negative calculated balance.",
    reserve:"Also leave enough signed balance for a full year of normal intake. A missing balance contributes no supply.",
    peak:"In addition to the reserve, require five open reports and cap intake at the 2019–23 high, prorated over the same days."
  };
  const encode=cfg=>[cfg.days,cfg.radius,cfg.loss,cfg.surge,cfg.mode,cfg.priority].join(",");
  function parse(raw){
    const [days,radius,loss,surge,mode,priority]=raw.split(",");
    const cfg={days:+days,radius:+radius,loss:+loss,surge:+surge,mode,priority};
    validate(db,cfg);
    guard(encode(cfg)===raw,"Invalid assumption list");
    return cfg;
  }
  let z=null,chosen="",excluded=[],cells=[],inactive="";
  let past=["1001568",2023,25,"all"],surveyCase=null;
  function jump(id){
    el(id).focus({preventScroll:true});el(id).scrollIntoView({block:"start"});
  }
  function tab(id){
    document.body.dataset.tab=id;
    for(const key of tabs){
      el(key).hidden=key!==id;
      el(key+"Tab").setAttribute("aria-pressed",String(key===id));
    }
  }
  const scene=IntakeScene.create(db,inspect);
  const history=IntakeHistory.create(db,local,(...args)=>{past=args;save(["history",...args].join("~"))});
  const survey=IntakeSurvey.create(db,(ids,cfg)=>{local(ids,cfg);jump("local")},(...args)=>{
    surveyCase=args;
    const [cfg,key,group,order]=args;
    save(["survey",encode(cfg),key,group,order].join("~"));
  });
  function filings(k,year=2023,pct=db.defaults.surge,start="all",scroll=true){
    tab("history");history.show(k,year,pct,start);if(scroll)jump("history");
  }
  const base=()=>[encode(z.settings),z.origins.join(","),excluded.join(","),chosen];
  const board=IntakeBoard.create(db,extra=>save(["trucks",...base(),extra].join("~")),jump,
    ()=>{local(z.origins,z.settings,excluded,chosen);jump("local")},
    (ids,key)=>{local(ids,db.defaults,[],ids[0],false);trucks(null,key,true)});
  function trucks(params=null,key="",scroll=false){
    if(inactive){noCase(inactive);return}
    if(!z)local(home,db.defaults,[],home[0],false);
    tab("trucks");
    board.show(z,params,key);
    if(scroll)jump("trucks");
  }
  function address(){
    save(["local",...base()].join("~"));
  }
  function inspect(k,scroll=true,persist=true){
    guard(z.origins.includes(k) || Object.hasOwn(z.receivers,k),"Site is outside this comparison");
    chosen=k;
    IntakeEvidence.detail(db,z,k,filings);
    if(persist)address();
    if(scroll)jump("evidence");
  }
  function toggle(k){
    const next=excluded.includes(k)?excluded.filter(v=>v!==k):[...excluded,k];
    local(z.origins,z.settings,next,k);
    el("toggle-"+k).focus({preventScroll:true});
  }
  function update(persist){
    const {origins,settings:cfg}=z;
    const test=z.tests[cfg.mode],amount=test.cuts_kg.demand;
    const pair=origins.length===2;
    const n=Object.keys(z.receivers).length;
    const additional=Math.max(0,...Object.values(z.receivers).map(r=>r.loss_if_removed_kg));
    for(const [id,v] of Object.entries(cfg))el(id).value=String(v);
    el("assume").textContent=assumptions[cfg.mode];
    el("priority").disabled=!pair;
    el("first").value=origins[0];
    el("second").value=origins[1]??"";
    for(const opt of el("second").options)opt.disabled=opt.value===origins[0];
    el("setting").textContent="2023 · "+cfg.days+" days · "+cfg.loss+"% loss · "+cfg.radius+" km · +"+cfg.surge+"% · "+names[cfg.mode];
    el("stageHeading").textContent=origins.map(name).join(" + ");
    el("mass").textContent=test.missed_kg?fmt(test.missed_kg)+" kg unserved":fmt(amount)+" kg fit the screen";
    const meaning=!n?"No other active point in range.":!test.missed_kg?
      (additional?"A single refusal can break this fit.":"Every single receiver loss still fits."):
      test.overcount_kg===test.missed_kg?"Each fits separately. The joint test counts shared supply once.":
      test.overcount_kg?"Separate searches count "+fmt(test.overcount_kg)+" kg twice.":"Supply falls short even before sharing.";
    el("summary").textContent=fmt(test.moved_kg)+" of "+fmt(amount)+" kg assigned. "+meaning;
    el("notes").textContent=n+" possible receivers · "+excluded.length+" withheld. "+
      (pair?priorities[cfg.priority]+". ":"")+"The numbers above show the final result. Step through the calculation to see how space fills.";
    scene.show(z);
    el("sourceNames").replaceChildren(...origins.flatMap((k,i)=>{
      const label=(i?"B":"A")+" · "+name(k);
      const nodes=[action(label,()=>inspect(k)),action((i?"B":"A")+" · Filings ↗",()=>filings(k))];
      if(db.capacity_ids.includes(k))nodes.push(link(route("capacity",k),(i?"B":"A")+" · State comparison ↗","button"));
      return nodes;
    }));
    IntakeEvidence.roster(db,z,inspect,toggle);
    IntakeEvidence.arithmetic(z);
    cells=IntakeEvidence.sensitivity(db,z,(settings,keep)=>{
      local(origins,settings,keep);
      jump("stage");
    });
    IntakeEvidence.audit(db,z,inspect,step=>{scene.seek(step);jump("stage")});
    inspect(chosen,false,persist);
  }
  function local(ids,cfg=db.defaults,removed=[],focus="",persist=true){
    const next=compare(db,ids,cfg,removed);
    z=next;
    inactive="";
    excluded=removed.slice().sort();
    chosen=focus || ids[0];
    tab("local");
    el("inactive").hidden=true;
    el("scenario").hidden=false;
    update(persist);
  }
  function noCase(k){
    inactive=k;z=null;chosen="";cells=[];
    tab("local");
    el("scenario").hidden=true;
    el("inactive").hidden=false;
    el("inactive").replaceChildren(make("b",name(k)+" · "+IntakeHistory.status[db.sites[k].status]),
      make("p","This ID cannot serve as a 2023 origin. Open its filing history or select an example above."),
      action("Inspect the filings",()=>filings(k)));
    save(k);
  }
  select(el("first"),choicesFor);
  select(el("second"),[["","Only A"],...choicesFor]);
  for(const k of Object.keys(dimensions))select(el(k),choices(db,k));
  select(el("priority"),Object.entries(priorities));
  select(el("mode"),Object.entries(names));
  for(const key of ["first","second"]){
    el(key).onchange=()=>{
      const a=el("first").value,b=el("second").value;
      const ids=a===b?z.origins.slice().reverse():b?[a,b]:[a];
      local(ids,z.settings);
    };
  }
  for(const k of [...Object.keys(dimensions),"priority","mode"]){
    el(k).onchange=()=>{
      const v=el(k).value;
      const cfg={...z.settings,[k]:Object.hasOwn(dimensions,k)?Number(v):v};
      local(z.origins,cfg,k==="radius"?[]:excluded,k==="radius"?z.origins[0]:chosen);
    };
  }
  el("restore").onclick=()=>local(z.origins,z.settings,[],chosen);
  el("again").onclick=()=>jump("stage");
  el("example").onclick=()=>local(home);
  el("fragile").onclick=()=>local(["1000046","1004692"]);
  el("together").onclick=()=>{local(["1007212","1007725"]);el("map").click()};
  el("isolated").onclick=()=>local(["1000216"]);
  el("revision").onclick=()=>filings("1001568");
  el("localTab").onclick=()=>inactive?noCase(inactive):z?local(z.origins,z.settings,excluded,chosen):local(home);
  el("historyTab").onclick=()=>filings(...past,false);
  el("trucksTab").onclick=()=>trucks();
  el("toTrucks").onclick=()=>trucks(null,"",true);
  el("surveyTab").onclick=()=>{
    tab("survey");
    if(surveyCase)survey.show(...surveyCase,false);
    else survey.show(z?.settings??db.defaults);
  };
  function visit(key){
    if(!key){local(home);return}
    if(Object.hasOwn(db.sites,key)){
      if(active(key))local([key]);
      else {inactive=key;z=null;filings(key,2023,db.defaults.surge,"all",false)}
      return;
    }
    const parts=key.split("~");
    guard(parts.length===(parts[0]==="trucks"?11:5),"Invalid saved comparison");
    const [view,first,second,third,last]=parts;
    if(view==="history"){
      guard(Object.hasOwn(db.sites,first) && /^(201[0-9]|202[0-3])$/.test(second) &&
        db.rules.surge.map(String).includes(third) && (last==="all" || Object.hasOwn(db.retrospective,last)),
        "Invalid filing or year");
      if(!active(first)){inactive=first;z=null}
      filings(first,+second,+third,last,false);
      return;
    }
    const cfg=parse(first);
    if(view==="survey"){
      guard(cfg.priority===db.defaults.priority,"Unsupported national priority");
      tab("survey");survey.show(cfg,second,third,last,true,true);
      return;
    }
    guard(["local","trucks"].includes(view) && last,"Invalid interruption");
    local(second.split(","),cfg,third?third.split(","):[],last,view==="local");
    if(view==="trucks")trucks(parts.slice(5));
  }
  proof(db,{...db.pins,capacity:db.capacity_pin,reported:db.summary,road_access_claim:false,observed_transfers:false,spare_capacity_claim:false});
  window.IntakeStudy={selected:()=>structuredClone(z),grid:()=>structuredClone(cells),
    sweep:cfg=>IntakeModel.sweep(db,cfg),calculate:(ids,cfg,removed)=>compare(db,ids,cfg,removed),
    book:()=>document.body.dataset.tab==="trucks"?board.selected():null,fleets:board.national,
    timing:board.timing,
    schedule:(ids,cfg,removed,p,d,k,l,h,r)=>ShiftModel.schedule(db,compare(db,ids,cfg,removed),p,d,k,l,h,r),
    prefix:n=>IntakeScene.prefix(z,n)};
  return visit;
});
