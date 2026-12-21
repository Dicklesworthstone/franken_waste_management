"""Exercise the installed gas view and check cohorts against a second decay calculation."""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
import atlas_release
from atlas_release import payload, require


def audit(page):
    # Compute residual stock directly, then take consecutive differences. This
    # path does not call the Python code that integrated the decay curves.
    counts = page.evaluate("""() => {
      let rebuilt=0, paths=0, checks=0, filings=0, aboveModel=0, missing=0, earlier=0, scored=0, improved=0;
      function close(a,b){
        if(!Number.isFinite(a+b)||Math.abs(a-b)>1e-6)throw Error("mass mismatch");
      }
      for(const [key,r] of all){
        const m=r.replay;
        filings+=r.reports.length;aboveModel+=r.reports.filter(above).length;
        missing+=r.reports.filter(f=>f.model==null).length;
        if(r.trial?.predicted){
          const f=r.reports.find(x=>x.year===2020),trial=r.trial;
          if(f.open!=="N")throw Error("not a closed facility");
          earlier++;
          const errors=[];
          for(let j=0;j<3;j++){
            const y=2021+j;
            let total=0;
            for(const c of trial.cohorts)for(const p of c.parts){
              const potential=Number(c.t)*p.share*p.doc*p.docf*f.fraction*f.mcf*4/3;
              total+=potential*(Math.exp(-p.k*(y-c.year-1))-Math.exp(-p.k*(y-c.year)));
            }
            close(total,trial.predicted[j]);
            const target=r.reports.find(x=>x.year===y)?.model;
            if(target!=null)errors.push([Math.abs(total-target),Math.abs(f.model-target)]);
          }
          if(errors.length===3){
            scored++;
            for(const j of [0,1])close(errors.reduce((s,v)=>s+v[j],0)/3,trial.mae[j]);
            if(trial.mae[0]<trial.mae[1])improved++;
          }else if(trial.mae!=null)throw Error("partial trial scored");
        }
        if(m.status!=="sensitivity"&&m.paths)throw Error("unexpected forecast");
        if(m.rebuilt==null)continue;
        const f=r.reports.find(x=>x.year===2023);
        const parts=r.cohorts.flatMap(c=>c.parts.map(p=>[c.year,
          Number(c.t)*p.share*p.doc*p.docf*f.fraction*f.mcf*4/3,Number(p.k)]));
        function amount(t,factor){
          let sum=0;
          for(const [year,p,k] of parts){
            if(year>=t)continue;
            const left=age=>p*Math.exp(-age*k*factor);
            sum+=left(t-year-1)-left(t-year);
          }
          return sum;
        }
        close(m.rebuilt,amount(2023,1));rebuilt++;
        if(!m.paths)continue;
        if(Math.abs(m.delta)>0.01*f.model||r.history!=="nonnegative_remainder")throw Error("invalid scenario "+key);
        for(const [j,factor] of [0.75,1,1.25].entries()){
          for(const t of future){
            close(amount(t,factor),m.paths[j][t-2024]);checks++;
            if(j===1)close(contributions(r,t).reduce((s,v)=>s+v[2],0),m.paths[j][t-2024]);
          }
        }
        paths++;
      }
      return {rebuilt,paths,checks,filings,aboveModel,missing,earlier,scored,improved};
    }""")
    require(counts == dict(rebuilt=838, paths=744, checks=66960, filings=18670, aboveModel=1070, missing=121,
                           earlier=91, scored=86, improved=84),
            "unexpected filing or reconstruction counts")
    return counts


