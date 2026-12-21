/* The isolated state study never adds a point to the national or EPA inventories. */
(() => {
  "use strict";
  const {el,make,mapNode,link,action,row,select,table,facts,fmt,coordinates}=Atlas;
  const data=Atlas.open(), records=data.records, stats=data.summary;
  if (!data.isolated || data.tier!=="T3" || data.export_authorized!==false || data.decision_grade!==false ||
      !data.retrospective_only || data.site_forecast!==false || data.closure_determined!==false)
    throw new Error("Wrong Georgia evidence lane");
  const counties=Object.entries(data.counties).sort(([,a],[,b])=>a.name.localeCompare(b.name));
  const codes=Object.keys(records).sort((a,b)=>{
    const x=records[a], y=records[b];
    return (y.year||9999)-(x.year||9999) || x.kind.localeCompare(y.kind) || x.row-y.row;
  });
  const names={register:"Register",capacity:"Capacity",tonnage:"Tons"};
  const label=r=>names[r.kind]+(r.year?" "+r.year:"")+" · row "+r.row;
  const source=r=>r.kind==="register"?"ga-facilities-next1":(r.kind==="tonnage"?"ga-tons-":"ga-cap-")+r.year;
  const num=(v,d=2)=>v==null?"—":fmt(Number(v),d);
  const check=r=>r.check || r.location;
  const flagged=r=>r.kind==="register"?r.issues.length || !r.map_county:
    r.kind==="capacity"?!["single","repeated"].includes(r.check) || r.fill_check!=="reported":r.check!=="agrees";
  const note=t=>make("p",t,"note");
  const jump=(id,text)=>action(text,()=>openRow(id), "nudge");
  const amounts=stats.tonnage.years;
  const reportYears=Object.keys(amounts).sort().reverse();
  const units="All sums use available cells only. A missing quarter stays unknown.";
  el("byline").textContent=fmt(stats.register.rows)+" register entries from April 2026 and "+
    fmt(stats.capacity.rows+stats.tonnage.rows)+" annual reports from 2003 through 2025. "+
    "Compare source rows before drawing conclusions about a site.";
  el("proof").textContent=JSON.stringify({study:data.pin,known_from:data.known_from,receipt:data.receipt,
    national:data.national_pin,facilities:data.facilities_pin,rights:data.rights,isolated:data.isolated,
    export_authorized:data.export_authorized,capture:data.received_at,listing:data.sources["ga-index"],
    redirect:data.sources["ga-facilities"],workbooks:Object.keys(data.workbooks).length,
    register:stats.register,coverage:stats.coverage,positions:stats.positions,permit_keys:stats.permit_keys,all_three_sources:stats.all_three,
    unkeyed:stats.unkeyed,tonnage:stats.tonnage.checks,capacity:stats.capacity.checks,
    schedules:data.comparisons.mass,omitted_capacity:data.comparisons.omitted,
    retrospective_only:data.retrospective_only,closure_determined:data.closure_determined},null,2);

  // A common projection and fixed legend for each coverage test.
  const projected=([lon,lat])=>[lon*Math.cos(33*Math.PI/180),-lat];
  const xy=counties.flatMap(([,c])=>c.rings.flat().map(projected));
  const bounds=d=>[Math.min(...xy.map(p=>p[d])),Math.max(...xy.map(p=>p[d]))];
  const [x0,x1]=bounds(0), [y0,y1]=bounds(1);
  const scale=Math.min(374/(x1-x0),344/(y1-y0));
  const project=point=>{
    const [x,y]=projected(point);
    return [(192.5+scale*(x-(x0+x1)/2)).toFixed(2),(177.5+scale*(y-(y0+y1)/2)).toFixed(2)];
  };
  const base=c=>c.national.length+c.echo.length>0;
  function stateRows(c,field) {
    if (field==="named" || !el("agree").checked) return c[field];
    return c[field].filter(k=>{
      const r=records[k];
      return r.map_county===r.named_county && !r.issues.length;
    });
  }
  const palette=["#166b60","#fba66b","#d2ded5"];
  const paths=new Map();
  for (const [id,c] of counties) {
    const d=c.rings.map(r=>"M"+r.map(p=>project(p).join(",")).join("L")+"Z").join("");
    const path=mapNode("path",{d,"data-fips":id,"fill-rule":"evenodd"});
    path.append(mapNode("title",{}));
    path.addEventListener("click",()=>{el("county").value=id;countyDetail();});
    paths.set(id,path);
    el("state").append(path);
  }
  const first=counties.find(([,c])=>!base(c)&&c.operating.length)?.[0];
  select(el("county"),counties.map(([k,c])=>[k,c.name+" · "+k]),first);
  function countyDetail() {
    const id=el("county").value, c=data.counties[id], panel=el("countyData"), field=el("definition").value;
    for (const [key,path] of paths) path.toggleAttribute("data-selected",key===id);
    el("state").append(paths.get(id));
    const ids=stateRows(c,field), disagree=ids.filter(k=>records[k].issues.length).length;
    const summary=fmt(c.national.length)+" national · "+fmt(c.echo.length)+" EPA · "+fmt(ids.length)+
      " state "+(field==="named"?"labels":"rows at "+new Set(ids.map(k=>records[k].point.join(","))).size+
        " locations")+(disagree?" · "+disagree+" flagged":"");
    const controls=row("div","actions");
    if (ids.length) controls.append(action("Read "+fmt(ids.length)+" state "+(ids.length===1?"row":"rows"),
      ()=>browse({subset:ids,title:c.name+" · "+el("definition").selectedOptions[0].text+
        (field!=="named" && el("agree").checked?" · matching county":"")}),"primary"));
    else controls.append(note("No state row under this definition. The county may still have facilities."));
    if (field!=="named" && c.named.length) controls.append(action("By name · "+fmt(c.named.length),
      ()=>browse({subset:c.named,title:c.name+" · county label only"})));
    if (c.landfill.length) controls.append(action("Plot all statuses ↓",()=>plot(id),"plot"));
    panel.replaceChildren(make("p",summary,"mono"),controls);
    if (base(c)) {
      const links=make("details");
      links.id="origins";
      links.append(make("summary","Other records in this county"),note("Proximity and common jurisdiction do not establish identity."));
      const list=row("div","actions");
      for (const [page,keys] of [["national",c.national],["facilities",c.echo]]) {
        for (const k of keys) list.append(link(page+".html#"+encodeURIComponent(k),k+" ↗","button"));
      }
      links.append(list);
      panel.append(links);
    }
  }
  function map() {
    const field=el("definition").value, areas=stats.coverage;
    el("agreeLabel").hidden=field==="named";
    const counts=field!=="named" && el("agree").checked?areas[field].agreed:areas[field];
    for (const [id,c] of counties) {
      const path=paths.get(id);
      const ids=stateRows(c,field);
      const bin=base(c)?0:ids.length?1:2;
      path.setAttribute("fill",palette[bin]);
      path.dataset.bin=String(bin);
      path.firstChild.textContent=c.name+" · "+ids.length+" state rows · "+(base(c)?"baseline present":"gap in baseline");
    }
    el("legend").replaceChildren(...[[areas.baseline,"national or EPA point"],[counts.additional,"added by Georgia"],
      [counts.remaining,"still without a lead"]].map(([value,text],i)=>{
      const n=row("span","",make("strong",fmt(value)),text);
      n.style.setProperty("--c",palette[i]);
      return n;
    }));
    el("mapNote").textContent="Start with a national landfill point or EPA code 562212 in "+areas.baseline+" of "+
      areas.counties+" counties. "+(field==="named"?"Use the printed county even without a point.":
      "Overlay "+fmt(counts.rows)+" rows at "+fmt(counts.coordinates)+" distinct coordinates in generalized outlines.")+
      (field==="landfill"?" Includes inert and closed entries.":field==="municipal"?" MSW means municipal solid waste.":"");
    countyDetail();
  }
  el("definition").onchange=map;
  el("agree").onchange=map;
  el("county").onchange=countyDetail;
  map();

  // A permit key and a common point answer different questions. Preserve every interest at a point.
  const counts=stats.positions;
  el("pointSummary").textContent=" · "+fmt(counts.shared)+" shared locations · "+
    fmt(counts.several_permits)+" with different permits · "+fmt(counts.several_statuses)+" with different statuses";
  select(el("pointCounty"),[["","All counties"],...counties.map(([k,c])=>[k,c.name])],"");
  const places=Object.entries(data.positions).sort(([k,a],[l,b])=>
    data.counties[a.county].name.localeCompare(data.counties[b.county].name) ||
    b.rows.length-a.rows.length || k.localeCompare(l));
  let visible=[];
  function drawLocation() {
    const at=el("position").value, spot=data.positions[at], plot=el("localMap");
    plot.replaceChildren();
    el("pointRows").replaceChildren();
    el("pointCaption").textContent="";
    el("pointPanel").hidden=!spot;
    if (!spot) {
      el("pointCounts").textContent="No locations match. Change the comparison or choose all counties.";
      return;
    }
    const c=data.counties[spot.county];
    const local=visible.filter(([,p])=>p.county===spot.county);
    const points=c.rings.flat().map(projected);
    const range=d=>[Math.min(...points.map(p=>p[d])),Math.max(...points.map(p=>p[d]))];
    const [w,e]=range(0), [n,s]=range(1);
    const zoom=Math.min(398/(e-w),268/(s-n));
    function place(p) {
      const [x,y]=projected(p);
      return [(215+zoom*(x-(w+e)/2)).toFixed(2),(150+zoom*(y-(n+s)/2)).toFixed(2)];
    }
    const d=c.rings.map(r=>"M"+r.map(p=>place(p).join(",")).join("L")+"Z").join("");
    plot.append(mapNode("path",{d,"fill-rule":"evenodd"}));
    for (const [key,p] of [...local.filter(([k])=>k!==at),[at,spot]]) {
      const [cx,cy]=place(p.point);
      const dot=mapNode("circle",{cx,cy,r:key===at?8:5,"data-at":key,class:key===at?"picked":""});
      dot.append(mapNode("title",{},coordinates(p.point)+" · "+fmt(p.rows.length)+" rows"));
      dot.addEventListener("click",()=>{el("position").value=key;drawLocation();});
      plot.append(dot);
    }
    el("pointCounts").textContent=fmt(visible.length)+" locations in this selection · "+fmt(local.length)+
      " in "+c.name+" · "+coordinates(spot.point);
    el("pointCaption").textContent=c.name+" · Orange marks the selected point. Nearby dots may overlap. "+
      "Choose a location from the menu to see every row.";
    const rows=spot.rows.map(k=>{
      const r=records[k], b=jump(k,"Row "+r.row);
      b.dataset.key=k;
      return [b,r.permit,r.status,r.type,r.name];
    });
    el("pointRows").append(table(["Register","Permit","Status","Type","Name"],rows,
      "Rows · "+fmt(rows.length)+"   /   Permit keys · "+spot.keys+"   /   Statuses · "+spot.statuses+
      "   /   Types · "+spot.types));
  }
  function chooseLocations(at=el("position").value) {
    const county=el("pointCounty").value, mode=el("pointMode").value;
    visible=places.filter(([,p])=>(!county || p.county===county) &&
      (mode==="all" || (mode==="shared"?p.rows.length:p[mode])>1));
    const options=visible.map(([k,p])=>[k,data.counties[p.county].name+" · "+coordinates(p.point)+" · "+p.rows.length]);
    select(el("position"),options,visible.some(([k])=>k===at)?at:visible[0]?.[0]);
    el("position").disabled=!visible.length;
    drawLocation();
  }
  function plot(county,at="") {
    el("positions").open=true;
    el("pointMode").value="all";
    el("pointCounty").value=county;
    chooseLocations(at);
    el("position").focus({preventScroll:true});
    el("positions").scrollIntoView({block:"start"});
  }
  el("pointMode").onchange=el("pointCounty").onchange=()=>chooseLocations();
  el("position").onchange=drawLocation;
  chooseLocations();

  // The two columns use physical row order. One-to-one amount matches are evidence, never corrections.
  let pairs=[],cursor=0;
  select(el("year"),reportYears.map(y=>[y,y]),"2019");
  function drawPairs() {
    const year=el("year").value, sheet=amounts[year], plot=el("braid");
    const total=sheet.rows, height=185, start=31;
    const y=r=>start+(r.row-2)*height/(total-1);
    const chosen=pairs[cursor];
    plot.replaceChildren(mapNode("text",{x:14,y:17},"Q1 + Q2 + Q3"),
      mapNode("text",{x:416,y:17,"text-anchor":"end"},"Annual − Q4"));
    function line(id,active) {
      const a=records[id], b=records[a.matches_to]||a, ly=y(a), ry=y(b);
      const curve=mapNode("path",{d:"M68 "+ly+"C185 "+ly+" 245 "+ry+" 362 "+ry,
        class:active?"picked":"", "data-row":a.row, "data-match":b.row});
      plot.append(curve);
      if (active) {
        for (const [x,v,ref] of [[68,ly,a],[362,ry,b]]) {
          plot.append(mapNode("circle",{cx:x,cy:v,r:4}),
            mapNode("text",{x:x===68?58:372,y:v+4,"text-anchor":x===68?"end":"start"},"r"+ref.row));
        }
      }
    }
    for (const id of pairs) if (id!==chosen) line(id,false);
    if (chosen) line(chosen,true);
    else plot.append(mapNode("text",{x:215,y:118,"text-anchor":"middle"},"No unique numerical links"));
    for (const [i,id] of pairs.entries()) {
      const r=records[id];
      const hit=mapNode("rect",{x:0,width:430,y:y(r)-height/(total-1)/2,height:height/(total-1)});
      hit.append(mapNode("title",{},"Choose left row "+r.row));
      hit.addEventListener("click",()=>{cursor=i;drawPairs();});
      plot.append(hit);
    }
    const review=el("review");
    review.replaceChildren();
    el("back").disabled=el("forward").disabled=pairs.length<2;
    el("walkText").replaceChildren();
    if (chosen) {
      const a=records[chosen], b=records[a.matches_to]||a;
      el("walkText").append(make("b",num(a.first_three)+" tons"),make("br"),
        "Row "+a.row+" → "+b.row+" · "+(cursor+1)+"/"+pairs.length);
      review.append(action("Read row "+a.row,()=>openRow(chosen),"primary"));
      if (a.matches_to) review.append(jump(a.matches_to,"Compare row "+b.row));
    }
    if (sheet.checks.conflict) review.append(action("Disagreements · "+sheet.checks.conflict,
      ()=>browse({kind:"tonnage",year,check:"conflict"})));
    review.append(action("All "+year+" rows",()=>browse({kind:"tonnage",year})));
  }
  function yearCheck() {
    const year=el("year").value, s=amounts[year], a=s.amounts;
    const fail=s.checks.conflict||0, match=s.checks.agrees||0;
    const pre=a.agrees?"The available cells balance across the sheet. ":"The available cells do not balance across the sheet. ";
    el("finding").replaceChildren(pre,make("b",fail+" of "+(fail+match)+" complete rows disagree."),
      s.checks.incomplete?" Incomplete rows · "+s.checks.incomplete:" Every row can be checked.");
    pairs=codes.filter(k=>{
      const r=records[k];
      return r.kind==="tonnage" && String(r.year)===year && (r.matches_to || r.check==="agrees" && r.match_count===1 && r.reverse_count===1);
    });
    cursor=Math.max(0,pairs.findIndex(k=>records[k].matches_to && records[k].check==="conflict"));
    el("caption").textContent=fmt(a.other_row)+" cross-row matches · "+fmt(pairs.length-a.other_row)+
      " same-row matches. Pick a left row or use the arrows.";
    el("math").textContent="Sum of "+(4*s.rows-a.missing_quarters)+" numeric quarter cells is "+num(a.quarters)+
      " tons. Sum of "+(s.rows-a.missing_annual)+" annual cells is "+num(a.annual)+" tons. "+units+
      " Each line requires a unique match in both directions within 0.01 ton. The two ends use printed row order. "+
      "Crossings cannot tell us who disposed of the waste. No value moves to another row.";
    drawPairs();
  }
  el("year").onchange=yearCheck;
  function step(delta) {
    if (!pairs.length) return;
    cursor=(cursor+delta+pairs.length)%pairs.length;
    drawPairs();
  }
  el("back").onclick=()=>step(-1);
  el("forward").onclick=()=>step(1);
  yearCheck();

  // Keep identifiers textual. A lookup is a set of possible records, including every repeated row.
  function evidence(id,r) {
    const book=source(r), sheet=data.workbooks[book], capture=data.sources[book];
    const text=row("div","stack",facts([["File",book],["Sheet · row",r.sheet+" · "+r.row],
      ["Capture UTC",capture.date],["Source URL",capture.url],["Response",capture.record_id],
      ["Body SHA-256",capture.sha256],["Study SHA-256",data.pin]]));
    if (r.location!=="shifted") {
      text.append(table(["Column","Field","Source heading"],Object.entries(sheet.columns).map(([k,v])=>
        [v+r.row,k,sheet.labels?.[k]||k]),"Source cells for "+id));
    }
    if (r.copies) text.append(table(["File","Sheet","Row"],r.copies.map(c=>[c.source,c.sheet,c.row]),
      "Matching copies in overlapping reports. Each primary row appears once in the history."));
    if (sheet.footer) text.append(note("Row "+sheet.footer.row+" is a control or footer. It is excluded from report rows."));
    el("source").replaceChildren(text);
  }
  function history(id,r) {
    const root=el("timeline");
    const group=(r.key && Object.hasOwn(data.groups,r.key))?data.groups[r.key]:[id];
    root.replaceChildren(make("h3","Matching permit text · "+fmt(group.length)+" "+(group.length===1?"row":"rows")));
    if (!r.key) {
      root.append(note("No usable permit key. Unkeyed entries stay separate."));
      return;
    }
    root.append(note("Only whitespace and case are normalized. Suffixes and punctuation stay distinct. "+
      "A repeated key can cover several interests. Bar length compares reconciled disposal tons in this history only."));
    const scale=Math.max(1,...group.map(k=>Number(records[k].reconciled)||0));
    const results=group.map(k=>{
      const other=records[k];
      let value="—";
      if (other.kind==="tonnage") {
        if (other.reconciled!==null) {
          value=make("div",num(other.reconciled)+" tons");
          const bar=make("span","","spark");
          bar.style.width=(100*Number(other.reconciled)/scale)+"%";
          value.append(bar);
        } else value="Withheld";
      } else if (other.kind==="capacity") {
        value=num(other.values.gross)+(other.unit==="yd3"?" yd³":" · unit unstated");
      } else value=other.status || "No status";
      return [jump(k,label(other)),value,make("span",check(other),flagged(other)?"badge warn":"badge"),
        other.name || "Withheld"];
    });
    const frame=table(["Source row","Gross, tons or status","Check","Reported name"],results,"Permit key "+r.key);
    const selected=frame.querySelectorAll("tbody tr")[group.indexOf(id)];
    selected.toggleAttribute("data-selected",true);
    root.append(frame);
    frame.scrollTop=Math.max(0,selected.offsetTop-frame.querySelector("thead").offsetHeight-65);
  }
  function register(r,figures,reason) {
    const county=k=>data.counties[k]?.name || "Unassigned";
    figures.append(facts([["Location check",r.location],["Reported point",coordinates(r.point)],
      ["Named county",r.county],["Map outline",county(r.map_county)],["Register status",r.status]]));
    if (r.issues.length) reason.append(make("p",r.issues.join(". ")+".","notice"));
    if (r.location==="shifted")
      reason.append(make("p","This row has shifted fields. They are withheld pending a source correction.","notice"));
    else if (!r.point) reason.append(note("Missing, placeholder and out-of-range coordinates stay off the map. No county centroid substitutes for a location."));
    if (r.at) {
      const n=data.positions[r.at].rows.length;
      reason.append(action(n>1?"Compare "+n+" rows at this point ↑":"Plot this point ↑",
        ()=>plot(r.map_county,r.at),"plot"));
    }
    if (r.map_county || r.named_county) {
      const key=r.map_county||r.named_county;
      reason.append(action("Locate "+county(key)+" ↑",()=>{
        el("county").value=key;
        el("definition").value=r.map_county?"landfill":"named";
        el("agree").checked=false;
        map();
        el("coverage").scrollIntoView({block:"start"});
      }));
    }
    reason.append(note("The state file was compiled in April 2026. This row describes a recorded interest. "+
      "A point can be outside the named county or shared by several interests. Contact and street fields are omitted."));
  }
  function fieldTable(r,fields) {
    const book=data.workbooks[source(r)];
    const values=fields.filter(k=>book.columns[k]).map(k=>{
      const v=r.values[k];
      const cell=v==null?(r.markers[k] || "Blank"):v;
      const shown=k==="fill"?(r.fill_date || r.fill_check):cell;
      return [book.columns[k]+r.row,book.labels[k],shown];
    });
    return table(["Cell","Source column","Reported value"],values,"Sheet "+r.sheet+" · row "+r.row);
  }
  function tonnage(r,figures,reason) {
    const strip=row("div","stats");
    for (const [caption,v] of [["Annual tons",r.values.total],["Four quarters",r.quarters_sum],["Difference",r.difference]]) {
      strip.append(row("div","",make("small",caption),make("strong",num(v))));
    }
    const precise=make("details");
    precise.append(make("summary","Full decimal values"),facts([["Source annual",r.values.total],
      ["Four-quarter sum",r.quarters_sum],["Quarters − annual",r.difference],["Agreement tolerance","±0.01 ton"]]));
    el("difference").append(strip,precise);
    figures.append(fieldTable(r,["q1","q2","q3","q4","total","recycled"]));
    const agrees=r.check==="agrees";
    reason.append(make("p",agrees?"All four quarters agree with the annual entry to 0.01 ton.":
      r.check==="incomplete"?"No reconciliation. At least one cell is missing or nonnumeric.":
      "The quarters and annual entry disagree. Reconciled tons are withheld.",agrees?"callout":"notice"));
    reason.append(facts([["Q1 + Q2 + Q3",num(r.first_three)],["Annual − Q4",num(r.annual_less_q4)],
      ["Reconciled tons",num(r.reconciled)]]));
    if (r.matches_to || r.matches_from) {
      reason.append(note("One-to-one matches within 0.01 ton are clues. Preserve the reported values on their original rows."));
      const controls=row("div","actions");
      if (r.matches_to) controls.append(jump(r.matches_to,"First three → row "+records[r.matches_to].row));
      if (r.matches_from) controls.append(jump(r.matches_from,"Annual less Q4 ← row "+records[r.matches_from].row));
      reason.append(controls);
    }
    reason.append(note("Recycling stays separate. These checks use the workbook’s decimal values. Derived amounts are displayed to two places."));
  }
  function capacity(r,figures,reason) {
    figures.append(fieldTable(r,["gross","cover","net","annual","daily","days","rate","years","fill"]));
    const notes={
      "single":"One report for this key and year.",
      "repeated":"The same key and year repeat with matching numeric fields. Copies of a quantity cannot be added.",
      "conflict":"Several entries share a key and year but disagree on at least one quantity. Keep the full set.",
      "wrong year":"The row says "+r.reported_year+" inside the "+r.year+" file. It stays out of year groups.",
      "no permit":"No usable permit was supplied. This row has no assigned history."
    };
    reason.append(make("p",notes[r.check],r.check==="single"?"callout":"notice"));
    if (r.group?.length>1) reason.append(row("div","actions",...r.group.map(k=>jump(k,"Row "+records[k].row))));
    addComparison(r,reason);
    if (r.unit==="unstated") reason.append(note("This column omits the remaining capacity unit. A rate printed in yd³/day does not supply that missing unit."));
    if (r.cover_difference!=null) reason.append(facts([["Gross after cover − net",num(r.cover_difference)]]),
      note("This compares gross × (1 − reported cover percent / 100) with the printed net amount, in source units."));
    const dates={missing:"No numeric date was supplied.",extrapolation:"A projected date beyond 2200 is suppressed.",
      "before report":"The date precedes the year of this file.",reported:"The workbook provides an estimated fill date."};
    reason.append(note(dates[r.fill_check]+" It cannot establish a closure date. No single current capacity is inferred."));
    if (r.copies) reason.append(note("This entry also appears on "+r.copies.length+" other sheets. See the source references below."));
  }
  function show(id) {
    const r=records[id];
    el("empty").hidden=!!r;
    el("record").hidden=!r;
    if (!r) {
      for (const k of ["ref","grade","name","labels","figures","reason","difference","timeline","source"])
        el(k).replaceChildren();
      return;
    }
    el("ref").textContent=label(r)+" · "+id;
    el("grade").textContent=check(r);
    el("grade").className=flagged(r)?"badge warn":"badge";
    el("name").textContent=r.name||"Shifted row · fields withheld";
    el("labels").textContent=[r.permit||"No permit",r.type,r.county,r.status,
      r.year_check==="source file"?"Year from file":null].filter(Boolean).join(" · ");
    const figures=el("figures"), reason=el("reason");
    el("difference").replaceChildren();
    el("difference").hidden=r.kind!=="tonnage";
    figures.replaceChildren();
    reason.replaceChildren();
    ({register,tonnage,capacity})[r.kind](r,figures,reason);
    history(id,r);
    evidence(id,r);
  }

  const index=new Map(codes.map(k=>{
    const r=records[k];
    return [k,[k,r.name,r.permit,r.key,r.county,r.type,r.status,r.map_county].join(" ").toLowerCase()];
  }));
  let selected="", subset=null, context="", invalid=false;
  const save=k=>Atlas.setKey(k?k+"|"+data.pin:"");
  const pager=Atlas.pager(k=>{
    const r=records[k];
    return [make("b",r.name||"Shifted row"), make("small",label(r)+" · "+(r.permit||"No permit")),
      make("small",check(r),flagged(r)?"warn":"dim")];
  },k=>{
    selected=k;
    pager.mark(k);
    save(k);
    show(k);
    Atlas.scrollToResult("detail");
  });
  function filters(year="",state="") {
    const kind=el("kind").value;
    const allowed=reportYears.filter(y=>kind!=="register" && (kind!=="capacity" || stats.capacity.years[y]));
    select(el("period"),[["","All years"],...allowed.map(y=>[y,y])],allowed.includes(year)?year:"");
    el("period").disabled=!allowed.length;
    const checks=[...new Set(codes.filter(k=>!kind || records[k].kind===kind).map(k=>check(records[k])))].sort();
    select(el("check"),[["","All checks"],...checks.map(c=>[c,c])],checks.includes(state)?state:"");
  }
  function results(useHash=true) {
    const query=Atlas.terms(el("query").value), kind=el("kind").value;
    const period=el("period").value, state=el("check").value;
    const keys=invalid?[]:codes.filter(k=>{
      const r=records[k];
      return (!subset || subset.has(k)) && (!period || String(r.year)===period) && (!kind || r.kind===kind)
        && (!state || check(r)===state) && query.every(word=>index.get(k).includes(word));
    });
    selected=keys.includes(selected)?selected:keys[0]||"";
    pager.show(keys,selected);
    el("testing").hidden=el("toTesting").disabled=!!invalid;
    el("status").hidden=!(invalid||context);
    el("status").textContent=invalid==="pin"?
      "FWASTE-REF-530 · Missing or different study digest. Reopen the saved edition or choose All records to search this edition.":
      invalid?"FWASTE-REF-253 · Unknown row or comparison. Choose All records and search again.":context;
    show(selected);
    if (!invalid && useHash) save(selected);
  }
  function reset(options={}) {
    selected=options.id||"";
    subset=options.subset?new Set(options.subset):null;
    invalid=options.pinMismatch?"pin":!!selected && !Object.hasOwn(records,selected);
    context=options.title||"";
    el("kind").value=options.kind||"";
    el("query").value="";
    filters(options.year,options.check);
    results(options.hash!==false);
  }
  function browse(options={}) {
    reset(options);
    el("find").scrollIntoView({block:"start"});
  }
  function openRow(id) {
    reset({id});
    el("detail").focus({preventScroll:true});
    el("detail").scrollIntoView({block:"start"});
  }
  el("query").oninput=()=>{invalid=false;results();};
  el("kind").onchange=()=>{invalid=false;filters(el("period").value,el("check").value);results();};
  for (const key of ["check","period"]) el(key).onchange=()=>{invalid=false;results();};
  el("reset").onclick=()=>browse();
  el("toRows").onclick=()=>{browse();el("query").focus({preventScroll:true});};
  el("toCapacity").onclick=()=>browse({kind:"capacity",year:reportYears[0]});
  const series=reportYears.map(year=>{
    const t=amounts[year], c=stats.capacity.years[year];
    function count(n,kind,check) {
      if (n==null || n===0) return n===null?"—":"0";
      const b=action(fmt(n),()=>browse({kind,year,check}),check==="conflict"?"nudge warn":"nudge");
      b.setAttribute("aria-label",year+" · "+kind+" · "+(check||"all rows")+" · "+n);
      return b;
    }
    return [action(year,()=>{
      el("year").value=year;
      yearCheck();
      el("yearCheck").scrollIntoView({block:"start"});
    },"nudge"),count(t.rows,"tonnage"),count(t.checks.agrees,"tonnage","agrees"),
      count(t.checks.conflict,"tonnage","conflict"),count(t.checks.incomplete,"tonnage","incomplete"),
      t.amounts.agrees?"Within 0.01":"Disagree",count(c?c.rows:null,"capacity"),
      count(c?c.checks.repeated:null,"capacity","repeated"),count(c?c.checks.conflict:null,"capacity","conflict")];
  });
  el("yearRows").append(table(["Year","Tons rows","Agree","Disagree","Incomplete","Available cell sums",
    "Capacity rows","Matching repeats","Conflicting sets · rows"],series,"Disposal arithmetic and capacity groups"));
  function restore() {
    const key=Atlas.locationKey();
    const id=key.split("|",1)[0]||key;
    const comparison=id.startsWith("compare:");
    const pinMismatch=(comparison || Object.hasOwn(records,id)) && key!==id+"|"+data.pin;
    const reference=comparison && !pinMismatch && restoreComparison(id);
    if (reference) {
      reset({id:reference,hash:false});
      return;
    }
    reset({id,hash:false,pinMismatch});
    if (key) el(invalid?"find":"detail").scrollIntoView({block:"start"});
  }
  window.addEventListener("hashchange",restore);
  const {addComparison,restoreComparison}=georgiaHistory(data,openRow);
  restore();
  document.body.dataset.ready="true";
})();
