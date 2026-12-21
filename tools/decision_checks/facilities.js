/* Record inspector. The primary key is an ECHO export row, never an inferred facility. */
const {el,make,mapNode,link,action,row,select,table,facts,fmt,coordinates}=Atlas;
const records=Atlas.open(), db=records.records, water=records.water, summary=records.summary;
const extra=new Set(summary.new_counties);
const norm=t=>t.toLocaleLowerCase("en-US");
const own=(obj,key)=>Object.hasOwn(obj,key);
const field=r=>r.focus.includes("562212") && records.states.includes(r.state);
const where=r=>[r.city,r.state].filter(Boolean).join(", ")||"Location unspecified";
const keys=Object.keys(db).sort((a,b)=>db[a].name.localeCompare(db[b].name,"en-US")||db[a].row-db[b].row);
const index=new Map(), reverse=new Map();
for (const key of keys) {
  const r=db[key];
  index.set(key,norm([key,r.name,r.state,r.city,r.county,r.map_county,r.derived_county,r.frs,
    ...Object.values(r.ids).flat(),...Object.values(r.codes).flat(), ...r.links.map(l=>l.to)].join(" ")));
  for (const l of r.links) {
    if (!reverse.has(l.to)) reverse.set(l.to,[]);
    reverse.get(l.to).push(key);
  }
}
let active="", national="", county="", invalid="";
const search=Atlas.pager(key=>{
  const r=db[key], count=r.ids.NPDES.length;
  return [make("b",r.name||"Unnamed record"),make("small",where(r)+" · "+key),
    make("small",r.links.length+(r.links.length===1?" lead":" leads")+" · "+count+(count===1?" water key":" water keys")+
      (r.issues.length||Object.keys(r.water_review).length?" · Review":""))];
},key=>{choose(key);Atlas.scrollToResult("record");});

