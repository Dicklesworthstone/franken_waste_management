/* Daily inventory, per-truck intervals and shared appointments come from the same book. */
const ShiftCalendar=(()=>{
  "use strict";
  const {el,make,row,action,select,table,fmt,mapNode}=Atlas;
  const {display,short,svg}=FieldReview;
  const colors=["#eab27f","#67d8bf","#ffcf66","#e3ecdb","#87bfff"];
  const phases=["Load","Outbound","Wait","Unload","Return"];
  const initial=i=>i?"B":"A";
  const time=m=>String(Math.floor(m/60)).padStart(2,"0")+":"+String(m%60).padStart(2,"0");
  const text=(x,y,s,anchor="start",color="#daeee7")=>
    mapNode("text",{x,y,"text-anchor":anchor,fill:color},s);
  const rect=(x,y,width,height,fill)=>mapNode("rect",{x,y,width,height,fill});
  function drawInventory(book,pick){
    const {shifts,detail,summary}=book,here=detail.day;
    const w=Math.max(210,el("inventory").clientWidth),h=143,top=15,bottom=h-26;
    const n=shifts.length,dx=w/n,peak=Math.max(1,summary.peak_pending_kg);
    const plot=svg(w,h,"Assigned kg waiting each evening, day "+here+" selected");
    for(const [i,s] of shifts.entries()){
      const x=i*dx;
      const ht=(bottom-top)*s.pending_kg/peak;
      if(!s.open || s.closed)plot.append(rect(x,top,dx,bottom-top,s.closed?"#9e6348":"#356664"));
      if(here===s.day)plot.append(rect(x,top,dx,bottom-top,"#4c7971"));
      if(ht>0)plot.append(rect(x+Math.min(1,dx/8),bottom-ht,dx-Math.min(2,dx/4),ht,
        here===s.day?"#fff2c8":"#ffce73"));
      else plot.append(rect(x,bottom-2,dx,2,"#72d4ba"));
      if(s.closed)plot.append(text(x+dx/2,11,"×","middle","#ffbb93"));
    }
    const pos=(here-.5)*dx;
    plot.append(rect(pos-1,top,2,bottom-top,"#f9ffff"));
    for(const j of new Set([1,Math.ceil(n/2),n])){
      plot.append(text(j===1?1:j===n?w-1:(j-.5)*dx,h-5,"Day "+j,
        j===1?"start":j===n?"end":"middle"));
    }
    const which=e=>{
      const box=plot.getBoundingClientRect();
      return Math.min(n,Math.max(1,Math.floor(n*(e.clientX-box.left)/box.width)+1));
    };
    const title=plot.querySelector("title");
    plot.onpointermove=e=>{
      const s=shifts[which(e)-1];
      title.textContent="Day "+s.day+" · "+fmt(s.pending_kg)+" kg waiting";
    };
    plot.onclick=e=>pick(which(e));
    el("inventory").replaceChildren(plot);
  }
  function create(db,pick){
    const name=k=>display(k,db.sites);
    const weekdays=db.shift_rules.choices.weekday;
    const markers=phases.map((v,i)=>{
      const chip=make("i");chip.style.setProperty("--c",colors[i]);
      return row("span","",chip,make("span",v));
    });
    const date=(p,d)=>"Day "+d+" · "+weekdays[(weekdays.indexOf(p.weekday)+d-1)%7];
    let book=null,p=null,day=1,jobs=[],current=-1,part="0",frame=0;
    const held=t=>t.truck<=book.hold;
    const route=t=>book.lanes[t.lane];
    const vehicle=t=>initial(route(t).origin)+t.truck;
    const gate=t=>name(route(t).receiver);
    const points=t=>[t.start,t.start+p.load_min,t.arrive,t.unload,t.unload+p.unload_min,t.return];
    const describe=t=>vehicle(t)+" · "+time(t.start)+" → "+time(t.return)+" · "+gate(t)+" · "+fmt(t.kg)+" kg";
    function viewTrip(index,bring=false){
      current=index;
      el("trip").value=String(index);
      const trip=jobs[index],box=el("journey");
      box.hidden=!trip;
      el("gantt").querySelectorAll("[data-trip]").forEach(n=>{
        const selected=Number(n.dataset.trip)===index;
        n.setAttribute("aria-pressed",String(selected));
        n.setAttribute("tabindex",selected?"0":"-1");
        if(selected && bring)n.scrollIntoView({block:"nearest",inline:"nearest"});
      });
      if(!trip){box.replaceChildren();return}
      const r=route(trip),times=points(trip);
      const clock=row("div","tripClock",...phases.map((label,i)=>{
        const phase=row("div","",make("span",time(times[i])),make("small",label+" · "+(times[i+1]-times[i])+" min"));
        phase.style.setProperty("--phase",colors[i]);
        return phase;
      }));
      const pos=Array.from(el("trip").options).findIndex(o=>o.value===String(index));
      const move=direction=>action(direction<0?"← Trip":"Trip →",()=>{
        const list=el("trip").options;
        const next=Number(list[(pos+direction+list.length)%list.length].value);
        viewTrip(next,true);
        el("journey").querySelectorAll("button")[direction<0?0:1].focus({preventScroll:true});
      });
      const label=vehicle(trip)+" · "+fmt(trip.kg)+" kg → "+gate(trip);
      const info="Loader "+trip.loader+" at "+name(book.origins[r.origin])+". "+
        "Oldest kg from day "+trip.since+". "+fmt(r.one_way_m/1000,3)+" km each way. "+
        "Bay "+trip.bay+" at "+time(trip.unload)+". Back at "+time(trip.return)+" with "+
        (p.hours*60-trip.return)+" min to spare."+(book.hold?(held(trip)?" Original appointment.":" Additional truck."):"");
      const controls=row("div","actions",move(-1),move(1));
      if(el("trip").options.length===1)controls.hidden=true;
      box.replaceChildren(row("div","titleline",make("h3",label),controls),clock,make("p",info));
    }
    function plot(){
      if(!book || el("trucks").hidden)return;
      const panel=el("gantt"),fleet=part.length===1,count=fleet?p.trucks:p.bays;
      const list=jobs.map((t,i)=>({t,i})).filter(({t})=>
        fleet?String(route(t).origin)===part:route(t).receiver===part);
      if(!fleet)list.sort((a,b)=>a.t.unload-b.t.unload || a.t.bay-b.t.bay);
      if(!list.length){
        const s=book.shifts[day-1];
        const why=!s.open?"No shift today. New material still enters the backlog.":
          part===s.closed?"This gate is closed for the day.":"No trips booked here. Check other vehicles, the assignment and the return window.";
        panel.replaceChildren(make("p",why));
        select(el("trip"),[["","No trips"]]);
        el("trip").disabled=true;
        el("runKey").replaceChildren();
        viewTrip(-1);
        return;
      }
      el("trip").disabled=false;
      select(el("trip"),list.map(({t,i})=>[i,describe(t)]));
      const w=panel.clientWidth||740,left=fleet?34:43,pad=16,rowHeight=fleet?30:47,height=count*rowHeight+35;
      const x=m=>left+(w-left-pad)*m/(p.hours*60);
      const plot=svg(w,height,fleet?"Vehicle time from load to return":"Reserved unloading slots");
      plot.setAttribute("role","group");
      for(let h=0;h<=p.hours;h++){
        const stride=(w-left-pad)/p.hours>28?1:w>=260?2:4;
        if(h===p.hours || (h%stride===0 && p.hours-h>=stride))
          plot.append(text(x(h*60),16,h+"h","middle"));
        plot.append(rect(x(h*60),24,1,height-29,"#527572"));
      }
      for(let j=0;j<count;j++){
        const y=29+rowHeight*j;
        plot.append(text(0,y+rowHeight/2+1,(fleet?initial(+part):"Bay ")+(j+1)));
        plot.append(rect(left,y+rowHeight-4,w-left-pad,1,"#39635e"));
      }
      for(const [pos,{t,i}] of list.entries()){
        const y=29+((fleet?t.truck:t.bay)-1)*rowHeight;
        const line=mapNode("g",{role:"button","aria-label":describe(t),"data-trip":i});
        const values=points(t);
        const title=describe(t)+" · bay "+t.bay+" at "+time(t.unload);
        line.append(mapNode("title",{},title));
        for(let c=0;c<5;c++){
          if((!fleet && c!==3)||values[c+1]===values[c])continue;
          const fill=fleet?colors[c]:route(t).origin?"#87bfff":"#67d8bf";
          line.append(rect(x(values[c]),y,x(values[c+1])-x(values[c]),rowHeight-8,fill));
        }
        const start=x(fleet?t.start:t.unload),end=x(fleet?t.return:t.unload+p.unload_min);
        if(!fleet && end-start>24)line.append(text((start+end)/2,y+rowHeight/2,vehicle(t),"middle","#082f30"));
        if(held(t))line.append(rect(start,y+rowHeight-11,end-start,3,"#345158"));
        line.append(mapNode("rect",{x:start,y,width:end-start,height:rowHeight-8,class:"edge"}));
        line.onclick=()=>viewTrip(i);
        line.onkeydown=e=>{
          if(["Enter"," "].includes(e.key)){e.preventDefault();viewTrip(i)}
          if(e.key==="ArrowLeft" || e.key==="ArrowRight"){
            e.preventDefault();
            const next=list[(pos+(e.key==="ArrowLeft"?-1:1)+list.length)%list.length].i;
            viewTrip(next,true);
            panel.querySelector('[data-trip="'+next+'"]').focus({preventScroll:true});
          }
        };
        plot.append(line);
      }
      const legend=fleet?markers:[row("span","",make("b","A"),make("span","Green")),
        ...(book.origins.length===2?[row("span","",make("b","B"),make("span","Blue"))]:[])];
      el("runKey").replaceChildren(...legend);
      if(book.hold)el("runKey").append(make("small","Dark underline · protected"));
      panel.replaceChildren(plot);
      viewTrip(list.some(v=>v.i===current)?current:list[0].i);
    }
    function ledger(){
      el("tripList").replaceChildren();
      if(!el("bookingLedger").open || !book)return;
      const lines=jobs.map((t,i)=>[action(vehicle(t),()=>{
        part=String(route(t).origin);
        el("resource").value=part;
        current=i;
        plot();
        viewTrip(i,true);
        const button=el("gantt").querySelector('[data-trip="'+i+'"]');
        button.focus({preventScroll:true});
      }),gate(t),fmt(t.kg),t.since,t.loader,time(t.start),time(t.arrive),t.unload-t.arrive,t.bay,
          time(t.unload),time(t.return),held(t)?"Yes":"No"]);
      el("tripList").append(table(["Truck","To","kg","Oldest day","Loader","Load","Arrive","Wait min","Bay","Unload","Back","Held"],
        lines,date(p,day)+" · "+fmt(jobs.length)+" trips"));
    }
    function show(next){
      book=next;p=book.settings;day=book.detail.day;jobs=book.detail.trips;current=-1;
      const s=book.shifts[day-1],left=book.shifts[day-2]?.pending_kg??0;
      const caption=date(p,day)+(!s.open?" · Off":s.closed?" · "+name(s.closed)+" closed":"");
      el("appointmentDate").textContent=caption+" · "+p.hours+" hours";
      el("dayLabel").textContent=caption;
      el("t-day").max=String(book.shifts.length);
      el("t-day").value=String(day);
      el("yesterday").disabled=el("dayBack").disabled=day===1;
      el("tomorrow").disabled=el("dayNext").disabled=day===book.shifts.length;
      el("dayBalance").textContent=fmt(left)+" kg waiting at open + "+fmt(s.new_kg)+" kg released − "+
        fmt(s.delivered_kg)+" kg delivered = "+fmt(s.pending_kg)+" kg waiting. "+
        fmt(s.trips)+" trips · "+fmt(s.partial)+" partial · "+fmt(s.gate_wait_min)+" min of gate waiting.";
      const peak=book.summary.peak_pending_kg;
      el("peak").textContent=peak?"High of "+fmt(peak)+" kg on day "+book.shifts.find(r=>r.pending_kg===peak).day:
        "No end-of-day backlog";
      drawInventory(book,pick);
      const options=book.origins.map((k,i)=>[String(i),initial(i)+" trucks · "+name(k)]);
      for(const k of Object.keys(book.bounds.receivers))options.push([k,"Bays · "+name(k)+" · "+k]);
      if(!options.some(v=>v[0]===part))part="0";
      select(el("resource"),options,part);
      plot();
      const byLane=book.detail.by_lane.map((r,i)=>{
        const lane=book.lanes[i];
        return [initial(lane.origin)+" → "+short(name(lane.receiver)),fmt(lane.assigned_kg),fmt(lane.delivered_kg),
          fmt(r.assigned_to_date_kg),fmt(r.delivered_before_kg),fmt(r.delivered_today_kg),fmt(r.pending_kg)];
      });
      el("loadTally").replaceChildren(byLane.length?table(["Route","Assigned","Delivered","Released to date","Before today","Today","Still waiting"],
        byLane,"Route totals in kg · columns 2–3 cover the whole interruption · columns 4–7 through day "+day):
        make("p","No receiver has an assignment. The entire gap starts at the interruption screen."));
      const cancelled=book.detail.cancelled;
      el("cancellations").hidden=!cancelled.length;
      el("cancellations").replaceChildren();
      if(cancelled.length)el("cancellations").append(table(["Truck","Gate","kg","Load","Bay","Unload"],
        cancelled.map(t=>[vehicle(t),gate(t),fmt(t.kg),time(t.start),t.bay,time(t.unload)]),
        cancelled.length+" cancelled trips · these appointments did not run"));
      ledger();
    }
    el("zoomTrips").onclick=()=>{
      const wide=el("gantt").toggleAttribute("data-wide");
      el("zoomTrips").setAttribute("aria-pressed",String(wide));
      el("zoomTrips").textContent=wide?"Fit timeline":"Widen timeline";
      plot();
      if(current>=0)viewTrip(current,true);
    };
    el("bookingLedger").ontoggle=ledger;
    el("resource").onchange=()=>{part=el("resource").value;current=-1;plot()};
    el("trip").onchange=()=>viewTrip(+el("trip").value,true);
    const watch=new ResizeObserver(()=>{
      cancelAnimationFrame(frame);
      frame=requestAnimationFrame(()=>{
        if(book && !el("trucks").hidden){drawInventory(book,pick);plot()}
      });
    });
    watch.observe(el("inventory"));watch.observe(el("gantt"));
    return {show,date,reset:()=>{part="0";current=-1}};
  }
  return {create};
})();
