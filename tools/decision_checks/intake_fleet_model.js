/* A finite comparison frame. Reuse the default interruption and keep each origin's delivered kg. */
const FleetModel=(()=>{
  "use strict";
  const {guard}=FieldReview;
  const variants=["base","fresh","protected"];
  function cases(db){
    const tests=[];
    for(const a of Object.keys(db.neighbors).sort()){
      tests.push([a]);
      for(const [d,b] of db.neighbors[a])if(a<b && d<=1000*db.pair_radius_km)tests.push([a,b]);
    }
    return tests;
  }
  function compare(db,plan){
    const request=plan.tests[plan.settings.mode];
    const runs={origins:plan.origins,demand_kg:request.cuts_kg.demand,assigned_kg:request.moved_kg};
    for(const k of variants){
      const {trucks,hold}=db.fleet_variants[k];
      const book=ShiftModel.schedule(db,plan,{trucks},1,null,null,hold);
      const result={by_origin_kg:[0,0]};
      for(const r of book.lanes)result.by_origin_kg[r.origin]+=r.delivered_kg;
      for(const field of ["delivered_kg","pending_kg","total_gap_kg","unavoidable_kg","trips","gate_wait_min",
        "vehicle_min","drive_m"]) result[field]=book.summary[field];
      guard(result.by_origin_kg[0]+result.by_origin_kg[1]===result.delivered_kg,"Incomplete delivery comparison");
      runs[k]=result;
    }
    const baseline=runs.base.by_origin_kg;
    guard(baseline.every((v,i)=>runs.protected.by_origin_kg[i]>=v),"Lost protected deliveries");
    runs.loss_kg=Math.max(0,...baseline.map((v,i)=>v-runs.fresh.by_origin_kg[i]));
    return runs;
  }
  const delta=r=>r.protected.delivered_kg-r.fresh.delivered_kg;
  function totals(rows){
    const count=fn=>rows.filter(fn).length;
    const out={cases:rows.length,some_assigned:count(r=>r.assigned_kg>0),
      all_assigned:count(r=>r.assigned_kg===r.demand_kg),
      loses_service:count(r=>r.loss_kg>0),
      loses_despite_gain:count(r=>r.loss_kg>0 && r.fresh.delivered_kg>r.base.delivered_kg),
      protect_more:count(r=>delta(r)>0),protect_less:count(r=>delta(r)<0),protect_tie:count(r=>!delta(r))};
    for(const k of variants){
      out[k]={all_displaced:count(r=>r[k].total_gap_kg===0),
        all_assigned_positive:count(r=>r.assigned_kg>0 && r[k].pending_kg===0),
        provable_shortfall:count(r=>r[k].unavoidable_kg>0),
        unsettled:count(r=>r[k].pending_kg>0 && r[k].unavoidable_kg===0),
        better:count(r=>r[k].delivered_kg>r.base.delivered_kg),
        worse:count(r=>r[k].delivered_kg<r.base.delivered_kg)};
    }
    return out;
  }
  function summarize(db,rows){
    const singles=totals(rows.filter(r=>r.origins.length===1)),pairs=totals(rows.filter(r=>r.origins.length===2));
    guard(pairs.cases===db.summary.pairs && singles.cases===db.summary.status.active,"Incomplete national case set");
    return {rows,totals:{singles,pairs},scenarios:db.fleet_variants,interruption:db.defaults,
      fleet:db.shift_rules.defaults,...ShiftModel.claims};
  }
  return {cases,compare,variants,summarize,delta};
})();
