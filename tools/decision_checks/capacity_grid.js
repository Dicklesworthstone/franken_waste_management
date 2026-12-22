/* Every unordered pair has one cell. Color is also carried as text by the pair reader. */
const ReviewGrid=(()=>{
  "use strict";
  const {el,make,select,action,row,table,fmt}=Atlas;
  const {display,short,range,rational,label,bar}=FieldReview;
  const key=(a,b)=>a<b?a+"-"+b:b+"-"+a;
  function score(tx,picks){
    return tx.comparison.cohorts.map(c=>{
      let overlap=0, reached=0;
      const marginal=picks.map(()=>0);
      for(const edge of tx.edges){
        if(!Object.hasOwn(edge.leads_st,c.stress_pct)) continue;
        const hits=picks.map(k=>k===edge.higher_state || k===edge.higher_federal);
        const first=hits.indexOf(true);
        if(first<0) continue;
        overlap+=hits.filter(Boolean).length-1;
        reached++; marginal[first]++;
      }
      const behind=c.alternatives[picks.length-1].optimal.reached-reached;
      FieldReview.guard(behind>=0,"List exceeds the verified bound");
      return {width:c.stress_pct,conflicts:c.conflicts,reached,marginal,overlap,untouched:c.conflicts-reached,behind};
    });
  }
  function create(db,state,change,lookup){
    const tx=db.texas, sites=tx.sites, name=k=>display(k,db.sites);
    const ids=tx.optional.slice().sort((a,b)=>+sites[a].state_st-Number(sites[b].state_st) || +a-Number(b));
    const n=ids.length, grid=el("grid"), positions=new Map(ids.map((k,i)=>[k,i]));
    const index=new Map(tx.edges.map((e,i)=>[key(e.higher_state,e.higher_federal),i]));
    const edge=(a,b)=>tx.edges[index.get(key(a,b))];
    const touches=e=>[e.higher_state,e.higher_federal].some(k=>state.ids.includes(k));
    const list=ids.map(k=>[k,short(name(k),28)+" · "+k]);
    select(el("issue"),[["","Same order or tie"],...tx.edges.map((e,i)=>[i,"Pair "+(i+1)+" · "+short(name(e.higher_federal),19)+" / "+short(name(e.higher_state),19)])]);
    for(const k of ["left","right"]){
      select(el(k),list);
      el(k).onchange=()=>{
        const i=k==="left"?0:1;
        const pair=state.pair.slice();
        if(pair[1-i]===el(k).value) pair.reverse();
        else pair[i]=el(k).value;
        change(pair);
      };
    }
    function jump(i){
      const e=tx.edges[(i+tx.edges.length)%tx.edges.length];
      change([e.higher_federal,e.higher_state]);
    }
    el("issue").onchange=()=>{if(el("issue").value!=="") jump(Number(el("issue").value))};
    el("issue").options[0].disabled=true;
    el("nextPair").onclick=()=>jump((index.get(key(...state.pair))??-1)+1);
    el("prevPair").onclick=()=>jump((index.get(key(...state.pair))??0)-1);
    function coordinate(event){
      const rect=grid.getBoundingClientRect();
      const x=Math.floor((event.clientX-rect.left)*n/rect.width);
      const y=Math.floor((event.clientY-rect.top)*n/rect.height);
      return x!==y && ids[x] && ids[y] && x>y ? [ids[y],ids[x]] : null;
    }
    const tip=el("matrixHint").textContent;
    grid.onpointerleave=()=>{el("matrixHint").textContent=tip};
    grid.onpointermove=event=>{
      const pair=coordinate(event);
      el("matrixHint").textContent=pair?pair.map(name).join(" vs ")+" · "+explain(...pair):tip;
    };
    grid.onclick=e=>{const p=coordinate(e); if(p)change(p)};
    grid.onkeydown=event=>{
      if(event.key==="Enter"){event.preventDefault(); lookup(state.pair[0]);return}
      if(!["ArrowUp","ArrowDown","ArrowLeft","ArrowRight"].includes(event.key))return;
      event.preventDefault();
      let [i,j]=state.pair.map(k=>positions.get(k)).sort((a,b)=>a-b);
      if(event.key==="ArrowUp") i=Math.max(0,i-1);
      if(event.key==="ArrowDown") i=Math.min(j-1,i+1);
      if(event.key==="ArrowLeft") j=Math.max(i+1,j-1);
      if(event.key==="ArrowRight") j=Math.min(n-1,j+1);
      change([ids[i],ids[j]]);
    };
    function explain(a,b){
      const e=edge(a,b);
      return !e?"Same order or tie at the original values":!e.leads_st[state.width]?"Ranges touch or overlap":
        touches(e)?"Reached by this list":"Untouched by this list";
    }
    function paint(result){
      const pixel=20;
      grid.width=grid.height=n*pixel;
      const ctx=grid.getContext("2d");
      for(let i=0;i<n;i++){
        for(let j=i;j<n;j++){
          const a=ids[i],b=ids[j],e=edge(a,b);
          ctx.fillStyle=i===j?"#86b4ad":!e?"#255653":!e.leads_st[state.width]?"#799492":touches(e)?"#ffce73":"#67d4bf";
          ctx.fillRect(j*pixel,i*pixel,pixel-3,pixel-3);
        }
      }
      for(const k of state.ids){
        const i=positions.get(k);
        ctx.strokeStyle="#ffce73";ctx.lineWidth=2;
        ctx.beginPath();ctx.moveTo(pixel*i+9,0);ctx.lineTo(pixel*i+9,pixel*i+9);
        ctx.lineTo(grid.width,pixel*i+9);ctx.stroke();
      }
      const [r,c]=state.pair.map(k=>positions.get(k)).sort((a,b)=>a-b);
      ctx.strokeStyle="#fff";ctx.lineWidth=5;ctx.strokeRect(pixel*c-5,pixel*r-5,27,27);
      ctx.fillStyle="#bfddd6";ctx.font="500 28px system-ui";
      ctx.fillText("DISTINCT PAIRS",18,610);
      ctx.fillStyle="#ffce73";ctx.font="122px Georgia";ctx.fillText(result.reached+" / "+result.conflicts,12,742);
      ctx.fillStyle="#edf6e9";ctx.font="36px system-ui";ctx.fillText(result.untouched+" still untouched",18,819);
      ctx.fillStyle="#b4d8d0";ctx.font="29px system-ui";ctx.fillText("State remainder   ↗",18,940);
      ctx.fillText("Thin amber lines mark your files.",18,993);
    }
    function pairReader(){
      const [a,b]=state.pair, e=edge(a,b);
      el("left").value=a; el("right").value=b;
      el("issue").value=index.get(key(a,b))??"";
      const content=[make("h3",explain(a,b))];
      if(e){
        const leads=e.leads_st[state.width], x=e.higher_state, y=e.higher_federal;
        content.push(make("p",name(x)+" leads in Texas. "+name(y)+" leads in the federal calculation at the original values.","note"));
        if(leads){
          content.push(label("Closest state lead · st",range(leads[0])),
            label("Closest federal lead · st",range(leads[1])));
        }
        content.push(make("p","Strict separation ends at "+fmt(rational(e.ends_at_pct),3)+"% ("+
          e.limiting+" side"+(e.limiting==="both"?"s":"")+"). Exact threshold "+e.ends_at_pct+"%.","fine"));
      }else{
        content.push(make("p","The original values do not establish opposite orders. Expanding the ranges cannot create a strict reversal.","note"));
      }
      for(const id of state.pair){
        const s=sites[id];
        content.push(row("div","stack",action(name(id)+" ↗",()=>lookup(id),"pairName"),
          make("p","Texas "+fmt(Number(s.state_st))+" · Federal "+range(s.p02_remainder_st)+" st","fine")));
      }
      el("lead").replaceChildren(...content);
    }
    function draw(result){
      paint(result); pairReader();
      el("total").textContent=fmt(100*result.reached/result.conflicts,1)+"% reached";
      el("matrixMode").textContent=state.width?"±"+state.width+"% on both sides":"Reported values";
      el("subtitle").textContent=result.reached+" of "+result.conflicts+" strict disagreements · "+result.behind+" behind the best list";
      el("summary").replaceChildren(...state.ids.map((k,i)=>label(short(name(k),32),"+"+result.marginal[i]+" new")),
        make("p",result.overlap+" shared "+(result.overlap===1?"pair counts":"pairs count")+" once.","note"));
    }
    return draw;
  }
  function comparisons(tx,state,scores,choose){
    const n=state.ids.length, current=tx.comparison.cohorts.find(c=>c.stress_pct===state.width);
    const result=current.alternatives[n-1];
    const grid=table(["Width","Strict","Reached","New by slot","Best","Left"],scores.map(x=>[
      x.width+"%",x.conflicts,x.reached,x.marginal.join(" + "),x.reached+x.behind,x.untouched]),"The same "+n+" files at all four widths");
    grid.querySelectorAll("tbody tr")[scores.findIndex(x=>x.width===state.width)].dataset.selected="";
    el("scorecards").replaceChildren(grid);
    const stress=tx.checked.stress.find(x=>x.stress_pct===state.width);
    el("tie").textContent="Best single at "+state.width+"% · "+stress.best_single_ids.join(" and ")+" reach "+
      stress.best_single_reach+". A tie goes to the lower ID.";
    el("benchmarkText").textContent="At "+state.width+"%, "+fmt(result.subsets)+" lists checked · "+
      fmt(result.co_optimal)+" at the best count. Reached pairs appear as a share of all "+current.conflicts+".";
    el("methods").replaceChildren(...Object.entries(choose).map(([method,text])=>{
      const r=result[method];
      const node=bar(text,[[r.reached/current.conflicts,"cedar"]],r.reached+" · "+r.ids.join(" / "));
      return node;
    }));
  }
  return {create,score,comparisons};
})();
