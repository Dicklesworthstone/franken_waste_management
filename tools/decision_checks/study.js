/* Shared local atlas behaviour. All strings from the reports enter the DOM as text. */
const Atlas = (() => {
  "use strict";
  const el = id => document.getElementById(id);
  function make(tag, text, style) {
    const node = document.createElement(tag);
    if (text != null) node.textContent = text;
    if (style) node.className = style;
    return node;
  }
  function mapNode(tag, args, content) {
    const n = document.createElementNS("http://www.w3.org/2000/svg",tag);
    for (const [k,v] of Object.entries(args)) n.setAttribute(k,String(v));
    if (content != null) n.textContent=content;
    return n;
  }
  function link(href, label, style="") {
    const a=make("a",label,style);
    a.href=href;
    return a;
  }
  function action(label, run, style) {
    const b=make("button",label,style);
    b.type="button";
    b.addEventListener("click",run);
    return b;
  }
  function row(tag, style, ...children) {
    const n=make(tag,null,style);
    n.append(...children);
    return n;
  }
  function select(node, choices, selected) {
    node.replaceChildren(...choices.map(([value,text]) => new Option(text,value)));
    if (selected != null) node.value=String(selected);
  }
  function table(headings, lines, caption, cls="") {
    const t=make("table",null,cls);
    if (caption) t.append(make("caption",caption));
    const head=t.createTHead().insertRow();
    for (const v of headings) {
      const h=make("th",v);
      h.scope="col";
      head.append(h);
    }
    const body=t.createTBody();
    for (const values of lines) {
      const r=body.insertRow();
      for (const v of values) {
        const cell=r.insertCell();
        cell.append(v == null || v === "" ? "—" : v);
      }
    }
    const wrapper=row("div","tableframe",t);
    wrapper.tabIndex=0;
    if (caption) wrapper.setAttribute("aria-label",caption);
    return wrapper;
  }
  function facts(items) {
    const dl=make("dl",null,"facts");
    for (const [k,v] of items) {
      const dd=make("dd");
      dd.append(v == null || v === "" ? "—" : v);
      dl.append(make("dt",k),dd);
    }
    return dl;
  }
  const numeric=new Map();
  function fmt(value, places=0) {
    if (!Number.isFinite(value)) return "—";
    if (!numeric.has(places)) numeric.set(places,new Intl.NumberFormat("en-US",
      {minimumFractionDigits:places, maximumFractionDigits:places}));
    return numeric.get(places).format(value);
  }
  function coordinates(point) {
    return point ? point[1].toFixed(6)+"°, "+point[0].toFixed(6)+"°" : "No point";
  }
  function locationKey() {
    try { return decodeURIComponent(location.hash.slice(1)); }
    catch { return "unreadable locator"; }
  }
  function setKey(key) {
    if (key===locationKey()) return;
    history.replaceState(null,"","#"+encodeURIComponent(key));
  }
  function fail(e) {
    const dest=el("error");
    dest.hidden=false;
    dest.textContent="FWASTE-REF-531 · "+(e?.message || "The study could not be read")+
      ". Verify the edition and reopen the local atlas.";
    el("studyBody").hidden=true;
  }
  window.addEventListener("error",e=>fail(e.error));
  window.addEventListener("unhandledrejection",e=>fail(e.reason));
  function open() {
    let db;
    try { db=JSON.parse(el("study").textContent); }
    catch { throw new Error("Cannot read the embedded study"); }
    el("study").remove();
    const parent=location.pathname.split("/").slice(0,-1);
    const live=parent.slice(-3).join("/")==="data/atlas/current";
    const staged=!live && parent.at(-1)==="current";
    const status=el("edition");
    status.textContent=live ? "CURRENT" : staged ? "CANDIDATE" : "SNAPSHOT";
    if (staged) el("archived").textContent="Staged copy. Use data/atlas/current/index.html for the installed edition.";
    if (!live) el("archived").hidden=false;
    el("pin").textContent=db.known_from.slice(0,10)+" · "+db.pin.slice(0,12);
    el("proof").textContent=JSON.stringify({study:db.pin,known_from:db.known_from},null,2);
    return db;
  }
  function terms(text) { return text.toLocaleLowerCase("en-US").split(/\s+/u).filter(Boolean); }
  function scrollToResult(id) {
    if (matchMedia("(max-width: 850px)").matches) el(id).scrollIntoView({block:"start"});
  }
  function pager(rowContent, choose) {
    const size=24;
    let rows=[], offset=0, selected=null;
    function draw() {
      el("prev").disabled=offset===0;
      el("next").disabled=offset+size>=rows.length;
      el("count").textContent=rows.length ?
        fmt(offset+1)+"–"+fmt(Math.min(offset+size,rows.length))+" of "+fmt(rows.length) : "0 matches";
      const page=rows.slice(offset,offset+size).map(key=>{
        const b=action("",()=>choose(key));
        b.dataset.key=key;
        b.setAttribute("aria-current",String(key===selected));
        b.append(...rowContent(key));
        return b;
      });
      el("list").replaceChildren(...page);
      const focus=page.find(b=>b.dataset.key===selected);
      el("list").scrollTop=focus?focus.offsetTop-page[0].offsetTop:0;
    }
    el("prev").onclick=()=>{offset=Math.max(0,offset-size);draw();};
    el("next").onclick=()=>{if (offset+size<rows.length) offset+=size;draw();};
    return {
      show(keys,key) {
        rows=keys;
        selected=key;
        offset=Math.max(0,Math.floor(rows.indexOf(key)/size)*size);
        draw();
      },
      mark(key) {
        selected=key;
        for (const b of el("list").children) b.setAttribute("aria-current",String(b.dataset.key===key));
      }
    };
  }
  return {el,make,mapNode,link,action,row,select,table,facts,fmt,coordinates,locationKey,setKey,
    fail,open,terms,scrollToResult,pager};
})();
