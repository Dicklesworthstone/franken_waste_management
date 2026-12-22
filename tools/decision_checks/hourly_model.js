/* One set of daily depths, two distributions of input within each local standard day. */
const Hourly = (() => {
  "use strict";
  const check = (ok, why) => { if (!ok) throw new Error(why); };
  const litres = m3 => Math.floor(m3*1000+.5);
  const mm = n => n*.254;

  function climate(info, days) {
    check(info.status==="complete" && info.rows===days, "Missing station days");
    const depth = new Int32Array(days), hourly = new Float64Array(24*days);
    let last = -1, total = 0;
    for (const [i,n] of info.wet) {
      check(Number.isInteger(i) && i>last && i<hourly.length && Number.isInteger(n) && n>0 && n<9999,
        "Bad hourly reading");
      last = i;
      depth[Math.floor(i/24)] += n;
      total += n;
      hourly[i] = mm(n);
    }
    check(total===info.total, "Changed station total");
    return {depth, hourly, rain:Array.from(depth,mm), total:mm(total)};
  }

  function prepare(db, key, year, trucks, outage) {
    check(Object.hasOwn(db.groups,key) && db.support[year]?.[key]==="complete",
      "No complete hourly group on one standard clock");
    check([1,2].includes(trucks) && ["none","outlet"].includes(outage), "Invalid hourly controls");
    const {rules} = db, days = year==="2024"?366:365;
    const settings = Fleet.parameters(rules,{fleet:trucks,outage,days:4,thermal:false});
    const weather = [], depth = new Int32Array(days), group = db.groups[key];
    const inputs = group.members.map((id,i) => {
      const [station,gauge_m] = db.links[id][year].eligible[0], record = db.catalog[station];
      const info = record.years[year], c = climate(info,days);
      weather.push(c);
      c.depth.forEach((v,d) => { depth[d] += v; });
      const radial_m = group.radial_m[i], road_m = rules.spur_m + Math.ceil(radial_m*settings.detour/100);
      return {id,station,gauge_m,offset:record.offset,cell:db.records[id].cell,radial_m,road_m,
        drive_min:Math.ceil(60*road_m/(settings.speed*1000)),hundredths:info.total};
    });
    check(inputs.length===3 && new Set(inputs.map(s=>s.offset)).size===1,"Mixed standard clocks");
    let wettest = 0, best = -1;
    for (let i=0; i<days-2; i++) {
      const n = depth[i]+depth[i+1]+depth[i+2];
      if (n>best) { best=n; wettest=i; }
    }
    settings.start = Math.min(days-settings.days,wettest);
    const physics = {coefficients:db.response.coefficients,cover:rules.cover,assumptions:rules.assumptions};
    return {anchor:key, year, inputs, weather, rules, physics, days, settings, wettest};
  }

  function metrics(op) {
    const r = {deficit_l:litres(op.deficit), feasible:op.deficit<=1e-9, by_site_l:op.sites.map(s=>litres(s.deficit)),
      first:op.sites.map(s=>s.first), peak_sump:op.sites.map(s=>s.peak_sump),
      deferred:op.waiting.reduce((a,b)=>a+b,0)};
    for (const k of ["waiting","deficit","input","input_kg","hauled","treated","held","trips",
                     "queue_min","duty_min","conflicts","uncontained_kg","delayed"]) r[k] = op[k];
    return r;
  }

  function compare(source, trace=false) {
    const {anchor,year,inputs,settings,wettest} = source;
    const pair = {anchor,year,inputs,settings,wettest,change:{}};
    for (const label of ["uniform","measured"]) {
      const weather = source.weather.map(c => ({
        ...c,hourly:label==="uniform"?null:c.hourly,hourLog:trace?[]:null
      }));
      const op = Fleet.season({...source,weather},settings,trace);
      pair[label] = metrics(op);
      if (trace) Object.assign(pair[label],{operation:op,hours:weather.map(c=>c.hourLog)});
    }
    for (const field of ["input","input_kg"]) {
      const a = pair.uniform[field], b = pair.measured[field];
      check(Math.abs(a-b)<=Math.max(1e-7,Math.max(a,b)*1e-10),"Paired inputs changed");
    }
    for (const k of ["deficit_l","trips","deferred","queue_min","duty_min"]) {
      pair.change[k] = pair.measured[k]-pair.uniform[k];
    }
    return pair;
  }
  return {prepare, compare, climate, mm};
})();
