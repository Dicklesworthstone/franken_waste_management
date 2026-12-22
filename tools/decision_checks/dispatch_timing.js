/* Calendar comparison. Only the interruption date moves. Every candidate starts the year empty. */
const Timing = (() => {
  "use strict";
  const {el,make,row,action,fmt,table,mapNode:svg}=Atlas;
  const {calendar,date}=Board;
  const litres=v=>Math.floor(v*1000+.5);
  const total=r=>({deficit_l:litres(r.deficit),point_l:r.sites.map(s=>litres(s.deficit)),trips:r.trips,
    duty_min:r.duty_min,conflict_hours:r.conflicts,held_m3:r.held,tracer_kg:r.uncontained_kg});
  const signed=v=>(v>0?"+":"")+fmt(v/1000,3);
  const text=(id,v)=>{el(id).textContent=v;};
  function summarize(rows) {
    const summary={starts:rows.length,improved:0,equal:0,worse:0,base_short:0,alternative_short:0,
      cleared:0,introduced:0,opposite_signs:0,improved_but_point_worse:0,
      peak_base:0,peak_alternative:0,low_change:0,high_change:0};
    for (const r of rows) {
      const a=r.base.deficit_l,b=r.alternative.deficit_l;
      const diff=r.alternative.point_l.map((n,i)=>n-r.base.point_l[i]);
      summary[a>b?"improved":a===b?"equal":"worse"]++;
      if (a) summary.base_short++;
      if (b) summary.alternative_short++;
      if (a && !b) summary.cleared++;
      if (!a && b) summary.introduced++;
      if (Math.max(...diff)>0 && Math.min(...diff)<0) summary.opposite_signs++;
      if (a>b && Math.max(...diff)>0) summary.improved_but_point_worse++;
      if (a>rows[summary.peak_base].base.deficit_l) summary.peak_base=r.day;
      if (b>rows[summary.peak_alternative].alternative.deficit_l) summary.peak_alternative=r.day;
      if (r.change_l<rows[summary.low_change].change_l) summary.low_change=r.day;
      if (r.change_l>rows[summary.high_change].change_l) summary.high_change=r.day;
    }
    return summary;
  }

  function mount(get,selectStart) {
    let serial=0, stamp="", rows=[], summary, index=0;
    // Moving the selected day within this sweep should preserve its results.
    const sweepKey=({source,alternative})=>JSON.stringify([source.anchor,source.year,alternative,
      {...source.settings,start:0}]);
    function adjacent(year) {
      const first=Math.max(0,Math.min(index-3,rows.length-7));
      const local=rows.slice(first,first+7);
      const high=Math.max(1,...local.flatMap(r=>[r.base.deficit_l,r.alternative.deficit_l]));
      text("localScale","Seven nearby starts · base above and comparison below. Both bars use a scale of "+
        fmt(high/1000,3)+" m³. The right column shows the change.");
      const bars=local.map(r=>{
        const diff=signed(r.change_l)+" m³";
        const button=action("",()=>{
          point(r.day);
          el("localStarts").querySelector('[aria-pressed="true"]').focus({preventScroll:true});
        });
        button.setAttribute("aria-pressed",String(index===r.day));
        button.dataset.start=r.day;
        const values=[r.base.deficit_l,r.alternative.deficit_l];
        const summary=date(year,r.day)+" · "+values.map(v=>fmt(v/1000,3)+" m³").join(" vs ")+" · "+diff;
        button.setAttribute("aria-label",summary);
        button.title=summary;
        const scale=row("span","tracks",...values.map(v=>{
          const bar=make("i");
          bar.style.width=100*v/high+"%";
          return bar;
        }));
        button.append(make("span",date(year,r.day)),scale,make("span",diff,r.change_l>0?"warn":""));
        return button;
      });
      el("localStarts").replaceChildren(...bars);
    }
    function point(d) {
      if (!rows.length) return;
      index=Math.max(0,Math.min(d,rows.length-1));
      const {source:s,labels,alternative:k}=get(), y=s.year;
      const r=rows[index], a=r.base, b=r.alternative;
      const range=date(y,index)+(s.settings.days>1?" – "+date(y,index+s.settings.days-1):"");
      text("windowDate",range+" · "+y);
      text("windowChange",signed(r.change_l)+" m³ difference");
      el("windowCursor").value=index;
      el("windowCursor").setAttribute("aria-valuetext",range);
      const x=1000*(index+.5)/rows.length;
      el("windowLine").setAttribute("x",x-6);
      adjacent(y);
      const cells=(title,x)=>[title,fmt(x.deficit_l/1000,3),...x.point_l.map(v=>fmt(v/1000,3)),
        fmt(x.trips),fmt(x.duty_min/60,1),fmt(x.conflict_hours),fmt(x.tracer_kg,3),fmt(x.held_m3,1)];
      el("windowDetails").replaceChildren(table(["Run","Total m³","A","B","C","Trips","Trip h","Conflicts h",
        "Tracer kg","End stock m³"],[cells(labels[s.settings.policy],a),cells(labels[k],b)],
        "Annual unmet volume by point, service, unmet tracer and year-end water at this start date"));
    }

    function draw() {
      const {source:s}=get(), y=s.year, n=rows.length;
      const plot=el("windowChart"), scale=Math.max(1,...rows.map(r=>Math.abs(r.change_l)));
      plot.replaceChildren();
      plot.append(svg("rect",{id:"windowLine",y:0,width:12,height:152,fill:"#e5cc89",opacity:.66}));
      for (const r of rows) {
        const at=1000*r.day/n;
        if (calendar(y,r.day).getUTCDate()===1) {
          plot.append(svg("line",{x1:at,y1:0,x2:at,y2:152,stroke:"#c8d9cc"}));
        }
        const h=Math.max(2,69*Math.abs(r.change_l)/scale);
        const mark=svg("rect",{x:at,y:r.change_l>0?76-h:76,width:1000/n,height:r.change_l?h:1,
          fill:r.change_l>0?"#aa4c24":r.change_l<0?"#086253":"#879a97"});
        mark.append(svg("title",{},date(y,r.day)+" · "+signed(r.change_l)+" m³"));
        plot.append(mark);
      }
      plot.append(svg("line",{x1:0,y1:76,x2:1000,y2:76,stroke:"#375f5c"}));
      const b=summary, worst=rows[b.peak_base], selected=rows[s.settings.start];
      text("windowStatus",fmt(n)+" possible dates. The comparison reduces annual unmet storage on "+
        fmt(b.improved)+", ties on "+fmt(b.equal)+" and increases it on "+fmt(b.worse)+"."+
        (b.improved?" Of the starts with lower total shortfall, "+fmt(b.improved_but_point_worse)+
        " leave at least one point worse off.":""));
      text("windowLimits","The first maximum for the base rule starts "+date(y,worst.day)+
        " ("+fmt(worst.base.deficit_l/1000,3)+" m³). Your start is "+date(y,selected.day)+
        " ("+fmt(selected.base.deficit_l/1000,3)+" m³). The base rule has a shortfall on "+
        fmt(b.base_short)+" starts and the comparison on "+fmt(b.alternative_short)+"."+
        (b.cleared || b.introduced?" The comparison clears "+fmt(b.cleared)+" and introduces "+fmt(b.introduced)+".":""));
      text("windowScale","Annual change in unmet storage · rust above zero means more, green below means less. "+
        "Range ±"+fmt(scale/1000,3)+" m³. Starts run from Jan 1 to "+date(y,n-1)+".");
      el("windowCursor").max=n-1;
      el("windowCursor").oninput=()=>point(+el("windowCursor").value);
      plot.onclick=e=>{
        const box=plot.getBoundingClientRect();
        point(Math.floor(n*(e.clientX-box.left)/box.width));
      };
      for (const [id,d] of [["windowWet",s.wettest],["windowPeak",b.peak_base],
        ["windowMin",b.low_change],["windowMax",b.high_change],["windowInitial",s.settings.start]]) {
        el(id).onclick=()=>point(d);
      }
      el("calendarResults").hidden=false;
      point(s.settings.start);
    }

    function cancel(note) {
      serial++;
      rows=[];
      summary=null;
      el("calendarResults").hidden=true;
      el("testDates").disabled=false;
      el("stopDates").hidden=true;
      el("dateProgress").hidden=true;
      text("windowStatus",note);
    }
    function sync() {
      const state=get(), p=state.source.settings, next=sweepKey(state);
      text("windowHeadline",p.days+(p.days===1?" day":" days")+" · "+state.source.year+" · "+
        state.labels[p.policy]+" vs "+state.labels[state.alternative]);
      if (next!==stamp) {
        cancel("Run the calendar to compare every possible start for this group and year.");
        stamp=next;
      }
      if (!p.days || p.interruption==="none" && p.outage==="none") {
        text("windowStatus","Select an interruption lasting at least one day in Weather & limits.");
        el("testDates").disabled=true;
      } else if (rows.length) draw();
    }
    async function run() {
      cancel("Moving the interruption…");
      const mine=serial, {source,alternative,trial}=get(), p=source.settings;
      const days=source.days-p.days+1, results=[], cached=trial.interruption==="none" && trial.outage==="none";
      const bar=el("dateProgress");
      bar.value=0;
      bar.max=days;
      bar.hidden=false;
      el("testDates").disabled=true;
      el("stopDates").hidden=false;
      let last=performance.now();
      for (let day=0;day<days;day++) {
        if (mine!==serial) return;
        const base=total(Fleet.season(source,{...p,start:day}));
        const other=cached && day?results[0].alternative:
          total(Fleet.season(source,{...trial,start:day},false,alternative==="dedicated"));
        results.push({day,start:calendar(source.year,day).toISOString().slice(0,10),base,alternative:other,
          change_l:other.deficit_l-base.deficit_l});
        if (performance.now()-last>28) {
          bar.value=day+1;
          text("windowStatus",fmt(day+1)+" of "+fmt(days)+" possible dates compared");
          await new Promise(done=>setTimeout(done,0));
          last=performance.now();
        }
      }
      if (mine!==serial) return;
      if (sweepKey(get())!==stamp || results.length!==days) throw new Error("Incomplete calendar replay");
      const selected=get().source.settings.start, r=results[selected];
      const current=get();
      if (r.base.deficit_l!==litres(current.base.deficit) ||
        r.alternative.deficit_l!==litres(current.test.deficit)) throw new Error("Calendar does not match the displayed run");
      rows=results;
      summary=summarize(rows);
      bar.hidden=true;
      el("stopDates").hidden=true;
      el("testDates").disabled=false;
      draw();
    }
    el("testDates").onclick=run;
    el("stopDates").onclick=()=>cancel("Stopped. No partial results displayed.");
    el("windowOpen").onclick=()=>{
      if (rows.length && sweepKey(get())===stamp) selectStart(index);
    };
    return {sync,report:()=>rows.length?structuredClone({results:rows,summary}):null};
  }
  return {mount};
})();
