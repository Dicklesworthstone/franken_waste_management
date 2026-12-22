"""Recompute all group-year experiments with the installed browser code and compare the full annual matrices."""
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dispatch_offline as offline
import dispatch_review as review
from dispatch import YEARS, require
from dispatch_years import METRICS


BATCH = """([scope,keys,fields,years]) => {
  const project = r => {
    const x=Object.fromEntries(fields.map(k=>[k,r[k]]));
    x.by_site=r.by_site ?? r.sites.map(s=>s.deficit);
    x.delayed=r.delayed;
    return x;
  };
  const replay=(key,y)=>{
    const start=(p,compare=false)=>DispatchStudy.run(key,y,p,false,compare);
    let r;
    const cases={};
    if (scope==="service") {
      r=start({},true);
      cases.pressure=project(r.operation);
      for (const label of ["oldest","nearest","dedicated","no_haul","extra_truck","extra_bay","extra_slot","no_outage"]) {
        cases[label]=project(r.comparisons[label]);
      }
    } else if (scope==="yard") {
      r=start({fleet:3,loads:8,unload:75},true);
      cases.yard=project(r.operation);
      cases.bay=project(r.comparisons.extra_bay);
      cases.slot=project(r.comparisons.extra_slot);
      cases.both=project(r.comparisons.both);
    } else if (scope==="reserve") {
      r=start({fleet:2});
      cases.open=project(r.operation);
      cases.reserve=project(start({fleet:2,booking:"reserve"}).operation);
      cases.slot=project(start({fleet:2,loads:7}).operation);
      cases.both=project(start({fleet:2,loads:7,booking:"reserve"}).operation);
    } else if (scope==="common") {
      for (const policy of ["pressure","oldest","nearest"]) {
        r=start({policy,gauge:"common"});
        cases[policy]=project(r.operation);
      }
    } else throw new Error("Unknown experiment");
    return {gauges:r.inputs.map(s=>s.station),start:r.wettest,cases};
  };
  return Object.fromEntries(keys.map(k=>[k,Object.fromEntries(years.map(y=>[y,replay(k,y)]))]));
}"""


def audit(page, view, data, args):
    studies = review.read(data, view["pin"], args)
    scores = {}
    for name, info in studies.items():
        rows = info["results"]
        keys = sorted(rows)
        counts = Counter()
        for start in range(0, len(keys), 25):
            subset = keys[start:start+25]
            expected = {k: rows[k] for k in subset}
            computed = page.evaluate(BATCH, [name, subset, METRICS, YEARS])
            offline.same(expected, computed, counts, name)
            for pair in computed.values():
                counts["cases"] += sum(len(r["cases"]) for r in pair.values())
            if start % 200 == 0:
                print(name, start+len(subset), "of", len(keys), "compared", file=sys.stderr, flush=True)
        require(counts["cases"] == info["summary"]["cases"], "wrong matrix size")
        scores[name] = dict(groups=len(rows), sha256=getattr(args, name+"_pin"), **counts)
    return scores


if __name__ == "__main__":
    offline.main(__doc__, audit, review.add_files)
