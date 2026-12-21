/* Pool file pairs by distance. Keep the two denominators and the unobserved outcomes separate. */
function georgiaFollowup(data,inspect,openRow) {
  "use strict";
  const {el,make,row,action,fmt,table}=Atlas;
  const {series,horizons}=data.comparisons;
  const share=(a,b)=>b?fmt(100*a/b,1)+"%":"—";
  const sign=v=>(v>0?"+":"")+fmt(v);
  const names={short:"5 years or less",long:"Above 5",absent:"No key",conflict:"Conflict",missing:"No years"};
  const colors={short:"#17685e",long:"#c25e31",absent:"#99aea5",conflict:"#674b75",missing:"#d39d31"};
  const gapNames={returned:"Usable again",unresolved:"Neither file usable",censored:"Too recent"};
  el("backCounts").onclick=()=>{
    const header=el("shortReports").querySelector("summary");
    header.scrollIntoView({block:"start"});
    header.focus({preventScroll:true});
  };
  const limits=range=>!range?"No starts":range[1]==null?
    "At least "+fmt(Number(range[0]),2)+" years, no finite upper bound":
    fmt(Number(range[0]),2)+" to "+fmt(Number(range[1]),2)+" years";
  let report,filters=[];
  function show(items,caption,button) {
    for (const b of filters) b.setAttribute("aria-pressed",String(b===button));
    const rows=items.map(item=>{
      const {start,end,key,before,after,gap}=item;
      function reportCell(y,state) {
        const obs=series[y][key];
        if (!obs) return make("span",names.absent,"note");
        const box=row("div","actions");
        box.append(make("span",obs.years==null?names[state]:fmt(Number(obs.years),2)+" yr"));
        for (const id of obs.rows) {
          const b=action("Row "+data.records[id].row,()=>openRow(id),"nudge");
          b.dataset.key=id;
          b.setAttribute("aria-label",y+" · row "+data.records[id].row+" · "+key);
          box.append(b);
        }
        return box;
      }
      const jump=before==="absent"?"Later file only":action("Compare",()=>inspect(start,end,key,before==="short"?"near":"all"));
      const recovery=item.return_year;
      const back=recovery?row("div","actions",make("b",String(recovery)),reportCell(recovery,"short")):gapNames[gap];
      return [start+" → "+end,key,jump,reportCell(start,before),reportCell(end,after),back];
    });
    const frame=table(["Files","Permit key","History","Earlier report","Later report","Two more files"],rows,
      caption+" · "+fmt(items.length)+" comparisons");
    Array.from(frame.querySelectorAll("tbody tr")).forEach((tr,i)=>{
      tr.dataset.start=items[i].start;
      tr.dataset.end=items[i].end;
      tr.dataset.key=items[i].key;
    });
    el("shortRows").replaceChildren(frame);
    el("shortCount").textContent=caption+" · "+fmt(items.length)+" of "+fmt(report.items.length);
  }
  function choice(label,items,caption,group) {
    const b=action(label,()=>{
      show(items,caption,b);
      const table=el("shortRows").querySelector(".tableframe");
      if (table.getBoundingClientRect().top>window.innerHeight-180) {
        el("shortCount").scrollIntoView({block:"start"});
      }
      table.focus({preventScroll:true});
    });
    b.disabled=!items.length;
    b.dataset.group=group;
    b.dataset.count=items.length;
    filters.push(b);
    return b;
  }
  function bar(id,side,counts,total,title) {
    const plot=row("div","shortBar"), list=row("div","actions");
    plot.setAttribute("aria-hidden","true");
    for (const [state,label] of Object.entries(names)) {
      const count=counts[state]||0;
      if (!count) continue;
      const segment=make("i");
      segment.dataset.count=String(count);
      segment.style.background=colors[state];
      segment.style.flexGrow=String(count);
      plot.append(segment);
      const group=report.items.filter(r=>r[side]===state && r[side==="before"?"after":"before"]==="short");
      const b=choice(fmt(count)+" · "+label,group,title+" · "+label,side+"-"+state);
      const dot=make("i");
      dot.style.background=colors[state];
      b.prepend(dot);
      list.append(b);
    }
    el(id).replaceChildren(total?plot:make("p","No reports in this group.","note"),list);
  }
  function sensitivity() {
    const {unknown,starts,repeated_bounds:[low,high],margin,margin_bounds:range,fixed_ties}=report;
    const control=el("unknownCount");
    control.disabled=!unknown;
    control.max=String(unknown);
    control.value="0";
    el("allocation").hidden=!unknown;
    el("uncertain").textContent=starts?
      fmt(low)+" of "+fmt(starts)+" starts have a confirmed repeat. Counting none or all of the "+
      fmt(unknown)+" unresolved outcomes as short gives "+share(low,starts)+" to "+share(high,starts)+".":"No short starts.";
    function assign() {
      const k=Number(control.value);
      el("assigned").textContent=fmt(k)+" of "+fmt(unknown);
      el("scenario").textContent="Under that assumption, "+fmt(low+k)+" of "+fmt(starts)+" would repeat ("+
        share(low+k,starts)+"). Source rows and scores are unchanged.";
    }
    control.oninput=assign;
    assign();
    el("margin").textContent="Countdown wins minus unchanged wins on paired reports · "+sign(margin)+
      ". Of the unresolved cases, "+fmt(fixed_ties)+" began at zero, so both rules always tie there. "+
      "If every other unknown favored one rule, the margin could range from "+sign(range[0])+" to "+sign(range[1])+".";
    el("errorLimits").replaceChildren(Atlas.facts([["Countdown",limits(report.countdown_bounds)],
      ["Unchanged",limits(report.unchanged_bounds)]]));
  }
  function render(t) {
    if (report?.years===t) return;
    report=data.followup[t];
    filters=[];
    const {starts,ends,start_keys,end_keys,at_end,at_start,gaps,items}=report;
    const same=at_end.short||0;
    const paired=horizons[t].near.n;
    const distance=t+(t===1?" year":" years");
    el("shortSummary").textContent=distance+" apart · "+fmt(same)+" of "+fmt(paired)+
      " initial short estimates with a usable follow-up were short again. The earlier list missed "+
      fmt(ends-same)+" of "+fmt(ends)+" later short estimates.";
    el("startTotals").textContent=fmt(starts)+" earlier short estimates · "+fmt(start_keys)+" permit keys";
    el("endTotals").textContent=fmt(ends)+" later short estimates · "+fmt(end_keys)+" permit keys";
    bar("shortForward","after",at_end,starts,"Later file");
    bar("shortReverse","before",at_start,ends,"Earlier file");
    el("shortFraction").textContent=paired?
      share(same,paired)+" were short again among "+fmt(paired)+" usable pairs. "+fmt(starts-paired)+" starts lack a usable follow-up.":
      "No usable pairs.";
    el("caughtFraction").textContent=ends?
      "The earlier list covers "+share(same,ends)+" of these later reports. A missing earlier key cannot be treated as a long estimate.":
      "No later short reports.";
    const tested=(gaps.returned||0)+(gaps.unresolved||0);
    el("recheck").textContent=tested?"Of "+fmt(tested)+" gaps with two further files, "+fmt(gaps.returned||0)+
      " have a usable estimate in at least one of them.":"No gap has two further files for a fair comparison.";
    const buttons=Object.entries(gapNames).map(([flag,label])=>choice(fmt(gaps[flag]||0)+" · "+label,
      items.filter(r=>r.gap===flag),label,flag));
    el("gapChoices").replaceChildren(...buttons);
    sensitivity();
    const all=choice("All cases",items,"Either endpoint short","all");
    el("allShort").replaceChildren(all);
    show(items,"Either endpoint short",all);
  }
  return render;
}
