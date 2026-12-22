/* Local view state belongs to a particular selection. A stale saved case never falls back to a new default. */
const FieldReview=(()=>{
  "use strict";
  const {el,make,link,fmt,row,mapNode}=Atlas;
  function guard(ok,why){if(!ok) throw new Error(why)}
  const edition=()=>document.documentElement.dataset.selection;
  function route(name,key){
    return name+".html#"+encodeURIComponent(edition()+"/"+name+"/"+key);
  }
  function start(name,load){
    const unready=()=>{document.body.dataset.ready="false"};
    window.addEventListener("error",unready);
    window.addEventListener("unhandledrejection",unready);
    document.addEventListener("DOMContentLoaded",()=>{
      try {
        const data=Atlas.open();
        el("skip").addEventListener("click",event=>{
          event.preventDefault();
          el("studyBody").focus();
        });
        guard(/^[a-f0-9]{64}$/.test(edition()) && data.export_authorized===false &&
          data.decision_grade===false,"Missing selection or invalid study claims");
        const stem=edition()+"/"+name+"/";
        const save=key=>Atlas.setKey(stem+key);
        const set=load(data,save);
        function visit(){
          const raw=Atlas.locationKey();
          if(raw && !raw.startsWith(stem)){
            el("studyBody").hidden=true;
            el("error").hidden=false;
            el("error").replaceChildren("FWASTE-REF-530 · This saved comparison belongs to another edition or address. ",
              link("index.html","Reopen the atlas")," and choose the study again.");
            document.body.dataset.ready="false";
            return;
          }
          guard(!raw || (raw.length<2048 && raw.length>stem.length),"Invalid comparison address");
          el("studyBody").hidden=false;
          set(raw?raw.slice(stem.length):"");
          el("error").hidden=true;
          document.body.dataset.ready="true";
        }
        window.addEventListener("hashchange",()=>{
          try{visit()}catch(error){document.body.dataset.ready="false";Atlas.fail(error)}
        });
        visit();
      }catch(error){document.body.dataset.ready="false";Atlas.fail(error)}
    },{once:true});
  }
  function display(k,records){
    const s=records[k];
    return s.name===s.name.toUpperCase() ?
      s.name.toLowerCase().replace(/\b[a-z]/g,m=>m.toUpperCase()).replace(/\b(Lf|Msw|MsW|Wm|Ii|Iii|Usa|Llc|Lp)\b/g,m=>m.toUpperCase())
      : s.name;
  }
  const short=(s,n=34)=>s.length>n?s.slice(0,n-1).trimEnd()+"…":s;
  const val=(v,p=0)=>v==null?"—":fmt(Number(v),p);
  const range=r=>!r?"—":r[0]===r[1]?fmt(r[0]):fmt(r[0])+" – "+fmt(r[1]);
  function rational(t){
    const [top,bottom]=t.split("/").map(Number);
    return top/(bottom??1);
  }
  function stats(...items){
    return row("div","stats",...items.map(([label,number,note,warning])=>
      row("div","",make("small",label),make("strong",number,warning?"warn":""),make("small",note))));
  }
  function label(text,value){
    return row("div","datum",make("span",text),make("b",value));
  }
  function sourceLinks(k){
    return row("div","actions",link("airspace.html#"+encodeURIComponent("hh:"+k),"Airspace history ↗"),
      link("national.html#"+encodeURIComponent("hh:"+k),"National record ↗"));
  }
  function bar(labelText,parts,desc){
    const track=make("div",null,"meter");
    track.setAttribute("aria-hidden","true");
    for(const [width,cls] of parts){
      const fill=make("span",null,cls);
      fill.style.width=Math.max(0,Math.min(width,1))*100+"%";
      track.append(fill);
    }
    return row("div","bar",row("div","wrap between",make("span",labelText),make("b",desc)),track);
  }
  function svg(w,h,title){
    const panel=mapNode("svg",{viewBox:"0 0 "+w+" "+h,role:"img","aria-label":title});
    panel.append(mapNode("title",{},title));
    return panel;
  }
  function proof(data,pins){
    el("proof").textContent=JSON.stringify({study:data.pin,model:data.model,known_from:data.known_from,
      ...pins,selection:edition(),decision_grade:false,export_authorized:false},null,2);
  }
  return {guard,route,start,display,short,val,range,rational,stats,label,sourceLinks,bar,svg,proof};
})();
