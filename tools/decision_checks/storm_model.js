/* Offline storm calculations. Inputs are daily depths, reported elevations and explicit screen assumptions.
   Water uses m³, tracer uses kg, residence times are hours. No model state depends on a render tick. */
const Storm = (() => {
  "use strict";
  const size = 65, spacing = 25, pixels = size * size;
  const ensure = (ok, why) => { if (!ok) throw new Error(why); };
  const bytes = s => Uint8Array.from(atob(s), c => c.charCodeAt(0));

  function signed(buf, length) {
    ensure(buf.byteLength === length * 2, "Unexpected series length");
    const view = new DataView(buf.buffer, buf.byteOffset, buf.byteLength);
    return Int16Array.from({length}, (_, i) => view.getInt16(2 * i, true));
  }

  async function heights(grid) {
    const body = new Blob([bytes(grid.z)]).stream().pipeThrough(new DecompressionStream("deflate"));
    const dm = signed(new Uint8Array(await new Response(body).arrayBuffer()), pixels);
    ensure(!dm.includes(-32768), "Incomplete terrain");
    return Int32Array.from(dm, v => v + grid.low_dm);
  }

  function climate(stations, station, thermometer, year) {
    const days = year === "2024" ? 366 : 365;
    const rain = Array.from(signed(bytes(stations[station].years[year].rain), days), value => {
      ensure(value === -2 || value >= 0, "Incomplete gauge year");
      return Math.max(0, value) / 10;
    });
    let temperature = null;
    if (thermometer) {
      const t = stations[thermometer].years[year];
      const low = signed(bytes(t.minimum), days), high = signed(bytes(t.maximum), days);
      temperature = Array.from(low, (v, i) => {
        ensure(v > -32768 && v <= high[i], "Incomplete extrema");
        return (v + high[i]) / 20;
      });
    }
    const tenths = rain.map(v => Math.round(10 * v));
    let best = -1, wet = 0;
    for (let i = 0; i < days - 2; i++) {
      const amount = tenths[i] + tenths[i+1] + tenths[i+2];
      if (amount > best) { best = amount; wet = i; }
    }
    return {station, thermometer, rain, temperature, wet, total:tenths.reduce((s,v) => s+v, 0)/10};
  }

  // Independent construction of a reverse adjacency list. Equal slopes retain the first direction.
  function slopes(z) {
    ensure(z.length === pixels && !z.includes(-32768), "Invalid elevations");
    const below = new Int32Array(pixels).fill(-1);
    const parents = Array.from({length:pixels}, () => []);
    for (let y = 1; y < size-1; y++) {
      for (let x = 1; x < size-1; x++) {
        const i = y*size + x;
        let best = 0;
        for (const dx of [-1,0,1]) for (const dy of [-1,0,1]) {
          const j = i + dx + size*dy, fall = z[i] - z[j];
          if (fall <= 0) continue;
          const slope = (fall * fall)/(dx*dx + dy*dy);
          if (slope > best) { best = slope; below[i] = j; }
        }
        if (below[i] >= 0) parents[below[i]].push(i);
      }
    }
    return {z, below, parents};
  }

  function catchment(field, p) {
    const cx = 32 + p.east, cy = 32 - p.north, half = p.half;
    function collect(x, y) {
      const cell = [], upstream = [];
      const mask = new Uint8Array(pixels);
      for (let j = y-half; j <= y+half; j++) for (let i = x-half; i <= x+half; i++) {
        cell.push(j*size+i);
        mask[j*size+i] = 1;
      }
      const queue = cell.slice();
      while (queue.length) {
        for (const id of field.parents[queue.pop()]) {
          if (mask[id]) continue;
          mask[id] = 2;
          upstream.push(id);
          queue.push(id);
        }
      }
      return {cell, upstream, mask};
    }
    const region = collect(cx,cy), area = spacing**2;
    const offsets = [[0,0],[-4,0],[4,0],[0,-4],[0,4]];
    const offsets_m2 = offsets.map(([x,y], i) =>
      (i ? collect(cx+x,cy+y) : region).upstream.length * area);
    return {...region, cx, cy, cell_m2:area*region.cell.length, upslope_m2:offsets_m2[0],
      center_dm:field.z[cy*size+cx], offsets_m2, interior_stops:region.cell.filter(i=>field.below[i]<0).length};
  }

  function solve(climate, site, p, physics, even=false, detail=false, drain=null) {
    return sequence(climate,site,p,physics,even,detail,drain).next().value;
  }

  // A shared schedule resumes every cell on the same clock, after treatment and before pickup.
  function* sequence(climate, site, p, physics, even=false, detail=false, drain=null, appointments=null) {
    ensure(!appointments || (!p.trucks && !["haul","all"].includes(p.outage)), "Conflicting truck policies");
    const {rain, temperature, wet, total, hourly, hourLog} = climate;
    if (hourly != null) {
      ensure(!even && !p.thermal && p.start >= 0 && hourly.length === rain.length*24,
        "Hourly rain needs complete liquid days and a fixed calendar");
      for (let day=0; day<rain.length; day++) {
        let sum = 0;
        for (let h=0; h<24; h++) {
          const x = hourly[24*day+h];
          ensure(Number.isFinite(x) && x >= 0, "Missing hourly amount");
          sum += x;
        }
        ensure(Math.abs(sum-rain[day]) < 1e-9, "Hourly depths disagree with daily total");
      }
    }
    const start = p.start < 0 ? wet : p.start;
    const {coefficients:[[a,b],[c,d]], assumptions:A} = physics;
    const fraction = physics.cover[p.cover];
    ensure(start < rain.length && (!p.thermal || temperature) && fraction > 0, "Unavailable forcing");
    const area = site.cell_m2 / 1000, upstream = site.upslope_m2 / 1000;
    const capture = A.runoff * (1 - p.divert / 100);
    const r = {days:rain.length, start, rain:total, runon:0, input:0, excluded:0, held:0, snow_m3:0,
      surface:0, fast:0, slow:0, peak:0, peak_day:null, peak_sump:0, sump:0, tank:0, pumped:0,
      treated:0, hauled:0, deficit:0, first:null, blocked_hours:0, limited_hours:0, trips:0, service_usd:0,
      input_kg:0, treated_kg:0, hauled_kg:0, residual_kg:0, uncontained_kg:0, error_m3:0, error_kg:0, rows:[]};
    let snow = 0, kgSump = 0, kgTank = 0;
    for (let day = 0; day < rain.length; day++) {
      const amount = even ? total/rain.length : rain[day];
      const solid = p.thermal ? amount*Math.min(1, Math.max(0,(2-temperature[day])/3)) : 0;
      const melt = p.thermal ? Math.min(snow+solid, A.melt*Math.max(0,temperature[day])) : 0;
      snow += solid;
      snow -= melt;
      const liquid = amount - solid + melt;
      const contact = upstream * liquid * capture, perHour = (area*liquid + contact)/24;
      let bypass = perHour*(1-fraction), infiltrating = perHour*fraction;
      const outage = day >= start && day < start+p.days ? p.outage : "none";
      const cut = service => outage === service || outage === "all";
      let inlet = 0, load = 0, high = 0, sumpHigh = 0;
      const oldTankers = r.hauled, oldTreated = r.treated, oldLoss = r.deficit;
      r.runon += contact;
      r.excluded += upstream*liquid - contact;
      r.input += amount*(area+upstream) + p.moisture;
      for (let hour = 0; hour < 24; hour++) {
        if (hourly != null) {
          const depth = hourly[day*24+hour];
          const waterIn = depth*site.cell_m2/1000 + depth*site.upslope_m2/1000*capture;
          bypass = waterIn*(1-fraction);
          infiltrating = waterIn*fraction;
        }
        const rapid = a*r.fast + b*bypass, column = c*r.slow + d*infiltrating;
        r.surface += r.fast+bypass-rapid;
        const arriving = r.slow+infiltrating-column, resident = p.moisture/24;
        r.fast = rapid;
        r.slow = column;
        let water=arriving+resident, kg=(arriving*A.fresh + resident*A.resident)/1000;
        const pumpSpace=cut("pump")?0:Math.min(p.pump/24,Math.max(0,p.tank-r.tank));
        let overflow=0, excessKg=0;
        if (drain) {
          const room=Math.max(0,p.sump-r.sump)+pumpSpace;
          const transfer=drain.dispatch(water,kg,room);
          water=transfer.delivery;
          kg=transfer.leaving;
          overflow=transfer.outside;
          excessKg=transfer.excess;
        }
        inlet += water;
        r.sump += water;
        kgSump += kg;
        r.input_kg += (infiltrating*A.fresh + resident*A.resident)/1000;

        const mix = r.sump > 0 ? kgSump/r.sump : 0;
        const pump = Math.min(r.sump,pumpSpace);
        if (drain) ensure(r.sump-pump-p.sump<=1e-9,"Inconsistent sump headroom");
        const excess = drain?0:Math.max(0,r.sump-pump-p.sump);
        if (excess+overflow > 1e-9 && r.first === null) r.first = 24*day+hour;
        r.deficit += excess+overflow;
        r.uncontained_kg += excess*mix+excessKg;
        r.sump = Math.max(0, r.sump-pump-excess);
        kgSump = r.sump*mix;
        r.tank += pump;
        kgTank += pump*mix;
        r.pumped += pump;
        high = Math.max(high,r.tank);
        sumpHigh = Math.max(sumpHigh,r.sump);

        const density = r.tank > 0 ? kgTank/r.tank : 0;
        const available = cut("outlet") ? 0 : Math.min(r.tank,p.outlet/24);
        let removed = available;
        if (1000*density > p.concentration + 1e-10) {
          if (available > 0) r.blocked_hours++;
          removed = 0;
        } else if (density > 0) {
          removed = Math.min(available,Math.max(0,p.load-load)/density);
          if (available-removed > 1e-9) r.limited_hours++;
        }
        r.tank -= removed;
        r.treated += removed;
        load += removed*density;
        r.treated_kg += removed*density;
        let collect = false;
        if (!appointments) {
          const dispatch = hour >= 7 && hour < 7+2*p.trucks && hour%2 === 1;
          collect = !cut("haul") && dispatch && r.tank > 1e-9 && r.tank + 1e-9 >= p.tank*p.trigger/100;
        } else if (appointments.has(hour+1)) {
          collect = yield {tank:r.tank,sump:r.sump,density};
          ensure(typeof collect === "boolean", "Missing fleet decision");
        }
        const truck = collect ? Math.min(A.tanker,r.tank) : 0;
        if (collect) {
          r.hauled += truck;
          r.tank -= truck;
          r.hauled_kg += density*truck;
          r.trips++;
        }
        kgTank = r.tank*density;
        if (hourLog) hourLog.push({inlet:water,tank:r.tank,sump:r.sump,deficit:excess+overflow,
          hauled:truck,treated:removed,pumped:pump});
        ensure(r.sump >= 0 && r.tank >= 0 && r.tank <= p.tank + 1e-9 &&
          r.sump <= p.sump + 1e-9 && load <= p.load+1e-9, "Invalid hourly stock");
      }
      if (high > r.peak) { r.peak = high; r.peak_day = day; }
      r.peak_sump = Math.max(r.peak_sump,sumpHigh);
      r.snow_m3 = snow*(area+upstream);
      r.held = r.snow_m3+r.fast+r.slow+r.sump+r.tank;
      r.residual_kg = r.slow*A.fresh/1000 + kgTank + kgSump;
      if (drain) {
        r.held+=drain.stats.held;
        r.residual_kg+=drain.stats.kg;
      }
      r.error_m3 = Math.max(r.error_m3, Math.abs(r.input-r.held-r.excluded-r.surface-r.treated-r.hauled-r.deficit));
      r.error_kg = Math.max(r.error_kg, Math.abs(r.input_kg-r.residual_kg-r.treated_kg-r.hauled_kg-r.uncontained_kg));
      ensure(r.error_m3 < 1e-6+r.input*1e-10 && r.error_kg < 1e-8+r.input_kg*1e-10,
        "The tracer or water balance failed");
      if (detail) r.rows.push({day,rain:amount,snow,melt,contact,inlet,tank:r.tank,sump:r.sump,peak:high,
        peak_sump:sumpHigh,treated:r.treated-oldTreated,hauled:r.hauled-oldTankers,deficit:r.deficit-oldLoss,
        outage,concentration:r.tank > 1e-9 ? kgTank*1000/r.tank : null,load});
    }
    r.service_usd = r.treated*A.treatment_usd_m3 + r.trips*A.trip_usd;
    return r;
  }
  function reference(db) {
    // Both the controls and the offline replay use this loader. Only full grids can enter the model.
    const cache = new Map();
    async function terrain(key) {
      const r = db.records[key];
      ensure(r?.full && r.grid != null, "Incomplete terrain");
      if (!cache.has(key)) {
        if (cache.size >= 5) cache.delete(cache.keys().next().value);
        const grid = (r.source === "echo" ? db.patches : db.base)[r.grid];
        cache.set(key,heights(grid).then(z=>({grid,field:slopes(z)})));
      }
      return cache.get(key);
    }
    function weather(key, year, thermal, choice) {
      const r=db.records[key], gauges=r.rain[year], temperature=r.temp[year];
      ensure(gauges?.length && (!thermal || temperature),"Unavailable weather year");
      const station=choice || gauges[0][0];
      ensure(gauges.some(pair=>pair[0]===station),"Unavailable gauge");
      return climate(db.stations,station,thermal ? temperature[0] : null,year);
    }
    function supported(thermal) {
      return Object.entries(db.records).flatMap(([k,r])=>r.full ?
        Object.keys(thermal ? r.temp : r.rain).map(y=>[k,y]) : []);
    }
    async function replay(pairs,thermal) {
      const settings={...db.defaults, thermal}, result=[];
      for (const [key,year,station,start] of pairs) {
        const {field}=await terrain(key);
        const site=catchment(field,settings), series=weather(key,year,thermal,station);
        const r=solve(series,site,start==null?settings:{...settings,start},db.physics);
        result.push([key,year,series.station,site.offsets_m2,r]);
      }
      return result;
    }
    async function drainage(key,year,station,p,geometry,k,detail) {
      const {field}=await terrain(key);
      const site=catchment(field,p), series=weather(key,year,p.thermal,station);
      return Drainage.family(series,site,p,db.physics,geometry,k,detail);
    }
    return Object.freeze({pin:db.pin,terrain,weather,supported,replay,drainage});
  }
  return {heights, climate, slopes, catchment, solve, sequence, reference, size, spacing};
})();
