/* Date comparison points open the corresponding ordinary shift book, with no separate version of the result. */
const GateTimingView=(()=>{
  "use strict";
  const {el,action,make,table,fmt,select,mapNode}=Atlas;
  const {svg,display}=FieldReview;
  const names={oldest:"Oldest work",quick:"Earliest return",far:"Longest drive"};
  const colors=["#ffce73","#69dfc4"];
  const sign=n=>n>0?"+"+fmt(n):fmt(n);
  function chart(record,day,pick){
    const {rows,open_kg}=record;
    const width=Math.max(196,el("timingPlot").clientWidth),height=229;
    const values=rows.map(r=>[r.cancel_kg-open_kg,r.rebook_kg-open_kg]);
    const low=Math.min(0,...values.flat()),high=Math.max(0,...values.flat());
    const left=width<500?68:93,right=width-12,gap=(right-left)/rows.length;
    const x=i=>left+(i+.5)*gap;
    const y=v=>high===low?111:19+170*(high-v)/(high-low);
    const panel=svg(width,height,"Change in delivered kilograms with one gate shut. Day "+day+" selected.");
    const round=n=>Math.abs(n)>=1e6?fmt(n/1e6,2)+"M":Math.abs(n)>=1e3?fmt(n/1000,1)+"k":fmt(n);
    const mark=rows.findIndex(r=>r.day===day);
    panel.append(mapNode("rect",{x:x(mark)-Math.max(4,gap/2),y:3,width:Math.max(8,gap),height:199,fill:"#335f5c"}));
    for(const price of new Set([0,high,low])){
      if(price!==0 && Math.abs(y(price)-y(0))<15)continue;
      panel.append(mapNode("text",{x:left-5,y:y(price)+4,"text-anchor":"end",fill:"#edf7e8"},round(price)));
      panel.append(mapNode("line",{x1:left,x2:right,y1:y(price),y2:y(price),stroke:price?"#4c7771":"#c2d7d3"}));
    }
    for(const j of [0,1]){
      const offset=j===0?-1:1;
      const cx=i=>x(i)+offset*Math.min(6,gap*.19);
      for(const [i,pair] of values.entries()){
        const radius=i===mark?5:Math.min(3,Math.max(1.1,gap*.155));
        panel.append(mapNode("line",{x1:cx(i),x2:cx(i),y1:y(0),y2:y(pair[j]),stroke:colors[j],
          "stroke-width":Math.min(3,Math.max(.7,gap/8)),opacity:.67}));
        const dot=mapNode("circle",{cx:cx(i),cy:y(pair[j]),r:radius,fill:colors[j],stroke:i===mark?"#fff":"none"});
        dot.append(mapNode("title",{},"Day "+rows[i].day+" · "+(j?"Rebook ":"Cancel only ")+sign(pair[j])+" kg"));
        panel.append(dot);
      }
    }
    const ends=[0,rows.length-1];
    if(width>390)ends.splice(1,0,Math.floor(rows.length/2));
    for(const i of ends){
      const anchor=i===0?"start":i===rows.length-1?"end":"middle";
      panel.append(mapNode("text",{x:x(i),y:222,"text-anchor":anchor,fill:"#daeee7"},"Day "+rows[i].day));
    }
    panel.onclick=e=>{
      const box=panel.getBoundingClientRect();
      const i=Math.floor(((e.clientX-box.left)*width/box.width-left)/gap);
      if(rows[i])pick(rows[i].day);
    };
    el("timingPlot").replaceChildren(panel);
  }

  function create(db,load,date){
    let report=null,job=null,priorInputs="",priorCase="",plan=null,p=null,frame=0,repaint=0;
    const read=()=>report.strategies[el("timingRule").value];
    const total=()=>ShiftModel.calendar(db,p,plan.settings.days).length*db.shift_rules.choices.strategy.length;
    const name=k=>display(k,db.sites);
    function selectDay(day){
      el("timingDay").value=String(day);
      const rule=el("timingRule").value,rec=read();
      const v=rec.rows.find(r=>r.day===day);
      chart(rec,day,selectDay);
      const effect=v.rebook_kg-v.cancel_kg;
      const cause=v.lost_kg<0?"The rebooked trips could also run with the gate open. The difference exposes a weaker original booking order.":
        v.rejoined?"All route balances match the original by the end of day "+v.rejoined+".":
        "Some route balances still differ at the end.";
      el("timingNote").textContent=date(p,day)+" at "+name(report.gate)+". Cancel "+fmt(v.cancelled_trips)+
        " trips to keep the others. "+(effect===0?"Both choices deliver the same total.":(effect>0?"Rebooking":"Keeping the other appointments")+
        " moves "+fmt(Math.abs(effect))+" kg more.")+" "+cause;
      const launch=(kind,label)=>action(label,()=>load(rule,day,kind==="open"?null:report.gate,
        kind==="cancel"?"cancel":"rebook"));
      const outputs=[["open","Open gate",rec.open_kg,rec.open_by_origin_kg],
        ["cancel","Cancel only",v.cancel_kg,v.cancel_by_origin_kg],["rebook","Rebook",v.rebook_kg,v.rebook_by_origin_kg]];
      el("timingChoices").replaceChildren(table(["Open a schedule","Delivered kg","Change kg","A kg",
        ...(report.origins.length===2?["B kg"]:[])],outputs.map(([kind,label,kg,amounts])=>
          [launch(kind,label+" ↑"),fmt(kg),sign(kg-rec.open_kg),...amounts.map(n=>fmt(n))]),
        names[rule]+" · "+date(p,day)+" · all other assignments fixed"));
      for(const tr of el("timingRows").querySelectorAll("tbody tr")){
        tr.toggleAttribute("data-selected",Number(tr.dataset.day)===day);
      }
    }
    const pickBy=score=>selectDay(read().rows.reduce((a,b)=>score(b)>score(a)?b:a).day);
    function showRule(){
      const rows=read().rows;
      const list=table(["Date","Trips cancelled","Cancel kg","Rebook kg","Rebook − open","Balances match by"],
        rows.map(r=>[action(date(p,r.day),()=>selectDay(r.day)),r.cancelled_trips,fmt(r.cancel_kg),
          fmt(r.rebook_kg),sign(-r.lost_kg),r.rejoined?"Day "+r.rejoined:"—"]),
        names[el("timingRule").value]+" · total delivered kg across the interruption");
      list.querySelectorAll("tbody tr").forEach((tr,i)=>{tr.dataset.day=rows[i].day});
      el("timingRows").replaceChildren(list);
      pickBy(r=>r.lost_kg);
    }
    function show(){
      el("timingRun").hidden=el("timingStop").hidden=true;
      el("timingStatus").textContent=fmt(total())+" date and rule combinations · "+report.open_days.length+
        " workdays · "+p.trucks+" trucks per origin · "+name(report.gate);
      el("timingOut").hidden=false;
      const labels=Object.entries(names);
      const lines=labels.map(([k,v])=>{
        const q=report.strategies[k];
        return [v,fmt(q.open_kg),q.cancel_better,q.rebook_better,
          q.rows.length-q.cancel_better-q.rebook_better,q.above_open];
      });
      el("timingRules").replaceChildren(table(["Rule","Open kg","Cancel wins","Rebook wins","Tied","Rebook beats open"],
        lines,"Compare total delivered kg. Counts are dates, with the same gate shut in each case."));
      select(el("timingRule"),labels,p.strategy);
      select(el("timingDay"),report.open_days.map(d=>[d,date(p,d)]));
      showRule();
    }
    function reset(message=""){
      cancelAnimationFrame(frame);
      job=null;report=null;
      el("timingRun").hidden=false;
      el("timingStop").hidden=el("timingOut").hidden=true;
      el("timingStatus").textContent=message;
    }
    function run(){
      if(job || report || el("timingRun").disabled)return;
      el("timingRun").hidden=true;
      el("timingStop").hidden=false;
      const n=total();
      job=GateTiming.study(db,plan,p,el("timingGate").value);
      function batch(){
        const start=performance.now();
        let result;
        do{
          result=job.next();
          if(result.done){job=null;report=result.value;show();return}
        }while(performance.now()-start<18);
        el("timingStatus").textContent=fmt(result.value)+" / "+fmt(n)+" date and rule combinations complete";
        frame=requestAnimationFrame(batch);
      }
      frame=requestAnimationFrame(batch);
    }
    function sync(z,b,key){
      plan=z;p=b.settings;
      const scheduleInputs=JSON.stringify([key,ShiftModel.keys.filter(k=>k!=="strategy").map(k=>p[k])]);
      const gates=b.bounds.receivers;
      const eligible=Object.keys(gates).sort((a,b)=>gates[b].assigned_kg-gates[a].assigned_kg || a.localeCompare(b));
      const previous=el("timingGate").value;
      const selected=b.closed??(key===priorCase && eligible.includes(previous)?previous:eligible[0]);
      if(priorInputs!==scheduleInputs || selected!==previous){
        priorInputs=scheduleInputs;
        priorCase=key;
        reset(eligible.length?"":"No receiving gate has an assignment. Change the interruption first.");
        select(el("timingGate"),eligible.map(k=>[k,name(k)+" · "+k]),selected);
        el("timingRun").disabled=el("timingGate").disabled=!eligible.length;
      }
    }
    el("timingRun").onclick=run;
    el("timingStop").onclick=()=>reset("Comparison stopped. Run it again to compare all dates.");
    el("timingGate").onchange=()=>reset();
    el("timingDay").onchange=()=>selectDay(+el("timingDay").value);
    el("timingRule").onchange=showRule;
    el("timingWorst").onclick=()=>pickBy(r=>r.lost_kg);
    el("timingBest").onclick=()=>pickBy(r=>r.rebook_kg);
    el("timingKeep").onclick=()=>pickBy(r=>r.cancel_kg-r.rebook_kg);
    const resize=new ResizeObserver(()=>{
      cancelAnimationFrame(repaint);
      repaint=requestAnimationFrame(()=>{
        if(report && !el("trucks").hidden)chart(read(),+el("timingDay").value,selectDay);
      });
    });
    resize.observe(el("timingPlot"));
    return {sync,results:()=>structuredClone(report)};
  }
  return {create};
})();
