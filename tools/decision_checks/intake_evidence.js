/* The sensitivity table changes two assumptions. Keep every other constraint and source visible. */
const IntakeEvidence=(()=>{
  "use strict";
  const {el,make,action,row,link,table,facts,coordinates,fmt}=Atlas;
  const {display,route,sourceLinks,stats,bar,label}=FieldReview;
  const {names}=IntakeHistory, {modes}=IntakeModel;
  const kg=v=>v==null?"Unknown":fmt(v)+" kg";
  const note=t=>make("p",t,"note");
  const sum=([a,b])=>a+b;
  const km=v=>v==null?"—":fmt(v/1000,3);
  const letter=i=>i?"B":"A";
  function detail(db,z,k,history){
    const s=db.sites[k],r=z.receivers[k],idx=z.origins.indexOf(k);
    const test=z.tests[z.settings.mode];
    const links=sourceLinks(k);
    links.prepend(action("Earlier filings",()=>history(k)));
    if(db.capacity_ids.includes(k))links.prepend(link(route("capacity",k),"State comparison ↗","button"));
    const parts=[make("div",(r?"Receiver":"Origin "+letter(idx))+" · "+k+" · "+s.state,"eyebrow"),
      make("h2",display(k,db.sites)),note(s.name+" · "+s.city+", "+s.state)];
    if(r){
      const limits=r.limits_kg,steps=modes.slice(0,modes.indexOf(z.settings.mode)+1);
      const reasons=steps.filter(m=>(limits[m]??0)===r.accepted_kg);
      const quiet=steps.filter(m=>limits[m]==null);
      const max=Math.max(1,...Object.values(limits));
      parts.push(make("h3",r.excluded?"Withheld for this case":
        kg(r.accepted_kg)+" · limited by "+reasons.map(m=>names[m]).join(" and ")));
      for(const m of modes){
        const v=limits[m];
        parts.push(bar(names[m]+(steps.includes(m)?"":" · unused"),[[(v??0)/max,steps.includes(m)?"cedar":"mineral"]],kg(v)));
      }
      if(quiet.length)parts.push(make("p","Missing "+quiet.map(m=>names[m]).join(" and ")+
        " input. This rule withholds the unknown amount.","notice"));
      if(/\binert\b/i.test(s.name))parts.push(make("p","The recorded name includes “inert”. Verify the permitted material. Try withholding this receiver.","notice"));
      parts.push(facts([["From A",kg(z.allocation_kg[k][0])],...(z.origins.length===2?[["From B",kg(z.allocation_kg[k][1])]]:[]),
        ["Still unused",kg(r.accepted_kg-sum(z.allocation_kg[k]))],
        ["If withheld next",r.excluded?"Already withheld":kg(test.missed_kg+r.loss_if_removed_kg)+" total gap"]]));
    }else{
      const n=test.demand_kg[idx],q=test.quota_kg[idx];
      parts.push(bar("Assigned",[[q/n,"cedar"],[(n-q)/n,"hatched"]],kg(q)+" of "+kg(n)),
        note(kg(n-q)+" remains unserved. Both interrupted origins are excluded from the alternatives."));
    }
    const record=s.history["2023"];
    parts.push(facts([["Annual intake",s.annual_t+" t"],["Design",record.design_t==null?"Unknown":record.design_t+" t"],
      ["Signed balance",s.balance_t==null?"Unknown":s.balance_t+" t"],
      ["2019–23 high",s.peak_t==null?"Incomplete series":s.peak_t+" t"],
      ["Reported point",coordinates(s.point)],["EPA table and row",record.ref.join(" · ")]]),links);
    el("evidence").replaceChildren(...parts);
  }
  function roster(db,z,inspect,toggle){
    const rows=Object.entries(z.receivers).sort((a,b)=>b[1].loss_if_removed_kg-a[1].loss_if_removed_kg ||
      b[1].accepted_kg-a[1].accepted_kg || a[0].localeCompare(b[0]));
    const pair=z.origins.length===2;
    const excluded=rows.filter(([,r])=>r.excluded);
    const gap=z.tests[z.settings.mode].missed_kg;
    el("restore").disabled=!excluded.length;
    const worst=rows[0]?.[1].loss_if_removed_kg??0;
    el("excluded").textContent=excluded.length+" withheld · "+rows.length+" alternative records. "+
      (!rows.length?"No other positive open reporter in range.":!worst?"No single further refusal increases the gap.":
        "Withhold "+display(rows[0][0],db.sites)+" next and the total gap rises to "+kg(gap+worst)+".");
    const previous=el("roster").querySelector(".tableframe");
    const x=previous?.scrollLeft??0,y=previous?.scrollTop??0;
    if(!rows.length){el("roster").replaceChildren();return}
    const grid=table(["Receiver","Use","Extra missed kg","Limit kg","A km",...(pair?["B km"]:[])],rows.map(([k,r])=>{
      const control=action(r.excluded?"Restore":"Withhold",()=>toggle(k));
      control.id="toggle-"+k;
      control.dataset.withheld=String(r.excluded);
      control.setAttribute("aria-label",control.textContent+" "+display(k,db.sites));
      const show=action(display(k,db.sites),()=>inspect(k));
      show.id="record-"+k;
      return [show,control,r.excluded?"—":fmt(r.loss_if_removed_kg),fmt(r.accepted_kg),
        km(r.distance_m[0]),...(pair?[km(r.distance_m[1])]:[])];
    }),"Recalculate after one more withdrawal · great-circle km");
    el("roster").replaceChildren(grid);
    grid.scrollLeft=x;grid.scrollTop=y;
  }
  function sensitivity(db,z,tryCase){
    const {settings:cfg,origins}=z;
    const excluded=Object.keys(z.receivers).filter(k=>z.receivers[k].excluded);
    const values=[make("span","km ↓"),...db.rules.surge.map(p=>make("span","+"+p+"%"))];
    const cells=[];
    for(const radius of db.rules.radius){
      values.push(make("span",radius));
      const group=new Set(IntakeModel.neighbors(db,origins,radius).map(r=>r.id));
      const keep=excluded.filter(k=>group.has(k));
      for(const surge of db.rules.surge){
        const settings={...cfg,radius,surge};
        const plan=IntakeModel.compare(db,origins,settings,keep);
        const result=plan.tests[cfg.mode],gap=result.missed_kg;
        const share=100*gap/sum(result.demand_kg);
        const worst=gap+Math.max(0,...Object.values(plan.receivers).map(r=>r.loss_if_removed_kg));
        const kind=gap?share>=50?"severe":"short":worst?"fragile":"fit";
        const cell=action(gap?share<.1?"<0.1%":share>99.9 && share<100?">99.9%":fmt(share,1)+"%":"Fits",
          ()=>tryCase(settings,keep),kind);
        cell.append(make("small",gap?"missed":worst?"fragile":"stable"));
        cell.id="test-"+radius+"-"+surge;
        cell.setAttribute("aria-pressed",String(radius===cfg.radius && surge===cfg.surge));
        cell.title=radius+" km · +"+surge+"% · "+kg(gap)+" gap · "+kg(worst)+" worst gap after one more withdrawal";
        cell.setAttribute("aria-label",cell.title);
        cells.push({radius,surge,gap,worst});values.push(cell);
      }
    }
    el("sensitivity").textContent=cfg.days+" days · "+cfg.loss+"% lost · "+names[cfg.mode]+". "+
      cells.filter(c=>!c.gap).length+" of "+cells.length+" settings fit. "+
      cells.filter(c=>!c.worst).length+" still fit after each single withdrawal. A cell keeps current exclusions within its radius. Outside exclusions drop from the selected case.";
    el("gridChart").replaceChildren(...values);
    return cells;
  }
  function arithmetic(z){
    const test=z.tests[z.settings.mode];
    const [l,r,s]=test.pools_kg;
    const [lo,hi]=test.first_range_kg;
    const labels={demand:"Total displaced",first:"B plus all supply A can reach",second:"A plus all supply B can reach",combined:"All distinct supply"};
    el("bounds").replaceChildren(...modes.map(m=>{
      const row=z.tests[m],n=sum(row.demand_kg);
      return bar(names[m]+(m===z.settings.mode?" · selected":""),[[row.moved_kg/n,"cedar"],[row.missed_kg/n,"hatched"]],kg(row.missed_kg)+" missed");
    }),make("p","Hatching shows the fraction left over. The reserve protects a full normal year. Prior peak also limits the extra pace to the largest of five complete annual totals less the current pace.","note"),
    label("Only A can reach",kg(l)),...(z.origins.length===2?[label("Only B can reach",kg(r)),label("Both can reach",kg(s))]:[]),
    label("Separate searches would assign",kg(test.apart_kg)),label("Counted twice",kg(test.overcount_kg)));
    el("math").replaceChildren(...Object.entries(test.cuts_kg).map(([k,v])=>label(labels[k],kg(v)+(test.moved_kg===v?" · binding":""))),
      label("Feasible from A",kg(lo)+" to "+kg(hi)),
      note(z.origins.length===1?"For a single origin, B contributes zero.":"The proportional rule gives A its demand share of the maximum, rounded to the nearest kg and clipped to this interval. A takes a tie."));
  }
  function audit(db,z,inspect,step){
    const name=k=>display(k,db.sites);
    const test=z.tests[z.settings.mode];
    el("allocation").replaceChildren(table(["Origin","Displaced kg","Assigned kg","Unserved kg"],
      z.origins.map((k,i)=>[letter(i)+" · "+name(k),fmt(test.demand_kg[i]),fmt(test.quota_kg[i]),fmt(test.demand_kg[i]-test.quota_kg[i])]),
      "Final split"),table(["Receiver","A kg","B kg","Total kg","Unused kg","A metres","B metres"],Object.entries(z.receivers).map(([k,v])=>{
        const q=z.allocation_kg[k];
        return [action(name(k),()=>inspect(k)),fmt(q[0]),fmt(q[1]),fmt(sum(q)),fmt(v.accepted_kg-sum(q)),...v.distance_m.map(m=>fmt(m))];
      }),"Final assignments · a dash means outside the screen or no second origin"));
    el("price").replaceChildren(stats(["Distance comparison",fmt(Number(z.kg_m)/1e6,2),"metric ton-km"],
      ["Exact kg·m",z.kg_m,"at the selected split"]));
    el("pathList").replaceChildren(table(["Step","From","To","Assigned kg","Move A to","Net metres per kg"],
      z.steps.map((s,i)=>[action("Review "+(i+1),()=>step(i+1)),letter(s.origin),name(s.receiver),fmt(s.kg),
        s.reassign_to?name(s.reassign_to):"Direct",fmt(s.delta_m)]),"Assignment steps · metres include any simultaneous exchange"));
  }
  return {detail,roster,sensitivity,arithmetic,audit};
})();