function evidence(r,type) {
  const histories=r.ids.NPDES.map(code=>water[code]);
  switch (type) {
    case "link":return r.links.length>0;
    case "unmatched":return !r.links.length;
    case "id":return r.links.some(l=>l.registry_conflict);
    case "far":return r.links.some(l=>l.meters>10000);
    case "many":return r.links.length>1;
    case "address":return r.links.some(l=>l.via.length===1 && l.via[0]==="address");
    case "noFrs":return !r.frs;
    case "point":return !r.point;
    case "new":return field(r)&&extra.has(r.map_county);
    case "water":return histories.length>0;
    case "feature":return histories.some(v=>v.features.some(f=>f.point));
    case "review":return Object.keys(r.water_review).length>0;
    case "zero":return histories.some(v=>v.interests.some(i=>i.location==="zero pair"));
    case "missing":return histories.some(v=>v.interests.some(i=>i.location==="missing"));
    case "outside":return !records.states.includes(r.state);
    default:return true;
  }
}
function filter(request="",navigate=true) {
  const tokens=Atlas.terms(el("find").value), state=el("state").value, code=el("code").value, type=el("evidence").value;
  const matches=(national ? reverse.get(national)||[] : keys).filter(key=>{
    const r=db[key];
    return !invalid && (!county || r.map_county===county) && (!state || state===r.state)
      && (!code || (code==="other" ? !r.focus.length : r.focus.includes(code))) && evidence(r,type)
      && tokens.every(t=>index.get(key).includes(t));
  });
  el("queryStatus").hidden=!(national||county);
  el("queryStatus").textContent=national ? "From "+national+" · direct leads only" :
    county ? records.counties[county].name+" · "+county : "";
  const id=matches.includes(request) ? request : matches[0];
  search.show(matches,id);
  el("empty").hidden=!!id;
  el("details").hidden=!id;
  if (!id) {
    active="";
    el("empty").textContent=invalid ? "FWASTE-REF-253 · Unknown ECHO locator. Clear the search and choose a retained record."
      : national ? "No matching direct lead for "+national+". Clear the filters or inspect its original program. This comparison cannot rule out other records."
      : "No selected records match. Clear the filters to search all retained rows.";
    if (navigate&&!national) Atlas.setKey("");
    return;
  }
  choose(id,navigate&&!national);
}
function clear() {
  for (const name of ["find","state","code","evidence"]) el(name).value="";
  county=national=invalid="";
}
function reveal() {
  el("selectors").classList.add("expanded");
  el("toggleSearch").setAttribute("aria-expanded","true");
}
function visit() {
  clear();
  const id=Atlas.locationKey();
  if (id.startsWith("national=")) {national=id.slice(9);reveal();}
  if (id&&!national&&!own(db,id)) invalid=id;
  filter(id||"echo:2202787",false);
}
function choose(key,navigate=true) {
  active=key;
  if (navigate) Atlas.setKey(key);
  search.mark(key);
  const r=db[key];
  el("identity").textContent=key+" · "+where(r);
  el("leadName").textContent=r.name||"Unnamed record";
  el("industries").replaceChildren(...(r.focus.length ? r.focus.map(k=>make("span",k+" · "+records.codes[k],"badge"))
    : [make("span","Direct ID lead outside the selected activities","badge")]));
  if (field(r)&&extra.has(r.map_county)) el("industries").append(make("span","Additional county indication","badge warn"));
  el("issues").hidden=!r.issues.length;
  el("issues").textContent=r.issues.join(" · ");
  el("jump").replaceChildren();
  if (records.storm&&field(r)) el("jump").append(link("storm.html#"+encodeURIComponent(key),"Storm operations in 3D ↗","button primary"));
  el("jump").append(link("#water","Water keys · "+r.ids.NPDES.length,"button"));
  el("jump").lastChild.onclick=e=>{e.preventDefault();el("water").scrollIntoView();};
  el("profileFacts").replaceChildren(facts([
    ["FRS ID",r.frs],["Reported county",r.county],["Map county",r.map_county ? records.counties[r.map_county].name+" · "+r.map_county : "Unassigned"],
    ["Lat, lon",coordinates(r.point)],["Reference",r.reference],["Collection",r.method],
    ["Accuracy field",r.accuracy_m==null?"Missing":fmt(r.accuracy_m)+" m"],
    ["Active flag",r.active_flag],["Last inspection field",r.last_inspection],
    ["Export row",fmt(r.row)]
  ]));
  el("codes").replaceChildren(facts([
    ...Object.entries(r.codes).map(([k,v])=>["NAICS · "+k,v.join(", ")]),
    ["Programs",r.programs.join(", ")],...Object.entries(r.ids).map(([k,v])=>[k+" IDs",v.join(", ")]),
    ["Derived county",r.derived_county],["HUC8",r.huc8],["HUC12",r.huc12]
  ]));
  const pane=el("crosswalk");
  pane.replaceChildren();
  if (!r.links.length) pane.append(make("p","No direct lead. A missing or different identifier could conceal a match.","callout"));
  for (const l of r.links) {
    const other=records.original[l.to], alternatives=reverse.get(l.to);
    const distance=l.meters==null ? "Separation unknown" : fmt(l.meters)+" m apart";
    const card=row("div",l.registry_conflict?"match conflict":"match",
      row("div","titleline",link("national.html#"+encodeURIComponent(l.to),(other.name||l.to)+" ↗"),
        make("span",distance,l.meters>10000?"badge warn":"badge")),
      make("div",l.to+" · "+where(other)+" · "+coordinates(other.point),"note"),
      make("div",l.via.join(" + ")+" · FRS "+(other.frs||"unknown")+(l.registry_conflict?" · Registry conflict":""),l.registry_conflict?"warn":""));
    const commands=make("div",null,"actions");
    if (alternatives.length>1) commands.append(action("Compare "+alternatives.length+" ECHO leads",()=>{
      clear();national=l.to;reveal();filter(key,false);
      history.replaceState(null,"","#national="+encodeURIComponent(national));
      el("selectors").scrollIntoView({block:"nearest"});
    }));
    if (records.storm && field(r) && records.states.includes(other.state) && other.kinds.some(k=>k.endsWith("_landfill"))) {
      const address="storm.html#"+encodeURIComponent(key+"|"+l.to);
      commands.append(link(address,"Compare terrain ↗","button"));
    }
    if (commands.childElementCount) card.append(commands);
    pane.append(card);
  }
  const ids=r.ids.NPDES;
  el("permitLabel").hidden=el("waterFacts").hidden=!ids.length;
  el("noWater").hidden=!!ids.length;
  const sought=ids.find(id=>Atlas.terms(el("find").value).includes(norm(id)));
  select(el("permit"),ids.map(name=>[name,name]),sought||ids[0]);
  showWater();
}

