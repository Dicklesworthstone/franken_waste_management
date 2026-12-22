/* Use one fixed population for the survey. Case-specific withdrawals are deliberately absent. */
const IntakeSurvey=(()=>{
  "use strict";
  const {el,make,row,select,table,fmt,action,terms}=Atlas;
  const {guard,display,stats,bar}=FieldReview;
  const {names}=IntakeHistory;
  const dimensions={days:"Days",radius:"Radius",loss:"Intake lost",surge:"Extra pace"};
  const suffix={days:" days",radius:" km",loss:"%",surge:"%"};
  const choices=(db,id)=>db.rules[id].map(v=>[v,v+suffix[id]]);
  const filters={
    falseFit:["Each fits alone",r=>r.gap>0 && r.gap===r.excess],
    counted:["Shared supply counted twice",r=>r.excess>0],
    fragile:["Fits until a receiver declines",r=>!r.gap && r.worst>0],
    steady:["Fits after any one loss",r=>!r.worst],
    empty:["No alternative point",r=>!r.receivers],
    pairs:["All pairs",r=>r.origins.length===2],
    singles:["All singles",r=>r.origins.length===1],
    all:["All cases",()=>true]
  };
  const sorts={gap:"Largest gap",excess:"Most overlap",worst:"Worst one lost",demand_kg:"Highest demand",name:"Alphabetical"};
  function overview(totals,mode){
    const a=totals.singles,b=totals.pairs,selected=b[mode];
    el("surveySummary").replaceChildren(stats(
      ["Pairs that fit",fmt(selected.covered)+" / "+fmt(b.count),names[mode]],
      ["Each fits alone",fmt(selected.false_fit),"but cannot fit together",true],
      ["After any one loss",fmt(selected.survives_any_one),"pairs still fit"],
      ["Single origins",fmt(a[mode].covered)+" / "+fmt(a.count),"fit the same assumptions"]));
    const boxes=[make("h2","How much changes with the rule?")];
    for(const group of ["pairs","singles"]){
      const t=totals[group];
      const data=IntakeModel.modes.map(k=>{
        const q=t[k];
        return [names[k],q.covered,q.survives_any_one,...(group==="pairs"?[q.double_counted,q.false_fit]:[])];
      });
      const grid=table(["Limit","Fit","Still fit",...(group==="pairs"?["Overcount","Only fit separately"]:[])],data,
        fmt(t.count)+" "+group+" · "+t.no_neighbor+" without an alternative point");
      grid.querySelectorAll("tbody tr")[IntakeModel.modes.indexOf(mode)].dataset.selected="";
      boxes.push(grid);
    }
    boxes.push(make("p","Still fit tests each receiver loss in turn. Overcount includes cases where the separate searches already fell short. This comparison keeps two interrupted sites out of both searches.","note"));
    el("totals").replaceChildren(...boxes);
  }
  function create(db,open,save){
    let report=null,held=null,options=[],frame=null,selection="";
    const name=k=>display(k,db.sites);
    const state=k=>db.sites[k].state;
    const id=key=>"survey-"+key;
    function pick(key){
      const r=options.find(v=>v.id===key);
      selection=r?.id??"";
      pager.mark(selection);
      if(!r){
        el("sampleInfo").replaceChildren(make("h3","No matching cases"),make("p","Clear the search or select a different group."));
      }else{
        const describe=IntakeModel.modes.map(m=>{
          const [gap]=r[m];
          return bar(names[m],[[1-gap/r.demand_kg,"cedar"],[gap/r.demand_kg,"hatched"]],fmt(gap)+" kg missed");
        });
        const max=r.demand_kg-r.gap;
        const title=r.gap===r.excess && r.gap?"Each would fit separately. Joint supply falls short.":
          r.gap?"The screen leaves a gap.":r.worst?"One refusal can break this fit.":"The fit survives any single receiver loss.";
        el("sampleInfo").replaceChildren(make("div",r.origins.map(k=>state(k)+" · "+k).join("  /  "),"eyebrow"),
          make("h2",r.title),make("p",title),stats(["Demand · kg",fmt(r.demand_kg),r.receivers+" other points"],
            ["Moved · kg",fmt(max),fmt(r.excess)+" kg overcounted alone"],["Gap · kg",fmt(r.gap),"worst one lost · "+fmt(r.worst),r.gap>0]),
          ...describe,make("p","Hatching shows the unmet share. The sum across both origins stays the same for any split of that maximum.","note"),
          action("Inspect this interruption →",()=>open(r.origins.slice(),{...frame}),"primary"));
      }
      save(frame,selection,el("filter").value,el("sort").value);
    }
    const pager=Atlas.pager(key=>{
      const r=options.find(v=>v.id===key);
      return [make("b",r.title),make("small",r.origins.map(state).join(" / ")+" · "+
        (r.gap?fmt(r.gap)+" kg missed":r.worst?"At risk after one loss":"Survives one loss"))];
    },key=>{pick(key);Atlas.scrollToResult("sampleInfo")});
    function filter(keep,strict=false){
      const words=terms(el("search").value);
      const order=el("sort").value;
      const test=filters[el("filter").value][1];
      options=held.filter(r=>test(r) && words.every(t=>r.label.includes(t)));
      options.sort((a,b)=>(order==="name"?a.title.localeCompare(b.title,"en-US"):b[order]-a[order])||a.id.localeCompare(b.id));
      const selected=options.find(r=>r.id===keep)?.id??options[0]?.id??"";
      guard(!strict || selected===keep || !keep,"Invalid national case");
      pager.show(options.map(r=>r.id),selected);
      pick(selected);
    }
    function show(cfg,focus="",group="falseFit",order="gap",clear=true,strict=false){
      guard(Object.hasOwn(filters,group) && Object.hasOwn(sorts,order),"Unknown case list");
      IntakeModel.validate(db,cfg);
      frame={...cfg,priority:db.defaults.priority};
      if(!report || !Object.keys(dimensions).every(k=>report.settings[k]===cfg[k]))report=IntakeModel.sweep(db,cfg);
      for(const k of Object.keys(dimensions)) el(id(k)).value=cfg[k];
      el("surveyMode").value=cfg.mode;
      if(clear)el("search").value="";
      el("sort").value=order;
      held=report.rows.map(r=>{
        const [gap,excess,worst]=r[cfg.mode],title=r.origins.map(name).join(" + ");
        const label=[title,...r.origins,...r.origins.map(state)].join(" ").toLowerCase();
        return {...r,id:r.origins.join(","),title,label,gap,excess,worst};
      });
      const types=Object.entries(filters).map(([key,[text,test]])=>[key,text+" · "+fmt(held.filter(test).length)]);
      select(el("filter"),types,group);
      overview(report.totals,cfg.mode);
      filter(focus,strict);
    }
    for(const [k,text] of Object.entries(dimensions)){
      const control=make("select");control.id=id(k);select(control,choices(db,k));
      control.onchange=()=>show({...frame,[k]:Number(control.value)},selection,el("filter").value,el("sort").value,false);
      el("surveyControls").append(row("label","",text,control));
    }
    select(el("sort"),Object.entries(sorts));
    select(el("surveyMode"),Object.entries(names));
    el("surveyMode").onchange=()=>show({...frame,mode:el("surveyMode").value},selection,el("filter").value,el("sort").value,false);
    el("sort").onchange=el("filter").onchange=el("search").oninput=()=>filter("");
    el("resetSurvey").onclick=()=>show(db.defaults);
    return {show};
  }
  return {create,choices,dimensions};
})();
