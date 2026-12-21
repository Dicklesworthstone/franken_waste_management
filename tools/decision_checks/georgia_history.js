/* The plotted values come from the checked Decimal comparison. Never score rounded display values. */
function georgiaHistory(data,openRow) {
  "use strict";
  const {el,make,mapNode,action,row,select,table,facts,fmt}=Atlas;
  const {series,spans,horizons,mass}=data.comparisons;
  const years=Object.keys(series).map(Number).sort((a,b)=>a-b);
  const lengths=Object.keys(horizons).map(Number).sort((a,b)=>a-b);
  const n=(v,d=2)=>v==null?"—":fmt(Number(v),d);
  const signed=v=>(Number(v)>0?"+":"")+n(v);
  const unit=t=>t===1?"year":"years";
  const first=k=>data.records[k];
  const link=k=>{
    const b=action("Row "+first(k).row,()=>openRow(k),"nudge");
    b.dataset.key=k;
    return b;
  };
  const label=(plot,x,y,t,align="middle")=>plot.append(mapNode("text",{x,y,"text-anchor":align},t));
  const line=(plot,x1,y1,x2,y2,style="axis")=>plot.append(mapNode("line",{x1,y1,x2,y2,class:style}));
  const ticks=max=>[0,1,5,20,100,1000,10000,100000,1000000].filter(v=>v<=max &&
    (max<100000 || ![1,20].includes(v)));
  const short=v=>v>=1000000?String(v/1000000)+"M":v>=1000?String(v/1000)+"k":String(v);
  const scoreLine=s=>s.n?"Median absolute error · "+n(s.median_error)+" years for the countdown and "+
    n(s.median_unchanged_error)+" unchanged. The countdown came closer "+fmt(s.wins.countdown||0)+
    " times, unchanged "+fmt(s.wins.unchanged||0)+" times. Ties · "+fmt(s.wins.tie||0)+".":"No comparable estimates.";
  const unpaired=s=>fmt(s.checks.absent||0)+" absent · "+fmt(s.checks.conflict||0)+" conflicting · "+
    fmt(s.checks["no years"]||0)+" missing years";
  const cohort=()=>el("cohort").value;
  const elapsed=()=>Number(el("elapsed").value);
  const pooled=t=>horizons[t][cohort()];
  const within=(p,k)=>k==="all"||p[k];
  const followup=georgiaFollowup(data,inspect,openRow);
  let span, choices=[], active=false;
  function loss() {
    const h=elapsed(), score=pooled(h), plot=el("loss");
    followup(h);
    const top=Math.max(1,...lengths.flatMap(t=>[pooled(t).median_error,pooled(t).median_unchanged_error].map(Number)));
    const maximum=Math.ceil(top/2)*2;
    const x=t=>40+(t-0.5)*32;
    const y=v=>202-177*v/maximum;
    plot.replaceChildren();
    for (const value of [0,maximum/2,maximum]) {
      line(plot,40,y(value),424,y(value));
      label(plot,33,y(value)+5,short(value),"end");
    }
    for (const t of lengths) {
      const z=pooled(t);
      if (t===h) plot.append(mapNode("rect",{x:x(t)-15,y:6,width:30,height:224,fill:"#fbe7c6",rx:6}));
      if (z.n) for (const [offset,key,color] of [[-11,"median_error","#166b60"],[1,"median_unchanged_error","#c25d31"]]) {
        const val=z[key];
        const bar=mapNode("rect",{x:x(t)+offset,y:y(val),width:10,height:202-y(val),fill:color,
          "data-horizon":t,"data-value":val,"data-rule":key});
        plot.append(bar);
      } else label(plot,x(t),186,"—");
      label(plot,x(t),221,String(t));
      const hit=mapNode("rect",{x:x(t)-15,y:0,width:30,height:232,class:"selectable",fill:"transparent"});
      hit.append(mapNode("title",{},t+" "+unit(t)+" later · "+scoreLine(z)));
      hit.onclick=()=>switchYears(t);
      plot.append(hit);
    }
    el("scoresIntro").textContent=h+" "+unit(h)+" later · "+fmt(score.n)+" comparable of "+fmt(score.total)+
      " selected starts across "+(years.length-h)+" windows. "+unpaired(score)+".";
    el("pooled").textContent=scoreLine(score);
    el("followup").textContent=score.n?fmt(score.moved_over_year)+" of "+fmt(score.n)+
      " implied end years moved by more than a year. Of "+fmt(score.elapsed)+" countdowns that reached zero, "+
      fmt(score.positive_after_elapsed)+" were followed by a positive estimate.":"Select another interval or include more reports.";
    const rows=lengths.map(t=>{
      const z=pooled(t);
      const choose=action(String(t),()=>switchYears(t),"nudge");
      choose.setAttribute("aria-pressed",String(t===h));
      return [choose,fmt(z.total),fmt(z.n),fmt(z.checks.absent||0),fmt(z.checks.conflict||0),
        fmt(z.checks["no years"]||0),n(z.median_error),n(z.median_unchanged_error),fmt(z.moved_over_year)];
    });
    el("windowTable").replaceChildren(table(["Years","Starts","Paired","Absent","Conflict","No years",
        "Countdown","Unchanged","Shift > 1 yr"],rows,"Median absolute errors in years"));
  }

  function scatter() {
    const plot=el("spanMap"), picked=el("permit").value;
    const all=Object.entries(span.cases).filter(([,p])=>within(p,cohort()) && p.check==="compared");
    plot.replaceChildren();
    if (!all.length) {
      label(plot,215,140,"No paired estimates");
      return;
    }
    const ceiling=Math.max(5,...all.flatMap(([,p])=>[Number(p.expected),Number(p.later)]));
    const scale=v=>Math.log1p(Number(v))/Math.log1p(ceiling);
    const x=v=>55+350*scale(v), y=v=>230-205*scale(v);
    for (const tick of ticks(ceiling)) {
      line(plot,x(tick),25,x(tick),230);
      line(plot,55,y(tick),405,y(tick));
      label(plot,x(tick),249,short(tick));
      label(plot,48,y(tick)+4,short(tick),"end");
    }
    label(plot,55,15,"Later report ↑","start");
    label(plot,405,273,"Countdown →","end");
    line(plot,55,230,405,25,"reference");
    all.sort(([a],[b])=>Number(a===picked)-Number(b===picked));
    const active=new Set(choices);
    for (const [k,p] of all) {
      const chosen=k===picked, among=active.has(k);
      const node=mapNode("circle",{cx:x(p.expected),cy:y(p.later),r:chosen?7:4.4,
        "data-key":k,"data-x":p.expected,"data-y":p.later,"data-active":chosen,
        fill:chosen?"#ffb271":among?"#166b60":"#c2d1ca",stroke:chosen?"#2c3024":"#fffef9",
        "stroke-width":chosen?2:0.85,class:"selectable"});
      node.append(mapNode("title",{},k+" · countdown "+n(p.expected)+" · reported "+n(p.later)));
      node.onclick=()=>{
        if (!among) el("caseFilter").value="all";
        pick(k);
        el("chosenCase").scrollIntoView({block:"start"});
      };
      plot.append(node);
    }
  }

  function drawTimeline(key) {
    const chart=el("trajectory");
    chart.replaceChildren();
    const x=year=>52+(year-years[0])*40;
    const points=years.map(y=>series[y][key]);
    const high=Math.max(5,...points.flatMap(p=>p?.range||[]).map(Number));
    const magnitude=10**Math.floor(Math.log10(high));
    const limit=Math.ceil(high/magnitude)*magnitude;
    const y=v=>126-111*Math.log1p(Number(v))/Math.log1p(limit);
    for (const t of [span.start,span.end]) chart.append(mapNode("rect",{x:x(t)-15,y:3,width:30,height:150,
      rx:6,fill:"#f9dfb9"}));
    for (const t of [0,limit]) {
      line(chart,43,y(t),550,y(t));
      label(chart,39,y(t)+4,short(t),"end");
    }
    let last=null;
    for (const t of years) {
      const p=series[t][key];
      label(chart,x(t),147,"’"+String(t).slice(2));
      if (last && p?.years!=null) {
        chart.append(mapNode("line",{x1:x(t-1),y1:y(last.years),x2:x(t),y2:y(p.years),stroke:"#166b60","stroke-width":2}));
      }
      last=p?.years==null?null:p;
      if (!p) continue;
      const raw=p.rows.map(k=>first(k).values.years).filter(v=>v!=null);
      if (!raw.length) continue;
      const conflict=p.check==="conflict";
      if (conflict) chart.append(mapNode("line",{x1:x(t),x2:x(t),y1:y(Math.min(...raw)),y2:y(Math.max(...raw)),
        stroke:"#bc511e","stroke-width":2}));
      for (const v of new Set(raw)) {
        const dot=mapNode("circle",{cx:x(t),cy:y(v),r:4.8,fill:conflict?"#bc511e":"#166b60",stroke:"white",
          "data-year":t,"data-years":v});
        dot.append(mapNode("title",{},t+" · "+v+" years · "+p.check));
        chart.append(dot);
      }
    }
  }

  function history(key) {
    drawTimeline(key);
    const lines=years.map(year=>{
      const r=series[year][key];
      if (!r) return [year,"No key",null,null,null,null,null,null];
      const s=r.schedule;
      const capacity=row("div","actions",...r.rows.map(link));
      const reports=Object.keys(s.tons);
      const tons=reports.length===1?s.tons[reports[0]]:null;
      const q=reports.length?row("div","actions",...reports.map(link)):"—";
      return [year,capacity,r.check,r.check==="conflict"?"Withheld":n(r.years),n(s.product),
        q,n(tons),s.check==="compared"?signed(s.delta):s.check];
    });
    const frame=table(["Year","Capacity","Check","Years left","Daily × days","Disposal","Reconciled tons","Product − tons"],
      lines,"File years · missing keys and unresolved schedules stay visible");
    for (const yr of [span.start,span.end]) {
      frame.querySelectorAll("tbody tr")[years.indexOf(yr)].toggleAttribute("data-selected",true);
    }
    el("caseHistory").replaceChildren(frame);
    frame.scrollTop=Math.max(0,frame.querySelector("tbody [data-selected]").offsetTop-
      frame.querySelector("thead").offsetHeight-50);
    el("massNote").textContent="Multiply reported daily tons by operating days, then subtract the same key’s "+
      "reconciled annual tons. A difference can reflect the reporting period, the average, or a different scope. "+
      "Across "+fmt(mass.n)+" keyed capacity observations, "+fmt(mass.counts.compared)+" have both quantities. "+
      "Of "+fmt(mass.tested)+" with positive annual tons, "+fmt(mass.within_one_percent)+" agree within 1%. "+
      "A zero total has no relative comparison. Disputed totals stay withheld.";
  }

  function bridge(v) {
    const split=v?.split;
    el("decomposition").hidden=!split;
    for (const key of ["mix","quotient","effects"]) el(key).replaceChildren();
    if (!split) return;
    const controls=[];
    function choose(which,stock,rate) {
      for (const b of controls) b.setAttribute("aria-pressed",String(b.dataset.mode===which));
      el("quotient").textContent=n(stock)+" yd³ ÷ "+n(rate)+" yd³ per year ≈ "+n(split[which],4)+" years.";
    }
    for (const [mode,caption,stock,rate] of [
      ["earlier","Earlier stock and rate",v.earlier,v.annual],
      ["held_rate","Later stock · earlier rate",v.later,v.annual],
      ["held_stock","Earlier stock · later rate",v.earlier,v.later_annual],
      ["later","Later stock and rate",v.later,v.later_annual]]) {
      const b=action(caption,()=>choose(mode,stock,rate));
      b.dataset.mode=mode;
      b.append(make("strong",n(split[mode])+" yr"));
      controls.push(b);
    }
    el("mix").append(...controls);
    choose("later",v.later,v.later_annual);
    el("effects").append(facts([["Stock effect",signed(split.stock)+" years"],
      ["Rate effect",signed(split.rate)+" years"],["Residual",n(split.remainder,5)+" years"]]));
  }

  function endpoint(key,year) {
    const p=series[year][key], box=row("div","stack");
    box.append(make("span",String(year)+" · "+(p?p.check:"no key"),"eyebrow"));
    if (!p) {
      box.append(make("p","No qualifying entry for this key. Its absence does not establish a closure.","note"));
      return box;
    }
    const refs=row("div","actions",...p.rows.map(link));
    const r=first(p.rows[0]);
    box.append(make("b",[...new Set(p.rows.map(k=>first(k).name))].join(" / ")),refs);
    if (p.check==="conflict") {
      box.append(make("p","Keep all rows. A difference in any reported quantity prevents a single estimate.","notice"));
    } else {
      box.append(facts([["Years left",n(p.years)],["Net remaining",p.yd3?n(r.values.net)+" yd³":"No explicit units"],
        ["Annual net",p.yd3?n(r.values.annual)+" yd³/yr":"No explicit units"],
        ["Daily × days",r.values.daily!=null && r.values.days!=null?n(r.values.daily)+" × "+n(r.values.days,0):"—"]]));
    }
    return box;
  }

  function currentCase() {
    const k=el("permit").value, item=span.cases[k];
    scatter();
    el("caseDetail").hidden=!item;
    el("caseLink").hidden=!item;
    el("prevCase").disabled=el("nextCase").disabled=choices.length<2;
    el("permit").disabled=!item;
    for (const dest of ["caseHeader","caseMetrics","endpoints","trajectory","caseHistory"]) el(dest).replaceChildren();
    bridge(null);
    if (!item) {
      el("caseLink").removeAttribute("href");
      if (active && Atlas.locationKey().startsWith("compare:")) Atlas.setKey("");
      el("caseStatus").textContent="No keys match these choices. Change the result filter or include all starting observations.";
      return;
    }
    const code=first(series[span.start][k].rows[0]).row;
    const locator=["compare",span.start,span.end,code,cohort(),el("caseFilter").value].join(":")+"|"+data.pin;
    el("caseLink").href="#"+encodeURIComponent(locator);
    if (active && Atlas.locationKey().startsWith("compare:")) Atlas.setKey(locator);
    const label=fmt(choices.indexOf(k)+1)+" of "+fmt(choices.length)+" keys · "+span.start+" → "+span.end;
    el("caseStatus").textContent=label+(item.check==="compared"?" · orange point selected":" · no point estimate");
    el("caseHeader").append(make("h3","Permit text · "+k));
    if (item.labels===false) el("caseHeader").append(make("p","The printed name or type differs or is missing.","notice"));
    const info=el("caseMetrics");
    if (item.check==="compared") {
      const strip=row("div","stats");
      for (const [name,v] of [[span.start+" reported",item.earlier],["Countdown",item.expected],
        [span.end+" reported",item.later],["Report − countdown",item.error]]) {
        strip.append(row("div","",make("small",name),make("strong",n(v)+" yr")));
      }
      let detail="Change in implied end year · "+signed(item.shift)+" years. ";
      if (!item.bounded) detail+="One or both estimates extend past 2200. Treat them as extreme source values. ";
      if (!item.continuous) detail+="One or more intervening estimates are unavailable or disputed. ";
      if (item.volume) {
        const v=item.volume;
        detail+="At the earlier annual rate the later stock would be "+n(v.expected)+" yd³. Reported minus that amount · "+
          signed(v.delta)+" yd³.";
      } else detail+="No net stock test. The two files need explicit net units and a usable annual volume.";
      info.append(strip,make("p",detail,item.bounded?"note":"notice"));
      bridge(item.volume);
    } else {
      const envelope=item.shift_range;
      info.append(make("p",envelope?"Across all row combinations the implied end year moves by "+
        signed(envelope[0])+" to "+signed(envelope[1])+" years. No pair is preferred.":
        "No complete comparison. Retain the earlier report without inferring an outcome.","notice"));
    }
    el("endpoints").append(endpoint(k,span.start),endpoint(k,span.end));
    history(k);
  }

  function matches(p,flag) {
    if (flag==="all" || flag===p.check) return true;
    if (p.check!=="compared") return false;
    if (flag==="longer") return Number(p.error)>0;
    if (flag==="shorter") return Number(p.error)<0;
    if (flag==="elapsed") return p.expected==="0" && Number(p.later)>0;
    return flag==="increase" && Number(p.volume?.change)>0;
  }
  function pick(preferred=el("permit").value) {
    const flag=el("caseFilter").value;
    choices=Object.keys(span.cases).filter(k=>within(span.cases[k],cohort()) && matches(span.cases[k],flag)).sort();
    const options=choices.map(k=>[k,k+" · "+span.cases[k].check+" · "+first(series[span.start][k].rows[0]).name]);
    select(el("permit"),options,choices.includes(preferred)?preferred:choices[0]);
    currentCase();
  }

  function windowView(preferred) {
    const start=Number(el("anchor").value);
    span=spans[start+"-"+(start+elapsed())];
    const s=span.scores[cohort()], a=span.scores.all;
    el("windowTitle").textContent=span.start+" → "+span.end+" · "+fmt(s.n)+" paired estimates";
    el("windowIntro").textContent=fmt(a.total)+" starting keys · "+fmt(span.added.length)+" later-only keys. "+
      fmt(s.total)+" starts meet the filter · "+unpaired(s)+".";
    el("windowResult").textContent=scoreLine(s);
    const v=s.volume;
    el("windowStock").textContent=v.n?fmt(v.n)+" pairs also specify net volumes in cubic yards. "+
      "Of these, "+fmt(v.increases)+" report an increase. Median absolute error using the earlier annual volume · "+
      n(v.median_error)+" yd³. Keeping stock unchanged · "+n(v.median_unchanged_error)+" yd³.":
      "No net volume comparison under this filter. Both files must explicitly identify the net units.";
    pick(preferred);
  }

  function switchYears(length,start=Number(el("anchor").value),preferred) {
    el("elapsed").value=String(length);
    const valid=years.filter(y=>y+length<=years.at(-1));
    select(el("anchor"),valid.map(y=>[y,String(y)]),valid.includes(start)?start:valid.at(-1));
    loss();
    windowView(preferred);
  }

  function inspect(start,end,key,scope="all",outcome="all") {
    el("caseFilter").value=outcome;
    el("cohort").value=scope;
    switchYears(end-start,start,key);
    el("chosenCase").scrollIntoView({block:"start"});
    el("permit").focus({preventScroll:true});
  }
  select(el("elapsed"),lengths.map(n=>[n,n+" "+unit(n)]),1);
  el("elapsed").onchange=()=>switchYears(elapsed());
  el("anchor").onchange=()=>windowView();
  el("cohort").onchange=()=>{loss();windowView();};
  el("caseFilter").onchange=()=>pick();
  el("permit").onchange=currentCase;
  function move(d) {
    if (choices.length<2) return;
    el("permit").value=choices[(choices.indexOf(el("permit").value)+d+choices.length)%choices.length];
    currentCase();
  }
  el("prevCase").onclick=()=>move(-1);
  el("nextCase").onclick=()=>move(1);
  el("toTesting").onclick=()=>el("testing").scrollIntoView({block:"start"});
  const recent=Object.values(spans).filter(w=>w.end-w.start===1 && w.scores.all.volume.split).at(-1);
  const sample=recent && Object.entries(recent.cases).filter(([,p])=>p.volume?.split && p.near)
    .sort(([,a],[,b])=>Number(b.change)-Number(a.change))[0];
  el("example").hidden=!sample;
  if (sample) {
    el("example").textContent=n(sample[1].earlier)+" → "+n(sample[1].later)+" years · inspect";
    el("example").onclick=()=>inspect(recent.start,recent.end,sample[0]);
  }
  switchYears(1,recent?.start,sample?.[0]);
  active=true;
  function addComparison(r,dest) {
    if (!r.key || r.kind!=="capacity" || !series[r.year]?.[r.key] || r.check==="wrong year") return;
    const start=r.year===years.at(-1)?years.findLast(y=>y<r.year && series[y][r.key]):r.year;
    if (!start) return;
    const end=start===r.year?start+1:r.year;
    dest.append(action("Check "+start+" → "+end+" ↑",()=>inspect(start,end,r.key),"historyLink"));
  }
  function restoreComparison(id) {
    const parts=id.split(":");
    const [,start,end,code,scope,outcome]=parts;
    const pair=spans[start+"-"+end], k=data.records["c:"+start+":"+code]?.key;
    const allowed=(selector,value)=>Array.from(el(selector).options).some(o=>o.value===value);
    if (parts.length!==6 || !pair || !k || !Object.hasOwn(pair.cases,k) ||
        !allowed("cohort",scope) || !allowed("caseFilter",outcome) || !within(pair.cases[k],scope) ||
        series[start][k].rows[0]!=="c:"+start+":"+code || !matches(pair.cases[k],outcome)) return false;
    el("testing").hidden=false;
    inspect(Number(start),Number(end),k,scope,outcome);
    return series[start][k].rows[0];
  }
  return {addComparison,restoreComparison};
}
