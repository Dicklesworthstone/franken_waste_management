/* Three independent water balances, one event clock. No wall time or future stocks enter a decision. */
const Fleet = (() => {
  "use strict";
  const check = (ok, message) => { if (!ok) throw new Error(message); };
  const sum = (items, key) => items.reduce((s, x) => s+x[key], 0);

  function parameters(rules, changes) {
    check(changes && typeof changes === "object" && !Array.isArray(changes)
      && Object.keys(changes).every(k => Object.hasOwn(rules.defaults,k)), "Unknown dispatch setting");
    const p = {...rules.defaults,...changes};
    for (const [name,values] of Object.entries(rules.options)) {
      check(values.includes(p[name]),"Invalid choice for "+name);
    }
    for (const [name,[low,high]] of Object.entries(rules.bounds)) {
      const n = p[name];
      check(Number.isInteger(n) && low <= n && n <= high, "Outside the range for "+name);
    }
    check(typeof p.thermal === "boolean", "Select a precipitation treatment");
    return p;
  }

  function prepare(db, key, year, changes={}) {
    const group = db.groups[key], rules = db.rules, p = parameters(rules,changes);
    check(Object.hasOwn(db.groups,key) && db.years.includes(year), "Choose a complete group and year");
    const weather = [], days = year === "2024" ? 366 : 365;
    const depth = new Int32Array(days);
    const inputs = group.members.map((id,i) => {
      const row = db.records[id], choices = row.rain[year];
      const station = p.gauge === "common" ? row.common : choices[Number(p.gauge === "second")]?.[0];
      const gauge = choices.find(([k]) => k === station);
      check(gauge,"This group lacks a requested gauge. Choose nearest gauges.");
      const thermometer = p.thermal ? row.temp[year] : null;
      check(!p.thermal || thermometer, "Missing temperature pair. Select liquid only.");
      const climate = Storm.climate(db.stations,station,thermometer?.[0],year);
      weather.push(climate);
      climate.rain.forEach((v,d) => { depth[d] += Math.round(v*10); });
      const radial_m = group.radial_m[i], road_m = rules.spur_m + Math.ceil(radial_m*p.detour/100);
      return {id,station,gauge_m:gauge[1],thermometer,cell:row.cell,radial_m,road_m,
        drive_min:Math.ceil(60*road_m/(p.speed*1000))};
    });
    check(p.start < days && p.start+p.days <= days, "Outage crosses the end of the year");
    let wettest = 0, best = -1;
    for (let i=0; i<=days-Math.max(3,p.days); i++) {
      const amount = depth[i]+depth[i+1]+depth[i+2];
      if (amount > best) { best=amount; wettest=i; }
    }
    if (p.start === -1) p.start = wettest;
    const physics = {coefficients:db.response.coefficients, cover:rules.cover, assumptions:rules.assumptions};
    return {anchor:key,year,inputs,weather,rules,physics,days,settings:p,wettest};
  }

  function schedule(pool, now, drive, p, rules) {
    if (pool.closed || !pool.trucks.length) return "closed";
    const pickup = Math.ceil((now+drive+rules.loading_min)/60)*60;
    const gate = pickup+drive, close = 60*(rules.open+p.shift);
    if (gate+p.unload > close) return "shift";
    if (pool.used >= p.loads) return "quota";
    const release = rules.open+Math.ceil(p.shift*2/3);
    if (p.booking==="reserve" && now<60*release && pool.used>=p.loads-Math.floor(p.loads/3)) return "protected";
    let unload = Infinity, bay;
    // Search each bay independently. A later dispatch can fit before a previously booked arrival.
    pool.bays.forEach((reservations, index) => {
      let at=gate;
      for (const other of reservations) {
        if (at+p.unload <= other.unload) break;
        if (at < other.finish) at=other.finish;
      }
      if (at < unload) { unload=at; bay=index; }
    });
    const finish = unload+p.unload;
    if (finish > close) return "bay";
    const truck = pool.trucks.findIndex(free => free <= now);
    if (truck < 0) return "busy";
    const arrive = pickup-rules.loading_min;
    const job = {booked:now,truck,bay,depart:arrive-drive,arrive,pickup,gate,unload,finish};
    pool.trucks[truck] = finish;
    pool.bays[bay].push(job);
    pool.bays[bay].sort((a,b) => a.unload-b.unload);
    pool.used++;
    return job;
  }

  function order(policy, a, b) {
    const age = a.since-b.since, urgent = b.litres-a.litres;
    const tie = Number(a.id>b.id)-Number(a.id<b.id);
    if (policy === "nearest") return a.drive-b.drive || urgent || age || tie;
    if (policy === "oldest") return age || urgent || tie;
    return urgent || age || tie;
  }

  function season(source, p, trace=false, dedicated=false) {
    const {inputs,weather,physics,rules,days} = source;
    check(weather.length === inputs.length && (weather.every(c => c.hourly == null)
      || weather.every(c => c.hourly != null)), "Incomplete hourly fleet");
    const hours = new Set(Array.from({length:p.shift}, (_,i) => rules.open+i));
    const streams = inputs.map(({cell},i) =>
      Storm.sequence(weather[i],cell,{...p,trucks:0},physics,false,trace,null,hours));
    const states = streams.map(s => s.next().value), jobs = inputs.map(() => null);
    const since = inputs.map(() => null);
    const r = {road_m:0,driving_min:0,duty_min:0,queue_min:0,conflicts:0,peak_requests:0,partial:0,empty:0,
      eligible:0,trips:0,hauled:0,hauled_kg:0,waiting:inputs.map(() => 0),tickets:[],delays:[],
      delayed:Object.fromEntries(rules.waits.map(k => [k,0]))};
    for (let day=0; day<days; day++) {
      const down = day >= p.start && day < p.start+p.days;
      const n = p.fleet-Number(down && p.interruption==="truck");
      const pools = Array.from({length:dedicated?inputs.length:1}, () => ({
        closed:down && p.interruption==="yard", trucks:Array(n).fill(0),
        bays:Array.from({length:p.bays}, () => []), used:0
      }));
      for (const hour of hours) {
        const now=hour*60, requests=[];
        for (let i=0; i<inputs.length; i++) {
          const s = states[i], job = jobs[i], collect = job?.pickup === now;
          if (collect) {
            const cap = physics.assumptions.tanker;
            job.m3 = Math.min(cap,s.tank);
            job.kg = job.m3*s.density;
            r.hauled += job.m3;
            r.hauled_kg += job.kg;
            s.tank -= job.m3;
            if (job.m3 < cap-1e-9) r.partial++;
            if (job.m3 <= 1e-9) r.empty++;
            jobs[i] = null;
          }
          states[i] = streams[i].next(collect).value;
          if (jobs[i]) continue;
          if (s.tank <= 1e-9 || s.tank+1e-9 < p.tank*p.trigger/100) { since[i]=null; continue; }
          if (since[i] === null) since[i] = day*24+hour;
          requests.push({site:i, id:inputs[i].id, since:since[i], tank:s.tank, sump:s.sump,
            drive:inputs[i].drive_min, litres:Math.floor((s.tank+s.sump)*1000+.5)});
        }
        r.eligible += requests.length;
        if (requests.length > 1) r.conflicts++;
        r.peak_requests = Math.max(r.peak_requests, requests.length);
        requests.sort((a,b) => order(p.policy,a,b));
        for (const q of requests) {
          const {site,tank,sump} = q, pool = dedicated ? site : 0;
          const res = schedule(pools[pool],now,q.drive,p,rules);
          if (typeof res === "string") {
            r.delayed[res]++;
            r.waiting[site]++;
            if (trace) r.delays.push({day,at:now,site,reason:res,tank,sump});
            continue;
          }
          Object.assign(res,{day,pool,site,since:q.since,tank,sump});
          jobs[site] = res;
          since[site] = null;
          r.trips++;
          r.road_m += 2*inputs[site].road_m;
          r.driving_min += 2*q.drive;
          r.duty_min += res.finish-res.depart;
          r.queue_min += res.unload-res.gate;
          if (trace) r.tickets.push(res);
        }
      }
      check(jobs.every(j => !j), "Unfinished booking at shift close");
    }
    r.sites = states;
    for (const k of ["deficit","uncontained_kg","held","residual_kg","treated","treated_kg","service_usd",
      "input","input_kg","excluded","surface"]) r[k]=sum(states,k);
    check(r.trips===sum(states,"trips") && Math.abs(r.hauled-sum(states,"hauled"))<1e-7 &&
      Math.abs(r.hauled_kg-sum(states,"hauled_kg"))<1e-7 &&
      r.eligible===r.trips+r.waiting.reduce((a,b)=>a+b), "Inconsistent booking ledger");
    return r;
  }

  function variants(p,rules) {
    const options = {};
    for (const policy of rules.options.policy) {
      if (policy !== p.policy) options[policy]={...p,policy};
    }
    options.dedicated = p;
    options.no_haul = {...p,fleet:0,interruption:"none"};
    for (const [name,k] of [["extra_truck","fleet"],["extra_bay","bays"],["extra_slot","loads"]]) {
      if (p[k]<rules.bounds[k][1]) options[name]={...p,[k]:p[k]+1};
    }
    if (p.bays<rules.bounds.bays[1] && p.loads<rules.bounds.loads[1]) {
      options.both={...p,bays:p.bays+1,loads:p.loads+1};
    }
    if (p.loads>=3) {
      if (p.booking==="open") {
        options.reserve={...p,booking:"reserve"};
        if (p.fleet<rules.bounds.fleet[1]) options.protected_truck={...p,fleet:p.fleet+1,booking:"reserve"};
      } else options.open={...p,booking:"open"};
    }
    options.no_outage = {...p,interruption:"none",outage:"none"};
    return options;
  }

  function run(source, trace=true, compare=true) {
    const {anchor,year,inputs,settings,wettest,rules}=source;
    const operation = season(source,settings,trace), comparisons={};
    if (compare) for (const [label,trial] of Object.entries(variants(settings,rules))) {
      const {sites,tickets,delays,...result} = season(source,trial,false,label==="dedicated");
      comparisons[label]={...result, by_site:sites.map(s => s.deficit)};
    }
    return {anchor,year,inputs,settings,wettest,operation,comparisons};
  }
  return {parameters, prepare, season, run, variants};
})();
