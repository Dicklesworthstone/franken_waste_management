/* Atlas drawing routines. All timetable positions are minutes from midnight on the model clock. */
const Board = (() => {
  "use strict";
  const {el,make,mapNode:svg,fmt,row}=Atlas;
  const colours=["#f8c267","#7eded5","#d2bcfb"];
  const code=i=>"ABC"[i];
  const clock=m=>[Math.floor(m/60),m%60].map(x=>String(x).padStart(2,"0")).join(":");
  const calendar=(year,d)=>new Date(Date.UTC(Number(year),0,d+1));
  const date=(year,d)=>calendar(year,d).toLocaleDateString("en-US",{month:"short",day:"numeric",timeZone:"UTC"});
  const line=(x1,y1,x2,y2,stroke,extra={})=>svg("line",{x1,y1,x2,y2,stroke,...extra});
  const rect=(x,y,width,height,fill,extra={})=>svg("rect",{x,y,width,height,fill,...extra});
  const text=(x,y,label,extra={})=>svg("text",{x,y,...extra},label);
  function badge(i) {
    const badge=make("span",code(i),"dot");
    badge.style.setProperty("--stop",colours[i]);
    return badge;
  }

  function map(points) {
    const dest=el("map");
    dest.replaceChildren();
    const [lng,lat]=points[0].point;
    const coords=points.map(({point:[x,y]})=>[
      ((x-lng+540)%360-180)*111.195*Math.cos(lat*Math.PI/180),(lat-y)*111.195]);
    const extent=values=>[Math.min(...values),Math.max(...values)];
    const [west,east]=extent(coords.map(p=>p[0])), [north,south]=extent(coords.map(p=>p[1]));
    const scale=Math.min(245/(east-west||.001),156/(south-north||.001));
    const placed=coords.map(([x,y])=>[170+(x-(east+west)/2)*scale,113+(y-(north+south)/2)*scale]);
    const [cx,cy]=placed[0];
    const step=[1,2,5,10,20,50].find(v=>v*scale>=40)||50;
    for (const sign of [-1,1]) {
      for (let i=sign<0?1:0; i<12; i++) {
        const x=cx+sign*i*step*scale,y=cy+sign*i*step*scale;
        dest.append(line(x,0,x,225,"#245651"),line(4,y,335,y,"#245651"));
      }
    }
    const scaleStyle={fill:"#c6e5d4","font-size":12};
    dest.append(line(12,214,12+step*scale,214,"#c6e5d4",{"stroke-width":2}),
      text(12,207,step+" km",scaleStyle),text(320,13,"N",scaleStyle),
      svg("path",{d:"M325 17 L319 37 L325 32 L331 37 Z",fill:"#d9efdd"}));
    const marked=[];
    placed.forEach(([x,y],i)=>{
      if (i) dest.append(line(cx,cy,x,y,"#afdbbf",{"stroke-dasharray":"4 4","stroke-width":1.6}));
      dest.append(svg("circle",{cx:x,cy:y,r:4.5,stroke:"#092e2e","stroke-width":1.5,fill:colours[i]}));
      const angles=[-1,0,1,2,3,4,5,6].map(n=>n*Math.PI/4);
      const choices=[24,45,68].flatMap(r=>angles.map(a=>[x+r*Math.cos(a),y+r*Math.sin(a)]));
      const [tx,ty]=choices.find(([u,v])=>u>17&&u<315&&v>15&&v<203&&
        !(u<125&&v>186)&&marked.every(([m,n])=>Math.hypot(m-u,n-v)>31)&&
        placed.every(([m,n])=>Math.hypot(m-u,n-v)>18)) || [x,y];
      marked.push([tx,ty]);
      dest.append(line(x,y,tx,ty,colours[i]));
    });
    marked.forEach(([x,y],i)=>{
      const group=svg("g",{});
      group.append(svg("title",{},code(i)+" · "+points[i].name),
        svg("circle",{cx:x,cy:y,r:13,fill:colours[i]}),
        text(x,y+5,code(i),{"font-size":14,"text-anchor":"middle",fill:"#09312f","font-weight":800}));
      dest.append(group);
    });
  }

  function calendarPlot(source, values) {
    const dest=el("yearChart"), {days,year,settings:p}=source;
    const high=Math.max(1,...values.flat());
    const w=Math.max(270,Math.round(dest.getBoundingClientRect().width));
    const x=d=>w*d/days;
    dest.replaceChildren();
    dest.setAttribute("viewBox","0 0 "+w+" 102");
    if (p.days && (p.outage!=="none"||p.interruption!=="none")) {
      dest.append(rect(x(p.start),0,Math.max(2,x(p.days)),81,"#8a6b33",{opacity:.74}));
    }
    for (let month=0;month<12;month++) {
      const d=(Date.UTC(+year,month,1)-Date.UTC(+year,0,1))/86400000;
      const name=calendar(year,d).toLocaleString("en-US",{month:"short",timeZone:"UTC"});
      dest.append(line(x(d),3,x(d),84,"#366361"));
      if (w>380 || month%2===0) dest.append(text(x(d)+2,98,name,{fill:"#bfd9cc","font-size":11}));
    }
    dest.append(line(0,41,w,41,"#9ebdb5"));
    values.forEach((series,j)=>series.forEach((v,d)=>{
      if (v<=1e-9) return;
      const h=Math.max(2,38*v/high);
      const bar=rect(x(d),j?42:40-h,Math.max(.9,x(1)-.3),h,j?"#ffcc81":"#cee889");
      bar.append(svg("title",{},date(year,d)+" · "+fmt(v,2)+" m³"));
      dest.append(bar);
    }));
    dest.append(line(0,0,0,83,"#fff",{id:"today","stroke-width":1.7}));
    el("seasonNote").textContent="Upper bars show your rule. Lower bars show the comparison. Both scales reach "+
      fmt(high,1)+" m³."+(p.days&&(p.outage!=="none"||p.interruption!=="none")?" Shading marks the interruption.":"");
  }
  function marker(source,d) {
    const x=el("yearChart").viewBox.baseVal.width*(d+.5)/source.days;
    for (const axis of ["x1","x2"]) el("today").setAttribute(axis,String(x));
  }

  function lane(parent, source, scenario, day, jobs, onPick) {
    const {result:r,title,params:p,separate}=scenario;
    const shell=make("div",null,"lane"), start=source.rules.open*60, end=start+p.shift*60;
    const loads=jobs.reduce((s,j)=>s+j.m3,0);
    const deficits=r.sites.map(s=>s.rows[day].deficit);
    shell.append(row("div","titleline",make("h3",title),
      make("span",jobs.length+" trips · "+fmt(loads,1)+" m³ hauled · "+fmt(deficits.reduce((a,b)=>a+b),1)+" m³ unmet","note")));
    if (!jobs.length) {
      const cut=day>=p.start && day<p.start+p.days;
      const note=!p.fleet?"No haul service in this comparison.":cut&&p.interruption==="yard"?"Yard closed.":
        cut&&p.interruption==="truck"&&p.fleet===1?"One truck down. No available tanker.":
        r.delays.some(j=>j.day===day)?"No booking fits this shift.":"No qualifying request during this shift.";
      shell.append(make("p",note,"note"));
      parent.append(shell);
      return;
    }
    const pools=separate ? 3 : 1;
    const rows=(p.fleet+p.bays)*pools, height=38+34*rows;
    const narrow=matchMedia("(max-width:620px)").matches;
    const left=narrow?54:80, span=narrow?300:776;
    const plot=svg("svg",{viewBox:"0 0 "+(left+span+14)+" "+height,"aria-label":title+" vehicle and receiving schedule",role:"group"});
    const x=t=>left+span*(t-start)/(end-start);
    const y=i=>29+i*34;
    for (let h=start; h<=end; h+=60) {
      plot.append(line(x(h),22,x(h),height-6,"#c6d6ca"),
        text(x(h),16,String(h/60).padStart(2,"0"),{"text-anchor":"middle"}));
    }
    for (let i=0; i<rows; i++) {
      const relative=i%(p.fleet+p.bays);
      const pool=separate?code(Math.floor(i/(p.fleet+p.bays)))+" ":"";
      const label=relative<p.fleet?"Rig "+(relative+1):"Bay "+(relative-p.fleet+1);
      plot.append(rect(left,y(i),span,24,"#e1e8e1",{opacity:.66}),text(2,y(i)+16,pool+label));
    }
    jobs.forEach((j,index)=>{
      const base=j.pool*(p.fleet+p.bays), truck=y(base+j.truck), bay=y(base+p.fleet+j.bay);
      const caption=title+" · "+code(j.site)+" · "+clock(j.depart)+" to "+clock(j.finish)+" · "+fmt(j.m3,1)+" m³";
      const bar=svg("g",{tabindex:0,role:"button","data-ticket":index,"aria-label":caption});
      const block=(a,b,v,c)=>rect(x(a),v,Math.max(0,x(b)-x(a)),24,c,{rx:2});
      bar.append(svg("title",{},caption),block(j.booked,j.finish,truck,"#c7d6cf"),
        block(j.depart,j.gate,truck,"#3d6964"),block(j.arrive,j.pickup,truck,colours[j.site]),
        block(j.gate,j.unload,truck,"#b76036"),block(j.unload,j.finish,truck,"#88a19e"),
        block(j.unload,j.finish,bay,colours[j.site]),
        text((x(j.arrive)+x(j.pickup))/2,truck+16,code(j.site),{"text-anchor":"middle",class:"center"}));
      bar.addEventListener("click",()=>onPick(j));
      bar.addEventListener("keydown",event=>{
        if (event.key==="Enter" || event.key===" ") { event.preventDefault(); onPick(j); }
      });
      plot.append(bar);
    });
    const rail=row("div","rail",plot);
    rail.tabIndex=0;
    shell.append(rail);
    parent.append(shell);
  }

  function ceiling(source,scenario,d) {
    // Give each resource its best possible workday in isolation. Actual loads can be lower.
    const {params:p,separate}=scenario, {rules,inputs}=source;
    const outage=d>=p.start && d<p.start+p.days ? p.interruption : "none";
    const start=rules.open*60, close=start+p.shift*60;
    const trucks=p.fleet-Number(outage==="truck"), slots=outage==="yard"?0:p.loads;
    return (separate?inputs.map(s=>s.drive_min):[Math.min(...inputs.map(s=>s.drive_min))]).map(min=>{
      let free=start,trips=0,first_gate=null,turns=0;
      for (let now=start;now<close;now+=60) {
        if (now<free) continue;
        const gate=Math.ceil((now+min+rules.loading_min)/60)*60+min;
        first_gate??=gate;
        free=gate+p.unload;
        if (free<=close) trips++;
      }
      for (let finish=first_gate+p.unload;finish<=close;finish+=p.unload) turns++;
      const by_truck=trucks*trips, by_bay=p.bays*turns;
      return {trucks,first_gate,by_truck,by_bay,slots,upper:Math.min(by_truck,by_bay,slots)};
    });
  }

  function bounds(scenario) {
    // Sweep interval edges with returns before new reservations at the same minute.
    const {result,params:p,separate}=scenario;
    const level={fleet:0,bays:0,loads:0}, times={};
    const events=[];
    for (const j of result.tickets) {
      for (const [field,t] of [["fleet",j.booked],["bays",j.unload],["loads",j.booked]]) {
        events.push({day:j.day,pool:j.pool,t,field,sign:1});
        if (field!=="loads") events.push({day:j.day,pool:j.pool,t:j.finish,field,sign:-1});
      }
    }
    events.sort((a,b)=>a.day-b.day || a.pool-b.pool || a.t-b.t || a.sign-b.sign);
    let prior="";
    for (const e of events) {
      const bucket=e.day+"/"+e.pool;
      if (bucket!==prior) {
        level.fleet=level.bays=level.loads=0;
        prior=bucket;
      }
      const k=e.field;
      level[k]+=e.sign;
      const lost=k==="fleet" && p.interruption==="truck" && e.day>=p.start && e.day<p.start+p.days;
      let required=level[k]+Number(lost);
      if (k==="loads" && p.booking==="reserve" && e.t<(6+Math.ceil(2*p.shift/3))*60) {
        // The usable quota before release is ceil(2n/3). Invert it for the observed early bookings.
        required=Math.floor(3*(required-1)/2)+1;
      }
      if (required>(times[k]?.required??0)) {
        times[k]={required,day:e.day,minute:e.t,pool:separate?code(e.pool):""};
      }
    }
    return times;
  }
  return {map,calendarPlot,marker,badge,lane,bounds,ceiling,calendar,date,clock,colours,code};
})();