function stats(dest, values) {
  el(dest).replaceChildren(...values.map(([n,k])=>row("div",null,make("strong",fmt(n)),make("small",k))));
}
function showWater() {
  const r=db[active], key=el("permit").value, current=water[key];
  const warnings=r.water_review[key]||[];
  el("review").hidden=!warnings.length;
  el("review").textContent=warnings.join(" · ")+". This key’s features are withheld from the terrain overlay.";
  locations(r,current);
  if (!current) return;
  const {versions,components,interests,inspections,features}=current;
  stats("waterStats",[[versions.length,"Permit versions"],[features.length,"Feature rows"],
    [inspections.length,"Inspections"],[components.length,"Components"]]);
  function show(id,head,lines,caption) {
    el(id).replaceChildren(lines.length ? table(head,lines,caption) :
      make("p",caption+" · No matching rows in this capture.","note"));
  }
  show("interests",["Interest","Facility UIN","State","Lat, lon","Row"],
    interests.map(i=>[i.interest,i.uin,i.state,i.point?coordinates(i.point):i.location,i.row]),
    "ICIS_FACILITIES.csv");
  show("versions",["Version","Status","Type","Effective","Expires","Retired","Terminated","Issued","Original","Master","Activity","Row"],
    versions.map(v=>[v.version,v.status,v.type,v.effective,v.expiration,v.retired,v.terminated,v.issued,v.original,v.master,v.activity,v.row]),
    "ICIS_PERMITS.csv");
  show("components",["Code","Description","Row"],components.map(c=>[c.code,c.description,c.row]),
    "NPDES_PERM_COMPONENTS.csv");
  show("featureTable",["Number","Feature ID","Lat, lon","Row"],
    features.map(f=>[f.number,f.id,f.point?coordinates(f.point):f.location,f.row]),"NPDES_PERM_FEATURE_COORDS.csv");
  show("inspections",["Begin","End","Code","Description","Activity","Registry","Row"],[...inspections].reverse()
    .map(v=>[v.begin,v.end,v.code,v.description,v.activity,v.frs,v.row]),"NPDES_INSPECTIONS.csv");
  timeline(versions,inspections);
}
function timeline(versions,inspections) {
  const svg=el("timeline");
  svg.replaceChildren();
  const events=inspections.map(i=>i.end||i.begin).filter(Boolean);
  const dates=events.concat(versions.flatMap(v=>[v.effective,v.expiration])).filter(Boolean);
  el("history").hidden=dates.length===0;
  if (!dates.length) return;
  const years=dates.map(d=>+d.slice(0,4)), first=Math.min(...years), last=Math.max(...years)+1;
  const begin=Date.UTC(first,0), end=Date.UTC(last,0);
  const project=d=>116+490*(Date.parse(d)-begin)/(end-begin);
  const line=i=>41+24*i, bottom=line(versions.length);
  svg.setAttribute("viewBox","0 0 630 "+(bottom+20));
  const label=(x,y,text)=>svg.append(mapNode("text",{x,y,fill:"#385e57","font-size":12},text));
  for (let y=first;y<last;y+=Math.max(1,Math.ceil((last-first)/7))) {
    const x=116+490*(y-first)/(last-first);
    svg.append(mapNode("path",{d:"M"+x+" 22V"+(bottom+12),stroke:"#d7e5da"}));
    label(x-10,15,y);
  }
  versions.forEach((v,i)=>{
    const y=line(i);
    label(3,y+4,"v"+v.version+" · "+v.status);
    if (v.effective&&v.expiration) {
      svg.append(mapNode("path",{d:"M"+project(v.effective)+" "+y+"H"+project(v.expiration),
        stroke:v.expiration<v.effective?"#9a401e":"#146756","stroke-width":7,"stroke-linecap":"round"}));
    } else if (v.effective||v.expiration) {
      svg.append(mapNode("circle",{cx:project(v.effective||v.expiration),cy:y,r:4,stroke:"#146756",fill:"none"}));
    }
  });
  label(3,bottom+4,"Inspections");
  for (const date of events) {
    const dot=mapNode("circle",{cx:project(date),cy:bottom,r:4,fill:"#b26214",opacity:.76});
    dot.append(mapNode("title",{},date));
    svg.append(dot);
  }
}

