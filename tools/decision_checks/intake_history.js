/* Keep missing filings, zero values and revisions to prior periods visible. */
const IntakeHistory=(()=>{
  "use strict";
  const {el,make,mapNode,row,link,action,fmt,coordinates,select,table,facts}=Atlas;
  const {route,stats,display,sourceLinks,svg,bar,val}=FieldReview;
  const status={active:"Open with positive intake",closed:"Reported closed",missing_intake:"Annual intake missing",
    no_report:"No 2023 report",zero_intake:"Zero intake",unknown_status:"Opening status missing"};
  const names={pace:"Pace only",reserve:"Reserve a year",peak:"Prior peak"};
  const yes=v=>v==null?"Unknown":v?"Yes":"No";
  const years=Array.from({length:14},(_,i)=>2010+i);
  const mass=t=>t==null?"—":t+" t";
  const tag=r=>!r?"No filing":r.open==="Y"?"Open":r.open==="N"?"Closed":"Unknown";
  function annual(series,selected,choose){
    const w=630,h=256,base=211;
    const chart=svg(w,h,"Annual intake by reporting year, in metric tons");
    const max=Math.max(1,...years.map(y=>Number(series[y]?.annual_t??0)));
    for(const f of [0,.5,1]){
      const y=base-f*176;
      chart.append(mapNode("line",{x1:8,y1:y,x2:w-8,y2:y,stroke:"#bfcdc1"}),
        mapNode("text",{x:8,y:y-7,fill:"#456058","font-size":14},fmt(max*f)+" t"));
    }
    years.forEach((year,i)=>{
      const x=22+i*42,t=series[year]?.annual_t;
      const height=t==null?0:176*Number(t)/max;
      const description=year+" · "+(t==null?"no annual amount":t+" metric tons");
      const group=mapNode("g",{role:"button",tabindex:0,"aria-label":description,"aria-pressed":year===selected});
      group.append(mapNode("title",{},description),mapNode("rect",{x,y:27,width:40,height:222,rx:5,
        fill:year===selected?"#f9e4b9":"transparent","fill-opacity":.65}));
      if(t!=null)group.append(mapNode("rect",{x:x+7,y:base-Math.max(2,height),width:27,height:Math.max(2,height),rx:2,
        fill:year===selected?"#9e421d":"#187560"}));
      else group.append(mapNode("text",{x:x+11,y:base-6,fill:"#637a72","font-size":20},"–"));
      group.append(mapNode("text",{x:x+20,y:237,fill:"#103d39","font-size":17,"text-anchor":"middle"},"’"+String(year).slice(-2)));
      group.onclick=()=>choose(year);
      group.onkeydown=e=>{
        if(e.key==="Enter" || e.key===" "){
          e.preventDefault();choose(year);el("recordChart").querySelector('[aria-pressed="true"]').focus();
        }
      };
      chart.append(group);
    });
    return chart;
  }
  function transition(old,now,year,pct){
    const start=year-1,target=IntakeModel.historical(old,now,pct);
    const content=[make("h3",start+" → "+year+" · annual increase of "+pct+"%")];
    if(!target){
      content.push(make("p",year===2010?"The first filing year has no starting report in this study.":
        "No open starting report with positive intake. This observation stays outside the annual test.","note"));
    }else{
      const result=target.observed==null?"Annual intake unknown":target.observed?"Met or exceeded":"Lower";
      content.push(stats(["Stock at start",yes(target.stock),"covers the increased year"],
        ["Trailing high",yes(target.high),"reached the threshold"],["Next report",result,"compared before rounding"]),
        make("p","Annual intake went from "+mass(old.annual_t)+" to "+mass(now?.annual_t)+
          ". The prior peak test "+(target.peak?"includes":"excludes")+" this starting report. Missing stock or an incomplete five-year window fails that test.","note"));
    }
    const step=now?.change;
    content.push(make("h3","Carry the starting balance forward one year"));
    if(step?.status==="comparable"){
      content.push(facts([
        ["Previous balance",mass(old.balance_t)],["Assume the last intake repeats",mass(old.annual_t)],
        ["Carried estimate",mass(step.carry_t)],["Balance from the new filing",mass(now.balance_t)],
        ["Estimate less new balance",mass(step.error_t)],["Revisions to previous years",mass(step.revision_t)+" · "+step.revised_years+" years changed"],
        ["Design change",mass(step.design_delta_t)]]));
      content.push(make("p","Estimate less new balance = new intake − starting intake + revisions to earlier quantities − design change. Revisions to old years can dominate current placement.","note"));
    }else content.push(make("p","No reconciliation · "+(step?.status??"missing ending filing")+".","note"));
    return row("div","inset stack",...content);
  }
  function pooled(db,start,pct){
    const records=Object.entries(db.retrospective).filter(([key])=>start==="all" || key===String(start)).map(([,value])=>value);
    const total=fn=>records.reduce((v,entry)=>v+(fn(entry)??0),0);
    const b=key=>total(r=>r.balance[key]);
    const active=total(r=>r.baselines.active);
    const tests=IntakeModel.modes.map(mode=>{
      const field=k=>total(r=>r.tests[pct][mode][k]);
      return [names[mode],...["screened_in","outside"].flatMap(prefix=>
        ["met","lower","unobserved"].map(suffix=>fmt(field(prefix+"_"+suffix))))];
    });
    const all=b("comparable"),over=b("overstated"),under=b("understated");
    const checked=total(r=>r.tests[pct].pace.screened_in_met);
    const caught=total(r=>r.tests[pct].peak.screened_in_met);
    el("outcomes").replaceChildren(
      stats(["Starting observations",fmt(active),"open with positive intake"],["Next report met +"+pct+"%",fmt(checked),"among all starting observations"],
        ["Prior peak included",fmt(caught),"of those that increased"],["Prior peak excluded",fmt(checked-caught),"of those that increased",true]),
      make("p","For a whole year, ask whether each report meets the starting rule. Compare the next intake with "+
        (100+pct)+"% of the starting amount. The reserve rule needs enough balance for that year. Prior peak adds five consecutive open reports and a peak at least that high.","note"),
      table(["Screen","In · met","In · lower","In · unknown","Out · met","Out · lower","Out · unknown"],tests,
        "Starting years "+(start==="all"?"2010–22":start)+" · inside and outside each screen"),
      make("h3","A separate check on consecutive balances"),
      bar("Estimate too high",[[over/all,"bronze"]],fmt(over)+" of "+fmt(all)),
      bar("Estimate too low",[[under/all,"cedar"]],fmt(under)+" of "+fmt(all)),
      facts([["Equal",fmt(all-over-under)],["Missed a later negative",fmt(b("missed_negative"))],
        ["Predicted a negative in error",fmt(b("false_negative_balance"))],["Past quantities revised in total",fmt(b("net_revision"))],
        ["Design changed",fmt(b("design_change"))],["Different first placement year",fmt(b("different first year"))],
        ["Incomplete inputs",fmt(b("incomplete inputs"))]]),
      make("p","The balance check requires adjacent filings with comparable histories, regardless of open status. Revisions and design changes can occur together. The annual increase setting affects only the first check.","note"));
  }
  function create(db,open,save){
    const namesFor=Object.keys(db.sites).map(k=>[k,display(k,db.sites)+" · "+db.sites[k].state+" · "+k])
      .sort((a,b)=>a[1].localeCompare(b[1],"en-US"));
    select(el("reporter"),namesFor);
    select(el("year"),years.map(y=>[y,y]),2023);
    select(el("startYear"),[["all","2010–22 combined"],...Object.keys(db.retrospective).map(y=>[y,y+" → "+(+y+1)])]);
    for(const id of ["pct","allPct"])select(el(id),db.rules.surge.map(v=>[v,"+"+v+"%"]),db.defaults.surge);
    function show(k,year=2023,pct=+el("pct").value,start=el("startYear").value){
      el("year").value=year;el("reporter").value=k;el("startYear").value=start;
      el("pct").value=el("allPct").value=pct;
      const s=db.sites[k],entries=s.history,r=entries[year];
      const follow=y=>show(k,y);
      el("recordTitle").replaceChildren(make("div",k+" · "+s.state+" · "+status[s.status]+" in the 2023 screen","eyebrow"),
        make("h2",display(k,db.sites)));
      el("recordChart").replaceChildren(annual(entries,year,follow));
      const links=sourceLinks(k);
      if(db.capacity_ids.includes(k))links.prepend(link(route("capacity",k),"State comparison ↗","button"));
      if(s.status==="active")links.prepend(action("Interrupt 2023 intake",()=>open([k]),"primary"));
      el("milestones").replaceChildren(links);
      el("recordInfo").replaceChildren(make("h3",year+" · "+tag(r)),facts([
        ["Annual intake",mass(r?.annual_t)],["Design",mass(r?.design_t)],["Signed balance",mass(r?.balance_t)],
        ["Five-year high",mass(r?.peak_t)],["EPA table and row",r?r.ref.join(" · "):"No report in this study"],
        ["Last reported point",coordinates(s.point)],["Federal registry",s.frs||"Unavailable"]]));
      const msg=s.status==="active"?"A negative calculated balance is a reason to check the source. It does not establish closure.":
        status[s.status]+". No interruption is calculated for this reporter. Choose an open 2023 report with positive intake to run that study.";
      el("historyNote").replaceChildren(make("p",msg,s.status==="active"?"note":"notice"));
      el("bridge").replaceChildren(transition(entries[year-1],r,year,pct));
      const grid=table(["Year","Status","Intake t","Design t","Balance t","Five-year high t","Revision t","EPA table and row"],years.map(y=>{
        const e=entries[y];
        return [action(y,()=>follow(y)),tag(e),e?.annual_t,e?.design_t,e?.balance_t,e?.peak_t,e?.change?.revision_t,e?.ref.join(" · ")];
      }),"Filing series · metric tons");
      grid.querySelectorAll("tbody tr")[year-years[0]].dataset.selected="";
      el("annualNumbers").replaceChildren(grid);
      pooled(db,start,pct);
      save(k,year,pct,start);
    }
    for(const id of ["reporter","year","pct","allPct","startYear"]){
      el(id).onchange=()=>show(el("reporter").value,+el("year").value,+el(id==="allPct"?"allPct":"pct").value);
    }
    el("quarantine").onclick=()=>show("1001568",2023,25,"all");
    return {show};
  }
  return {create,status,names};
})();
