/* Explore a bounded, hypothetical drainage layer without changing the reference case or its ledger. */
const DrainPanel=(()=>{
  "use strict";
  const {el,make,row,facts,select,action,mapNode,fmt,table}=Atlas;
  const modes=[["selected","Selected timing"],["even","Even precipitation"],["available","No interruption"]];
  const code=k=>"10"+({"0.01":"⁻²","0.001":"⁻³","0.0001":"⁻⁴","0.00001":"⁻⁵"})[String(k)];
  const volume=x=>fmt(x,2)+" m³";
  const height=x=>fmt(100*x,2)+" cm";
  function mount(physics,engine,onDay) {
    const model=physics.drainage;
    let current=null, family=null, position=0, data=null, config=null, renderer=null, three=false;
    const q=name=>el("layer"+name);
    const geometry=()=>Object.fromEntries(Object.keys(model.bounds).map(k=>[k,Number(q(k).value)]));
    const active=()=>data[el("layerMode").value];
    const settings=()=>({...config});
    const stamp=t=>t==null?"None":current.date(Math.floor(t/24))+" · "+
      String(t%24).padStart(2,"0")+":00";
    select(el("layerMode"),modes,"selected");
    select(el("layerK"),model.k.map(k=>[k,code(k)+" m/s"]),.0001);
    const fields={
      length:["Drainage run","m"],grade:["Grade","%"],pores:["Available pores","%"],thickness:["Layer thickness","cm"]
    };
    function reset() {
      for (const [k,n] of Object.entries(model.defaults)) {
        q(k).value=n;
        q(k+"Value").value=n+" "+fields[k][1];
      }
      el("layerK").value="0.0001";
      el("layerMode").value="selected";
      compute();
    }
    for (const [key,[label,unit]] of Object.entries(fields)) {
      const [min,max]=model.bounds[key], input=make("input"), output=make("output");
      const id="layer"+key;
      Object.assign(input,{id,type:"range",min,max,step:1,value:model.defaults[key]});
      const name=make("label",label);
      name.htmlFor=id;
      output.id=id+"Value";
      output.value=input.value+" "+unit;
      input.oninput=()=>{output.value=input.value+" "+unit;};
      input.onchange=compute;
      el("layerFields").append(row("div",null,row("div","line between",name,output),input));
    }
    function compute() {
      if (!current||!el("below").open) return;
      const {site,series,params,key,year}=current;
      config=geometry();
      const selected=Number(el("layerK").value);
      family=model.k.map(k=>Drainage.family(series,site,params,physics,config,k,k===selected));
      data=family[model.k.indexOf(selected)];
      el("layerContext").textContent=key+" · "+year+" · "+series.station+" · "+fmt(site.cell_m2)+" m² square · "+
        params.cover+" · "+params.trucks+" slots/day · "+(params.thermal?"with snow":"liquid only");
      summary();
    }
    function summary() {
      if (!data) return;
      const chosen=el("layerMode").value,run=active(),s=run.layer;
      const rows=family.map(f=>{
        const v=f[chosen],a=v.layer;
        const b=action(code(a.k),()=>{el("layerK").value=String(a.k);compute();});
        b.setAttribute("aria-pressed",String(s.k===a.k));
        return [b,height(a.at_mean),height(a.max_height),fmt(a.hours_at_mark),fmt(a.constrained),volume(a.held),
          volume(a.outside),fmt(v.service.trips)];
      });
      const t=table(["k · m/s","Steady","Peak","≥ 30 cm · h","Limited · h","Dec 31","Excess","Trips"],rows,
        "Same controls and dates · "+modes.find(([id])=>id===chosen)[1]);
      t.querySelectorAll("tbody tr")[model.k.indexOf(s.k)].setAttribute("data-selected","");
      el("layerTable").replaceChildren(t);
      el("layerAlternates").replaceChildren(table(
        ["Timing","Rain","Peak tank","Peak layer","≥ 30 cm · h","Excess","Trips","Service"],
        modes.map(([id,label])=>{
          const item=data[id],a=item.layer,r=item.service;
          return [label,fmt(r.rain,1)+" mm",volume(r.peak),height(a.max_height),fmt(a.hours_at_mark),
            volume(a.outside),fmt(r.trips),"$"+fmt(r.service_usd,2)];
        }),"At "+code(s.k)+" m/s"));
      const v=run.service;
      el("layerStocks").replaceChildren(facts([
        ["To the layer",volume(s.inflow)],["To the sump",volume(s.delivery)],["Still in layer",volume(s.held)],
        ["Outside the layer",volume(s.outside)],["Tracer retained",fmt(s.kg,3)+" kg"],
        ["Tracer outside",fmt(s.outside_kg,3)+" kg"],["Longest ≥ 30 cm",fmt(s.longest)+" h"],
        ["First ≥ 30 cm",stamp(s.first_mark)],["First excess",stamp(s.first_excess)],
        ["Daily balance errors",v.error_m3.toExponential(2)+" m³ · "+v.error_kg.toExponential(2)+" kg"]]));
      el("layerStatus").className=s.hours_at_mark?"notice":"callout";
      el("layerStatus").textContent=code(s.k)+" m/s · "+(s.first_excess!=null?
        "The assumed layer fills. Excess volume leaves this calculation with unknown fate.":
        s.hours_at_mark?"Water reaches the 30 cm comparison line. The layer stays within its assumed capacity.":
        "Below the 30 cm comparison line throughout this run.")+" No site drainage properties have been measured here.";
      el("layerPeak").disabled=s.peak_hour==null;
      el("layerFirst").disabled=s.first_mark==null;
      el("layerExcess").disabled=s.first_excess==null;
      el("layerRecipe").textContent=JSON.stringify({id:current.key,year:current.year,station:current.series.station,
        settings:current.params,geometry:settings(),slice:s.k,mode:chosen,study:current.pin,model:current.model},null,2);
      timeline();
      show(position);
    }
    function timeline() {
      const svg=el("layerYear"), samples=active().hours, n=samples.length/24;
      const days=Array.from({length:n},(_,i)=>Math.max(...samples.slice(i*24,i*24+24).map(s=>s.height*100)));
      const w=Math.max(304,Math.round(svg.clientWidth)),h=145,x=d=>48+(w-66)*(d+.5)/n;
      const y=v=>112-92*v/config.thickness;
      const tag=(x,y,str)=>mapNode("text",{x,y,"font-size":12,fill:"#315651","text-anchor":"end"},str);
      svg.replaceChildren();
      svg.setAttribute("viewBox","0 0 "+w+" "+h);
      const path=days.map((v,i)=>(i?"L":"M")+x(i)+" "+y(v)).join("");
      const start=active().service.start;
      if (el("layerMode").value!=="available"&&current.params.outage!=="none") {
        svg.append(mapNode("rect",{x:x(start-.5),y:16,width:x(Math.min(start+current.params.days,n)-.5)-x(start-.5),
          height:96,fill:"#ffe0a4"}));
      }
      svg.append(mapNode("path",{d:path+" V112H"+x(0)+"Z",fill:"#b8e0da"}),
        mapNode("path",{d:path,fill:"none",stroke:"#08725f","stroke-width":1.7}));
      for (const value of new Set([0,30,config.thickness])) {
        const top=value===config.thickness;
        svg.append(mapNode("path",{d:"M48 "+y(value)+" H"+(w-18),
          stroke:value===30?"#a64c15":"#8aa79c","stroke-dasharray":value===30?"6 4":""}));
        if (value!==30||top||config.thickness>=36) svg.append(tag(42,y(value)+4,value+" cm"));
      }
      const year=Number(current.year);
      for (let m=0;m<12;m++) {
        const d=(Date.UTC(year,m,1)-Date.UTC(year,0,1))/86400000;
        svg.append(tag(x(d)+6,132,"JFMAMJJASOND"[m]));
      }
      svg.append(mapNode("path",{d:"M0 8V118",stroke:"#173a35","stroke-width":2,id:"layerCursor"}));
      svg.onclick=e=>{
        const box=svg.getBoundingClientRect(), point=(e.clientX-box.left)/box.width*w;
        const day=Math.max(0,Math.min(n-1,Math.floor((point-48)*n/(w-66))));
        const hour=samples.slice(24*day,24*day+24).find(s=>s.height*100===days[day]);
        move(hour.hour);
      };
    }
    function show(hour) {
      if (!data) return;
      const run=active();
      position=Math.min(hour,run.hours.length-1);
      const value=run.hours[position];
      const label=stamp(position);
      el("layerStamp").textContent=label;
      el("layerHour").max=String(run.hours.length-1);
      el("layerHour").value=String(position);
      el("layerHour").setAttribute("aria-valuetext",label);
      const w=el("layerYear").viewBox.baseVal.width;
      el("layerCursor").setAttribute("transform","translate("+(48+(w-66)*(Math.floor(position/24)+.5)*24/run.hours.length)+" 0)");
      const surface=three?renderer.show:DrainView.project;
      const scale=surface(config,value,model.mark);
      el("sliceScale").textContent=fmt(scale,1)+"× height · triangular storage proxy";
      el("sliceSummary").textContent=height(value.height)+" · "+fmt(value.retained,1)+" of "+fmt(run.layer.capacity,1)+" m³";
      el("layerReadout").replaceChildren(facts([
        ["Input this hour",volume(value.inflow)],["Passed to sump",volume(value.delivery)],
        ["Outside storage",volume(value.outside)],["Tracer here",fmt(value.kg,3)+" kg"],
        ["Downstream limit",value.constrained?"Binding":"Slack"]]));
    }
    function move(h) {if (h!=null) {show(h);onDay(Math.floor(position/24));}}
    function perspective(spatial) {
      if (spatial&&!renderer) renderer=DrainView.solid(engine);
      three=!!renderer&&spatial;
      el("sliceCanvas").hidden=!three;
      el("sliceMap").toggleAttribute("hidden",three);
      el("sliceOrbit").setAttribute("aria-pressed",String(three));
      el("sliceSection").setAttribute("aria-pressed",String(!three));
      if (spatial&&!three) {el("sliceOrbit").disabled=true;el("sliceNote").hidden=false;}
      if (three) renderer.reset();
      show(position);
    }
    el("sliceOrbit").onclick=()=>perspective(true);
    el("sliceSection").onclick=()=>perspective(false);
    if (!engine) {el("sliceOrbit").disabled=true;el("sliceNote").hidden=false;}
    el("layerHour").oninput=()=>move(+el("layerHour").value);
    el("layerPeak").onclick=()=>move(active().layer.peak_hour);
    el("layerFirst").onclick=()=>move(active().layer.first_mark);
    el("layerExcess").onclick=()=>move(active().layer.first_excess);
    el("layerReset").onclick=reset;
    el("layerK").onchange=compute;
    el("layerMode").onchange=summary;
    el("below").ontoggle=compute;
    new ResizeObserver(()=>{
      if (el("below").open&&data&&el("layerYear").clientWidth>0) {timeline();show(position);}
    }).observe(el("layerYear"));
    return {
      update(input) {current=input;data=null;family=null;compute();},
      day(d) {
        position=d*24+position%24;
        if (el("below").open) show(position);
      }
    };
  }
  return {mount};
})();