function locations(r,current) {
  const svg=el("positions");
  svg.replaceChildren();
  svg.setAttribute("viewBox","0 0 396 292");
  const caption=el("positionNote");
  const ring=(x,y,radius,stroke,fill)=>mapNode("circle",{cx:x,cy:y,r:radius,fill,stroke,"stroke-width":1.5});
  const text=(x,y,s,fill="#ecf7ed",size=12)=>mapNode("text",{x,y,fill,"font-size":size},s);
  if (!r.point) {
    svg.append(text(30,144,"No reported point for this window."));
    caption.textContent="Inspect coordinates in the source tables.";
    return;
  }
  const [lon,lat]=r.point;
  const east=111320*Math.cos(lat*Math.PI/180);
  const candidates=r.links.map(l=>({point:records.original[l.to].point,label:l.to,kind:"lead",color:"#e3efce"}));
  const objects=candidates.concat((current?.features||[]).map(f=>({point:f.point,label:f.number,kind:"feature",color:"#51dce4"})),
    (current?.interests||[]).map(f=>({point:f.point,label:"ICIS "+f.interest,kind:"interest",color:"#e7abee"})));
  const within=[];
  for (const obj of objects) {
    if (!obj.point) continue;
    const dx=(((obj.point[0]-lon)+540)%360-180)*east, dy=(lat-obj.point[1])*111132;
    if (Math.abs(dx)<=1100 && Math.abs(dy)<=800) within.push({...obj,x:198+dx*.16,y:146+dy*.16});
  }
  for (let q=-4;q<=4;q++) {
    const x=198+q*40,y=146+q*40;
    svg.append(mapNode("path",{d:"M"+x+" 0V292M0 "+y+"H396",stroke:"#285a52","stroke-width":1}));
  }
  for (const d of [40,80,120]) svg.append(ring(198,146,d,"#3e766a","none"));
  svg.append(mapNode("path",{d:"M18 39L24 19L30 39L24 34Z",fill:"#deefe2"}),text(19,15,"N"));
  const taken=[[206,131,260,145]];
  for (const o of within.sort((a,b)=>Number(b.kind==="lead")-Number(a.kind==="lead"))) {
    const mark=o.kind==="feature" ? ring(o.x,o.y,4,"#083633",o.color) :
      mapNode("rect",{x:o.x-5,y:o.y-5,width:10,height:10,fill:o.color,stroke:"#183835",
        transform:"rotate(45 "+o.x+" "+o.y+")"});
    mark.append(mapNode("title",{},o.label+" · "+coordinates(o.point)));
    svg.append(mark);
    if (taken.length>22||o.kind==="interest") continue;
    const width=Math.min(192,7*o.label.length);
    for (const [dx,dy] of [[9,3],[9,-12],[-width-8,3],[-width-8,17]]) {
      const x=o.x+dx,y=o.y+dy;
      if (x<3||x+width>390||y<15||y>258||taken.some(([l,t,r,b])=>x<=r&&x+width>=l&&y+3>=t&&y-13<=b)
        || within.some(q=>q!==o&&q.x>=x-6&&q.x<=x+width+6&&q.y<=y+8&&q.y>=y-17)) continue;
      const title=text(x,y,o.label,o.color,11);
      title.setAttribute("paint-order","stroke");
      title.setAttribute("stroke","#0c3c37");
      title.setAttribute("stroke-width",3);
      svg.append(title);
      taken.push([x,y-12,x+width,y+2]);
      break;
    }
  }
  svg.append(ring(198,146,8,"#ffce71","none"),ring(198,146,4,"#092f2c","#ffc05e"),
    text(209,141,"ECHO","#ffce71"),mapNode("path",{d:"M20 266v6h80v-6",fill:"none",stroke:"#d5e9dc","stroke-width":2}),
    text(45,262,"500 m"),text(238,273,"Rings every 250 m","#b5d2c8",11));
  caption.textContent="Approximate local offsets · "+fmt(within.length)+" of "+fmt(objects.length)+
    " candidate, interest and feature rows shown. Points can coincide. Missing or distant locations stay in the tables.";
}

