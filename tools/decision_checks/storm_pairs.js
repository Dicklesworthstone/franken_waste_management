/* Controlled point and gauge comparisons. Results are annual uncontained volumes in m³. */
const Pairs = (() => {
  "use strict";
  const {el,make,link,action,row,table,select,fmt}=Atlas;
  const found=r=>r.status==="ready", dual=r=>r.stations.length===2;
  const spread=r=>found(r)?Math.max(...r.values.map(([a,b])=>Math.abs(a-b))):-1;
  const opposite=r=>dual(r)&&Math.sign(r.values[0][1]-r.values[0][0])*Math.sign(r.values[1][1]-r.values[1][0])===-1;
  const description={terrain:"Incomplete surface",rain:"Missing local year",disjoint:"No common gauge"};
  const date=(y,d)=>new Date(Date.UTC(+y,0,d+1)).toLocaleDateString("en-US",{timeZone:"UTC",month:"short",day:"numeric"});
  const score=x=>x===0?"0":Math.abs(x)<.05?(x<0?"−":"+")+"<0.05":fmt(x,1);
  const outcome=v=>v===0?"Within storage":v<.05?"<0.05 m³":fmt(v,1)+" m³";
  function makeInspector(db,render,onOpen) {
    const library=db.pairs, records=db.records, links=db.links;
    const linkOf=r=>links[r.a][r.b];
    const selectedYear=()=>el("pairYear").value;
    const chunk=12;
    let results=[], page=0, selected;
    const yearCount=library.years[selectedYear()].length;
    const states=new Set(library.years[selectedYear()].map(r=>records[r.a].state));
    select(el("pairState"),[["","All states"],...[...states].sort().map(k=>[k,k])]);
    const categories={
      available:r=>found(r), point:r=>r.point_flip, weather:r=>r.gauge_flip,
      both:r=>r.point_flip&&r.gauge_flip, two:r=>dual(r), reversal:r=>opposite(r),
      missing:r=>!found(r), terrain:r=>r.status==="terrain", rain:r=>r.status==="rain",
      disjoint:r=>r.status==="disjoint", all:()=>true
    };
    const identifiers={
      all:()=>true, conflict:r=>linkOf(r).registry_conflict, address:r=>linkOf(r).via.length===1&&linkOf(r).via[0]==="address",
      direct:r=>linkOf(r).via.some(v=>v!=="address")&&!linkOf(r).registry_conflict,
      far:r=>linkOf(r).meters>10000, close:r=>linkOf(r).meters!=null&&linkOf(r).meters<=1000,
      same:r=>records[r.a].point&&records[r.b].point&&records[r.a].point.every((x,i)=>x===records[r.b].point[i])
    };
    function filter() {
      const y=selectedYear(),state=el("pairState").value, ids=identifiers[el("linkFilter").value];
      const tokens=Atlas.terms(el("pairFind").value);
      const list=library.years[y].filter(r=>{
        if (!ids(r)||(state&&records[r.a].state!==state)) return false;
        const text=[r.a,r.b,...[r.a,r.b].flatMap(k=>[records[k].name,records[k].city,records[k].state]),
          ...r.stations].join(" ").toLocaleLowerCase("en-US");
        return tokens.every(t=>text.includes(t));
      });
      const matched=list.filter(found), two=matched.filter(dual);
      const total=(n,m)=>fmt(n)+" / "+fmt(m);
      const metrics=[
        [total(matched.length,list.length),"Shared gauge / direct leads"],
        [total(matched.filter(r=>r.point_flip).length,matched.length),"Point changes outcome / supported"],
        [total(two.filter(r=>r.gauge_flip).length,two.length),"Gauge changes outcome / two gauges"],
        [total(two.filter(opposite).length,two.length),"Ordering reverses / two gauges"]
      ];
      el("pairStats").replaceChildren(...metrics.map(([value,name])=>row("div",null,make("strong",value),make("small",name))));
      const count=kind=>fmt(list.filter(r=>r.status===kind).length);
      el("pairGaps").textContent="Of these direct leads, exclusions are "+count("terrain")+" incomplete terrain, "+
        count("rain")+" missing weather and "+count("disjoint")+" without a common gauge. Counts above precede the outcome filter.";
      results=list.filter(categories[el("pairScope").value]).sort((a,b)=>spread(b)-spread(a)||a.a.localeCompare(b.a)||a.b.localeCompare(b.b));
      page=0;
      draw();
    }
    function draw() {
      const a=page*chunk, visible=results.slice(a,a+chunk);
      el("pairPrev").disabled=a===0;
      el("pairNext").disabled=a+chunk>=results.length;
      el("pairCount").textContent=results.length ? fmt(a+1)+"–"+fmt(a+visible.length)+" of "+fmt(results.length) : "0 matching pairs";
      el("pairList").replaceChildren();
      el("pairDetail").hidden=!visible.length;
      if (!visible.length) {
        el("pairList").append(make("p","No pair matches these filters. Broaden the search to include omitted comparisons.","callout"));
        return;
      }
      for (const r of visible) {
        const rec=records[r.a];
        const item=action("",()=>{focus(r);Atlas.scrollToResult("pairDetail");});
        item.append(make("b",rec.name||r.a),make("small",rec.state+" · "+r.a+" / "+r.b),
          make("small",found(r)?"Largest location difference · "+score(spread(r))+" m³":description[r.status]));
        item.dataset.pair=r.a+"|"+r.b;
        el("pairList").append(item);
      }
      el("pairList").scrollTop=0;
      focus(visible[0]);
    }
    function focus(r) {
      selected=r;
      const y=selectedYear();
      for (const button of el("pairList").children) button.setAttribute("aria-current",String(button.dataset.pair===r.a+"|"+r.b));
      const info=linkOf(r),a=records[r.a],b=records[r.b];
      const detail=el("pairDetail");
      detail.replaceChildren(
        row("div","titleline",make("h3",info.meters==null?"Separation unknown":fmt(info.meters)+" m apart"),
          make("span",info.via.join(" + ")+(info.registry_conflict?" · FRS conflict":""),info.registry_conflict?"badge warn":"badge")),
        row("div",null,link("facilities.html#"+encodeURIComponent(r.a),"A · "+(a.name||r.a)+" ↗"),make("p",r.a+" · "+Atlas.coordinates(a.point),"note")),
        row("div",null,link("national.html#"+encodeURIComponent(r.b),"B · "+(b.name||r.b)+" ↗"),make("p",r.b+" · "+Atlas.coordinates(b.point),"note"))
      );
      if (!found(r)) {
        detail.append(make("p","FWASTE-REF-253 · "+description[r.status]+". Try the other year or a pair with common support.","notice"));
        return;
      }
      const rows=r.values.map(([left,right],g)=>[r.stations[g],outcome(left),outcome(right),score(right-left)]);
      const end=r.start+library.settings.days-1,last=y==="2024"?365:364;
      detail.append(make("p",y+" · Treatment interrupted from "+date(y,r.start)+" through "+
        date(y,Math.min(end,last))+". Dates held fixed."+(end>last?" Stops at year end.":""),"note"),
        table(["Gauge","A","B","B − A, m³"],rows,"Shortfall at each coordinate"));
      const metrics=[["Coordinate effect",score(r.delta)],["Gauge effect",r.gauge==null?"Requires two gauges":score(r.gauge)],
        ["Interaction",r.interaction==null?"Requires two gauges":score(r.interaction)]];
      detail.append(Atlas.facts(metrics),make("p","Effects in m³. Positive values mean more shortfall at B or with the second gauge. A missing second gauge leaves that comparison open.","note"));
      const actions=make("div",null,"actions");
      for (const [g,station] of r.stations.entries()) {
        const button=action("Run gauge "+(g+1)+" in 3D",()=>{
          toggle(false);
          render(r.a,r.b,y,station,r.start);
          el("identity").scrollIntoView({block:"start"});
        },g===0?"primary":"");
        button.dataset.station=station;
        actions.append(button);
      }
      detail.append(actions,make("small","Running a comparison applies the default study settings and its fixed outage dates."));
    }
    function toggle(open) {
      el("pairPanel").hidden=!open;
      el("pairOpen").setAttribute("aria-expanded",String(open));
      el("pairOpen").textContent=open?"Close national comparison":"Compare nationwide";
      if (open) {
        onOpen();
        if (!selected) filter();
        el("pairPanel").scrollIntoView({block:"start"});
      }
    }
    for (const id of ["pairYear","pairFind","pairState","linkFilter","pairScope"]) el(id).oninput=filter;
    el("pairReset").onclick=()=>{
      el("pairFind").value=el("pairState").value="";
      el("linkFilter").value="all";el("pairScope").value="available";
      filter();
    };
    el("pairPrev").onclick=()=>{if (page>0) {page--;draw();}};
    el("pairNext").onclick=()=>{if ((page+1)*chunk<results.length) {page++;draw();}};
    el("pairOpen").onclick=()=>toggle(el("pairPanel").hidden);
    el("pairClose").onclick=()=>toggle(false);
    el("pairDenominator").textContent=fmt(yearCount)+" direct leads per year · two daily slots · liquid only · centered 225 m cell";
    return {toggle};
  }
  return {makeInspector};
})();
