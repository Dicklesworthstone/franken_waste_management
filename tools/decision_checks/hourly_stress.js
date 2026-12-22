/* Annual water outside storage for every start. The ledger uses only tank and sump as its stock boundary. */
const RainStress = (() => {
  "use strict";
  const {el,make,row,table,fmt,mapNode:svg}=Atlas;
  const modes=["uniform","measured"];
  const volume=n=>fmt(n/1000,3)+" m³";
  const teal="#006a61", copper="#9a4c17";

  function range(rows,wet,n,mode) {
    const cases=rows.map(r=>r[mode][n-1]), loss=cases.map(r=>r.deficit_l);
    const maximum=Math.max(...loss), minimum=Math.min(...loss);
    const dates=loss.flatMap((v,i)=>v===maximum?[i]:[]);
    return {minimum_l:minimum,maximum_l:maximum,wet_l:loss[wet],gap_l:maximum-loss[wet],
      maximum_days:dates,above_wet:loss.filter(v=>v>loss[wet]).length,
      fits:cases.filter(c=>c.feasible).length,wet_fits:cases[wet].feasible};
  }

  function balance(pair,index) {
    const first=pair.settings.start, end=first+4, results={};
    if (pair.settings.outage!=="outlet") return null;
    for (const mode of modes) {
      const sites=pair[mode].operation.sites;
      const records=(index===-1?sites:[sites[index]]).map(s=>s.rows);
      const total=f=>records.reduce((sum,days)=>sum+f(days),0);
      const quantity=(field,a,b)=>total(days=>days.slice(a,b).reduce((sum,r)=>sum+r[field],0));
      const held=d=>d===0?0:total(days=>days[d-1].tank+days[d-1].sump);
      const before=quantity("deficit",0,first), after=quantity("deficit",end);
      const [inlet,hauled,treated,during]=["inlet","hauled","treated","deficit"].map(k=>quantity(k,first,end));
      const opening=held(first), closing=held(end);
      if (Math.abs(opening+inlet-hauled-treated-during-closing)>1e-6 || treated>1e-9) {
        throw new Error("The four-day water balance did not close");
      }
      results[mode]={opening,inlet,treated,hauled,during,closing,before,after,annual:before+during+after};
    }
    return results;
  }

  function renderBalance(pair,source) {
    const display=el("fourDays");
    display.hidden=!pair || pair.settings.outage!=="outlet";
    if (display.hidden) {el("fourDayTable").replaceChildren();return;}
    const {start}=pair.settings, id=Number(el("stockSite").value);
    const ledger=balance(pair,id);
    const selection=id===-1?"All three points":"Point "+"ABC"[id];
    const served=(id===-1?3:1)*(pair.settings.tank+pair.settings.sump);
    const level=ledger.measured.opening;
    el("beforeOutage").textContent=selection+" · "+fmt(level,3)+" of "+fmt(served)+
      " m³ held before shutdown with recorded hours. "+fmt(Math.max(0,served-level),3)+" m³ free.";
    const prior=Math.min(start,7);
    const items=source.weather.flatMap((w,i)=>{
      if (id!==-1 && id!==i) return [];
      const rain=(x,y)=>fmt(w.rain.slice(x,y).reduce((a,b)=>a+b,0),3);
      return [["ABC"[i],prior?rain(start-prior,start):"—",rain(start,start+4)]];
    });
    el("antecedent").replaceChildren(table(["Point",prior?"Prior "+prior+" d":"Prior days","Shut 4 d"],items,
      "Rain in mm at each point’s gauge. No dates before January 1 are modeled."));
    const rows=[["Opening tank + sump","opening"],["Inlet","inlet"],["Treated","treated"],["Hauled","hauled"],
      ["Shortfall during","during"],["Closing tank + sump","closing"],["Shortfall before","before"],
      ["Shortfall after","after"],["Annual shortfall","annual"]];
    el("fourDayTable").replaceChildren(table(["Water · m³","Uniform","Recorded"],rows.map(([label,key])=>
      [label,...modes.map(mode=>fmt(ledger[mode][key],3))]),selection+" · four days without treatment"));
  }

  function draw(rows,year,n,chosen,wet,active,stamp,change) {
    const host=el("stressPlot"), w=Math.max(224,host.clientWidth), h=185;
    const main=range(rows,wet,n,"measured"), base=range(rows,wet,n,"uniform");
    const maximum=Math.max(1,Math.ceil(Math.max(main.maximum_l,base.maximum_l)/1000));
    const left=8+fmt(maximum).length*7, right=w-10, top=16, bottom=h-33;
    const x=i=>left+(right-left)*i/(rows.length-1), y=q=>bottom-(bottom-top)*q/(maximum*1000);
    const chart=svg("svg",{viewBox:"0 0 "+w+" "+h,role:"img",
      "aria-label":"Annual shortfall in cubic metres against the first day without treatment"});
    const line=(x1,y1,x2,y2,color,extra={})=>chart.append(svg("line",{x1,y1,x2,y2,stroke:color,...extra}));
    const text=(x,y,t,anchor)=>chart.append(svg("text",{x,y,"font-size":11,"text-anchor":anchor,fill:"#365f55"},t));
    for (const q of [0,Math.floor(maximum/2),maximum].filter((v,i,a)=>i===a.indexOf(v))) {
      const at=y(q*1000);
      line(left,at,right,at,"#c2d4cb");
      text(left-5,at+4,fmt(q),"end");
    }
    for (let i=0;i<12;i++) {
      const index=(Date.UTC(+year,i,1)-Date.UTC(+year,0,1))/86400000, pos=x(index);
      line(pos,top,pos,bottom,"#dce6de");
      if (i%(w<520?3:1)===0) text(pos,bottom+20,"JanFebMarAprMayJunJulAugSepOctNovDec".slice(3*i,3*i+3),"middle");
    }
    line(x(wet),top,x(wet),bottom,"#697f6f",{"stroke-dasharray":"4 3","stroke-width":2});
    if (active) line(x(chosen),top,x(chosen),bottom,"#082e35",{"stroke-width":1.5});
    for (const [mode,color,dash] of [["measured",teal,"none"],["uniform",copper,"4 3"]]) {
      const loss=i=>rows[i][mode][n-1].deficit_l;
      const points=rows.map((r,i)=>x(i)+","+y(loss(i))).join(" ");
      chart.append(svg("polyline",{points,stroke:color,"stroke-width":2,fill:"none",
        "stroke-linejoin":"round","stroke-dasharray":dash}));
      if (active) chart.append(svg("circle",{cx:x(chosen),cy:y(loss(chosen)),r:4,fill:color,stroke:"white"}));
    }
    host.replaceChildren(chart);
    host.onclick=e=>{
      const bounds=chart.getBoundingClientRect();
      const target=((e.clientX-bounds.left)*w/bounds.width-left)/(right-left);
      change(Math.round(Math.min(1,Math.max(0,target))*(rows.length-1)));
    };
    const slide=el("startTrack");
    slide.max=String(rows.length-1);
    slide.value=String(chosen);
    slide.setAttribute("aria-valuetext",stamp(year,chosen));
    slide.oninput=()=>change(Number(slide.value));
    const caseAt=(mode)=>volume(rows[chosen][mode][n-1].deficit_l);
    el("dateReadout").textContent=(active?"Showing ":"If shut from ")+stamp(year,chosen)+
      " · Recorded "+caseAt("measured")+" · Uniform "+caseAt("uniform");
    el("stressTitle").textContent="Annual shortfall by start date · "+(n===1?"one truck":"two trucks");
    const short=d=>new Date(Date.UTC(+year,0,d+1)).toLocaleDateString("en-US",{month:"short",day:"numeric",timeZone:"UTC"});
    el("wetReference").textContent="The dashed marker shows the automatic start on "+short(wet)+". "+
      "With recorded hours, "+main.above_wet+" of "+rows.length+" starts exceed its "+volume(main.wet_l)+
      " shortfall. "+main.fits+(main.fits===1?" start stays":" starts stay")+" within storage.";
    for (const [id,label,r] of [["peakRecorded","Recorded hours",main],["peakUniform","Uniform day",base]]) {
      const button=el(id), dates=r.maximum_days;
      const same=r.maximum_l===r.minimum_l;
      const next=dates.find(t=>t>chosen)??dates[0];
      const caption=same?"All starts tie":dates.length===1?"Highest · "+short(next):
        dates.length+" tied for highest · next "+short(next);
      button.disabled=same;
      button.replaceChildren(row("span","",make("small",label),make("b",volume(r.maximum_l)),make("span",caption)));
      button.onclick=()=>change(next);
    }
  }
  return {range,balance,renderBalance,draw};
})();