const countyList=Object.entries(records.counties).sort(([ka,a],[kb,b])=>a.state.localeCompare(b.state)||a.name.localeCompare(b.name)||ka.localeCompare(kb));
const added=new Map();
for (const r of Object.values(db)) {
  if (field(r)&&r.map_county) added.set(r.map_county,(added.get(r.map_county)||0)+1);
}
const classify=(code,c)=>c.landfill_records?"old":extra.has(code)?"new":"gap";
const outlineLabel=(k,c)=>c.state+" · "+c.name+" · "+k+" · "+c.landfill_records+" original / "+(added.get(k)||0)+" ECHO";
function counties() {
  const state=el("mapRegion").value;
  return state ? countyList.filter(([,c])=>c.state===state) : countyList;
}
function options() {
  const kind=el("mapGroup").value;
  const included=counties().filter(([k,c])=>kind==="all"||kind===classify(k,c));
  select(el("outline"),included.length?included.map(([k,c])=>[k,outlineLabel(k,c)]):[["","No outlines in this selection"]]);
  el("readCounty").disabled=!included.length;
  highlight();
}
function highlight() {
  const id=el("outline").value;
  el("chart").querySelector("[data-active]")?.removeAttribute("data-active");
  if (id) {
    const path=el("county"+id);
    path.setAttribute("data-active","true");
    path.parentNode.append(path);
  }
  el("hover").textContent=id ? outlineLabel(id,records.counties[id]) : "Choose a different region or coverage class.";
}
function coverage() {
  const svg=el("chart"), items=counties(), state=el("mapRegion").value;
  svg.replaceChildren();
  svg.setAttribute("viewBox","0 0 700 430");
  const count=k=>items.filter(([id,c])=>classify(id,c)===k).length;
  stats("outlineCounts",[[count("old"),"Original"],[count("new"),"Additional"],[count("gap"),"Neither"]]);
  const draw=(list,box)=>{
    if (!list.length) return;
    let west=1e3,south=1e3,east=-1e3,north=-1e3;
    const longitude=x=>x>0 ? x-360 : x;
    for (const [,c] of list) for (const ring of c.rings) for (const [x,y] of ring) {
      west=Math.min(west,longitude(x));east=Math.max(east,longitude(x));south=Math.min(south,y);north=Math.max(north,y);
    }
    const factor=Math.cos(Math.PI*(south+north)/360);
    const [x0,y0,w,h]=box, scale=Math.min(w/((east-west)*factor),h/(north-south));
    const center=x0+w/2, mid=y0+h/2;
    const project=([x,y])=>(center+(longitude(x)-(west+east)/2)*factor*scale).toFixed(2)+","+(mid+((south+north)/2-y)*scale).toFixed(2);
    for (const [k,c] of list) {
      const d=c.rings.map(ring=>"M"+ring.map(project).join(" ")+"Z").join("");
      const kind=classify(k,c);
      const p=mapNode("path",{id:"county"+k,d,"fill-rule":"evenodd",fill:{new:"#dc8725",old:"#0c6556",gap:"#cbd9cf"}[kind]});
      p.append(mapNode("title",{},outlineLabel(k,c)));
      p.addEventListener("pointerenter",()=>{el("hover").textContent=outlineLabel(k,c);});
      p.onclick=()=>{el("mapGroup").value=kind;options();el("outline").value=k;highlight();};
      svg.append(p);
    }
  };
  if (state) draw(items,[12,12,676,406]);
  else {
    const insets={AK:[14,350,160,60],HI:[195,350,100,60],PR:[315,360,82,40]};
    draw(items.filter(([,c])=>!own(insets,c.state)),[8,6,684,335]);
    for (const [id,box] of Object.entries(insets)) {
      draw(items.filter(([,c])=>c.state===id),box);
      svg.append(mapNode("text",{x:box[0],y:422,fill:"#33564c","font-size":12},id+" · inset"));
    }
  }
  options();
}