def exercise(page, receipt):
    page.goto(Path(receipt["entry"]).absolute().as_uri())
    page.click('a[href="methane.html"]')
    page.wait_for_selector("#timeline svg")
    require(receipt["views"]["methane"]["pin"] in page.inner_text("#origin"), "wrong methane pin")
    require(page.locator("#results button").count() == 1528 and "1,526" in page.inner_text("#overview"),
            "reporters merged across programs")
    counts = audit(page)
    require("hh:1000090" in page.inner_text("#identity") and "7,308.254303" in page.inner_text("#comparison")
            and "3,544.2" in page.inner_text("#readings") and "2,893.92" in page.inner_text("#readings")
            and "14,541.88" in page.inner_text("#changeSummary"), "wrong Grand Prairie calculation")
    page.click("#system summary")
    require("357,776,936.34" in page.inner_text("#hardware") and "51.6" in page.inner_text("#hardware"),
            "wrong gas quantity or concentration")
    page.click("#layers summary")
    require("222687" in page.inner_text("#inputs") and "hh_hist_yr_waste_qty_detl" in page.inner_text("#sourceRows"),
            "missing input citation")
    page.select_option("#horizon", "2053")
    page.fill("#capture", "0")
    require("2,521.21" in page.inner_text("#partition") and
            page.locator("#partition b").all_text_contents() == ["2,521.21", "0", "2,521.21"], "bad partition")
    page.fill("#upgrade", "0")
    require("Difference 0 t" in page.inner_text("#changeSummary"), "neutral change altered the total")
    page.select_option("#change", "2053")
    page.fill("#upgrade", "100")
    require("Difference 2,521.21 t" in page.inner_text("#changeSummary"), "change touched an earlier year")
    page.click("#benchmark summary")
    for name, n in (("closed", 186), ("scored", 86), ("excluded", 100), ("losses", 2)):
        page.click("#"+name)
        require(page.locator("#results button").count() == n, "incorrect 2020 cohort "+name)
    require("534.5661" in page.inner_text("#outcomes") or "139.3313" in page.inner_text("#outcomes"),
            "missing counterexample")
    page.click("#clear")
    page.fill("#query", "hh:1003667")
    require("Score withheld" in page.inner_text("#outcomes"), "scored an incomplete follow-up")
    page.click("#clear")
    page.select_option("#year", "2023")
    require(page.locator("#results button").count() == 1287, "wrong selection by year")
    page.select_option("#review", "over")
    require(page.locator("#results button").count() == 49 and "exceeds" in page.inner_text("#anomaly"),
            "missing recovery contradiction")
    page.select_option("#review", "generation_discrepancy")
    require(page.locator("#results button").count() == 36, "wrong replay discrepancies")
    page.click("#clear")
    for key, text in (("hh:1007274", "211,119.82342"), ("hh:1000291", "0.9999999"),
                      ("hh:1000370", "missing"), ("tt:1004449", "Industrial")):
        page.fill("#query", key)
        require(text in page.inner_text("#comparison") and page.is_hidden("#projection"),
                "unsupported scenario at "+key)
    require(page.locator("#readings b").nth(1).inner_text() == "0", "lost reported zero")
    page.click("#system summary")
    require("Clay cover" in page.inner_text("#hardware") and "Sand cover" in page.inner_text("#hardware"),
            "industrial cover lost")
    page.fill("#query", "hh:1000176")
    require(page.locator("#readings b").nth(1).inner_text() == "—", "imputed unreported recovery")
    page.fill("#query", "no such record")
    require(page.is_hidden("#card"), "stale selection after empty search")
    page.fill("#query", "1008180")
    require(page.locator("#results button").count() == 2, "lost a subpart")
    page.select_option("#program", "tt")
    page.click("#map")
    page.wait_for_selector("#side a#methane")
    page.click("#methane")
    page.locator("#identity").filter(has_text="tt:1008180").wait_for()
    page.set_viewport_size(dict(width=390, height=844))
    page.fill("#second", "120")
    for c, expected in [("50", "952.32 Pa"), ("200", "102.84 Pa"), ("600", "0.27 Pa")]:
        page.select_option("#leak", c)
        require(expected in page.inner_text("#bench"), "incorrect pressure experiment "+c)
    page.click("#clear")
    page.click("#layers summary")
    require(page.evaluate("document.documentElement.scrollWidth<=innerWidth"), "mobile page overflows")
    return counts


def run(opts):
    try:
        from playwright.sync_api import Error, sync_playwright
    except ImportError as exc:
        raise payload.Refusal(253, 5, "missing browser driver", "Install Playwright for Python.") from exc
    receipt = atlas_release.verify(opts.root, opts.expect)
    errors, external = [], []
    try:
        with sync_playwright() as p:
            with p.chromium.launch(channel="chrome", headless=True, args=["--disable-background-networking"]) as browser:
                page = browser.new_page(viewport=dict(width=1400, height=930), offline=True)
                page.on("pageerror", lambda error: errors.append(error))
                page.on("request", lambda r: external.append(r) if not r.url.startswith("file:") else None)
                counts = exercise(page, receipt)
    except Error as exc:
        raise ValueError("Methane browser step failed "+str(exc)[:240]) from exc
    require(not errors and not external, "page error or external request")
    require(atlas_release.verify(opts.root, opts.expect) == receipt, "release changed during replay")
    return dict(release=receipt["release"], page_errors=len(errors), external_requests=len(external),
                counts=counts, viewport_widths=[1400, 390], export_authorized=False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path("data/atlas"))
    parser.add_argument("--expect", required=True)
    opts = parser.parse_args()
    sys.exit(payload.run(lambda: run(opts)))
