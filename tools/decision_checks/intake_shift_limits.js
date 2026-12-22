/* Distinguish a schedule's backlog from a limit that survives another booking order. */
const ShiftLimits=(()=>{
  "use strict";
  const {el,make,fmt,table,row}=Atlas;
  const {bar,stats,display,label}=FieldReview;
  const initial=i=>i?"B":"A";
  function headline(db,z,b){
    const {origins,interruption:c,lanes,summary:s,settings:p}=b;
    const name=k=>display(k,db.sites);
    el("shiftTitle").textContent=origins.map(name).join(" + ");
    el("shiftAssumptions").textContent="Simulation · "+c.days+" days · "+p.trucks+" trucks per origin · "+
      p.payload_t+" t · "+p.hours+" h · "+s.open_days+" shifts"+(b.hold?" · keep "+b.hold:"")+
      (b.closed?" · "+name(b.closed)+" shut day "+b.lost_day:"");
    el("moved").textContent=fmt(s.delivered_kg)+" kg delivered";
    const status=!s.assigned_kg?"No trips to schedule. ":s.pending_kg?
      fmt(s.pending_kg)+" kg still waiting at the end. ":"All assigned work finished. ";
    el("truckHeadline").textContent=fmt(s.assigned_kg)+" kg assigned. "+status+
      fmt(s.allocation_gap_kg)+" kg lacked an assignment. "+fmt(s.total_gap_kg)+" kg unserved overall."+
      (b.response==="cancel"?" Cancelled "+fmt(s.cancelled_trips)+" trips carrying "+fmt(s.cancelled_kg)+" kg in the original schedule. All other bookings kept.":
       b.closed?" Rebooked around the closure.":"");
    const limits=z.tests[c.mode];
    el("shiftParts").replaceChildren(...origins.map((k,i)=>{
      const total=limits.demand_kg[i],covered=limits.quota_kg[i];
      const done=lanes.filter(r=>r.origin===i).reduce((n,r)=>n+r.delivered_kg,0);
      return bar(initial(i)+" · "+name(k),[[done/total,"cedar"],[(covered-done)/total,"bronze"],
        [(total-covered)/total,"hatched"]],fmt(done)+" / "+fmt(total)+" kg delivered");
    }));
    const rule=IntakeHistory.names[c.mode];
    const priority=origins.length===2?" · "+({first:"A first",second:"B first",proportional:"demand shares"})[c.priority]:"";
    el("fixedPlan").textContent="Fixed assignment · "+c.loss+"% lost · "+c.radius+" km · +"+c.surge+"% · "+
      rule+priority+(b.withheld.length?" · withheld "+b.withheld.map(name).join(", "):"")+
      ". Changing the interruption resets truck assumptions. Vehicle settings never change the assigned routes.";
  }
  function evidence(db,book){
    const {bounds:b,summary:s,lanes,settings:p}=book;
    const name=k=>display(k,db.sites);
    el("truckBounds").replaceChildren(stats(
      ["Waiting at the end",fmt(s.pending_kg),"assigned kg"],
      ["At least",fmt(s.unavoidable_kg),"kg cannot finish in time",s.unavoidable_kg>0],
      ["Still unexplained",fmt(s.pending_kg-s.unavoidable_kg),"kg above that minimum"],
      ["Trips",fmt(s.trips),fmt(s.partial)+" partial loads"],
      ["Driving",fmt(s.drive_m/1000,3),"km including empty returns"],
      ["Gate waiting",fmt(s.gate_wait_min),"minutes across all trucks"]));
    const conclusion=!s.assigned_kg?"There was no route to schedule.":
      !s.pending_kg?"These trips carry every assigned kg. Any original intake gap remains.":
      s.unavoidable_kg?"Even perfect ordering cannot finish all assigned work. A different order may change how much waits.":
      "This schedule leaves material waiting. These limits alone cannot say whether another order could finish.";
    el("boundStory").replaceChildren(make("p",conclusion),make("p",
      "For "+fmt(s.assigned_kg)+" kg over "+s.open_days+" shifts, the fastest journeys and loading positions allow at most "+
      fmt(b.fleet_kg)+" kg. The gates allow up to "+fmt(b.gate_kg)+" kg. Checking the smaller fleet or route limit at each origin gives "+
      fmt(b.mixed_kg)+" kg. The lowest ceiling is "+fmt(b.upper_kg)+" kg.","note"));
    const fleet=b.origins.map((r,i)=>[initial(i),fmt(r.at_least_trucks),fmt(r.at_least_loaders),fmt(r.work_min),
      fmt(r.upper_kg),fmt(b.separate_gates_kg[i])]);
    const gates=Object.entries(b.receivers).map(([k,g])=>[name(k),g.at_least_bays??"No slot",g.open_shifts,
      fmt(g.slots_per_bay),fmt(g.assigned_kg),fmt(g.upper_kg)]);
    el("sourceLimits").replaceChildren(make("h3","Minimum equipment at each origin"),
      table(["From","Trucks","Loaders","Truck min","Fleet kg","Route kg"],fleet,"At least "+fmt(b.minimum_trips)+
        " trips for all assignments · "+p.payload_t+" t payload"),
      make("p","Truck and loader counts are necessary for all assigned work under pooled hours. Route kg gives each origin the entire gate to itself.","note"));
    el("gateLimits").replaceChildren(make("h3","Minimum bays at each receiver"),gates.length?
      table(["Gate","Bays","Days","Slots per bay","Assigned kg","Ceiling kg"],gates,
        p.bays+" assumed per gate · "+p.unload_min+" minutes each"):
      make("p","No gate received an assignment."),
      make("p","Slots use the widest window. Extra bays cannot fix an impossible return or material arriving after the last shift.","note"));
    const cuts=[];
    for(const [k,g] of Object.entries(b.receivers)){
      const add=(who,slots,value)=>cuts.push([name(k),who,slots,value.after_day,
        fmt(value.upper_kg-value.later_slots_kg),fmt(value.later_slots_kg),fmt(value.upper_kg)]);
      add("Shared",Math.max(...g.separate.map(r=>r.daily_slots)),g.shared);
      for(const route of g.separate)add(initial(route.origin),route.daily_slots,route);
    }
    const caption="Maximum kg at each midnight cutoff · take the smaller of shared and summed individual limits";
    const lines=lanes.map(r=>[initial(r.origin),name(r.receiver),fmt(r.metres),fmt(r.one_way_m),r.drive_min,
      fmt(r.minimum_trips),fmt(r.assigned_kg),fmt(r.delivered_kg)]);
    el("cutoffs").replaceChildren(...(lines.length?[row("div","stack",
      table(["Gate","From","Slots / bay / day","After day","Released kg","Future kg","Ceiling kg"],cuts,caption),
      table(["Origin","Gate","Point m","Scaled m","Drive min","Min trips","Assigned kg","Moved kg"],lines,
        "Every route · driving time and distance are one way"),
      label("Total truck time in use",fmt(s.vehicle_min)+" minutes"))]:[]));
  }
  function holding(db,b,select){
    const jump=v=>v===null?"Within limit":Atlas.action("Day "+v,()=>select(v));
    const tests=[],lines=[];
    el("yardSummary").replaceChildren(...b.holding.map((h,i)=>{
      const name=initial(i)+" · "+display(b.origins[i],db.sites);
      const peak=h.peak,all=h.peak_with_unassigned;
      for(const r of h.limits)tests.push([initial(i),r.days,fmt(r.kg),jump(r.first_over),r.days_over]);
      for(const r of h.days)lines.push([jump(r.day),initial(i),fmt(r.before_kg),fmt(r.after_kg),
        r.oldest_day?"Day "+r.oldest_day:"—",fmt(r.unassigned_to_date_kg),fmt(r.combined_before_kg)]);
      return row("article","inset",make("h3",name),
        label("Peak at open",fmt(peak.before_kg)+" kg · day "+peak.day),
        label("If unassigned waste also stays",fmt(all.combined_before_kg)+" kg · day "+all.day),
        label("Nights between shifts and days off",fmt(h.kg_nights)+" kg-nights"));
    }));
    el("yardLimits").replaceChildren(table(["Origin","Days of intake","Limit kg","First day over","Days over"],
      tests,"Assigned kg on hand before loading · select a date to inspect the day"));
    el("yardDays").replaceChildren(table(["Day","Origin","Before kg","After kg","Oldest after","Unassigned kg","Combined before kg"],
      lines,"Each overnight kg counts once per night before the last day. Oldest after is the first release still waiting."));
  }
  return {headline,evidence,holding};
})();
