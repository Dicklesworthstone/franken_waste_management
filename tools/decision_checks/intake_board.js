/* Persist reproducible assumptions, excluding chart focus and search state. */
const IntakeBoard=(()=>{
  "use strict";
  const {el,select}=Atlas;
  const {guard,display}=FieldReview;
  const {keys,calendar,schedule}=ShiftModel;
  const suffix={trucks:"",payload_t:" t",loaders:"",bays:"",hours:" h",load_min:" min",
    unload_min:" min",speed:" km/h",detour:"%",weekday:""};
  const gaps={5:"Mon – Fri",6:"Mon – Sat",7:"Every day"};
  const dispatch={oldest:"Oldest work",quick:"Earliest return",far:"Longest drive"};
  const value=(k,v)=>k==="strategy"?dispatch[v]:k==="week"?gaps[v]:v+suffix[k];
  function create(db,save,jump,change,open){
    const {choices,defaults}=db.shift_rules;
    const name=k=>display(k,db.sites);
    const cal=ShiftCalendar.create(db,pick);
    const national=FleetView.create(db,open);
    const dates=GateTimingView.create(db,(strategy,day,closed,response)=>{
      cal.reset();
      refresh({p:{...opts.p,strategy},day,closed,lost:closed?day:null,hold:0,response},
        "Date comparison opened with no protected appointments.");
      jump("shiftOverview");
    },cal.date);
    const control=k=>el("t-"+k);
    const fresh=()=>({p:{...defaults},hold:0,day:1,closed:null,lost:null,response:"rebook"});
    const variant=key=>{
      const {trucks,hold}=db.fleet_variants[key];
      return {...fresh(),p:{...defaults,trucks},hold};
    };
    for(const k of keys)select(control(k),choices[k].map(v=>[v,value(k,v)]));
    let plan=null,caseKey="",opts=fresh(),book=null,records=[],reference=null;
    function encode(o){
      return [keys.map(k=>o.p[k]).join(","),o.day,o.closed??"",o.lost??"",o.hold,o.response].join("~");
    }
    function parse(parts){
      const [text,d,id,l,h,response]=parts,values=text.split(",");
      const p=Object.fromEntries(keys.map((k,i)=>[k,typeof defaults[k]==="number"?Number(values[i]):values[i]]));
      const decoded={p,day:+d,closed:id||null,lost:l?+l:null,hold:+h,response};
      guard(parts.length===6 && parts.join("~")===encode(decoded),"Malformed truck comparison");
      return decoded;
    }
    function sync(reason=""){
      const {p,closed,lost,hold}=opts;
      for(const k of keys)control(k).value=String(p[k]);
      select(control("hold"),[[0,"None · rebook all"],
        ...choices.trucks.filter(n=>n<p.trucks).map(n=>[n,n+" original trucks"])],hold);
      control("hold").disabled=p.trucks===1;
      el("holdMeaning").textContent=hold?"Keep the "+hold+"-truck schedule under these conditions. Only the "+
        (p.trucks-hold)+" extra trucks per origin look for openings.":
        "Choose a smaller fleet to protect its slots and loads. Extra trucks can use the gaps.";
      const gates=Object.keys(book.bounds.receivers);
      select(control("closed"),[["","No closure"],...gates.map(k=>[k,name(k)+" · "+k])],closed??"");
      control("closed").disabled=el("tryClosure").disabled=gates.length===0;
      const shifts=book.shifts.filter(s=>s.open).map(s=>[s.day,cal.date(p,s.day)]);
      select(control("lost"),closed?shifts:[["","Select a gate first"]],lost??"");
      control("lost").disabled=!closed;
      control("response").disabled=!closed;
      control("response").value=opts.response;
      el("controlFeedback").textContent=reason;
    }
    function pick(d,keep=true){
      guard(Number.isInteger(d) && d>=1 && d<=records.length,"Unknown shift");
      opts.day=d;
      book.detail=records[d-1];
      cal.show(book);
      if(keep)save(encode(opts));
    }
    function active(){
      return FleetModel.variants.find(key=>{
        const r=variant(key);
        return !opts.closed && opts.hold===r.hold && keys.every(k=>opts.p[k]===r.p[k]);
      });
    }
    function refresh(o,reason=""){
      const days=[];
      const next=schedule(db,plan,o.p,o.day,o.closed,o.lost,o.hold,o.response,days);
      opts=o;book=next;records=days;
      sync(reason);
      ShiftLimits.headline(db,plan,book);
      ShiftLimits.evidence(db,book);
      ShiftLimits.holding(db,book,d=>{pick(d);jump("shiftOverview")});
      dates.sync(plan,book,caseKey);
      FleetView.comparison(db,reference,active(),standard);
      pick(o.day);
    }
    function standard(key){
      cal.reset();
      refresh(variant(key),"Standard hours, vehicle settings and receiving days restored. No one-day closure.");
      jump("shiftOverview");
    }
    function show(z,params=null,key=""){
      const scenarioInputs=JSON.stringify([z.origins,Object.keys(db.defaults).map(k=>z.settings[k]),
        Object.keys(z.receivers).filter(k=>z.receivers[k].excluded)]);
      const changed=scenarioInputs!==caseKey;
      const o=params?parse(params):key?variant(key):changed?fresh():opts;
      plan=z;
      if(changed){
        reference=FleetModel.compare(db,z);
        cal.reset();
        caseKey=scenarioInputs;
      }
      refresh(o);
    }
    function adjust(){
      const p=Object.fromEntries(keys.map(k=>[k,typeof defaults[k]==="number"?+control(k).value:control(k).value]));
      const o={...opts,p,hold:+control("hold").value};
      const feedback=[];
      if(o.hold>=p.trucks){
        o.hold=0;
        feedback.push("Fleet is now too small to preserve these appointments. Rebooking all trucks.");
      }
      const work=calendar(db,p,plan.settings.days);
      if(o.closed && !work.includes(o.lost)){
        o.closed=o.lost=null;
        o.response="rebook";
        feedback.push("The closure fell on a new day off. Select a gate again to reschedule it.");
      }
      refresh(o,feedback.join(" "));
    }
    for(const k of [...keys,"hold"])control(k).onchange=adjust;
    function close(k){
      const work=calendar(db,opts.p,plan.settings.days);
      const lost=k?(work.find(d=>d>=opts.day)??work.at(-1)):null;
      refresh({...opts,closed:k,lost,day:lost??opts.day,response:k?opts.response:"rebook"},
        k?"Gate closed on day "+lost+". The assignment stays fixed.":"Closure lifted.");
    }
    control("closed").onchange=()=>close(control("closed").value||null);
    control("response").onchange=()=>refresh({...opts,response:control("response").value,day:opts.lost});
    control("lost").onchange=()=>{
      const d=+control("lost").value;
      refresh({...opts,lost:d,day:d});
    };
    el("tryClosure").onclick=()=>{
      const gates=book.bounds.receivers;
      const key=Object.keys(gates).sort((a,b)=>gates[b].assigned_kg-gates[a].assigned_kg || a.localeCompare(b))[0];
      close(key);jump("shiftOverview");
    };
    control("day").oninput=()=>pick(+control("day").value,false);
    control("day").onchange=()=>save(encode(opts));
    for(const id of ["yesterday","dayBack"])el(id).onclick=()=>pick(opts.day-1);
    for(const id of ["tomorrow","dayNext"])el(id).onclick=()=>pick(opts.day+1);
    el("toTrips").onclick=()=>jump("appointment");
    el("toFleet").onclick=()=>{jump("fleetStudy");national.run()};
    el("openSettings").onclick=el("seeSettings").onclick=()=>jump("truckControls");
    el("seeTiming").onclick=()=>jump("timing");
    el("seeHolding").onclick=()=>jump("yard");
    el("yardBack").onclick=el("timingBack").onclick=()=>jump("shiftOverview");
    el("backOverview").onclick=()=>jump("shiftOverview");
    el("shiftReset").onclick=()=>standard("base");
    el("changePlan").onclick=change;
    el("colorado").onclick=()=>open(["1003911","1006044"],"fresh");
    el("texasPair").onclick=()=>open(["1004491","1006817"],"protected");
    return {show,national:national.results,timing:dates.results,selected:()=>structuredClone(book)};
  }
  return {create};
})();
