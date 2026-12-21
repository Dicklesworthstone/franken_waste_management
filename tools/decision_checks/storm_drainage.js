/* A separate conditional storage calculation. No geometry or drain is inferred from the reported coordinate. */
const Drainage = (() => {
  "use strict";
  function ensure(valid) {
    if (!valid) throw new Error("Drainage response outside the model");
  }

  function layer(area, k, g, {mark,peak_bins_per_m:bins}, detail) {
    const slope=g.grade/100, c=Math.cos(Math.atan(slope));
    const scale=area*(g.pores/100)*.5/c;
    const ratio=c/g.length;
    const u=area*k*slope*ratio/scale, v=area*k*(ratio/scale)**2;
    const capacity=scale*g.thickness/100;
    ensure(Number.isFinite(k)&&k>0&&area>0&&scale>0&&capacity>0);
    const stats={k,geometry:g,capacity,held:0,kg:0,inflow:0,delivery:0,outside:0,outside_kg:0,
      first_excess:null,constrained:0,max_height:0,peak_hour:null,first_mark:null,hours_at_mark:0,longest:0,
      max_inflow:0,steady_flux:0,at_mean:0,residual_m3:0,residual_kg:0};
    let tick=0, streak=0;
    const hours=detail?[]:null;
    function dispatch(water,kg,room) {
      const initial=stats.held, rate=water/3600;
      // Closed form of V' = rate - uV - vV² using a hyperbolic tangent. Flat-bed recession has d=0.
      const d=Math.sqrt(u*u+4*v*rate), z=d>0?Math.tanh(d*1800)/d:1800;
      const wanted=(initial*Math.max(0,1-u*z)+2*rate*z)/(1+(u+2*v*initial)*z);
      const start=initial+water, mass=kg+stats.kg, density=start>0?mass/start:0;
      ensure(wanted>=0&&wanted<=start+1e-8&&room>=0);
      const free=Math.max(0,start-wanted), delivery=Math.min(room,free);
      const retained=Math.min(capacity,start-delivery);
      const outside=start-delivery-retained;
      const leaving=density*delivery, excess=density*outside;
      const height=retained/scale;
      stats.held=retained;
      stats.kg=density*retained;
      stats.outside+=outside;
      stats.outside_kg+=excess;
      stats.delivery+=delivery;
      stats.inflow+=water;
      stats.max_inflow=Math.max(stats.max_inflow,water);
      const constrained=free-room>1e-9;
      if (constrained) stats.constrained++;
      if (outside>1e-9&&stats.first_excess===null) stats.first_excess=tick;
      if (height>stats.max_height) {
        if (stats.peak_hour===null||Math.round(height*bins)>Math.round(stats.max_height*bins)) stats.peak_hour=tick;
        stats.max_height=height;
      }
      if (height>=mark-1e-12) {
        if (stats.first_mark===null) stats.first_mark=tick;
        stats.longest=Math.max(stats.longest,++streak);
        stats.hours_at_mark++;
      } else streak=0;
      stats.residual_m3=Math.max(stats.residual_m3,Math.abs(start-outside-delivery-retained));
      stats.residual_kg=Math.max(stats.residual_kg,Math.abs(mass-leaving-excess-stats.kg));
      ensure(stats.residual_m3<=1e-7&&stats.residual_kg<=1e-8);
      if (detail) hours.push({hour:tick,height,inflow:water,delivery,outside,retained,kg:stats.kg,constrained});
      tick++;
      return {delivery,leaving,outside,excess};
    }
    function finish() {
      ensure(tick>0&&Math.abs(stats.inflow-stats.delivery-stats.held-stats.outside)<1e-6+stats.inflow*1e-10);
      const q=stats.inflow/(tick*3600*area);
      stats.steady_flux=q;
      stats.at_mean=g.length*(Math.sqrt(slope*slope+4*q/k)-slope)/(2*c);
      return stats;
    }
    return {stats,dispatch,finish,hours};
  }

  function simulate(series,site,p,physics,g,k,mode,detail) {
    const drain=layer(site.cell_m2,k,g,physics.drainage,detail);
    const params=mode==="available"?{...p,outage:"none"}:p;
    const service=Storm.solve(series,site,params,physics,mode==="even",false,drain);
    const result=drain.finish();
    ensure(Math.abs(result.delivery-service.pumped-service.sump)<1e-6&&
      Math.abs(result.outside-service.deficit)<1e-6);
    delete service.rows;
    return {layer:result,service,hours:drain.hours};
  }
  function family(series,site,p,physics,g,k,detail) {
    const run=mode=>simulate(series,site,p,physics,g,k,mode,detail);
    return {selected:run("selected"),even:run("even"),available:run("available")};
  }
  return {family,simulate};
})();
