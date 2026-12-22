/* Reconstruct every intermediate assignment from solver steps. The chart never treats unassigned mass as moved. */
const IntakeScene=(()=>{
  "use strict";
  const {el,fmt,mapNode}=Atlas;
  const {guard,display,short,svg}=FieldReview;
  const colors=["#69dfc4","#8dcffb"],amber="#ffce73",ink="#f6fcf8",note="#c0dfd9";
  const sum=([a,b])=>a+b;
  const text=(x,y,s,fill=ink,size=14,extra={})=>mapNode("text",{x,y,fill,"font-size":size,...extra},s);
  const box=(x,y,width,height,fill,r=3)=>mapNode("rect",{x,y,width,height,fill,rx:r});
  const label=k=>k?"B":"A";
  const tiny=n=>n>=1e6?fmt(n/1e6,2)+"M":n>=1000?fmt(n/1000,1)+"k":fmt(n);
  const lineName=(db,k)=>display(k,db.sites).replace(/ (Sanitary |MSW )?Landfill( LLC)?$/i,"");
  function prefix(result,n){
    guard(Number.isSafeInteger(n) && n>=0 && n<=result.steps.length,"Invalid replay step");
    const entries=Object.keys(result.receivers);
    const totals=[0,0],flow=Object.fromEntries(entries.map(k=>[k,[0,0]]));
    let cost=0n;
    for(const s of result.steps.slice(0,n)){
      flow[s.receiver][s.origin]+=s.kg;
      totals[s.origin]+=s.kg;
      cost+=BigInt(s.kg)*BigInt(s.delta_m);
      if(s.reassign_to){
        flow[s.receiver][0]-=s.kg;
        flow[s.reassign_to][0]+=s.kg;
      }
    }
    const final=n===result.steps.length;
    for(const [k,q] of Object.entries(flow)){
      guard(sum(q)<=result.receivers[k].accepted_kg && q.every(v=>v>=0) &&
        (!final || q.every((v,i)=>v===result.allocation_kg[k][i])),"Replay disagrees with assignment");
    }
    guard(!final || String(cost)===result.kg_m,"Different final distances");
    return {flow,totals,cost};
  }
  function point(k,title,choose){
    const g=mapNode("g",{role:"button",tabindex:0,"aria-label":title,"data-site":k});
    g.append(mapNode("title",{},title));
    g.onclick=()=>choose(k);
    g.onkeydown=e=>{if(e.key==="Enter" || e.key===" "){e.preventDefault();choose(k)}};
    return g;
  }
  function ribbons(db,z,part,width,choose){
    const test=z.tests[z.settings.mode],narrow=width<580,w=Math.max(286,width);
    const scale=(narrow?126:174)/sum(test.demand_kg);
    const row=narrow?48:52;
    const groups=Object.keys(z.receivers).sort((a,b)=>{
      const rank=k=>z.receivers[k].distance_m[0]==null?2:z.receivers[k].distance_m[1]==null?0:1;
      const near=k=>Math.min(...z.receivers[k].distance_m.filter(v=>v!=null));
      return rank(a)-rank(b) || near(a)-near(b) || +a-Number(b);
    });
    const at=[],unserved=test.demand_kg.map((v,i)=>v-test.quota_kg[i]);
    let y=29;
    function add(key,units){
      const span=scale*sum(units),height=Math.max(row,span+11);
      at.push({key,units,mid:y+height/2,top:y+(height-span)/2});
      y+=height;
    }
    for(const k of groups)add(k,part.flow[k]);
    if(sum(unserved))add(null,unserved);
    const h=Math.max(y+9,narrow?284:312),x1=narrow?10:Math.round(w*.21),x2=w-(narrow?133:Math.min(310,w*.364));
    const chart=svg(w,h,"Interrupted origins, assigned kilograms and the final gap");
    const left=[],bars=[],count=z.origins.length;
    const sourceHeight=scale*sum(test.demand_kg);
    const air=(h-29-sourceHeight)/(count+1);
    chart.append(text(0,17,"ORIGINS",note,11,{"letter-spacing":1}),text(x2,17,"RECEIVERS  /  KG",note,11,{"letter-spacing":1}));
    let cursor=29+air;
    for(const [i,k] of z.origins.entries()){
      const span=scale*test.demand_kg[i],mid=cursor+span/2;
      const title=label(i)+" · "+display(k,db.sites)+" · "+fmt(test.demand_kg[i])+" kg displaced";
      const front=point(k,title,choose);
      front.append(box(x1-9,cursor,9,Math.max(1,span),"#46726b"),
        box(x1-9,cursor,9,part.totals[i]*scale,colors[i]),
        box(x1-9,cursor+span-unserved[i]*scale,9,unserved[i]*scale,amber));
      if(narrow){
        front.append(text(1,cursor-23,label(i)+" · "+short(lineName(db,k),Math.max(8,Math.floor(x2/7)-6)),colors[i],12,{"font-weight":650}),
          text(1,cursor-7,tiny(part.totals[i])+" assigned",ink,11));
      }else{
        front.append(text(0,mid-14,label(i)+" · "+short(lineName(db,k),Math.floor((x1-24)/8.2)-4),colors[i],14,{"font-weight":650}),
          text(0,mid+6,fmt(part.totals[i])+" kg",ink,x1<148?12:14),
          text(0,mid+24,"of "+fmt(test.demand_kg[i]),note,12));
      }
      left.push({now:cursor,missed:cursor+span-unserved[i]*scale});
      bars.push(front);
      cursor+=span+air;
    }
    for(const {key:k,units,mid,top} of at){
      let dest=top;
      for(const [i,v] of units.entries()){
        if(!v) continue;
        const start=k?left[i].now:left[i].missed,dy=scale*v,dx=(x2-x1)*.46;
        const a=x1+dx,b=x2-dx;
        const d=["M",x1,start,"C",a,start,b,dest,x2,dest,"v",dy,"C",b,dest+dy,a,start+dy,x1,start+dy,"Z"].join(" ");
        const band=mapNode("path",{d,fill:k?colors[i]:amber,opacity:k?.64:.85});
        band.append(mapNode("title",{},label(i)+" → "+(k?display(k,db.sites):"unserved")+" · "+fmt(v)+" kg"));
        chart.append(band);
        if(k)left[i].now+=dy;
        dest+=dy;
      }
      const v=sum(units),receiver=z.receivers[k];
      const name=k?lineName(db,k):"Unserved";
      const suffix=!k?"final gap":receiver.excluded?"withheld":!receiver.accepted_kg?"zero limit":
        v===receiver.accepted_kg?"at limit":"assigned";
      const info=fmt(v)+" kg · "+suffix;
      const g=k?point(k,display(k,db.sites)+" · "+info,choose):mapNode("g",{});
      const color=k?(v?ink:note):amber;
      g.append(box(x2,mid-21,w-x2,42,"transparent"),box(x2,v?top:mid-3,7,v?Math.max(1,v*scale):6,k?(v?"#cae6da":"#628d86"):amber),
        text(x2+14,mid-3,short(name,narrow?17:Math.floor((w-x2-16)/8.5)),color,narrow?12:14,{"font-weight":630}),
        text(x2+14,mid+14,narrow?tiny(v)+" · "+suffix:info,note,narrow?11:12));
      bars.push(g);
    }
    chart.append(...bars);
    return chart;
  }
  function positions(db,z,part,width,choose){
    const w=Math.max(278,width),h=Math.min(442,Math.max(296,w*.56));
    const chart=svg(w,h,"Schematic of reported points. Lines represent current assignments.");
    const ids=[...z.origins,...Object.keys(z.receivers)];
    const [lon,lat]=db.sites[ids[0]].point;
    const rad=Math.PI/180,km=6371.0088*rad;
    const xy=ids.map(k=>{
      const [x,y]=db.sites[k].point;
      return [((x-lon+540)%360-180)*km*Math.cos(lat*rad),(lat-y)*km];
    });
    const r=z.settings.radius;
    const lo=[0,1].map(i=>Math.min(...xy.map((v,n)=>v[i]-(n<z.origins.length?r:0))));
    const hi=[0,1].map(i=>Math.max(...xy.map((v,n)=>v[i]+(n<z.origins.length?r:0))));
    const px=Math.min((w-52)/(hi[0]-lo[0]),(h-62)/(hi[1]-lo[1]));
    const coords=xy.map(v=>v.map((x,i)=>(i?h:w)/2+(x-(hi[i]+lo[i])/2)*px));
    const wide=hi[0]-lo[0]>550 || hi[1]-lo[1]>550;
    if(!wide){
      for(const [i] of z.origins.entries()){
        const [cx,cy]=coords[i];
        chart.append(mapNode("circle",{cx,cy,r:r*px,fill:colors[i],"fill-opacity":.05,stroke:colors[i],"stroke-dasharray":"4 5"}));
      }
      const unit=[100,50,25,10,5,1].find(v=>v*px<w*.25);
      if(unit){
        chart.append(box(8,h-12,unit*px,2,note),text(8,h-18,"≈ "+unit+" km",note,11));
      }
    }
    chart.append(text(w-9,20,"↑ N",ink,13,{"text-anchor":"end"}));
    const test=z.tests[z.settings.mode];
    for(const [k,q] of Object.entries(part.flow)){
      for(const [i,v] of q.entries()){
        if(!v)continue;
        const [x1,y1]=coords[i],[x2,y2]=coords[ids.indexOf(k)];
        const path=mapNode("line",{x1,y1,x2,y2,stroke:colors[i],"stroke-width":1+14*Math.sqrt(v/sum(test.demand_kg)),opacity:.75});
        path.append(mapNode("title",{},label(i)+" → "+display(k,db.sites)+" · "+fmt(v)+" kg"));
        chart.append(path);
      }
    }
    for(let i=ids.length-1;i>=0;i--){
      const k=ids[i],origin=i<z.origins.length,[cx,cy]=coords[i],site=z.receivers[k];
      const name=display(k,db.sites);
      const amount=origin?part.totals[i]:sum(part.flow[k]);
      const g=point(k,name+" · "+fmt(amount)+" kg "+(origin?"sent":"assigned"),choose);
      g.append(mapNode("circle",{cx,cy,r:origin?11:6,stroke:ink,"stroke-width":1.4,fill:origin?colors[i]:site.excluded?"#b45c34":amount?"#fff6cd":"#294c49"}));
      if(origin)g.append(text(cx,cy+4,label(i),"#0b3738",12,{"text-anchor":"middle","font-weight":700}));
      else if(site.excluded)g.append(text(cx,cy+4,"×",ink,12,{"text-anchor":"middle"}));
      if(ids.length<=10 && w>500 && !coords.some(([x,y],j)=>j!==i && Math.abs(y-cy)<31 && Math.abs(x-cx)<134)){
        g.append(text(cx,cy-(origin?17:12),short(lineName(db,k),21),ink,12,{"text-anchor":"middle","paint-order":"stroke",stroke:"#0b3738","stroke-width":4}));
      }
      chart.append(g);
    }
    el("mapNote").textContent="Reported coordinates. Brighter points have an assignment. Crosses mark exclusions. "+
      (wide?"Sites far apart. Large distortion.":"Dashed circles approximate the search. Distances in the tables use great circles.")+
      " Overlapping points are listed below. Lines show no roads.";
    return chart;
  }
  function create(db,choose){
    let result=null,current=0,layer="flows";
    const frame=el("track");
    function paint(){
      if(!result || !frame.clientWidth)return;
      const z=result,part=prefix(z,current),s=z.steps[current-1],n=z.steps.length;
      const name=k=>display(k,db.sites);
      el("step").max=n;
      el("step").value=current;
      el("step").disabled=!n;
      el("back").disabled=!current;
      el("forward").disabled=el("end").disabled=current===n;
      el("frameLabel").textContent="Step "+current+" of "+n+" · "+fmt(sum(part.totals))+" kg assigned";
      el("commentary").textContent=!n?"No assignment is possible under these limits.":!s?
        "Start with every receiver empty. The terminal gap stays visible throughout.":
        (s.reassign_to?"Move "+fmt(s.kg)+" kg of A from "+name(s.receiver)+" to "+name(s.reassign_to)+
          ". Give the freed space to B.":"Assign "+fmt(s.kg)+" kg from "+label(s.origin)+" to "+name(s.receiver)+".")+
        " Total so far "+fmt(Number(part.cost)/1e6,2)+" metric ton-km.";
      for(const k of ["map","flows"]) el(k).setAttribute("aria-pressed",String(k===layer));
      el("secondKey").hidden=z.origins.length===1;
      el("unservedKey").hidden=layer==="map";
      el("mapNote").textContent="Band thickness follows assigned kg. Gold is the final gap. Select a record for details. "+(frame.clientWidth<580?"k = thousand, M = million.":"");
      frame.replaceChildren((layer==="map"?positions:ribbons)(db,z,part,frame.clientWidth,choose));
    }
    function seek(n){current=n;paint()}
    el("step").oninput=()=>seek(+el("step").value);
    el("back").onclick=()=>seek(current-1);
    el("forward").onclick=()=>seek(current+1);
    el("end").onclick=()=>seek(result.steps.length);
    for(const mode of ["map","flows"])el(mode).onclick=()=>{layer=mode;paint()};
    let width=0,queued=false;
    new ResizeObserver(()=>{
      // Height follows the new drawing. Finish the resize notification before replacing the SVG.
      if(queued || width===frame.clientWidth)return;
      queued=true;
      requestAnimationFrame(()=>{
        queued=false;
        if(width!==frame.clientWidth){width=frame.clientWidth;paint()}
      });
    }).observe(frame);
    return {seek,show(z){result=z;seek(z.steps.length)}};
  }
  return {prefix,create};
})();
