/* Each date starts a new pair of full years. Never reuse another start's tank, queue or treatment load. */
const HourlyDates = (() => {
  "use strict";
  const {el,make,fmt,table,action}=Atlas;
  const months=["January","February","March","April","May","June","July","August","September","October","November","December"];

  function forDate(source,day) {
    if (day===null) return source;
    if (source.settings.outage!=="outlet" || !Number.isInteger(day) || day<0 || day+4>source.days) {
      throw new Error("Choose four complete days within the selected year");
    }
    return {...source,settings:{...source.settings,start:day}};
  }
  function project(result) {
    const {deficit_l,feasible,by_site_l,trips,deferred,queue_min}=result;
    return {deficit_l,feasible,by_site_l,trips,deferred,queue_min};
  }
  function run(source,day) {
    const trial=forDate(source,day), result={day,uniform:[],measured:[]};
    for (const fleet of [1,2]) {
      const pair=Hourly.compare({...trial,settings:{...trial.settings,fleet}});
      for (const mode of ["uniform","measured"]) result[mode].push(project(pair[mode]));
    }
    return result;
  }
  const savings=pair=>pair[0].deficit_l-pair[1].deficit_l;
  function disposition(result) {
    const u=Math.sign(savings(result.uniform)), m=Math.sign(savings(result.measured));
    if (u*m<0) return "Reversal";
    if (u===0 && m===0) return "Tie";
    if (u===0 || m===0) return "One tie";
    return u>0?"Both save":"Both add";
  }
  const sign=n=>(n>0?"+":"")+fmt(n/1000,3);

  function panel(db,stamp,change) {
    let id,year,chosen,active,rows=[],token=0,month,source,pair;
    function stress() {
      if (source && rows.length && !el("calendarResults").hidden) {
        RainStress.draw(rows,year,source.settings.fleet,chosen,Math.min(source.days-4,source.wettest),
          active,stamp,change);
      }
    }
    function monthView() {
      const dates=rows.filter(r=>new Date(Date.UTC(+year,0,r.day+1)).getUTCMonth()===month);
      el("month").textContent=months[month]+" "+year;
      el("prevMonth").disabled=month===0;
      el("nextMonth").disabled=month===11;
      const leading=new Date(Date.UTC(+year,month,1)).getUTCDay();
      const content=["Su","Mo","Tu","We","Th","Fr","Sa"].map(t=>make("small",t));
      for (let i=0;i<leading;i++) content.push(make("span"));
      for (const r of dates) {
        const button=action(String(Number(stamp(year,r.day).slice(-2))),()=>change(r.day));
        button.dataset.effect=disposition(r);
        button.setAttribute("aria-pressed",String(active && chosen===r.day));
        button.title=stamp(year,r.day)+" · "+button.dataset.effect+" · Uniform "+
          sign(savings(r.uniform))+" m³ · Recorded "+sign(savings(r.measured))+" m³ saved";
        button.setAttribute("aria-label",button.title);
        content.push(button);
      }
      el("calendar").replaceChildren(...content);
    }
    function draw() {
      const events=rows.filter(r=>disposition(r)!=="Tie");
      const reversals=events.filter(r=>disposition(r)==="Reversal");
      el("calendarStatus").textContent="Across "+rows.length+" starts, the two fleets tie under both schedules on "+
        (rows.length-events.length)+" dates. The better fleet changes with rainfall timing on "+reversals.length+
        (reversals.length===1?" date. ":" dates. ")+
        "Each start is a separate scenario. The counts do not give the chance of an interruption.";
      const items=events.map(r=>[action(stamp(year,r.day),()=>change(r.day)),
        sign(savings(r.uniform)),sign(savings(r.measured)),disposition(r)]);
      el("differentDates").replaceChildren(items.length?table(["Start","Uniform m³","Recorded m³","Effect"],items,
        "Shortfall saved by a second truck. Dates tied on both clocks are omitted."):
        make("p","Neither clock shows a change in annual shortfall for any start."));
      el("calendarResults").hidden=false;
      monthView();
      stress();
    }
    function sweep() {
      const runToken=++token, results=[];
      const local=Hourly.prepare(db,id,year,1,"outlet");
      const count=local.days-3;
      el("testDates").disabled=true;
      el("endSweep").hidden=false;
      el("calendarResults").hidden=true;
      el("calendarStatus").textContent="Computing "+count+" dates…";
      function next() {
        if (token!==runToken) return;
        const until=performance.now()+30;
        do { results.push(run(local,results.length)); } while (results.length<count && performance.now()<until);
        el("calendarStatus").textContent="Compared "+results.length+" of "+count+" starts.";
        if (results.length<count) { requestAnimationFrame(next);return; }
        rows=results;
        el("testDates").disabled=false;
        el("endSweep").hidden=true;
        draw();
      }
      requestAnimationFrame(next);
    }
    function reset() {
      token++;
      rows=[];
      el("calendarStatus").textContent="";
      el("calendarResults").hidden=true;
      el("calendar").replaceChildren();
      el("differentDates").replaceChildren();
      el("stressPlot").replaceChildren();
      el("stressPlot").onclick=el("peakUniform").onclick=el("peakRecorded").onclick=el("startTrack").oninput=null;
      el("testDates").disabled=false;
      el("endSweep").hidden=true;
    }
    function sync(current,results) {
      if (!current || id!==current.anchor || year!==current.year) {
        reset();
        el("stockSite").value="-1";
      }
      source=current;
      pair=results;
      RainStress.renderBalance(pair,source);
      if (!current) { id=null; return; }
      id=current.anchor;
      year=current.year;
      active=current.settings.outage==="outlet";
      chosen=active?current.settings.start:Math.min(current.wettest,current.days-4);
      month=new Date(Date.UTC(+year,0,chosen+1)).getUTCMonth();
      const input=el("startDate");
      input.min=stamp(year,0);
      input.max=stamp(year,current.days-4);
      input.value=stamp(year,chosen);
      const site=db.records[id];
      el("calendarLabel").textContent=[site.city,site.state].filter(Boolean).join(", ")+" · "+id+" · "+
        (active?"Outlet shut "+stamp(year,chosen)+" through "+stamp(year,chosen+3)+".":
        "The outlet is open above. Choosing a start here applies a four-day interruption.");
      if (rows.length) {monthView();stress();}
    }
    el("startDate").onchange=event=>{
      const input=event.target;
      if (!input.value || !input.validity.valid) { input.value=stamp(year,chosen);return; }
      change((input.valueAsNumber-Date.UTC(+year,0,1))/86400000);
    };
    el("maxWindow").onclick=()=>change(null);
    el("stockSite").onchange=()=>RainStress.renderBalance(pair,source);
    el("testDates").onclick=sweep;
    el("endSweep").onclick=reset;
    el("prevMonth").onclick=()=>{month--;monthView();};
    el("nextMonth").onclick=()=>{month++;monthView();};
    return {sync,stress};
  }
  return {forDate,run,panel};
})();
