/* Compute the national comparison only on request. Keep the local case intact until a row is opened. */
const FleetView=(()=>{
  "use strict";
  const {el,action,row,make,table,fmt,terms,select}=Atlas;
  const {stats,display}=FieldReview;
  const {variants,delta}=FleetModel;
  const labels={base:"16 trucks",fresh:"32 rebooked",protected:"32 · keep 16"};
  const positive=r=>r.fresh.delivered_kg>r.base.delivered_kg;
  const suffix=n=>n>0?"+"+fmt(n):fmt(n);
  const filters={
    loss:["One origin loses",r=>r.loss_kg,v=>v.loss_kg],
    gain:["Total rises, one loses",r=>r.loss_kg && positive(r),r=>r.loss_kg],
    help:["Keeping slots helps",r=>delta(r)>0,delta],
    trade:["Keeping slots costs kg",r=>delta(r)<0,r=>-delta(r)],
    same:["Same total either way",r=>!delta(r),r=>r.assigned_kg],
    ceiling:["Cannot finish with 16",r=>r.base.unavoidable_kg,r=>r.base.unavoidable_kg],
    unclear:["16 behind, cause open",r=>!r.base.unavoidable_kg && r.base.pending_kg,r=>r.base.pending_kg],
    covered:["Everything fits with 16",r=>!r.base.total_gap_kg,r=>r.demand_kg],
    none:["No assignment",r=>!r.assigned_kg,r=>r.demand_kg],
    all:["All cases",()=>true,r=>r.demand_kg]
  };
  function comparison(db,study,active,open){
    const lines=variants.map(k=>{
      const r=study[k],button=action(labels[k],()=>open(k));
      button.setAttribute("aria-pressed",String(k===active));
      return [button,...study.origins.map((_,i)=>fmt(r.by_origin_kg[i])),
        fmt(r.delivered_kg),fmt(r.pending_kg),fmt(r.trips),fmt(r.gate_wait_min)];
    });
    const columns=["Fleet","A",...(study.origins.length===2?["B"]:[]),"Total kg","Waiting kg","Trips","Wait min"];
    const box=table(columns,lines,active?"Delivered kg at standard settings · selected row highlighted":
      "Delivered kg at standard settings · your custom schedule is above");
    if(active)box.querySelectorAll("tbody tr")[variants.indexOf(active)].dataset.selected="";
    el("scenarioTable").replaceChildren(box);
    const lost=study.origins.findIndex((_,i)=>study.fresh.by_origin_kg[i]<study.base.by_origin_kg[i]);
    const gap=study.fresh.delivered_kg-study.base.delivered_kg;
    const cost=delta(study);
    const find=lost<0?study.origins.length===2?"Neither origin loses service.":"":"But "+
      display(study.origins[lost],db.sites)+" loses "+fmt(study.loss_kg)+" kg.";
    const kept=cost===0?"Keeping the original slots gives the same total as rebooking.":
      "Keeping the original slots moves "+fmt(Math.abs(cost))+" kg "+(cost>0?"more":"less")+" than rebooking.";
    el("fleetFinding").textContent=study.assigned_kg?
      ("Rebooking with 32 trucks "+(gap?"moves "+fmt(Math.abs(gap))+" kg "+(gap>0?"more":"less")+
        " overall.":"moves the same total.")+" "+find+" "+kept).replace(/  +/g," "):
      "No assignment for a fleet to carry. Use Change interruption to try a different screen.";
  }
  function nationwide(report){
    const out=report.totals,b=out.pairs;
    const totals=stats(["Pairs with less service",fmt(b.loses_service)+" / "+fmt(b.cases),"at one origin when rebooked",true],
      ["Despite a larger total",fmt(b.loses_despite_gain),"of those pairs"],
      ["Keeping slots helps",fmt(b.protect_more),"pairs move more than rebooking"],
      ["Keeping slots costs kg",fmt(b.protect_less),"pairs move less than rebooking"]);
    const summary=Object.entries(out).map(([k,s])=>table(
      ["Fleet","All demand","All assigned*","Proven delay","Other delay","Improved","Worse"],variants.map(v=>{
        const r=s[v];
        return [labels[v],r.all_displaced,r.all_assigned_positive,r.provable_shortfall,r.unsettled,r.better,r.worse];
      }),fmt(s.cases)+" "+k+" · "+fmt(s.all_assigned)+" fit the intake screen · "+fmt(s.some_assigned)+" assigned at least 1 kg"));
    el("fleetTotals").replaceChildren(totals,...summary,make("p",
      "* All assigned counts cases with a positive assignment that gets delivered in full. Proven delay means the resource ceiling rules out completing it. Other delay means this order falls short with no such proof. Improved and worse compare total kg with 16 trucks. All demand includes the original intake gap.","note"));
  }
  function create(db,open){
    const take=8;
    let results=null,offset=0;
    const name=k=>display(k,db.sites);
    function draw(){
      const words=terms(el("fleetFind").value);
      const n=+el("fleetGroup").value;
      const [,test,score]=filters[el("fleetFilter").value];
      const rows=results.rows.filter(r=>(!n || r.origins.length===n) && test(r) &&
        words.every(w=>r.origins.some(k=>(name(k)+" "+k+" "+db.sites[k].state).toLocaleLowerCase("en-US").includes(w))))
        .sort((a,b)=>score(b)-score(a)||a.origins.join().localeCompare(b.origins.join(),"en-US"));
      const here=rows.slice(offset,offset+take);
      el("fleetCount").textContent=rows.length?fmt(offset+1)+" – "+fmt(offset+here.length)+" of "+fmt(rows.length):
        "No matches. Try All cases or clear the search.";
      el("fleetBack").disabled=!offset;
      el("fleetNext").disabled=offset+take>=rows.length;
      const lines=here.map(r=>{
        const label=row("div","",...r.origins.flatMap((id,i)=>[make("b",(i?"B":"A")+" · "+name(id)),
          make("small",db.sites[id].state+" · "+id)]));
        const choices=variants.map(k=>{
          const out=r[k];
          const button=action(fmt(out.delivered_kg),()=>open(r.origins,k));
          button.setAttribute("aria-label",labels[k]+" for "+r.origins.map(name).join(" + ")+" · "+fmt(out.delivered_kg)+" kg");
          button.append(make("small",r.origins.map((_,i)=>(i?"B ":"A ")+fmt(out.by_origin_kg[i])).join(" · ")));
          return button;
        });
        return [label,...choices,fmt(r.loss_kg),suffix(delta(r))];
      });
      el("fleetRows").replaceChildren();
      if(here.length) el("fleetRows").append(table(["Sites",...variants.map(k=>labels[k]),"Loss at one origin","Kept − rebooked"],
        lines,"Click a total to inspect trips · all figures in kg"));
    }
    select(el("fleetFilter"),Object.entries(filters).map(([k,v])=>[k,v[0]]),"loss");
    select(el("fleetGroup"),[[0,"Singles and pairs"],[2,"Pairs"],[1,"Single origins"]]);
    el("fleetGroup").onchange=()=>{
      if(el("fleetGroup").value==="1" && ["loss","gain"].includes(el("fleetFilter").value))el("fleetFilter").value="all";
      offset=0;draw();
    };
    el("fleetFilter").onchange=el("fleetFind").oninput=()=>{offset=0;draw()};
    el("fleetBack").onclick=()=>{offset-=take;draw()};
    el("fleetNext").onclick=()=>{offset+=take;draw()};
    function run(){
      if(results || el("runFleet").disabled)return;
      el("runFleet").disabled=true;
      const cases=FleetModel.cases(db),rows=[];
      const progress=make("progress"),line=make("span","Calculating locally…");
      progress.max=cases.length;
      progress.value=0;
      progress.setAttribute("aria-label","Cases complete");
      el("fleetProgress").replaceChildren(line,progress);
      function batch(){
        const start=performance.now();
        do{
          const plan=IntakeModel.compare(db,cases[rows.length],db.defaults);
          rows.push(FleetModel.compare(db,plan));
        }while(rows.length<cases.length && performance.now()-start<22);
        progress.value=rows.length;
        line.textContent=fmt(rows.length)+" / "+fmt(cases.length)+" cases checked";
        if(rows.length<cases.length){requestAnimationFrame(batch);return}
        results=FleetModel.summarize(db,rows);
        nationwide(results);
        el("fleetProgress").textContent=fmt(rows.length*variants.length)+" schedules complete on this device.";
        el("fleetResults").hidden=false;
        el("runFleet").hidden=true;
        draw();
      }
      requestAnimationFrame(batch);
    }
    el("runFleet").onclick=run;
    return {run,results:()=>structuredClone(results)};
  }
  return {create,comparison};
})();
