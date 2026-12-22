/* A report can appear in the original population without qualifying for a point comparison. */
const ReviewRecords=(()=>{
  "use strict";
  const {el,make,action,link,row,select,table,facts,fmt,coordinates}=Atlas;
  const {val,display,range,rational,route,stats,sourceLinks,bar}=FieldReview;
  const box=(...parts)=>row("div","box stack",...parts);
  const note=t=>make("p",t,"note");
  const warning=t=>make("p",t,"notice");
  const reasons={shared_permit:"shared permit",shared_swis:"shared SWIS ID",relaxed_only:"relaxed match",closed:"reported closed"};
  function texas(s,k,state,change,look,other){
    const parts=[make("h2","Texas · FY 2024"),note("AS-187 extract · August 31, 2024 · P02 join row "+s.join_row+
      ". Only counted permits enter the state total. FRS rows refer to the program extract.")];
    parts.push(table(["Permit","Counted","Site","Type","Remainder yd³","lb/yd³","Remainder st","FY st","AS-187 row","FRS rows"],
      s.records.map(p=>[p.permit,p.counted?"Yes":"No",p.site_name,p.type,val(p.rem_cy),val(p.rate_lb_cy),
        val(p.rem_tons_st),val(p.tons_fy2024_st),p.row,p.frs_rows.join(", ")||"No chain"]),"Permit evidence"));
    if(s.excluded_for.length){
      parts.push(warning("Outside the comparison · "+s.excluded_for.map(x=>reasons[x]).join(", ")+"."));
      return [box(...parts)];
    }
    parts.push(facts([["Through 2023",s.reported_cumulative_t+" t"],["Additional 8 months",s.extrapolated_t+" t at the 2023 pace"],
      ["Frozen cumulative",fmt(s.cumulative_t)+" t"],["Repeated rows",s.duplicate_rows+" in "+s.years+" years"],
      ["State remainder",val(s.state_st)+" st"],["Federal at source precision",range(s.exact_remainder_st)+" st"],
      ["Federal from frozen join",range(s.p02_remainder_st)+" st"],["Source ratio",s.ratio+" × state remainder"]]));
    if(s.contradictions.length){
      parts.push(warning("Mandatory review. The calculated remainder is negative. Check the design boundary and disposal history. Do not infer closure."));
      return [box(...parts)];
    }
    parts.push(action("Inspect pairs with this file",()=>other(k),"primary"));
    const output=[box(...parts)];
    if(!s.experiments) return output;
    const p=s.records.find(v=>v.counted);
    const controls=make("select"); controls.id="rate";
    select(controls,Object.keys(s.experiments).map(x=>[x,fmt(Number(x))+" lb/yd³"]),state.rate);
    controls.onchange=()=>change(Number(controls.value));
    const result=s.experiments[state.rate];
    const compare=[make("h2","What if the reported conversion changed?"),
      note("Hold "+val(p.rem_cy)+" yd³ at permit "+p.permit+" fixed. Multiply by the trial rate and divide by 2,000. Only this permit changes."),
      row("label","", "Trial conversion",controls),
      stats(["Filed · "+val(p.rate_lb_cy)+" lb/yd³",val(p.rem_tons_st),"short tons"],["Trial range",range(result.state_st),"short tons, rounded out"],
        ["Equality with federal",fmt(rational(s.break_even_lb_cy),2),"lb/yd³, calculated only"]),
      table(["Width","Before","Lost","New","After"],Object.entries(result.changes).map(([w,v])=>
        [w+"%",v.lost.length+v.retained.length,v.lost.length,v.gained.length,v.gained.length+v.retained.length]),
        "Opposite orders involving this site")];
    const changed=result.changes[state.width];
    for(const [field,heading] of [["lost","No longer strict opposites"],["gained","Newly opposite"],["retained","Still opposite"]]){
      const ids=changed[field];
      compare.push(row("details","",make("summary",heading+" at "+state.width+"% · "+ids.length),
        ids.length?row("div","actions",...ids.map(v=>action(v,()=>look(v)))):note("No sites in this group.")));
    }
    compare.push(warning("This test neither corrects the source nor reranks files. Confirm the units and date with the original report."));
    output.push(box(...compare));
    return output;
  }
  function california(s){
    const parts=[make("h2","California · SWIS"),
      note("Dated disposal activities with cubic-yard quantities · P02 join row "+s.join_row+
        ". The federal reconstruction uses the latest of the listed dates for its historical comparison."),
      table(["SWIS","Activity","Date","Remaining yd³","Maximum yd³","Activity row"],s.records.map(r=>[
        r.swis,r.activity,r.on,fmt(rational(r.remaining_cy)),fmt(rational(r.maximum_cy)),r.row]),"Reported activities in cubic yards")];
    if(s.frs_conflict) parts.push(warning("Registry identifiers differ. The nearby name match does not establish common identity."));
    if(s.excluded_for.length) parts.push(warning("Outside the comparison · "+s.excluded_for.map(k=>reasons[k]).join(", ")+"."));
    if(s.screen_unavailable) parts.push(warning(s.screen_unavailable==="mixed_activity_dates"?
      "Different measurement dates. The original benchmark sums these activities. No single-date screen is available.":
      "Activity membership is unresolved. No single-date screen is available."));
    parts.push(facts([["Activity units",s.units.join(", ")],["Observed to comparison date",s.observed_t+" t"],
      ["Extended beyond reports",s.extrapolated_t+" t"],["Calculated balance",s.signed_remainder_t+" t"],
      ["Federal fraction",s.ghgrp_fraction],["State fraction",s.swis_fraction],["Ratio of fractions",s.fraction_ratio]]));
    const b=s.conditional_airspace;
    if(b){
      const max=Math.max(1,b.state_st[1],b.federal_st[1]);
      parts.push(make("h3","Federal amount falls "+b.position+" the conditional state range"),
        bar("State range · short tons",[[b.state_st[0]/max,"cedar"],[(b.state_st[1]-b.state_st[0])/max,"hatched"]],range(b.state_st)),
        bar("Federal · short tons",[[Math.max(0,b.federal_st[1])/max,"mineral"]],range(b.federal_st)),
        note("Hatching spans 0.40–0.90 short tons per cubic yard. A negative federal balance stays in the label and contributes zero length."),
        facts([["Federal less state",range(b.federal_minus_state_st)+" st"]]),
        note("Single reported activity at one date. No density measurement, approval or available tonnage follows."));
    }
    return [box(...parts)];
  }
  function directory(db,state,save,pair){
    const sites=db.sites,tx=db.texas,ca=db.california,inventory=db.inventory;
    const mandatory=tx.checked.mandatory;
    const records={...tx.sites,...ca.sites};
    const ids=Object.keys(sites).sort((a,b)=>sites[a].name.localeCompare(sites[b].name,"en-US")||a.localeCompare(b));
    const findings=k=>inventory.findings.filter(f=>f.facility_id===k);
    const flags=k=>!records[k]?"Unmatched":records[k].excluded_for.length?"Excluded":mandatory.includes(k)?"Mandatory":
      records[k].screen_unavailable?"Mixed dates":sites[k].state==="TX"?"Optional":"Conditional";
    const views={
      "All reporters":()=>true,"Texas":k=>sites[k].state==="TX","California":k=>sites[k].state==="CA",
      "Optional Texas files":k=>tx.optional.includes(k),"Mandatory August reviews":k=>mandatory.includes(k),
      "Year-end negatives":k=>findings(k).some(f=>f.kind==="negative_remaining"),
      "Unit finding":k=>findings(k).some(f=>f.kind==="unit_as_rate_field"),
      "Incomplete federal history":k=>!!inventory.incomplete[k],"No state link":k=>!records[k],
      "Outside comparison":k=>records[k]?.excluded_for.length,"SWIS registry conflict":k=>records[k]?.frs_conflict,
      "Mixed activity dates":k=>records[k]?.screen_unavailable};
    const text=k=>[k,sites[k].name,sites[k].county,sites[k].state,...(records[k]?.records??[]).flatMap(r=>
      [r.permit,r.site_name,r.swis,r.name])].join(" ").toLowerCase();
    select(el("filter"),Object.entries(views).map(([name,test])=>[name,name+" · "+ids.filter(test).length]));
    function info(){
      const k=state.site,s=sites[k],linked=records[k];
      const sections=[
        make("div",k+" · "+s.state+" · "+(s.county??"County unavailable")+" · "+flags(k),"eyebrow"),
        make("h2",display(k,sites)),
        note(s.open==="Y"?"Reported open in 2023":"Reported closed in 2023"),
        stats(["Design · t",val(s.design_t),"metric tons"],["Reported intake · t",val(s.annual_t,2),"2023"],
          ["Signed balance · t",val(s.balance_t,2),"December 2023",Number(s.balance_t)<0]),
        facts([["Reported point",coordinates(s.point)],["EPA table and row",s.hh[0]+" · "+s.hh[1]],
          ["Match grade",linked?linked.grade+" · "+({A:"registry",B:"nearby name",R:"relaxed"})[linked.grade]:"No link"]])];
      for(const finding of findings(k)){
        sections.push(warning((finding.kind==="negative_remaining"?"Negative at year end · P02 row "+finding.p02_row:
          "Check "+val(finding.reported_lb_per_cy)+" lb/yd³ · AS-187 row "+finding.as187_row)+". "+finding.resolver));
      }
      if(inventory.incomplete[k]) sections.push(warning("No complete 2023 disposal series. Last annual year · "+
        (inventory.incomplete[k].last_annual_year??"missing")+". No point comparison."));
      const links=sourceLinks(k);
      links.prepend(link(route("intake",k),"Test intake ↗","button primary"));
      sections.push(links);
      const dest=[box(...sections)];
      if(!linked) dest.push(box(make("h3","No state association"),note("This ID stays in the original population. No state amount is imputed.")));
      else if(s.state==="TX") dest.push(...texas(linked,k,state,rate=>{
        state.rate=rate; save(); info(); el("rate").focus({preventScroll:true});
      },look,pair));
      else dest.push(...california(linked));
      el("evidenceInfo").replaceChildren(...dest);
    }
    const pager=Atlas.pager(k=>[make("b",display(k,sites)),make("small",sites[k].state+" · "+k+" · "+flags(k))],k=>{
      state.site=k; pager.mark(k); info();save();Atlas.scrollToResult("evidenceInfo");
    });
    function filter(){
      const test=views[el("filter").value],tokens=Atlas.terms(el("search").value);
      const keep=ids.filter(k=>test(k) && tokens.every(t=>text(k).includes(t)));
      if(!keep.includes(state.site) && keep.length){state.site=keep[0];save()}
      pager.show(keep,state.site);
      if(keep.length) info();
      else el("evidenceInfo").replaceChildren(box(make("h3","No matching records"),note("Clear the search or select another group.")));
    }
    function look(k,jump=true,subset="All reporters"){
      state.site=k;el("search").value="";el("filter").value=subset;
      filter();save();
      if(jump){
        const dest=el(matchMedia("(max-width: 850px)").matches?"evidenceInfo":"ledger");
        dest.focus({preventScroll:true});dest.scrollIntoView({block:"start"});
      }
    }
    el("search").oninput=filter;
    el("filter").onchange=filter;
    for(const id of mandatory) el("mandatoryButtons").append(action(id,()=>look(id,true,"Mandatory August reviews")));
    const slides={rateExample:"1002514",badlands:"1000046",mixed:"1004010"};
    for(const [id,k] of Object.entries(slides)) el(id).onclick=()=>look(k);
    el("mandatoryExample").onclick=()=>look(mandatory[0],true,"Mandatory August reviews");
    el("coverage").append(table(["State","Reporters","Linked","Excluded after link","Without link","Comparison"],
      [["Texas",tx.matched+tx.unmatched.length,tx.matched,tx.matched-tx.eligible,tx.unmatched.length,tx.eligible],
       ["California",ca.hh_facilities,ca.matched,ca.excluded,ca.unmatched.length,ca.matched-ca.excluded]],"Complete populations"));
    return {look,info};
  }
  return {directory};
})();
