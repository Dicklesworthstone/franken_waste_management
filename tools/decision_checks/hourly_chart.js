/* The x coordinate of each hour denotes the end of the interval, after any pickup. */
const RainPlot = (() => {
  "use strict";
  const {el, make, row, fmt, mapNode:svg} = Atlas;
  const ink="#d7e5dc", teal="#8ceed9", sand="#ffd080", red="#ff9069", grid="#326064";
  const clock = n => String(n).padStart(2,"0")+":00";
  const storage = v => v.tank+v.sump;
  const maxIndex = list => list.reduce((i,v,j)=>v>list[i]?j:i,0);

  function landmarks(source, pair, i) {
    const a = pair.uniform.hours[i], b = pair.measured.hours[i];
    const deltas = b.map((v,j)=>Math.abs(v.deficit-a[j].deficit));
    const shortfall = deltas.some(v=>v>1e-9);
    const gap = shortfall
      ? maxIndex(deltas) : maxIndex(b.map((v,j)=>Math.abs(storage(v)-storage(a[j]))));
    const pickups = mode=>new Set(pair[mode].operation.tickets.filter(t=>t.site===i).map(t=>24*t.day+t.pickup/60-1));
    const steady=pickups("uniform"), recorded=pickups("measured");
    const start=source.wettest*24;
    const depths=source.weather[i].hourly.slice(start,start+72);
    const pulse=depths.some(n=>n>0)?start+maxIndex(depths):maxIndex(source.weather[i].hourly);
    return {gap,pulse,shortfall,
      change:a.findIndex((_,j)=>recorded.has(j)!==steady.has(j))};
  }

  function draw(source, pair, i, day, hour, selectHour) {
    const node = el("timeline"), w=Math.max(238,node.clientWidth);
    const x0=39, width=w-x0-6, step=width/24, x=h=>x0+step*(h+.5);
    const a=pair.uniform.hours[i], b=pair.measured.hours[i], origin=24*day;
    const obs=source.weather[i], rain=obs.hourly.slice(origin,origin+24), flat=obs.rain[day]/24;
    const upper=Math.max(1,Math.ceil(Math.max(...rain))), capacity=source.settings.tank+source.settings.sump;
    const wet=v=>122-v/upper*80, held=v=>296-v/capacity*120;
    const chart=svg("svg",{viewBox:"0 0 "+w+" 330",role:"img",
      "aria-label":"Recorded and uniform precipitation and water held at the end of each hour"});
    function line(x1,y1,x2,y2,stroke=grid,extra={}) {
      chart.append(svg("line",{x1,y1,x2,y2,stroke,...extra}));
    }
    function text(left,top,value,fill=ink,anchor="start",size=11) {
      chart.append(svg("text",{x:left,y:top,fill,"text-anchor":anchor,"font-size":size},value));
    }
    function rect(left,top,width,height,fill,opacity=1) {
      chart.append(svg("rect",{x:left,y:top,width,height,fill,opacity,rx:1.5}));
    }
    rect(x0+6*step,28,12*step,269,"#2b7570",.22);
    rect(x(hour)-step*.48,29,step*.96,268,"#c4e6dc",.13);
    text(0,14,"Rain · mm",ink,"start",13);
    text(w-6,14,"Shift 06–18",teal,"end",12);
    text(0,154,"End storage · m³",ink,"start",13);
    text(w-6,154,"Tank + sump",ink,"end",11);
    for (const [y,caption] of [[42,upper],[122,0],[176,capacity],[236,capacity/2],[296,0]]) {
      line(x0,y,x0+width,y);
      text(x0-7,y+4,fmt(caption),ink,"end");
    }
    for (let h=0; h<24; h++) {
      const ht=122-wet(rain[h]);
      if (ht>0) rect(x(h)-.38*step,122-Math.max(1,ht),.76*step,Math.max(1,ht),teal);
      if (b[origin+h].deficit>1e-9) rect(x(h)-step*.4,165,step*.8,6,red);
      if (a[origin+h].deficit>1e-9) rect(x(h)-step*.4,301,step*.8,6,red);
    }
    line(x0,wet(flat),x0+width,wet(flat),sand,{"stroke-width":2,"stroke-dasharray":"5 4"});
    for (const [series,colour,dash] of [[b,teal,"none"],[a,sand,"5 4"]]) {
      const points=series.slice(origin,origin+24).map((v,h)=>x(h)+","+held(storage(v))).join(" ");
      chart.append(svg("polyline",{points,fill:"none",stroke:colour,"stroke-width":2.4,
        "stroke-linejoin":"round","stroke-dasharray":dash}));
      chart.append(svg("circle",{cx:x(hour),cy:held(storage(series[origin+hour])),r:4,fill:colour,stroke:"#082c30"}));
    }
    for (let h=0;h<=24;h+=w<450?6:3) {
      text(x0+step*h,323,String(h).padStart(2,"0"),ink,h===24?"end":h===0?"start":"middle");
    }
    node.setAttribute("role","slider");
    node.setAttribute("aria-valuemin","0");
    node.setAttribute("aria-valuemax","23");
    node.setAttribute("aria-valuenow",String(hour));
    node.setAttribute("aria-label","Local hour of precipitation");
    node.tabIndex=0;
    const j=origin+hour;
    const range=clock(hour)+"–"+clock(hour+1);
    node.setAttribute("aria-valuetext",range+" · "+fmt(rain[hour],3)+" mm measured · "+
      fmt(storage(b[j]),3)+" cubic metres held versus "+fmt(storage(a[j]),3)+" uniform");
    node.onkeydown=e=>{
      const next={ArrowRight:hour+1,ArrowLeft:hour-1,ArrowUp:hour+1,ArrowDown:hour-1,Home:0,End:23}[e.key];
      if (next!==undefined) { e.preventDefault(); selectHour(Math.min(23,Math.max(0,next))); }
    };
    node.onclick=e=>{
      const column=Math.floor((e.clientX-chart.getBoundingClientRect().left-x0)/step);
      if (column>=0 && column<24) selectHour(column);
    };
    node.replaceChildren(chart);
    function item(name,text) {return row("div","",make("small",name),make("b",text));}
    const metric = quantity=>fmt(quantity(b[j]),2)+" / "+fmt(quantity(a[j]),2);
    el("readout").replaceChildren(item("Hour starting",clock(hour)),
      item("Rain · mm",fmt(rain[hour],3)+" / "+fmt(flat,3)),
      item("Stored · m³",metric(storage)),item("Shortfall · L",metric(v=>1000*v.deficit)),
      item("Collected · m³",metric(v=>v.hauled)),item("Treated · m³",metric(v=>v.treated)));
    el("dayNote").textContent=fmt(obs.rain[day],3)+" mm on both schedules. Read each pair as recorded / uniform. "+
      "Orange ticks above storage mark recorded shortfalls. Ticks below mark uniform shortfalls.";
  }
  return {draw,landmarks,clock,storage};
})();
