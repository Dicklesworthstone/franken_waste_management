/* The review list is local to this comparison. It never mutates the underlying evidence. */
FieldReview.start("capacity",(db,save)=>{
  "use strict";
  const {guard,display,proof}=FieldReview;
  const {el,make,select,row,action,table}=Atlas;
  const tx=db.texas, state={};
  const choose={optimal:"Most pairs",degree:"Most per site",greedy:"Most new per slot",gap:"Largest gaps"};
  const why={
    optimal:"Compare every list of this size. Choose the lowest IDs in a tie.",
    degree:"Count all disagreements per site. Choosing both ends of the same pair can waste a slot.",
    greedy:"Add the site that reaches the most new pairs at each step.",
    gap:"Rank by the absolute difference divided by the state remainder.",
    custom:"Keep the same list when the ranges change. Pick a different file in any slot to compare."
  };
  const methods={...choose,custom:"My list"};
  const widths=tx.comparison.cohorts.map(c=>c.stress_pct);
  const nominal=()=>({width:0,rule:"optimal",ids:best(0,"optimal",3),pair:["1002514","1000090"],site:"1002514",rate:1200});
  const options=tx.optional.map(k=>[k,display(k,db.sites)+" · "+k]).sort((a,b)=>a[1].localeCompare(b[1],"en-US"));
  const best=(width,rule,n)=>tx.comparison.cohorts.find(c=>c.stress_pct===width).alternatives[n-1][rule].ids.slice();
  const list=(ids,n=0)=>Array.isArray(ids) && (n?ids.length===n:ids.length>=1 && ids.length<=3) &&
    new Set(ids).size===ids.length && ids.every(k=>tx.optional.includes(k));
  const address=v=>[v.width,v.rule,v.ids.join(","),v.pair.join(","),v.site,v.rate].join("~");
  const saveHere=()=>save(address(state));
  const jump=()=>{
    el("decision").focus({preventScroll:true});
    el("decision").scrollIntoView({block:"start"});
  };
  function parse(key){
    if(!key) return nominal();
    if(Object.hasOwn(db.sites,key)) return {...nominal(),site:key};
    const [w,rule,ids,pair,site,r]=key.split("~");
    const width=Number(w),rate=Number(r);
    const next={width,rule,ids:ids?.split(","),pair:pair?.split(","),site,rate};
    guard(widths.includes(width) && Object.hasOwn(methods,rule) && Object.hasOwn(db.sites,site) &&
      list(next.ids) && list(next.pair,2) && Object.hasOwn(tx.sites["1002514"].experiments,rate) &&
      (rule==="custom" || best(width,rule,next.ids.length).join(",")===ids) && address(next)===key,
      "Invalid record, review selection or comparison");
    return next;
  }
  const records=ReviewRecords.directory(db,state,saveHere,k=>{
    const edge=tx.edges.find(e=>[e.higher_federal,e.higher_state].includes(k));
    const other=edge?[edge.higher_federal,edge.higher_state].find(x=>x!==k):tx.optional.find(x=>x!==k);
    changePair([k,other]);jump();
  });
  const draw=ReviewGrid.create(db,state,changePair,k=>records.look(k));
  const score=ids=>ReviewGrid.score(tx,ids);
  const current=()=>score(state.ids).find(v=>v.width===state.width);
  function changePair(pair){
    guard(list(pair,2),"Invalid pair");
    state.pair=pair;draw(current());saveHere();
  }
  function paint(){
    const scores=score(state.ids);
    for(const [k,v] of Object.entries({countPicks:state.ids.length,width:state.width,rule:state.rule})) el(k).value=v;
    el("ruleHelp").textContent=why[state.rule]+" Changing a slot switches to My list.";
    for(const [i,control] of slots.entries()){
      control.parentElement.hidden=i>=state.ids.length;
      control.value=state.ids[i]??"";
      for(const option of control.options) option.disabled=state.ids.includes(option.value) && state.ids[i]!==option.value;
    }
    draw(scores.find(v=>v.width===state.width));
    ReviewGrid.comparisons(tx,state,scores,choose);
    saveHere();
  }
  const slots=[1,2,3].map((i)=>{
    const control=make("select");control.id="file"+i;
    select(control,options);
    control.onchange=()=>{
      state.ids[i-1]=control.value;
      state.rule="custom";
      paint();
    };
    el("sourcePicks").append(row("label","", "File "+i,control));
    return control;
  });
  select(el("width"),widths.map(w=>[w,w?"±"+w+"%":"Reported values"]));
  select(el("countPicks"),[1,2,3].map(n=>[n,n+" "+(n===1?"file":"files")]));
  select(el("rule"),Object.entries(methods));
  for(const id of ["countPicks","rule","width"]){
    el(id).onchange=()=>{
      const width=Number(el("width").value),rule=el("rule").value,n=Number(el("countPicks").value);
      const ids=rule==="custom"?[...new Set([...state.ids,...best(width,"optimal",3)])].slice(0,n):best(width,rule,n);
      Object.assign(state,{width,rule,ids});
      paint();
      records.info();
    };
  }
  el("nominal").onclick=()=>{visit("");jump()};
  el("return").onclick=jump;
  const {cover,cliques}=tx.comparison.witness;
  el("cliques").append(table(["Group","Included in cover","Omitted"],cliques.map((ids,i)=>{
    const links=include=>row("div","actions",...ids.filter(k=>cover.includes(k)===include).map(k=>action(k,()=>records.look(k))));
    return [i+1,links(true),links(false)];
  }),"One minimum cover at the reported values"));
  proof(db,{intake:db.intake_pin,inventory:db.inventory.digest_sha256,texas:tx.checked.source_sha256,
    california:db.california.digest_sha256,ranking_changed:false});
  function visit(key){
    Object.assign(state,parse(key));
    paint();
    records.look(state.site,Object.hasOwn(db.sites,key));
  }
  window.CapacityStudy={score,selected:()=>structuredClone(state)};
  return visit;
});