function source() {
  const s=records.selection;
  el("census").replaceChildren(facts([
    ["ECHO records read",fmt(s.scanned)],["Any 562 token",fmt(s.sector)],
    ["Other sector rows counted only",fmt(s.sector_unselected)],["Direct ID leads in any industry",fmt(s.direct_id)],
    ["Retained outside 562",fmt(s.selected_outside_sector)],["Selected rows",fmt(summary.records)],
    ["Domestic rows",fmt(summary.domestic)],["Landfill-coded US rows",fmt(summary.landfill)],
    ["Without a direct lead",fmt(summary.unmatched_landfill)],["Candidate pairs",fmt(summary.candidates)],
    ["Distinct original records",fmt(summary.national_linked)],["Conflicting FRS pairs",fmt(summary.conflicts)],
    ["Water keys",fmt(summary.permits)],["Review keys",fmt(summary.reviewed_keys)],
    ["Feature rows with points",fmt(summary.located_features)+" / "+fmt(summary.features)],
    ["Inspection rows",fmt(summary.inspections)]
  ]));
  el("sectorCodes").append(table(["Code","Rows","Focus category"],Object.entries(s.sector_codes)
    .map(([k,n])=>[k,fmt(n),records.codes[k]]),"Sector codes · sets overlap"));
  el("sectorStates").append(table(["State","Sector","Industry set"],Object.entries(s.sector_states)
    .map(([k,v])=>[k,fmt(v.sector||0),fmt(v.focus||0)]),"By reported jurisdiction"));
  el("proof").textContent=JSON.stringify({study:records.pin,national:records.national_pin,
    known_from:records.known_from,warc:records.warc,responses:records.sources,member_records:records.population},null,2);
}
select(el("state"),[["","All"],...records.states.map(k=>[k,k])]);
select(el("code"),[["","All codes"],...Object.entries(records.codes).map(([k,v])=>[k,k+" · "+v]),["other","ID lead only"]]);
select(el("mapRegion"),[["","All "+fmt(countyList.length)+" outlines"],...[...new Set(countyList.map(([,c])=>c.state))].map(k=>[k,k])]);
el("mapGroup").onchange=options;
el("outline").onchange=highlight;
el("mapRegion").onchange=coverage;
el("chart").onpointerleave=highlight;
el("mapButton").onclick=()=>{
  const visible=el("coverage").hidden;
  el("coverage").hidden=!visible;
  el("mapButton").setAttribute("aria-expanded",String(visible));
  el("mapButton").textContent=visible ? "Close coverage" : "Explore coverage";
  if (visible&&!el("chart").childElementCount) coverage();
};
function leaveMap() {
  reveal();filter();el("mapButton").click();
  el("selectors").scrollIntoView({block:"nearest"});
}
el("readCounty").onclick=()=>{clear();county=el("outline").value;leaveMap();};
el("newOnly").onclick=()=>{clear();el("evidence").value="new";leaveMap();};
el("reset").onclick=()=>{clear();reveal();filter();};
el("demo").onclick=()=>{clear();filter("echo:2202787");Atlas.scrollToResult("record");};
el("permit").onchange=showWater;
el("toggleSearch").onclick=()=>{
  const expanded=el("selectors").classList.toggle("expanded");
  el("toggleSearch").setAttribute("aria-expanded",String(expanded));
  if (expanded) el("find").focus();
};
for (const input of ["find","state","code","evidence"]) el(input).oninput=()=>{invalid="";filter();};
window.addEventListener("hashchange",visit);
source();
visit();
document.body.dataset.ready="true";
